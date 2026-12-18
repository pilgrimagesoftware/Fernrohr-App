//! What the Connections window lists, as plain data read from the registry: one
//! row per context with at least one holder, its state as the status bar shows
//! it, its bound tunnel, and who holds it. No rendering and no I/O (the tunnel
//! names are cached by the window), so tests assert on rows directly.
//!
//! A lingering hold (an ended agent session's, kept open for a while) is listed
//! as an [`HolderLabel::Ended`] holder, named by the client it came from with
//! how long it keeps the connection open (App#543): up to its grace period, or
//! while its client runs (App#534). Ended holders are listed in the order their
//! sessions ended. One kept while its client runs has no time limit, so it can
//! be ended like an agent's hold ([`EndTarget`]); one in its grace period goes
//! by itself and has no End button. Disconnect closes the connection either way.
//!
//! A hold allowed until its client exits says so, with how long ago the user
//! allowed it (security pass 2026-12-18, S1): that allowance has no time limit,
//! so its age is what tells the user it has been open for days.
//!
//! A window is named as "Window", numbered when several hold the context, with
//! the other contexts it shows - not by its title, which repeats the row's
//! context name and the app's (App#543).

use crate::k8s::cluster::session::{
    AgentId, ClusterRegistry, Holder, LingerId, LingerUntil, LiveAgents,
};
use crate::ui::picker_tunnel::TunnelChoice;
use crate::ui::status_bar::{StatusBarView, StatusItem};
use gpui_kit::App;
use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime};

/// How many of a window's other contexts its label names before "and N more".
const OTHER_CONTEXTS_NAMED: usize = 2;

/// One holder of a row's context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HolderLabel {
    /// A window. `number` tells it apart when several windows hold the context
    /// (1 is the frontmost); `others` are the other contexts it shows.
    Window {
        number: Option<usize>,
        others: Vec<String>,
    },
    /// An MCP session. `name` is what its client reported about itself: a label
    /// for the user, never an identity and never used to decide anything.
    Agent {
        id: AgentId,
        name: Option<String>,
        /// Whether this agent's request opened the connection.
        connected_it: bool,
        /// How long ago the user allowed this hold until the client exits;
        /// `None` for a hold allowed for this session only.
        held_for: Option<Duration>,
    },
    /// An ended MCP session's lingering hold: its client's self-reported
    /// `name`, and how long the hold keeps the connection open after the
    /// session ended.
    Ended {
        hold: LingerId,
        name: Option<String>,
        until: LingerUntil,
        /// How long ago the user allowed the hold kept while its client runs;
        /// `None` in its grace period.
        held_for: Option<Duration>,
    },
}

/// A holder the user can end on its own, by End Agent's Hold: a live agent's
/// hold, or one kept while its client runs (App#534).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EndTarget {
    Agent(AgentId),
    Kept(LingerId),
}

impl EndTarget {
    /// Ends this holder's hold on `context`, closing the connection if nothing
    /// else holds it. Either way, no session of its client uses the context
    /// again without new approval.
    pub(super) fn end(self, context: &str, cx: &mut App) {
        match self {
            EndTarget::Agent(agent) => ClusterRegistry::release(cx, context, agent),
            EndTarget::Kept(hold) => ClusterRegistry::end_lingering(cx, hold),
        }
    }
}

impl HolderLabel {
    /// What End Agent's Hold ends for this holder: `None` for a window, and for
    /// an ended session's hold in its grace period, which goes by itself.
    pub(super) fn end_target(&self) -> Option<EndTarget> {
        match self {
            HolderLabel::Agent { id, .. } => Some(EndTarget::Agent(*id)),
            HolderLabel::Ended {
                hold,
                until: LingerUntil::ClientExits,
                ..
            } => Some(EndTarget::Kept(*hold)),
            HolderLabel::Ended {
                until: LingerUntil::Grace(_),
                ..
            }
            | HolderLabel::Window { .. } => None,
        }
    }

