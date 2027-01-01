//! Enter in a dialog whose buttons answer for themselves: it acts as it goes
//! down, and only once.

use super::CONFIRM_KEY;
use gpui_kit::component::dialog::Confirm;
use gpui_kit::{App, KeyDownEvent, Window};

/// Runs the dialog's `Confirm` as an unmodified Enter goes down on a button
/// whose parent handles `Confirm`; for that parent's `capture_key_down`.
///
/// Since gpui-kit 1.0 a dialog leaves Enter to the focused button, which GPUI
/// presses when the key is let go. Here Enter acts as it goes down instead, and
/// the button never hears it: its release, with the dialog already answered and
/// still animating out, can't press the button as well.
pub(crate) fn enter_runs_confirm(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    if event.keystroke.key == CONFIRM_KEY && !event.keystroke.modifiers.modified() {
        cx.stop_propagation();
        window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
    }
}
