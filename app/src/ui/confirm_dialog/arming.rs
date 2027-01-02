//! Arming (security pass 2, S1; pass 3, S7): a dialog someone else opens - an
//! agent's approval - can appear, and take focus, while the user is typing or
//! clicking elsewhere, and an Enter, Space or click already on its way would
//! answer it. Such a dialog ignores its confirm routes until it has been in
//! front of the user for [`APPROVAL_ARMING_DELAY`]:
//!
//! - The delay counts from the first frame the window is active with focus in
//!   the dialog, not from when it opened - bringing a hidden or minimised app
//!   forward can take longer than the delay - and starts again whenever the
//!   window stops being active or focus leaves the dialog.
//! - Until then, a click on a confirm button does nothing, and neither does one
//!   whose press came before: the button has to go down, as well as up, once
//!   the dialog has armed (App#612).
//! - Until then, a confirm key (Enter, Space, the confirm shortcuts) does
//!   nothing, and it must be let go before any confirm key counts: a key held
//!   down from before the dialog, auto-repeating, never answers it - not
//!   even Space, which presses a focused button when it is let go. Only that
//!   key's own release lets go of it: tapping another key while it repeats
//!   doesn't.
//!
//! Escape, Cancel and the close control work at once. Recoverable dialogs
//! still confirm on Enter once armed, so the keyboard-first tiers hold.

use super::fresh_key::FreshKey;
use super::{Alternate, Confirmation, Detail, Handler, show};
use crate::consts::APPROVAL_ARMING_DELAY;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::{
    Action, App, ClickEvent, KeyDownEvent, MouseButton, MouseDownEvent, Pixels, Point,
    Subscription, Window,
};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

/// When a dialog's confirm routes start working.
#[derive(Clone)]
pub(super) struct Arming {
    /// `None`: at once.
    gate: Option<Rc<Gate>>,
    /// Keeps a held shortcut from answering, in every dialog.
    fresh: Rc<FreshKey>,
}

/// An armed dialog's state, shared by its buttons' handlers.
#[derive(Default)]
struct Gate {
    /// Since when the user has had the dialog in front of them - the window
    /// active, focus in the dialog - by the app's clock; `None` while not.
    attended_since: Cell<Option<Instant>>,
    /// The keys that came too early - before the dialog armed, or
    /// auto-repeating - and haven't been let go since, by name ("enter"):
    /// until each is, no confirm key counts. `None` for one whose name wasn't
    /// heard, which any release lets go of.
    held: RefCell<Vec<Option<String>>>,
    /// The key last pressed in the dialog's window, heard before any binding
    /// acts on it: a confirm action doesn't say which key it came from.
    last_pressed: RefCell<Option<String>>,
    /// Where the left button last went down on the buttons, if the dialog had
    /// armed by then and has stayed in front of the user since: the one press
    /// whose click may answer.
    armed_press: Cell<Option<Point<Pixels>>>,
    /// Hears [`Self::last_pressed`]; dropped with the dialog.
    _keystrokes: RefCell<Option<Subscription>>,
}

impl Gate {
    fn hold(&self, key: Option<String>) {
        let mut held = self.held.borrow_mut();
        if !held.contains(&key) {
            held.push(key);
        }
    }
}

impl Arming {
    /// Armed from the start: a dialog the user opened.
    pub(super) fn now(window: &Window, cx: &mut App) -> Self {
        Self {
            gate: None,
            fresh: FreshKey::new(window, cx),
        }
    }

    /// Waits to arm: a dialog the user didn't open, in `window`.
    fn gated(window: &Window, cx: &mut App) -> Self {
        let gate = Rc::new(Gate::default());
        let handle = window.window_handle();
        let weak: Weak<Gate> = Rc::downgrade(&gate);
        let keystrokes = cx.intercept_keystrokes(move |event, window, _| {
            if window.window_handle() != handle {
                return;
            }
            if let Some(gate) = weak.upgrade() {
                *gate.last_pressed.borrow_mut() = Some(event.keystroke.key.clone());
            }
        });
        *gate._keystrokes.borrow_mut() = Some(keystrokes);
        Self {
            gate: Some(gate),
            fresh: FreshKey::new(window, cx),
        }
    }

    /// Called as the dialog draws, with whether the user has it in front of
    /// them: starts the delay the first time they do, and stops it when they
    /// don't.
    pub(super) fn attend(&self, attending: bool, cx: &App) {
        let Some(gate) = &self.gate else { return };
        match (attending, gate.attended_since.get()) {
            (true, None) => gate
                .attended_since
                .set(Some(cx.background_executor().now())),
            (false, Some(_)) => {
                gate.attended_since.set(None);
                gate.armed_press.set(None);
            }
            (true, Some(_)) | (false, None) => {}
        }
    }

