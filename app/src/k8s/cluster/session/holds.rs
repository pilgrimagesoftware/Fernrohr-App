//! Holds on a context's session (`mcp-connections` design decision 2): `hold`,
//! `release`, releasing everything one holder has, and reading who holds a
//! context. A holder is a window or an agent ([`Holder`]); the session, and with
//! it the connection and tunnel forward, lives while any holder remains.

use super::*;

impl ClusterRegistry {
    /// Adds `holder` to `context_name`'s holders, connecting (or reusing) its
    /// session first if none exists yet. Design decision 1: a window's hold on a
    /// context is independent of whether any panel has subscribed to a watch - the
    /// Resource panel can list kinds for a context with no open panels. The first
    /// holder a session ever has is remembered as the one that connected it.
    ///
    /// An agent must be live ([`LiveAgents`]): a call that outlived its MCP
    /// session (an approval answered after the client left) is refused here,
    /// before anything connects, so it can't leave a hold no session will ever
    /// release (review of App#434, F1). Returns whether the hold was taken;
    /// a window's always is.
    pub fn hold(cx: &mut App, context_name: &str, holder: impl Into<Holder>) -> bool {
        let holder = holder.into();
        if let Holder::Agent(agent) = holder
            && !LiveAgents::is_live(cx, agent)
        {
            return false;
        }
        Self::ensure_init(cx, context_name);
        let session = cx
            .global_mut::<Self>()
            .sessions
            .get_mut(context_name)
            .expect("ensure_init just inserted this session");
        session.connected_by.get_or_insert(holder);
        session.holders.insert(holder);
        true
    }

    /// Removes `holder` from `context_name`'s holders. On the last release, drops
    /// the session entirely - its connection (and so, via `ClusterConnection`'s own
    /// `Drop`, its tunnel forward) and its watches. A no-op if the context has no
    /// session, or `holder` wasn't holding it - even for a session no one holds.
    ///
    /// `window-context-bar` section 3.3's Disconnect calls this directly for the one
    /// context being disconnected; closing a window releases every context it holds
    /// at once, through [`Self::release_window`] instead.
    pub fn release(cx: &mut App, context_name: &str, holder: impl Into<Holder>) {
        let holder = holder.into();
        // An agent's allowance ends with its hold (security pass 2, S4), and a
        // lingering hold ended by the user can't be taken back by the client's
        // next session.
        match holder {
            Holder::Agent(agent) => LiveAgents::forget_agent_context(cx, agent, context_name),
            Holder::Lingering(hold) => LiveAgents::forget_lingering(cx, &[hold]),
            Holder::Window(_) => {}
        }
        if !cx.has_global::<Self>() {
            return;
        }
        let should_remove = {
            let Some(session) = cx.global_mut::<Self>().sessions.get_mut(context_name) else {
                return;
            };
            session.remove_holder(&holder) && session.holders.is_empty()
        };
        if should_remove {
            Self::drop_session(cx, context_name);
        }
    }

    /// Releases every hold `window_id` has, across every context - what closing a
    /// window does (design.md decision 2's "closing a window releases all its
    /// holds"), without the caller needing to know which contexts that window used.
    /// A context an agent also holds stays connected.
    pub fn release_window(cx: &mut App, window_id: WindowId) {
        Self::release_everywhere(cx, Holder::Window(window_id));
    }

    /// Releases every hold `agent` has, across every context - what an agent's
    /// MCP session ending does. A context a window also holds stays connected.
    // UNWIRED(#367): the MCP session layer (section 2) calls this when a session
    // ends; until then only tests release agent holds.
    #[allow(dead_code)]
    pub fn release_agent(cx: &mut App, agent: AgentId) {
        Self::release_everywhere(cx, Holder::Agent(agent));
    }

