//! The Notifications section from the keyboard (`desktop-notifications` D7):
//! the tab reached and the switch toggled with Tab and Space, each way; and
//! Toggle Desktop Notifications registered for the palette, flipping the
//! same setting the switch shows.

use super::super::Section;
use super::super::notifications::CHECKBOX;
use super::layout::{press_button, shown};
use super::{app, open};
use crate::command::CommandRegistry;
use crate::config::ui::DesktopNotifications;
use crate::ui::desktop_notifications::{TOGGLE_COMMAND_ID, ToggleDesktopNotifications, current};
use gpui_kit::{TestAppContext, VisualTestContext};

#[gpui_kit::test]
async fn the_switch_toggles_from_the_keyboard(cx: &mut TestAppContext) {
    let main = app(cx);
    let (handle, _) = open(main, cx);
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    press_button(&mut vcx, handle.into(), Section::Notifications.button_id());
    assert_eq!(shown(cx, handle), Section::Notifications);
    assert_eq!(vcx.update(|_, cx| current(cx)), DesktopNotifications::On);

    press_button(&mut vcx, handle.into(), CHECKBOX);
    assert_eq!(vcx.update(|_, cx| current(cx)), DesktopNotifications::Off);
    press_button(&mut vcx, handle.into(), CHECKBOX);
    assert_eq!(vcx.update(|_, cx| current(cx)), DesktopNotifications::On);
}

#[gpui_kit::test]
async fn the_toggle_command_flips_the_setting(cx: &mut TestAppContext) {
    let main = app(cx);
    let mut registry = CommandRegistry::new();
    crate::ui::desktop_notifications::register_commands(&mut registry);
    let command = registry
        .iter()
        .find(|command| command.id == TOGGLE_COMMAND_ID)
        .expect("registered for the palette");
    assert_eq!(command.title, "Toggle Desktop Notifications");
    assert!(command.context.is_none(), "offered everywhere");

    let mut vcx = VisualTestContext::from_window(main.into(), cx);
    vcx.update(|window, cx| window.dispatch_action(Box::new(ToggleDesktopNotifications), cx));
    vcx.run_until_parked();
    assert_eq!(vcx.update(|_, cx| current(cx)), DesktopNotifications::Off);
}
