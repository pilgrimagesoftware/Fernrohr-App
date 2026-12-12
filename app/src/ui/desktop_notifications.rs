//! The Desktop notifications preference (`desktop-notifications` D7): whether
//! Fernrohr posts a desktop notification when a context needs the user while
//! another application is active. On by default.
//!
//! Toggle Desktop Notifications is a palette command with no default key, and
//! the checkbox in Settings > Notifications dispatches it, so both take one
//! path. Turning it off withdraws the notifications still up; turning it on
//! posts nothing for items already pending.

use crate::command::{Command, CommandRegistry};
use crate::config::{self, ui::DesktopNotifications, ui::UiConfig};
use gpui_kit::{App, Global, actions};
use std::path::{Path, PathBuf};

actions!(notifications, [ToggleDesktopNotifications]);

/// The command's id.
pub const TOGGLE_COMMAND_ID: &str = "notifications.toggle";

/// The checkbox's label in Settings, and what the docs call the setting.
pub const LABEL: &str = "Show desktop notifications when Fernrohr needs you";

/// The current preference, and the file it's saved to - none in tests that
/// never call [`init`], so nothing is written.
struct Preference {
    value: DesktopNotifications,
    path: Option<PathBuf>,
}

impl Global for Preference {}

/// Remembers the stored preference and the file (`ui.toml`) it came from.
pub fn init(value: DesktopNotifications, path: PathBuf, cx: &mut App) {
    cx.set_global(Preference {
        value,
        path: Some(path),
    });
}

/// The current preference: the one last set, else the default (on).
pub fn current(cx: &App) -> DesktopNotifications {
    cx.try_global::<Preference>()
        .map_or(DesktopNotifications::default(), |preference| {
            preference.value
        })
}

/// Whether notifications are posted.
pub(crate) fn enabled(cx: &App) -> bool {
    current(cx) == DesktopNotifications::On
}

/// Makes `value` the preference and saves it. Off withdraws what is up. A
/// no-op when it's already current.
pub fn set(value: DesktopNotifications, cx: &mut App) {
    if value == current(cx) {
        return;
    }
    let path = cx
        .try_global::<Preference>()
        .and_then(|preference| preference.path.clone());
    cx.set_global(Preference {
        value,
        path: path.clone(),
    });
    if value == DesktopNotifications::Off {
        crate::notify::withdraw_delivered(cx);
    }
    if let Some(path) = path {
        save(value, &path);
    }
}

/// Rewrites only `desktop_notifications` in the preference file.
fn save(value: DesktopNotifications, path: &Path) {
    let mut ui: UiConfig = config::load(path);
    ui.desktop_notifications = value;
    if let Err(error) = config::save(path, &ui) {
        log::warn!(
            "failed to save the desktop notifications preference to {}: {error}",
            path.display()
        );
    }
}

pub(crate) fn register_commands(registry: &mut CommandRegistry) {
    registry.register(Command {
        id: TOGGLE_COMMAND_ID,
        title: "Toggle Desktop Notifications",
        default_binding: "",
        context: None,
        action: Box::new(ToggleDesktopNotifications),
        menu: None,
    });
}

/// The app-wide handler. Called once at startup, beside the other windows'.
pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ToggleDesktopNotifications, cx: &mut App| set(current(cx).toggled(), cx));
}