    /// A mouse button went down on the dialog's buttons, heard before the
    /// button under it. Each left press replaces the one before.
    pub(super) fn mouse_pressed(&self, event: &MouseDownEvent, cx: &App) {
        if let Some(gate) = &self.gate
            && event.button == MouseButton::Left
        {
            let armed = gate.delay_passed(cx);
            gate.armed_press.set(armed.then_some(event.position));
        }
    }

    /// Whether a click on a confirm button that no key made counts: both its
    /// press and its release came once the dialog had armed. A screen reader's
    /// press is a mouse press and release at once, so it only has to wait.
    fn click_ready(&self, event: &ClickEvent, cx: &App) -> bool {
        let Some(gate) = &self.gate else { return true };
        let pressed = gate.armed_press.take();
        // GPUI makes no touch clicks on the desktop; one has no press to check.
        let ClickEvent::Mouse(click) = event else {
            return false;
        };
        pressed == Some(click.down.position) && gate.delay_passed(cx)
    }

    /// Whether a confirm key counts. One that doesn't, because the dialog
    /// hasn't armed, has to be let go ([`Self::key_released`]) before any
    /// confirm key does.
    pub(super) fn key_ready(&self, cx: &App) -> bool {
        let Some(gate) = &self.gate else { return true };
        // Not known to be a fresh press: not an answer.
        if self.fresh.is_unheard() {
            return false;
        }
        let pressed = gate.last_pressed.borrow().clone();
        if gate.held.borrow().is_empty() && gate.delay_passed(cx) {
            return true;
        }
        // Too early, or while a key is held: this key has to be let go too.
        gate.hold(pressed);
        false
    }

    /// Whether the shortcut `action` answers: a confirm key that, in any
    /// dialog, has to be freshly pressed ([`FreshKey`]).
    pub(super) fn shortcut_ready(&self, action: &dyn Action, cx: &mut App) -> bool {
        self.fresh.judge(action, cx) && self.key_ready(cx)
    }

    /// Whether a click on a confirm button answers: a press of the focused
    /// button with Space or Enter is a confirm key, a mouse click a click.
    pub(super) fn answers(&self, event: &ClickEvent, cx: &App) -> bool {
        if event.is_keyboard() {
            self.key_ready(cx)
        } else {
            self.click_ready(event, cx)
        }
    }

    /// A key went down in the dialog that no binding took: Enter, Space -
    /// which a focused button presses on its release - or a shortcut waiting
    /// to be judged. One that comes before arming, or auto-repeats, holds the
    /// confirm keys back until its release is heard. A later press that isn't
    /// marked as held doesn't show it was let go: X11 marks no repeat.
    pub(super) fn key_pressed(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        if let Some(gate) = &self.gate {
            let key = &event.keystroke.key;
            if event.is_held || !gate.delay_passed(cx) {
                gate.hold(Some(key.clone()));
            }
        }
        self.fresh.heard(event, window, cx);
    }

    /// `key` was let go in the dialog: it holds the confirm keys back no
    /// longer, nor does a held key whose name wasn't heard. Called once the
    /// release has been handled: a button pressed by it decides on the hold
    /// as it stood.
    pub(super) fn key_released(&self, key: &str) {
        if let Some(gate) = &self.gate {
            gate.held
                .borrow_mut()
                .retain(|held| held.as_deref().is_some_and(|held| held != key));
        }
    }
}

impl Gate {
    fn delay_passed(&self, cx: &App) -> bool {
        self.attended_since
            .get()
            .is_some_and(|since| cx.background_executor().now() >= since + APPROVAL_ARMING_DELAY)
    }
}

/// What an armed dialog runs: its confirm, an optional alternate confirm,
/// and its cancel.
pub(crate) struct Answers {
    pub(crate) on_confirm: Handler,
    pub(crate) alternate: Option<Alternate>,
    pub(crate) on_cancel: Handler,
}

/// [`super::open_with`] for a dialog the user didn't open: its confirm routes
/// wait to arm. An alternate adds a second confirm button on
/// [`super::ConfirmAlternate`]'s key - only for a recoverable question, whose
/// Enter presses the default. Returns the dialog's id, to close it by.
pub(crate) fn open_armed(
    confirmation: Confirmation,
    details: Vec<Detail>,
    answers: Answers,
    window: &mut Window,
    cx: &mut App,
) -> DialogId {
    debug_assert!(
        answers.alternate.is_none() || confirmation.severity == super::Severity::Recoverable,
        "an alternate confirm is only for a recoverable question"
    );
    show(
        confirmation,
        details,
        answers.on_confirm,
        answers.alternate,
        answers.on_cancel,
        Arming::gated(window, cx),
        window,
        cx,
    )
}
