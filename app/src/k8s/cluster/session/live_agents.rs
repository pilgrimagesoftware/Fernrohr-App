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
//! And the [`ClientProcess`] that launched its adapter, when the kernel names
//! one. Some MCP clients - a stdio-to-HTTP gateway, say - start a new adapter,
//! and so a new session, for every request (App#490). A hold the user allowed
//! "until this client exits" is the client's, not the session's: every live
//! session of that client may use it, and when its session ends it lingers,
//! with no time limit, for as long as the client runs, for the client's next
//! session to take back (App#534). A watcher ([`client_watch`]) notices the
//! client exit and starts the hold's grace period. A hold allowed "for this
//! session" - the default - is that session's alone, as before.
//!
//! A client-scoped allowance also carries when the user granted it, from the
//! session that asked to its kept hold and on to every later session of the
//! client that takes it back, so the Connections window can show how long an
//! allowance with no time limit has been open (security pass 2026-12-18, S1).
//! Wall-clock time ([`SystemTime`]), not [`std::time::Instant`]: on macOS an
//! `Instant` stops while the machine sleeps, and an allowance open over several
//! nights would read hours short.

use super::{AgentId, ClientProcess, ClusterRegistry, LingerId, LingerUntil};
use gpui_kit::{App, Global};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime};

/// A live agent: its self-reported name, who launched its adapter, and the
/// contexts it holds for that whole client rather than for itself.
struct Agent {
    name: Option<String>,
    client: Option<ClientProcess>,
    /// Contexts whose hold the user allowed until the client exits, each with
    /// when the user granted that allowance.
    for_client: HashMap<String, SystemTime>,
}

/// A lingering hold kept for a running client: whose, on which context, the
/// grace period it gets once the client exits, and when the user granted the
/// allowance it carries.
#[derive(Clone)]
struct Kept {
    client: ClientProcess,
    context: String,
    grace: Duration,
    granted: SystemTime,
}

/// The live agents, and the lingering holds a later session may take back.
#[derive(Default)]
pub struct LiveAgents {
    agents: HashMap<AgentId, Agent>,
    /// Client-scoped holds lingering for a client still running.
    reclaimable: HashMap<LingerId, Kept>,
    /// Clients that outlived one of their sessions (App#534): a gateway that
    /// starts a session per request. One entry per client process the app has
    /// seen do so, and the start time keeps a reused pid out of it, so it
    /// stays as small as the number of such clients run since launch.
    outlived_a_session: HashSet<ClientProcess>,
    /// Clients a watcher polls for exit ([`client_watch`]): at most one
    /// watcher per client, and only while it has a kept hold.
    watched: HashSet<ClientProcess>,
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
    /// launched by `client`. Client-scoped holds an earlier session of the
    /// same client left lingering become `agent`'s, still client-scoped.
    pub fn open_for(
        cx: &mut App,
        agent: AgentId,
        name: Option<String>,
        client: Option<ClientProcess>,
    ) {
        let live = cx.default_global::<Self>();
        let mut taken = Vec::new();
        if let Some(client) = client {
            live.reclaimable.retain(|hold, kept| {
                let mine = kept.client == client;
                if mine {
                    taken.push((*hold, kept.context.clone(), kept.granted));
                }
                !mine
            });
        }
        let for_client = taken
            .iter()
            .map(|(_, context, granted)| (context.clone(), *granted))
            .collect();
        live.agents.insert(
            agent,
            Agent {
                name,
                client,
                for_client,
            },
        );
        let holds: Vec<LingerId> = taken.into_iter().map(|(hold, _, _)| hold).collect();
        ClusterRegistry::reclaim(cx, &holds, agent);
    }

    /// Ends `agent`, if it is live: it can't hold anything from now on, and its
    /// holds linger, then go (`ClusterRegistry::linger_agent_by`) - for
    /// `grace`, but a client-scoped hold for as long as the client runs, for
    /// its next session to take back, and for `grace` once it exits.
    pub fn end(cx: &mut App, agent: AgentId, grace: Duration) {
        Self::end_with(cx, agent, grace, true);
    }

