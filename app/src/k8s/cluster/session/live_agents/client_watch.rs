//! Notices when a client with a hold kept for it exits (App#534). A hold the
//! user allowed until the client exits has no idle limit, so nothing else
//! would ever release it while the client's sessions stay away. One watcher
//! per client polls [`ClientProcess::is_running`] every
//! [`MCP_CLIENT_EXIT_POLL`]. When the client has exited, each of its kept holds
//! gets its grace period ([`ClusterRegistry::start_grace`]). The watcher stops
//! once the client has no kept hold left, because a session took them back,
//! the user ended them, or MCP stopped serving.
//!
//! Owns only when to look and what an exit does to kept holds. What a kept
//! hold is, and who may take it back, stays in [`super`].

use super::{ClientProcess, ClusterRegistry, LingerId, LiveAgents};
use crate::consts::MCP_CLIENT_EXIT_POLL;
use gpui_kit::App;
use std::time::Duration;

impl LiveAgents {
    /// Starts watching `client` for its exit, unless a watcher already does.
    /// Detached on purpose: the task owns only the [`ClientProcess`], and ends
    /// itself on the first check that finds nothing left to watch for.
    pub(super) fn watch(cx: &mut App, client: ClientProcess) {
        if !cx.default_global::<Self>().watched.insert(client) {
            return;
        }
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor().timer(MCP_CLIENT_EXIT_POLL).await;
                // A process table read: off the main thread.
                let running = cx
                    .background_executor()
                    .spawn(async move { client.is_running() })
                    .await;
                if cx.update(|cx| Self::client_checked(cx, client, running)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// What one check of `client` found. Returns whether its watcher is done:
    /// the client has no kept hold any more, or it exited and its kept holds
    /// now run out their grace period.
    fn client_checked(cx: &mut App, client: ClientProcess, running: bool) -> bool {
        let live = cx.default_global::<Self>();
        let kept: Vec<(LingerId, Duration)> = live
            .reclaimable
            .iter()
            .filter(|(_, kept)| kept.client == client)
            .map(|(hold, kept)| (*hold, kept.grace))
            .collect();
        if running && !kept.is_empty() {
            return false;
        }
        live.watched.remove(&client);
        live.reclaimable.retain(|_, kept| kept.client != client);
        for (hold, grace) in kept {
            ClusterRegistry::start_grace(cx, &[hold], grace);
        }
        true
    }
}