    /// What `agent`'s MCP session ending does (`mcp-connections` design decision
    /// 3): each of its holds becomes a [`Holder::Lingering`] that keeps the
    /// connection open for `grace`, then is released. Returns the lingering
    /// holds. No session can use one, so a restarted client asks for approval
    /// again; the grace period only spares the cluster a redial if the user
    /// approves it in time.
    #[cfg(test)]
    pub fn linger_agent(cx: &mut App, agent: AgentId, grace: std::time::Duration) -> Vec<LingerId> {
        let name = LiveAgents::name(cx, agent);
        Self::linger_agent_by(cx, agent, name, |_| LingerUntil::Grace(grace))
            .into_iter()
            .map(|(_, hold)| hold)
            .collect()
    }

    /// [`Self::linger_agent`], each hold kept for its own context's
    /// [`LingerUntil`]: [`LiveAgents`] keeps a hold allowed until the client
    /// exits while that client runs, with no timer, for its next session to
    /// take back (App#490, App#534). Each hold remembers `name`, what the ended
    /// session's client reported, for the Connections window (App#543).
    /// Returns each lingering hold with its context.
    pub(super) fn linger_agent_by(
        cx: &mut App,
        agent: AgentId,
        name: Option<String>,
        until: impl Fn(&str) -> LingerUntil,
    ) -> Vec<(String, LingerId)> {
        if !cx.has_global::<Self>() {
            return Vec::new();
        }
        let lingering: Vec<(String, LingerId, LingerUntil)> = cx
            .global_mut::<Self>()
            .sessions
            .iter_mut()
            .filter_map(|(context, session)| {
                if !session.holders.remove(&Holder::Agent(agent)) {
                    return None;
                }
                let (id, until) = (LingerId::next(), until(context));
                session.holders.insert(Holder::Lingering(id));
                session.lingering.insert(
                    id,
                    Lingered {
                        name: name.clone(),
                        until,
                    },
                );
                Some((context.clone(), id, until))
            })
            .collect();
        for &(_, hold, until) in &lingering {
            if let LingerUntil::Grace(grace) = until {
                Self::release_after(cx, hold, grace);
            }
        }
        lingering
            .into_iter()
            .map(|(context, hold, _)| (context, hold))
            .collect()
    }

    /// Starts the grace period of lingering `holds` kept while their client
    /// ran: the client exited, or MCP stopped serving, so no session can take
    /// them back (App#534). Each is released after `grace`, and the Connections
    /// window says so meanwhile. A hold already released is skipped.
    pub(super) fn start_grace(cx: &mut App, holds: &[LingerId], grace: std::time::Duration) {
        if holds.is_empty() || !cx.has_global::<Self>() {
            return;
        }
        let mut started = Vec::new();
        for session in cx.global_mut::<Self>().sessions.values_mut() {
            for hold in holds {
                if let Some(lingered) = session.lingering.get_mut(hold) {
                    lingered.until = LingerUntil::Grace(grace);
                    started.push(*hold);
                }
            }
        }
        for hold in started {
            Self::release_after(cx, hold, grace);
        }
    }

    /// Releases lingering `hold` after `grace`. Detached on purpose: the timer
    /// owns only the id, and releasing one that something else already dropped
    /// (the session's last window disconnecting it, a new session taking it
    /// back, the user ending it) is a no-op.
    fn release_after(cx: &mut App, hold: LingerId, grace: std::time::Duration) {
        cx.spawn(async move |cx| {
            cx.background_executor().timer(grace).await;
            cx.update(|cx| Self::end_lingering(cx, hold));
        })
        .detach();
    }

    /// Ends lingering `hold` now: no session can take it back, and the
    /// connection closes if nothing else holds it. The Connections window's End
    /// for a hold kept while its client runs (App#534), and the end of a grace
    /// period.
    pub fn end_lingering(cx: &mut App, hold: LingerId) {
        LiveAgents::forget_lingering(cx, &[hold]);
        Self::release_everywhere(cx, Holder::Lingering(hold));
    }

