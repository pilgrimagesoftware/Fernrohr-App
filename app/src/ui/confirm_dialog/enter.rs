//! Enter in a dialog whose buttons' parents answer it: it acts as it goes down.

use gpui_kit::component::dialog::Confirm;
use gpui_kit::{App, KeyDownEvent, Window};

/// The key gpui-kit binds the dialog's `Confirm` to.
const CONFIRM_KEY: &str = "enter";

/// Runs the dialog's `Confirm` as an unmodified Enter goes down on a button
/// whose parent handles `Confirm`; for that parent's `capture_key_down`.
///
/// Since gpui-kit 1.0 a dialog leaves Enter to the focused button, which GPUI
/// presses when the key is let go, past those handlers. Here Enter acts as it
/// goes down, as in the rest of the app, and nothing else hears that press. An
/// auto-repeat isn't a press: it may be the Enter that opened the dialog.
pub(crate) fn enter_runs_confirm(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    if event.keystroke.key == CONFIRM_KEY && !event.keystroke.modifiers.modified() && !event.is_held
    {
        cx.stop_propagation();
        window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
    }
}