    fn end_with(cx: &mut App, agent: AgentId, grace: Duration, reclaimable: bool) {
        // Lingering below still applies to an agent the registry never tracked.
        let ended = if cx.has_global::<Self>() {
            cx.global_mut::<Self>().agents.remove(&agent)
        } else {
            None
        };
        let name = ended.as_ref().and_then(|ended| ended.name.clone());
        // Asked once: whether the client outlived this session decides both
        // what it may take back and whether it starts sessions per request.
        let running = ended
            .as_ref()
            .and_then(|agent| agent.client)
            .filter(|client| reclaimable && client.is_running());
        if let Some(client) = running {
            cx.default_global::<Self>()
                .outlived_a_session
                .insert(client);
        }
        let (client, for_client) = match (running, ended) {
            (Some(client), Some(Agent { for_client, .. })) if !for_client.is_empty() => {
                (Some(client), for_client)
            }
            _ => (None, HashMap::new()),
        };
        let lingering = ClusterRegistry::linger_agent_by(cx, agent, name, |context| {
            if for_client.contains_key(context) {
                LingerUntil::ClientExits
            } else {
                LingerUntil::Grace(grace)
            }
        });
        let Some(client) = client else {
            return;
        };
        let live = cx.default_global::<Self>();
        live.reclaimable
            .extend(lingering.into_iter().filter_map(|(context, hold)| {
                let granted = *for_client.get(&context)?;
                Some((
                    hold,
                    Kept {
                        client,
                        context,
                        grace,
                        granted,
                    },
                ))
            }));
        Self::watch(cx, client);
    }

    /// Ends every live agent, as stopping the MCP server does. Covers agents
    /// whose own end hadn't reached the main thread yet. Nothing can take
    /// their holds back, so each lingers for `grace` only - holds already
    /// kept for a running client too.
    pub fn end_all(cx: &mut App, grace: Duration) {
        let agents: Vec<AgentId> = cx
            .try_global::<Self>()
            .map(|live| live.agents.keys().copied().collect())
            .unwrap_or_default();
        for agent in agents {
            Self::end_with(cx, agent, grace, false);
        }
        if cx.has_global::<Self>() {
            let kept: Vec<LingerId> = cx
                .global_mut::<Self>()
                .reclaimable
                .drain()
                .map(|(hold, _)| hold)
                .collect();
            ClusterRegistry::start_grace(cx, &kept, grace);
        }
    }

    /// The process that launched live `agent`'s adapter, if the kernel named
    /// one: only then can the user allow a hold until that client exits.
    pub fn client(cx: &App, agent: AgentId) -> Option<ClientProcess> {
        cx.try_global::<Self>()
            .and_then(|live| live.agents.get(&agent))
            .and_then(|agent| agent.client)
    }

    /// Whether live `agent`'s client starts a session per request (App#534):
    /// another of its sessions ended while it kept running, or one runs beside
    /// this one. Then a hold allowed for this session alone ends with the call
    /// that asked for it, and no later request can use it. `false` for a
    /// client the kernel didn't name.
    pub fn starts_session_per_request(cx: &App, agent: AgentId) -> bool {
        let Some(live) = cx.try_global::<Self>() else {
            return false;
        };
        let Some(client) = live.agents.get(&agent).and_then(|agent| agent.client) else {
            return false;
        };
        live.outlived_a_session.contains(&client)
            || live
                .agents
                .iter()
                .any(|(other, sibling)| *other != agent && sibling.client == Some(client))
    }

    /// Marks live `agent`'s hold on `context` as allowed until its client
    /// exits. A no-op for an agent with no known client. The allowance keeps
    /// the time it was first granted: a session taking up an allowance its
    /// client already has (a sibling's, or a kept hold) carries that one's
    /// time, and only a fresh approval starts the clock now.
    pub fn hold_for_client(cx: &mut App, agent: AgentId, context: &str) {
        if !cx.has_global::<Self>() {
            return;
        }
        let live = cx.global_mut::<Self>();
        let Some(client) = live.agents.get(&agent).and_then(|agent| agent.client) else {
            return;
        };
        let granted = live
            .client_granted(client, context)
            .unwrap_or_else(SystemTime::now);
        if let Some(agent) = live.agents.get_mut(&agent) {
            agent
                .for_client
                .entry(context.to_string())
                .or_insert(granted);
        }
    }

