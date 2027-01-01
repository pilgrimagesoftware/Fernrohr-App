//! Tells a fresh press of an answer's shortcut from an auto-repeat.
//!
//! A shortcut reaches its handler as an action, which doesn't say whether the
//! key was just pressed or has been held since before the dialog opened. Only
//! the key event does, and a binding that handles the key keeps the event from
//! every listener. So the handler doesn't answer at once: it leaves the action
//! with [`FreshKey::judge`] and lets the key through to the dialog's key
//! listener, which answers if the press is fresh ([`FreshKey::heard`]). Keys
//! aren't named anywhere, so this holds for a rebound key or a chord too.
//!
//! Two consequences, both on the side of not answering: a shortcut that is
//! also the start of a longer one never answers, as GPUI replays it without
//! saying whether it was held; and another command bound to the same key where
//! the dialog is open takes the key first.

use gpui_kit::{Action, App, KeyDownEvent, Subscription, Window};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// What is known of the key now being handled in a dialog's window.
#[derive(Default)]
pub(super) struct FreshKey {
    /// A key is being handled, and its event hasn't been heard.
    unheard: Cell<bool>,
    /// The answer that key asked for, until its event is heard.
    waiting: RefCell<Option<Box<dyn Action>>>,
    /// Hears each key before any binding does; dropped with the dialog.
    _keystrokes: RefCell<Option<Subscription>>,
}

impl FreshKey {
    pub(super) fn new(window: &Window, cx: &mut App) -> Rc<Self> {
        let fresh = Rc::new(Self::default());
        let handle = window.window_handle();
        let weak: Weak<Self> = Rc::downgrade(&fresh);
        let keystrokes = cx.intercept_keystrokes(move |_, window, cx| {
            let Some(fresh) = weak.upgrade() else { return };
            if window.window_handle() != handle {
                return;
            }
            fresh.unheard.set(true);
            fresh.waiting.take();
            // Once the key has been handled, an action comes from elsewhere -
            // unless the key waits for the rest of a chord.
            window.defer(cx, move |window, _| {
                if !window.has_pending_keystrokes() {
                    fresh.unheard.set(false);
                    fresh.waiting.take();
                }
            });
        });
        *fresh._keystrokes.borrow_mut() = Some(keystrokes);
        fresh
    }

    pub(super) fn is_unheard(&self) -> bool {
        self.unheard.get()
    }

    /// Whether `action` may answer now. If its key's event is still to be
    /// heard, keeps it for [`Self::heard`] and lets the key through.
    pub(super) fn judge(&self, action: &dyn Action, cx: &mut App) -> bool {
        if !self.unheard.get() {
            return true;
        }
        self.waiting
            .borrow_mut()
            .get_or_insert_with(|| action.boxed_clone());
        cx.propagate();
        false
    }

    /// The dialog's key listener heard `event`: a fresh press sends the answer
    /// it asked for again, now to be acted on; a repeat drops it.
    pub(super) fn heard(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        if is_replay(event) {
            return;
        }
        self.unheard.set(false);
        if let Some(action) = self.waiting.take()
            && !event.is_held
        {
            window.dispatch_action(action, cx);
        }
    }
}

/// Whether `event` may be GPUI replaying the start of a chord that didn't
/// complete: it marks those this way, and never as held, even if they were.
/// (Windows marks AltGr characters so too; those don't answer either.)
pub(super) fn is_replay(event: &KeyDownEvent) -> bool {
    event.prefer_character_input
}