    /// How the row names the holder: a window as "Window" with what tells it
    /// apart, an MCP client as it reported itself (and saying so) or as
    /// unnamed, and an ended session's hold with how long it stays open.
    pub(super) fn text(&self) -> String {
        match self {
            HolderLabel::Window { number, others } => window_text(*number, others),
            HolderLabel::Agent { name, held_for, .. } => {
                let mut text = client_text(name.as_deref());
                if let Some(age) = held_for {
                    text.push_str(" \u{00b7} allowed until the client exits");
                    text.push_str(&held_for_text(*age));
                }
                text
            }
            HolderLabel::Ended {
                name,
                until,
                held_for,
                ..
            } => format!(
                "{}, session ended \u{00b7} {}{}",
                client_text(name.as_deref()),
                until_text(*until),
                held_for.map(held_for_text).unwrap_or_default()
            ),
        }
    }
}

/// " · held for 3 h 12 min": how long a client-scoped allowance has been open,
/// rounded down, so it never reads longer than it is.
fn held_for_text(age: Duration) -> String {
    format!(" \u{00b7} held for {}", age_text(age))
}

/// An age in whole minutes, hours and minutes, or days and hours.
pub(super) fn age_text(age: Duration) -> String {
    let mins = age.as_secs() / 60;
    let (days, hours, mins) = (mins / (24 * 60), mins / 60 % 24, mins % 60);
    match (days, hours, mins) {
        (0, 0, 0) => "under a minute".to_string(),
        (0, 0, mins) => format!("{mins} min"),
        (0, hours, 0) => format!("{hours} h"),
        (0, hours, mins) => format!("{hours} h {mins} min"),
        (days, 0, _) => format!("{days} d"),
        (days, hours, _) => format!("{days} d {hours} h"),
    }
}

/// An agent, with its MCP client by the name it reported - labelled as
/// self-reported - or as unnamed. "Agent" first, so the row uses the word the
/// actions on it (End Agent's Hold, Disconnect) use (UX pass U1).
fn client_text(name: Option<&str>) -> String {
    match name {
        Some(name) => format!("Agent (MCP client reporting itself as \u{201c}{name}\u{201d})"),
        None => "Agent (unnamed MCP client)".to_string(),
    }
}

/// "Window", "Window 2", and "…, also showing a, b and 3 more".
fn window_text(number: Option<usize>, others: &[String]) -> String {
    let mut text = match number {
        Some(number) => format!("Window {number}"),
        None => "Window".to_string(),
    };
    if !others.is_empty() {
        let named = others.len().min(OTHER_CONTEXTS_NAMED);
        text.push_str(", also showing ");
        text.push_str(&others[..named].join(", "));
        match others.len() - named {
            0 => {}
            more => text.push_str(&format!(" and {more} more")),
        }
    }
    text
}

/// How long an ended session's hold stays open.
fn until_text(until: LingerUntil) -> String {
    match until {
        LingerUntil::Grace(grace) => format!("stays open up to {}", grace_text(grace)),
        LingerUntil::ClientExits => "stays open while the client runs".to_string(),
    }
}

/// A grace period in seconds below a minute, else in whole minutes or hours,
/// rounded up: it follows "up to", so it must never read shorter than it is.
pub(super) fn grace_text(grace: Duration) -> String {
    let secs = grace.as_secs() + u64::from(grace.subsec_nanos() > 0);
    if secs < 60 {
        return format!("{secs} s");
    }
    match secs.div_ceil(60) {
        mins if mins < 60 => format!("{mins} min"),
        _ => format!("{} h", secs.div_ceil(3600)),
    }
}

/// One listed connection.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ConnectionRow {
    pub(super) context: String,
    /// The state, with the status bar's icon and text.
    pub(super) item: StatusItem,
    pub(super) tunnel: Option<String>,
    /// Windows first, then agents, then ended sessions' holds.
    pub(super) holders: Vec<HolderLabel>,
}

impl ConnectionRow {
    /// Each holder the user can end on its own (agents, and holds kept while
    /// their client runs) with how the row names it, in row order.
    pub(super) fn end_targets(&self) -> Vec<(EndTarget, String)> {
        self.holders
            .iter()
            .filter_map(|holder| holder.end_target().map(|target| (target, holder.text())))
            .collect()
    }

