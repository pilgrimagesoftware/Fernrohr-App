//! The Settings window's Notifications section (`desktop-notifications` D7):
//! the Desktop notifications switch, a checkbox that dispatches the same
//! Toggle Desktop Notifications command as the palette, and what it covers.
//! The checkbox is a tab stop; Space toggles it.

use crate::ui::desktop_notifications::{LABEL, ToggleDesktopNotifications};
use gpui_kit::*;

/// The checkbox's element id.
pub(crate) const CHECKBOX: &str = "settings-desktop-notifications";

/// What the switch covers, under it.
const NOTE: &str = "While another application is active, Fernrohr posts one notification for \
                    an agent's request awaiting your approval, a manual tunnel awaiting \
                    confirmation, or a context that needs you to sign in again. Clicking it \
                    opens the window that needs you. Fernrohr's own prompts appear either way.";

/// The section: one card with the switch and its note.
pub(super) fn section(cx: &App) -> impl IntoElement {
    use super::card::{body, card, hint};
    let on = crate::ui::desktop_notifications::enabled(cx);
    body(cx).child(
        card("Desktop notifications", cx)
            .child(
                gpui_kit::component::checkbox::Checkbox::new(CHECKBOX)
                    .label(LABEL)
                    .checked(on)
                    .on_click(|_checked, window, cx| {
                        window.dispatch_action(Box::new(ToggleDesktopNotifications), cx)
                    }),
            )
            .child(hint(NOTE, cx)),
    )
}
