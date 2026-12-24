//! What happens to each approval question, in the application log (App#563):
//! asked, answered, withdrawn, its dialog gone from the screen, and every
//! mouse press in its window meanwhile. A report that the buttons did nothing
//! can then say whether the presses arrived, and what the dialog was doing.
//!
//! By question id only, never what is asked or by whom: a log can end up in a
//! public bug report.

use crate::mcp::approval::Answer;
use gpui_kit::*;
use std::cell::Cell;
use std::rc::{Rc, Weak};

/// A question's dialog, from asked until gone from the screen. The dialog's
/// own handlers hold it, so dropping it says the dialog went, however it did.
pub(super) struct Shown {
    id: u64,
    window: AnyWindowHandle,
    /// Answered or withdrawn: its dialog is on its way out, but still drawn
    /// and in the way of presses until it has gone.
    closing: Cell<bool>,
}

impl Shown {
    /// The user chose `answer`. `heard` is false when the call that asked had
    /// already gone.
    pub(super) fn answered(&self, answer: Answer, heard: bool) {
        self.closing.set(true);
        let id = self.id;
        log::info!("approval question {id}: answered {answer:?}, heard by its call: {heard}");
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        log::info!("approval question {}: dialog removed", self.id);
    }
}

/// The questions whose dialogs are on screen: usually one, and one more while
/// the last is on its way out.
#[derive(Default)]
struct OnScreen(Vec<Weak<Shown>>);

impl Global for OnScreen {}

/// Every question still on screen.
fn on_screen(cx: &App) -> impl Iterator<Item = Rc<Shown>> {
    cx.try_global::<OnScreen>()
        .into_iter()
        .flat_map(|on_screen| on_screen.0.iter().filter_map(Weak::upgrade))
}

/// Question `id` is asked in `window`. The dialog's handlers keep what this
/// returns.
pub(super) fn opened(id: u64, window: &Window, cx: &mut App) -> Rc<Shown> {
    let active = window.is_window_active();
    log::info!("approval question {id}: opened, window active: {active}");
    let shown = Rc::new(Shown {
        id,
        window: window.window_handle(),
        closing: Cell::new(false),
    });
    let questions = &mut cx.default_global::<OnScreen>().0;
    questions.retain(|question| question.strong_count() > 0);
    questions.push(Rc::downgrade(&shown));
    shown
}

/// Question `id` is withdrawn: its call went away first.
pub(super) fn withdrawn(id: u64, cx: &App) {
    log::info!("approval question {id}: withdrawn");
    for shown in on_screen(cx).filter(|shown| shown.id == id) {
        shown.closing.set(true);
    }
}

/// Logs each mouse press in the window it is drawn in while a question shows
/// there. A main window draws it before `first_click::guard`, which stops the
/// press that activates the window, so that one is logged too.
pub(crate) fn press_log() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, _, window, _| {
            window.on_mouse_event(|event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let (handle, active) = (window.window_handle(), window.is_window_active());
                for shown in on_screen(cx).filter(|shown| shown.window == handle) {
                    log::info!(
                        "approval question {}: mouse press, first mouse: {}, window active: \
                         {active}, closing: {}",
                        shown.id,
                        event.first_mouse,
                        shown.closing.get(),
                    );
                }
            });
        },
    )
    .absolute()
    .size_0()
}
