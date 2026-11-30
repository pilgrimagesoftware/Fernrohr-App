//! Which agents are live (`mcp-connections` design decision 3, review of
//! App#434 F1/F2): every MCP session, by its in-app [`AgentId`], from the moment
//! the MCP layer hands out its identifier until its end is handled - both on the
//! main thread. [`ClusterRegistry::hold`] refuses an agent that isn't live, so a
//! call that outlives its session (an approval answered after the client left)
//! can't leave a hold no session will ever release.
//!
//! Each live agent also carries the name its MCP client reported: a label for
//! the user, never an identity, and never used to decide anything.
//!
//! And the [`ClientProcess`] that launched its adapter, when the adapter said.
//! Some MCP clients - a stdio-to-HTTP gateway, say - start a new adapter, and
//! so a new session, for every request (App#490). An ended session's holds
//! then linger for [`MCP_CLIENT_IDLE_LINGER`] while that process lives, and the
//! next session it launches takes them back, so a context it connected stays
//! connected between its requests.

use super::{AgentId, ClusterRegistry, LingerId};
use crate::consts::MCP_CLIENT_IDLE_LINGER;
use crate::util::process_facts;
use gpui_kit::{App, Global};
use std::collections::HashMap;
use std::time::Duration;

/// The process that launched an agent's MCP adapter - the MCP client, or a
/// gateway in front of it - by process id and start time. Read from the kernel
/// ([`Self::launcher_of`] the adapter's socket peer), never reported by the
/// adapter: taking back a lingering hold skips the user's approval, so a
/// client must not be able to claim another's. The start time keeps a later
/// process that reuses the pid from passing as the same client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClientProcess {
    pid: u32,
    started: u64,
}

impl ClientProcess {
    /// The process that launched `adapter` (a pid the kernel named as the
    /// socket's peer), unless there's no real launcher: one that already
    /// exited leaves the adapter to init or launchd (pid 1).
    pub fn launcher_of(adapter: u32) -> Option<Self> {
        let parent = process_facts::read(adapter)?.parent;
        if parent <= 1 {
            return None;
        }
        Self::of(parent)
    }

    /// `pid` as it runs now, with its start time.
    pub(crate) fn of(pid: u32) -> Option<Self> {
        let started = process_facts::read(pid)?.started;
        Some(Self { pid, started })
    }

    /// Whether this same process still runs: the pid is live and started when
    /// this one did.
    fn is_running(self) -> bool {
        Self::of(self.pid) == Some(self)
    }

    /// A process with this test process's pid that started at another time -
    /// one that has exited, its pid since reused.
    #[cfg(test)]
    pub(crate) fn exited() -> Self {
        Self {
            pid: std::process::id(),
            started: u64::MAX,
        }
    }
}

/// A live agent: its self-reported name, and who launched its adapter.
struct Agent {
    name: Option<String>,
    client: Option<ClientProcess>,
}

/// The live agents, and the lingering holds a later session may take back.
#[derive(Default)]
pub struct LiveAgents {
    agents: HashMap<AgentId, Agent>,
    /// Lingering holds kept for a client still running, by the client.
    reclaimable: HashMap<LingerId, ClientProcess>,
}

impl Global for LiveAgents {}

impl LiveAgents {
    /// Records `agent` as live, reporting itself as `name`, with no known
    /// client process.
    #[cfg(test)]
    pub fn open(cx: &mut App, agent: AgentId, name: Option<String>) {
        Self::open_for(cx, agent, name, None);
    }

    /// Records `agent` as live, reporting itself as `name`, its adapter
    /// launched by `client`. Holds an earlier session from the same client
    /// left lingering become `agent`'s.
    pub fn open_for(
        cx: &mut App,
        agent: AgentId,
        name: Option<String>,
        client: Option<ClientProcess>,
    ) {
        let live = cx.default_global::<Self>();
        live.agents.insert(agent, Agent { name, client });
        let Some(client) = client else {
            return;
        };
        let mut taken = Vec::new();
        live.reclaimable.retain(|hold, owner| {
            let mine = *owner == client;
            if mine {
                taken.push(*hold);
            }
            !mine
        });
        ClusterRegistry::reclaim(cx, &taken, agent);
    }

