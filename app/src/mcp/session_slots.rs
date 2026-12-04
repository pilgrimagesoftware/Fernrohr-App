//! Session slots (security pass 2, S12): how many MCP sessions may be open at
//! once, in all ([`MCP_MAX_SESSIONS`]) and from one launching client
//! ([`MCP_MAX_SESSIONS_PER_CLIENT`]), so one local process can't take every
//! slot and lock real clients out. Sessions whose launcher is unknown share
//! one per-client budget. Owns counting only; refusing a session is
//! `serve_session`'s.

use crate::consts::{MCP_MAX_SESSIONS, MCP_MAX_SESSIONS_PER_CLIENT};
use crate::k8s::cluster::session::ClientProcess;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;

/// The open sessions, counted in all and by launching client.
#[derive(Debug, Default)]
pub(in crate::mcp) struct SessionSlots {
    open: Mutex<HashMap<Option<ClientProcess>, usize>>,
}

impl SessionSlots {
    /// A slot for a session from `client`, or `None` when either budget is
    /// spent. The slot frees itself when dropped.
    pub(in crate::mcp) fn try_take(
        self: &Arc<Self>,
        client: Option<ClientProcess>,
    ) -> Option<SessionSlot> {
        let mut open = self.open.lock();
        let in_all: usize = open.values().sum();
        let from_client = open.get(&client).copied().unwrap_or(0);
        if in_all >= MCP_MAX_SESSIONS || from_client >= MCP_MAX_SESSIONS_PER_CLIENT {
            return None;
        }
        *open.entry(client).or_insert(0) += 1;
        Some(SessionSlot {
            slots: Arc::clone(self),
            client,
        })
    }
}

/// One open session's place in [`SessionSlots`], given back on drop.
#[derive(Debug)]
pub(in crate::mcp) struct SessionSlot {
    slots: Arc<SessionSlots>,
    client: Option<ClientProcess>,
}

impl Drop for SessionSlot {
    fn drop(&mut self) {
        let mut open = self.slots.open.lock();
        if let Some(count) = open.get_mut(&self.client) {
            *count -= 1;
            if *count == 0 {
                open.remove(&self.client);
            }
        }
    }
}

#[cfg(test)]
mod tests;
