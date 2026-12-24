//! The click that brings a window forward only brings it forward (App#520).
//!
//! macOS hands a click on an inactive window to the window as well as
//! activating it (gpui accepts the first mouse), so a click meant only to
//! focus the window - often aimed at whatever was behind it - landed on the
//! content: a dialog's backdrop, a confirm button, a row's action. [`guard`]
//! swallows that click, as most Mac apps do. It does nothing elsewhere: no
//! other platform marks a click as the activating one.
//!
//! In the windows where a click can act on a cluster without asking first -
//! a main window, and the Connections window. Settings, About and the other
//! utility windows keep click-through.

use gpui_kit::*;

/// Swallows the first, activating click on the window it is drawn in. The
/// window's content view draws it before its content (a main window draws only
/// `agent_approval::press_log`, which stops nothing, before it): mouse listeners
/// hear an event in the order they were drawn in, front-most last, so this one
/// hears it before anything else in the window - gpui-kit's dialog and sheet
/// layers included, which draw after the content.
pub(crate) fn guard() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, _, window, _| {
            window.on_mouse_event(|event: &MouseDownEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.first_mouse {
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests;
