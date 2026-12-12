//! The platform's notification service through `notify-rust`
//! (`desktop-notifications` D5): the freedesktop D-Bus service on Linux and
//! the BSDs; on macOS the older notification center, used when the
//! `UNUserNotificationCenter` backend ([`super::macos`]) can't be - an
//! unbundled build, or authorization failing - and nothing on Windows.
//!
//! D-Bus reports a click through the default action, on a thread that waits
//! for it, and withdraws by id (`CloseNotification`). The older macOS center
//! reports no click without blocking the main run loop, and can't withdraw,
//! so there a click only brings Fernrohr forward.

use super::{Backend, Clicks, Note};
use std::sync::Arc;

pub(super) fn backend() -> Arc<dyn Backend> {
    Arc::new(System::default())
}

#[derive(Default)]
pub(super) struct System {
    /// Each shown notification's server id and text, by identifier, so a
    /// withdrawal can name it. D-Bus only.
    #[cfg(all(unix, not(target_os = "macos")))]
    shown: Arc<parking_lot::Mutex<std::collections::HashMap<String, (u32, Note)>>>,
}

#[cfg(target_os = "macos")]
impl Backend for System {
    fn post(&self, _id: &str, note: &Note, _clicks: &Clicks) -> Result<(), String> {
        static APPLICATION: std::sync::Once = std::sync::Once::new();
        APPLICATION.call_once(|| {
            // Fails only when it was set already, or in a build macOS doesn't
            // know by that identifier (`cargo run`); the spec accepts that a
            // development build may show nothing.
            if let Err(error) = notify_rust::set_application(crate::consts::BUNDLE_IDENTIFIER) {
                log::debug!(target: "fernrohr::notify", "notifications as {}: {error}", crate::consts::BUNDLE_IDENTIFIER);
            }
        });
        // The handle sends the notification when it drops, not waiting for
        // the user.
        notify_rust::Notification::new()
            .summary(&note.title)
            .body(&note.body)
            .show()
            .map(drop)
            .map_err(|error| error.to_string())
    }

    fn withdraw(&self, _id: &str) {}
}

/// The action a click on the notification's body reports.
#[cfg(all(unix, not(target_os = "macos")))]
const DEFAULT_ACTION: &str = "default";

#[cfg(all(unix, not(target_os = "macos")))]
impl System {
    fn notification(note: &Note) -> notify_rust::Notification {
        let mut notification = notify_rust::Notification::new();
        notification
            .appname(crate::consts::APP_NAME)
            .summary(&note.title)
            .body(&note.body)
            // Without a default action, a click on the body reports nothing.
            .action(DEFAULT_ACTION, "Show");
        notification
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
impl Backend for System {
    fn post(&self, id: &str, note: &Note, clicks: &Clicks) -> Result<(), String> {
        let handle = Self::notification(note)
            .show()
            .map_err(|error| error.to_string())?;
        let server_id = handle.id();
        self.shown
            .lock()
            .insert(id.to_string(), (server_id, note.clone()));
        let (id, clicks, shown) = (id.to_string(), clicks.clone(), self.shown.clone());
        // Waiting blocks until the user acts or it closes, so on a thread of
        // its own; it ends with the notification.
        let waited = std::thread::Builder::new()
            .name("fernrohr-notify-wait".into())
            .spawn(move || {
                handle.wait_for_action(|action| {
                    if action == DEFAULT_ACTION {
                        let _ = clicks.send(id.clone());
                    }
                });
                let mut shown = shown.lock();
                if shown
                    .get(&id)
                    .is_some_and(|(shown_id, _)| *shown_id == server_id)
                {
                    shown.remove(&id);
                }
            });
        waited.map(drop).map_err(|error| error.to_string())
    }

    fn withdraw(&self, id: &str) {
        let Some((server_id, note)) = self.shown.lock().remove(id) else {
            return;
        };
        // The handle that showed it is the waiting thread's, and closing takes
        // a handle: re-show the same text under its server id, which replaces
        // it in place, and close that.
        match Self::notification(&note).id(server_id).show() {
            Ok(handle) => handle.close(),
            Err(error) => {
                log::debug!(target: "fernrohr::notify", "couldn't withdraw {id}: {error}")
            }
        }
    }
}

#[cfg(not(unix))]
impl Backend for System {
    fn post(&self, _: &str, _: &Note, _: &Clicks) -> Result<(), String> {
        Err("desktop notifications aren't supported on this platform".to_string())
    }

    fn withdraw(&self, _: &str) {}
}
