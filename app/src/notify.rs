//! Desktop notifications (`desktop-notifications`): one notification per item
//! that needs the user, posted only while Fernrohr isn't the active
//! application, withdrawn once the item is resolved, and a click that focuses
//! what needs the user.
//!
//! Sources - an agent's request, a manual tunnel awaiting confirmation, a
//! context whose sign-in expired - report through [`raise`] and [`resolve`]
//! ([`attention`], design D1). Each one samples [`app_is_active`] before it
//! brings anything forward, and passes the sample in (D2).
//!
//! Backends post and withdraw off the main thread, in order, on one worker
//! ([`queue`]); a failure is logged at `warn` and otherwise ignored, since
//! every item also has an in-app prompt. Clicks come back over a channel and
//! are routed on the main thread ([`clicks`], D3). The platform's backend is
//! [`macos`]'s `UNUserNotificationCenter` on a bundled macOS build, else
//! [`system`]'s `notify-rust` (D4, D5).

mod active;
mod attention;
mod clicks;
#[cfg(target_os = "macos")]
mod macos;
mod queue;
mod system;

pub(crate) use active::app_is_active;
pub(crate) use attention::{
    AttentionKey, FocusTarget, Prompt, raise, resolve, resolve_where, withdraw_delivered,
};

/// One notification's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Note {
    pub(crate) title: String,
    pub(crate) body: String,
}

/// Where a backend reports a click: the clicked notification's identifier.
/// Sending never blocks, so a platform callback on any thread may use it.
pub(crate) type Clicks = tokio::sync::mpsc::UnboundedSender<String>;

/// Shows and withdraws notifications. Called on the notification worker
/// ([`queue`]), one call at a time and in order, so it may block briefly, but
/// must not wait for the user: a backend that reports clicks by waiting does
/// it on a thread of its own.
pub(crate) trait Backend: Send + Sync {
    /// Shows `note` under `id`, reporting a click on it by sending `id` on
    /// `clicks`.
    fn post(&self, id: &str, note: &Note, clicks: &Clicks) -> Result<(), String>;

    /// Removes `id`'s notification, shown or not yet shown. Best effort.
    fn withdraw(&self, id: &str);
}

#[cfg(test)]
pub(crate) use active::{set_test_active, set_test_active_follows_windows};
#[cfg(test)]
pub(crate) use attention::{set_backend, test_flush};

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