    /// When `client`'s allowance on `context` was granted: the earliest among
    /// its live sessions and kept holds, as one allowance can be on several.
    fn client_granted(&self, client: ClientProcess, context: &str) -> Option<SystemTime> {
        let live = self
            .agents
            .values()
            .filter(|agent| agent.client == Some(client))
            .filter_map(|agent| agent.for_client.get(context).copied());
        let kept = self
            .reclaimable
            .values()
            .filter(|kept| kept.client == client && kept.context == context)
            .map(|kept| kept.granted);
        live.chain(kept).min()
    }

    /// When the user allowed live `agent`'s hold on `context` until its client
    /// exits: `None` for a hold the agent has for its session only.
    pub fn allowed_since(cx: &App, agent: AgentId, context: &str) -> Option<SystemTime> {
        cx.try_global::<Self>()
            .and_then(|live| live.agents.get(&agent))
            .and_then(|agent| agent.for_client.get(context).copied())
    }

    /// When the user granted the allowance lingering `hold` is kept for: `None`
    /// once it isn't kept for a running client any more.
    pub fn kept_since(cx: &App, hold: LingerId) -> Option<SystemTime> {
        cx.try_global::<Self>()
            .and_then(|live| live.reclaimable.get(&hold))
            .map(|kept| kept.granted)
    }

    /// Test-only: moves every allowance's grant time `by` into the past, as if
    /// it had been granted that long ago.
    #[cfg(test)]
    pub fn backdate(cx: &mut App, by: Duration) {
        let live = cx.default_global::<Self>();
        let back = |time: &mut SystemTime| *time = time.checked_sub(by).unwrap_or(*time);
        for agent in live.agents.values_mut() {
            agent.for_client.values_mut().for_each(back);
        }
        live.reclaimable
            .values_mut()
            .for_each(|kept| back(&mut kept.granted));
    }

    /// Whether live `agent` may use `holder`'s hold on `context`: `holder`
    /// holds it for their shared, running client - parallel per-request
    /// sessions of one client (App#490). A hold `holder` has for itself alone
    /// grants nothing.
    pub fn shares_hold(cx: &App, holder: AgentId, agent: AgentId, context: &str) -> bool {
        let Some(live) = cx.try_global::<Self>() else {
            return false;
        };
        let (Some(holder), Some(agent)) = (live.agents.get(&holder), live.agents.get(&agent))
        else {
            return false;
        };
        holder.for_client.contains_key(context)
            && holder.client.is_some()
            && holder.client == agent.client
    }

    /// Whether live `agent`'s client is the one lingering `hold` was kept for,
    /// so `agent` may use it before any session takes it back.
    pub fn may_take(cx: &App, hold: LingerId, agent: AgentId) -> bool {
        let Some(live) = cx.try_global::<Self>() else {
            return false;
        };
        let client = live.agents.get(&agent).and_then(|agent| agent.client);
        client.is_some_and(|client| {
            live.reclaimable
                .get(&hold)
                .is_some_and(|kept| kept.client == client)
        })
    }

    /// Forgets every allowance on `context`: no agent holds it for its client
    /// any more, and no lingering hold on it can be taken back. The user's
    /// Disconnect ([`ClusterRegistry::release_all`]) revokes it entirely, so a
    /// later hold - through a window, say - starts as the agent's own again,
    /// not silently client-scoped (security pass 2, S4).
    pub(super) fn forget_context(cx: &mut App, context: &str) {
        if !cx.has_global::<Self>() {
            return;
        }
        let live = cx.global_mut::<Self>();
        for agent in live.agents.values_mut() {
            agent.for_client.remove(context);
        }
        live.reclaimable.retain(|_, kept| kept.context != context);
    }

    /// Forgets `agent`'s allowance on `context`, as ending that agent's hold
    /// does: its client's other sessions can't use it either.
    pub(super) fn forget_agent_context(cx: &mut App, agent: AgentId, context: &str) {
        if !cx.has_global::<Self>() {
            return;
        }
        if let Some(agent) = cx.global_mut::<Self>().agents.get_mut(&agent) {
            agent.for_client.remove(context);
        }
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

    /// The contexts live `agent` holds for its whole client, sorted.
    #[cfg(test)]
    pub fn for_client(cx: &App, agent: AgentId) -> Vec<String> {
        let mut contexts: Vec<String> = cx
            .try_global::<Self>()
            .and_then(|live| live.agents.get(&agent))
            .map(|agent| agent.for_client.keys().cloned().collect())
            .unwrap_or_default();
        contexts.sort();
        contexts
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

mod client_watch;
#[cfg(test)]
mod tests;
