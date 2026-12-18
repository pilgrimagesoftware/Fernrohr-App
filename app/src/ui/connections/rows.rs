//! What the Connections window lists, as plain data read from the registry: one
//! row per context with at least one holder, its state as the status bar shows
//! it, its bound tunnel, and who holds it. No rendering and no I/O (the tunnel
//! names are cached by the window), so tests assert on rows directly.
//!
//! A lingering hold (an ended agent session's, kept open for a while) is listed
//! as an [`HolderLabel::Ended`] holder, named by the client it came from with
//! how long it keeps the connection open (App#543). No agent owns it, so it has
//! no End button; Disconnect still closes the connection.
//!
//! A window is named as "Window", numbered when several hold the context, with
//! the other contexts it shows - not by its title, which repeats the row's
//! context name and the app's (App#543).

use crate::k8s::cluster::session::{AgentId, ClusterRegistry, Holder, LiveAgents};
use crate::ui::picker_tunnel::TunnelChoice;
use crate::ui::status_bar::{StatusBarView, StatusItem};
use gpui_kit::App;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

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
    },
    /// An ended MCP session's lingering hold: its client's self-reported
    /// `name`, and how long the hold keeps the connection open after the
    /// session ended.
    Ended {
        name: Option<String>,
        grace: Duration,
    },
}

impl HolderLabel {
    /// How the row names the holder: a window as "Window" with what tells it
    /// apart, an MCP client as it reported itself (and saying so) or as
    /// unnamed, and an ended session's hold with how long it stays open.
    pub(super) fn text(&self) -> String {
        match self {
            HolderLabel::Window { number, others } => window_text(*number, others),
            HolderLabel::Agent { name, .. } => client_text(name.as_deref()),
            HolderLabel::Ended { name, grace } => format!(
                "{}, session ended \u{00b7} stays open up to {}",
                client_text(name.as_deref()),
                grace_text(*grace)
            ),
        }
    }
}

/// An MCP client, by the name it reported - labelled as self-reported - or as
/// unnamed.
fn client_text(name: Option<&str>) -> String {
    match name {
        Some(name) => format!("MCP client reporting itself as \u{201c}{name}\u{201d}"),
        None => "Unnamed MCP client".to_string(),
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

/// A grace period in its largest whole unit: "30 s", "15 min", "2 h".
fn grace_text(grace: Duration) -> String {
    match grace.as_secs() {
        secs if secs < 60 => format!("{secs} s"),
        secs if secs < 3600 => format!("{} min", secs / 60),
        secs => format!("{} h", secs / 3600),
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
    /// Each agent holding this context with how the row names it, in row order.
    pub(super) fn agent_labels(&self) -> Vec<(AgentId, String)> {
        self.holders
            .iter()
            .filter_map(|holder| match holder {
                HolderLabel::Agent { id, .. } => Some((*id, holder.text())),
                HolderLabel::Window { .. } | HolderLabel::Ended { .. } => None,
            })
            .collect()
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
                ),
                Holder::Agent(id) => (1, 0, Some(*id)),
                Holder::Lingering(_) => (2, 0, None),
            });
            // Lingering holds keep the registry's order: as they began.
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
                        }),
                        Holder::Lingering(hold) => ClusterRegistry::lingered(cx, &context, *hold)
                            .map(|lingered| HolderLabel::Ended {
                                name: lingered.name,
                                grace: lingered.grace,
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