    /// Ends `agent`, if it is live: it can't hold anything from now on, and its
    /// holds linger, then go (`ClusterRegistry::linger_agent`) - for `grace`,
    /// or [`MCP_CLIENT_IDLE_LINGER`] if the process that launched its adapter
    /// still runs, which may then take them back in a new session.
    pub fn end(cx: &mut App, agent: AgentId, grace: Duration) {
        Self::end_with(cx, agent, grace, true);
    }

    fn end_with(cx: &mut App, agent: AgentId, grace: Duration, reclaimable: bool) {
        let client = cx
            .try_global::<Self>()
            .is_some()
            .then(|| cx.global_mut::<Self>().agents.remove(&agent))
            .flatten()
            .and_then(|ended| ended.client)
            .filter(|client| reclaimable && client.is_running());
        let grace = match client {
            Some(_) => grace.max(MCP_CLIENT_IDLE_LINGER),
            None => grace,
        };
        let lingering = ClusterRegistry::linger_agent(cx, agent, grace);
        if let Some(client) = client {
            let live = cx.default_global::<Self>();
            live.reclaimable
                .extend(lingering.into_iter().map(|hold| (hold, client)));
        }
    }

    /// Ends every live agent, as stopping the MCP server does. Covers agents
    /// whose own end hadn't reached the main thread yet. Nothing can take
    /// their holds back, so each lingers for `grace` only.
    pub fn end_all(cx: &mut App, grace: Duration) {
        let agents: Vec<AgentId> = cx
            .try_global::<Self>()
            .map(|live| live.agents.keys().copied().collect())
            .unwrap_or_default();
        for agent in agents {
            Self::end_with(cx, agent, grace, false);
        }
        if cx.has_global::<Self>() {
            cx.global_mut::<Self>().reclaimable.clear();
        }
    }

    /// Whether live agents `a` and `b` were launched by the same running
    /// client: per-request sessions of one client run side by side, and each
    /// may use what another holds (App#490).
    pub fn same_client(cx: &App, a: AgentId, b: AgentId) -> bool {
        let Some(live) = cx.try_global::<Self>() else {
            return false;
        };
        let client = |agent| live.agents.get(&agent).and_then(|agent| agent.client);
        client(a).is_some_and(|a| Some(a) == client(b))
    }

    /// Whether live `agent`'s client is the one lingering `hold` was kept for,
    /// so `agent` may use it before any session takes it back.
    pub fn may_take(cx: &App, hold: LingerId, agent: AgentId) -> bool {
        let Some(live) = cx.try_global::<Self>() else {
            return false;
        };
        live.agents
            .get(&agent)
            .and_then(|agent| agent.client)
            .is_some_and(|client| live.reclaimable.get(&hold) == Some(&client))
    }

    /// Forgets lingering holds that have gone, so none is taken back later.
    pub(super) fn forget_lingering(cx: &mut App, holds: &[LingerId]) {
        if cx.has_global::<Self>() {
            let live = cx.global_mut::<Self>();
            for hold in holds {
                live.reclaimable.remove(hold);
            }
        }
    }

    /// Whether `agent`'s session is live.
    pub fn is_live(cx: &App, agent: AgentId) -> bool {
        cx.try_global::<Self>()
            .is_some_and(|live| live.agents.contains_key(&agent))
    }

    /// The name `agent`'s client reported: `None` when it reported none, or the
    /// agent isn't live.
    pub fn name(cx: &App, agent: AgentId) -> Option<String> {
        cx.try_global::<Self>()
            .and_then(|live| live.agents.get(&agent))
            .and_then(|live| live.name.clone())
    }
}
