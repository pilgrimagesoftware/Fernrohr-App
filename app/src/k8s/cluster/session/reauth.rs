//! A context that needs the user to sign in again (`desktop-notifications`
//! D6): after a 401, [`ClusterRegistry::handle_unauthorized`] pauses the
//! context and refreshes its credentials. This watches that refresh and
//! raises one notification when it fails - a `Failed` state, or the stream
//! ending without `Connected` - or is still running after
//! [`crate::consts::REAUTH_NOTIFY_AFTER`], as an exec plugin waiting for a
//! browser sign-in does.
//!
//! Both raise the same key, so they give one notification. It is resolved
//! when the refresh connects and when the session goes. Its in-app
//! counterpart is the context's Paused capsule.

use super::*;
use crate::notify::{AttentionKey, FocusTarget, Prompt};

/// Why a context needs the user's sign-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SignIn {
    /// The refresh failed.
    Failed,
    /// The refresh is still running - waiting for the user, likely.
    Waiting,
}

impl ClusterRegistry {
    /// Applies a credential refresh's states for `context_name`: `Connected`
    /// resumes it ([`Self::refresh_client`]); a failure, the stream ending
    /// without `Connected`, or the refresh outlasting
    /// [`crate::consts::REAUTH_NOTIFY_AFTER`] raises its sign-in item.
    /// `was_active` is whether Fernrohr was in front when the 401 arrived.
    pub(super) fn watch_refresh(
        cx: &mut App,
        context_name: String,
        mut states: tokio::sync::mpsc::Receiver<ConnectionState>,
        was_active: bool,
    ) {
        let waiting = context_name.clone();
        // Owned by this refresh's watcher, which drops it - cancelling it -
        // once the refresh connects or ends, so it can't fire during a later
        // refresh of the same context with this one's `was_active`.
        let mut timer = Some(cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(crate::consts::REAUTH_NOTIFY_AFTER)
                .await;
            cx.update(|cx| Self::needs_sign_in(cx, &waiting, SignIn::Waiting, was_active));
        }));
        cx.spawn(async move |cx| {
            let mut connected = false;
            while let Some(state) = states.recv().await {
                match state {
                    ConnectionState::Connected(client) => {
                        connected = true;
                        timer = None;
                        cx.update(|cx| Self::refresh_client(cx, &context_name, client));
                    }
                    ConnectionState::Failed(_) => cx.update(|cx| {
                        Self::needs_sign_in(cx, &context_name, SignIn::Failed, was_active)
                    }),
                    ConnectionState::Connecting | ConnectionState::WaitingForTunnel => {}
                }
            }
            drop(timer);
            if !connected {
                cx.update(|cx| Self::needs_sign_in(cx, &context_name, SignIn::Failed, was_active));
            }
        })
        .detach();
    }

    /// Raises `context_name`'s sign-in item, if it is still paused for a
    /// credential refresh: a refresh that connected meanwhile, or a context
    /// disconnected meanwhile, needs nothing.
    fn needs_sign_in(cx: &mut App, context_name: &str, why: SignIn, was_active: bool) {
        if !Self::refreshing_credentials(cx, context_name) {
            return;
        }
        crate::notify::raise(
            AttentionKey::Reauth(context_name.to_string()),
            sign_in_prompt(context_name, why),
            was_active,
            cx,
        );
    }

    fn refreshing_credentials(cx: &App, context_name: &str) -> bool {
        cx.has_global::<Self>()
            && cx.global::<Self>().sessions.contains_key(context_name)
            && matches!(
                Self::health(cx, context_name),
                ContextHealth::Paused {
                    reason: PauseReason::CredentialRefresh,
                    ..
                }
            )
    }

    /// `context_name` no longer needs a sign-in - refreshed, or gone.
    pub(super) fn forget_sign_in(cx: &mut App, context_name: &str) {
        crate::notify::resolve(&AttentionKey::Reauth(context_name.to_string()), cx);
    }
}

/// The notification for `context_name` needing a sign-in. A click focuses a
/// window holding it.
pub(super) fn sign_in_prompt(context_name: &str, why: SignIn) -> Prompt {
    let body = match why {
        SignIn::Failed => "Refreshing its credentials failed. Sign in with the cluster's login \
                           command, then disconnect and connect it again."
            .to_string(),
        SignIn::Waiting => "Refreshing its credentials is taking a while. Its sign-in may be \
                            waiting in your browser."
            .to_string(),
    };
    Prompt {
        title: format!("{context_name} needs you to sign in again"),
        body,
        target: FocusTarget {
            window: None,
            context: Some(context_name.to_string()),
        },
    }
}

#[cfg(test)]
#[path = "reauth_tests.rs"]
mod tests;
