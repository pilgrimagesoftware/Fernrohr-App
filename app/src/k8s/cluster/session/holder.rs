//! Who keeps a context's connection open (`mcp-connections` design decision 2):
//! a window, or an agent's MCP session. A session lives while any holder of
//! either kind remains.
//!
//! An agent is named here by an [`AgentId`], an in-app handle, never by its MCP
//! session identifier: that identifier is a secret (`mcp-connections` Security 4)
//! and stays in the MCP layer, which maps it to an `AgentId`.

use gpui_kit::WindowId;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// An agent's in-app handle: unique for the app's lifetime and never reused, so a
/// hold can't pass from an ended agent to a new one. Carries no secret. Ordered by
/// when it was handed out, so a list of agents reads the same on every draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AgentId(u64);

impl AgentId {
    /// Where this agent falls in the order agents were created.
    pub(super) fn order(self) -> u64 {
        self.0
    }

    /// A fresh handle, distinct from every one handed out before.
    pub fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// An ended agent session's hold, kept until its grace period ends
/// (`mcp-connections` design decision 3), or while its client runs when the
/// user allowed it until the client exits (App#534). Unique and never reused;
/// only a later session launched by the same running client can take it back
/// (App#490). Ordered by when the hold began, so ended holders list in the
/// order their sessions ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LingerId(u64);

impl LingerId {
    /// Where this hold falls in the order lingering holds were created.
    pub(super) fn order(self) -> u64 {
        self.0
    }

    pub(super) fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// Where a lingering hold came from, for the Connections window (Fernrohr-App#543):
/// the name the ended session's MCP client reported - a label for the user, never
/// an identity - and how long the hold keeps the connection open after it ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lingered {
    pub name: Option<String>,
    pub until: LingerUntil,
}

/// How long a lingering hold keeps its connection open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LingerUntil {
    /// For the grace period, then it is released.
    Grace(Duration),
    /// While the client that launched the ended session runs, with no time
    /// limit (App#534): the user allowed it until that client exits. Once the
    /// client exits it becomes [`Self::Grace`].
    ClientExits,
}

/// One holder of a context's connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Holder {
    /// A window that uses the context: its capsule, Resource panel and panels.
    Window(WindowId),
    /// An agent's MCP session, approved for the context or sharing a window's.
    Agent(AgentId),
    /// What an ended agent session's hold becomes: it keeps the connection open
    /// until its grace period ends. No session can use it; only a new session
    /// from the same running client can take it back (App#490).
    Lingering(LingerId),
}

impl From<WindowId> for Holder {
    fn from(window: WindowId) -> Self {
        Self::Window(window)
    }
}

impl From<AgentId> for Holder {
    fn from(agent: AgentId) -> Self {
        Self::Agent(agent)
    }
}

impl Holder {
    /// Whether this holder is a window.
    pub fn is_window(&self) -> bool {
        matches!(self, Self::Window(_))
    }
}