    /// Whether a holder shows how long its client-scoped allowance has been
    /// held, which goes stale without a redraw.
    pub(super) fn shows_age(&self) -> bool {
        self.holders.iter().any(|holder| {
            matches!(
                holder,
                HolderLabel::Agent {
                    held_for: Some(_),
                    ..
                } | HolderLabel::Ended {
                    held_for: Some(_),
                    ..
                }
            )
        })
    }

    /// How the row names each window holding this context.
    pub(super) fn window_labels(&self) -> Vec<String> {
        self.holders
            .iter()
            .filter(|holder| matches!(holder, HolderLabel::Window { .. }))
            .map(HolderLabel::text)
            .collect()
    }
}

/// The tunnel names the window caches, refreshed only when `tunnels.toml`
/// changes - the same rule the status bar follows.
#[derive(Default)]
pub(super) struct TunnelNames {
    pub(super) choices: Vec<TunnelChoice>,
    pub(super) bindings: BTreeMap<String, String>,
}

impl TunnelNames {
    fn of(&self, context: &str) -> Option<String> {
        let id = self.bindings.get(context)?;
        self.choices
            .iter()
            .find(|choice| &choice.id == id)
            .map(|choice| choice.name.clone())
    }
}

/// Every context with an open connection and a holder, by name.
pub(super) fn rows(cx: &App, tunnels: &TunnelNames) -> Vec<ConnectionRow> {
    let now = Instant::now();
    let wall = SystemTime::now();
    // A clock set back reads as "under a minute", never as a panic.
    let age = |since: SystemTime| wall.duration_since(since).unwrap_or_default();
    let mut contexts = ClusterRegistry::open_contexts(cx);
    contexts.sort();
    contexts
        .into_iter()
        .filter_map(|context| {
            let held = ClusterRegistry::holders(cx, &context);
            if held.is_empty() {
                return None;
            }
            let connected_by = ClusterRegistry::connected_by(cx, &context);
            let windows = crate::util::shell::windows_holding(&context, cx);
            let numbered = windows.len() > 1;
            // The registry's holders are unordered: windows as they stack (the
            // frontmost first), then agents as they connected, so a row reads
            // the same on every draw.
            let mut held = held;
            held.sort_by_key(|holder| match holder {
                Holder::Window(id) => (
                    0,
                    windows
                        .iter()
                        .position(|(handle, _)| handle.window_id() == *id)
                        .unwrap_or(usize::MAX),
                    None,
                    None,
                ),
                Holder::Agent(id) => (1, 0, Some(*id), None),
                // As their sessions ended, not the registry's set order.
                Holder::Lingering(hold) => (2, 0, None, Some(*hold)),
            });
            let holders =
                held.iter()
                    .filter_map(|holder| match holder {
                        Holder::Window(id) => {
                            let position = windows
                                .iter()
                                .position(|(handle, _)| handle.window_id() == *id);
                            let others = position
                                .map(|at| {
                                    windows[at]
                                        .1
                                        .iter()
                                        .filter(|shown| **shown != context)
                                        .cloned()
                                        .collect()
                                })
                                .unwrap_or_default();
                            Some(HolderLabel::Window {
                                number: position.filter(|_| numbered).map(|at| at + 1),
                                others,
                            })
                        }
                        Holder::Agent(id) => Some(HolderLabel::Agent {
                            id: *id,
                            name: LiveAgents::name(cx, *id),
                            connected_it: connected_by == Some(*holder),
                            held_for: LiveAgents::allowed_since(cx, *id, &context).map(age),
                        }),
                        Holder::Lingering(hold) => ClusterRegistry::lingered(cx, &context, *hold)
                            .map(|lingered| HolderLabel::Ended {
                                hold: *hold,
                                name: lingered.name,
                                until: lingered.until,
                                held_for: LiveAgents::kept_since(cx, *hold).map(age),
                            }),
                    })
                    .collect();
            Some(ConnectionRow {
                item: StatusBarView::item_for(&context, cx, now),
                tunnel: tunnels.of(&context),
                context,
                holders,
            })
        })
        .collect()
}