    /// Hands the lingering `holds` to `agent`: each becomes `agent`'s own hold,
    /// on whichever context it keeps open. A hold already released is skipped.
    /// Only [`LiveAgents::open_for`] calls this, for client-scoped holds the
    /// same client's earlier session left (App#490).
    pub(super) fn reclaim(cx: &mut App, holds: &[LingerId], agent: AgentId) {
        if holds.is_empty() || !cx.has_global::<Self>() {
            return;
        }
        for session in cx.global_mut::<Self>().sessions.values_mut() {
            for hold in holds {
                if session.remove_holder(&Holder::Lingering(*hold)) {
                    session.holders.insert(Holder::Agent(agent));
                }
            }
        }
    }

    /// Releases every holder of `context_name` - windows, agents and lingering
    /// holds alike - dropping its session: the Connections window's Disconnect
    /// (`connections-window`). Windows should close their panels for it first
    /// ([`crate::util::shell::disconnect_everywhere`]); this then ends whatever
    /// agents still hold.
    pub fn release_all(cx: &mut App, context_name: &str) {
        if cx.has_global::<Self>() {
            Self::drop_session(cx, context_name);
        }
        // A Disconnect revokes every agent's allowance on it too (security
        // pass 2, S4).
        LiveAgents::forget_context(cx, context_name);
    }

    /// Drops `context_name`'s session, and with it any notification that it
    /// needs a sign-in (`desktop-notifications`).
    fn drop_session(cx: &mut App, context_name: &str) {
        cx.global_mut::<Self>().sessions.remove(context_name);
        Self::forget_sign_in(cx, context_name);
    }

    /// Removes `holder` from every context's holders, dropping each session it
    /// leaves with none.
    fn release_everywhere(cx: &mut App, holder: Holder) {
        if !cx.has_global::<Self>() {
            return;
        }
        let emptied: Vec<String> = cx
            .global_mut::<Self>()
            .sessions
            .iter_mut()
            .filter_map(|(context_name, session)| {
                session.remove_holder(&holder);
                session.holders.is_empty().then(|| context_name.clone())
            })
            .collect();
        for context_name in emptied {
            Self::drop_session(cx, &context_name);
        }
    }

    /// How many *windows* currently hold `context_name` - `0` for a context with
    /// no session. Agents aren't counted: the disconnect confirmation
    /// (`window-context-bar` section 3.3) reads this minus one (itself) for "stays
    /// connected in N other windows", and the close-window warnings read it for
    /// "held by no other window".
    pub fn window_holder_count(cx: &App, context_name: &str) -> usize {
        cx.try_global::<Self>()
            .and_then(|registry| registry.sessions.get(context_name))
            .map(|session| session.holders.iter().filter(|h| h.is_window()).count())
            .unwrap_or(0)
    }

    /// Everyone holding `context_name`, windows first, then agents - empty for a
    /// context with no session.
    pub fn holders(cx: &App, context_name: &str) -> Vec<Holder> {
        let mut holders: Vec<Holder> = cx
            .try_global::<Self>()
            .and_then(|registry| registry.sessions.get(context_name))
            .map(|session| session.holders.iter().copied().collect())
            .unwrap_or_default();
        // A stable order, not the set's (review of App#433, note B): windows by
        // id, then agents by id - so in the order they connected - then
        // lingering holds.
        holders.sort_by_key(|holder| match holder {
            Holder::Window(window) => (0, window.as_u64()),
            Holder::Agent(agent) => (1, agent.order()),
            Holder::Lingering(hold) => (2, hold.order()),
        });
        holders
    }

    /// The holder that first held `context_name`'s current session: who connected
    /// it, for the Connections window's "connected by" - `None` for a context with
    /// no session, or one created by a read and never held.
    pub fn connected_by(cx: &App, context_name: &str) -> Option<Holder> {
        cx.try_global::<Self>()
            .and_then(|registry| registry.sessions.get(context_name))
            .and_then(|session| session.connected_by)
    }

    /// Where lingering `hold` on `context_name` came from: the ended session's
    /// self-reported client name and its grace period - `None` once released.
    pub fn lingered(cx: &App, context_name: &str, hold: LingerId) -> Option<Lingered> {
        cx.try_global::<Self>()
            .and_then(|registry| registry.sessions.get(context_name))
            .and_then(|session| session.lingering.get(&hold).cloned())
    }
}

#[cfg(test)]
mod tests;
