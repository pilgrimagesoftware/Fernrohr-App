//! What Open in Window, Disconnect and End Agent's Hold do to a row. Each acts on
//! the selected row; a row's icon button selects its row first, so the click and
//! the key do the same thing.
//!
//! End Agent's Hold ends exactly one agent's hold. By mouse, each agent on the
//! row has its own button. By key, a row with one agent ends that agent's hold
//! at once, and a row with several opens a picker ([`super::agent_picker`]) so
//! the user chooses which; the others keep the context. That agent's later
//! request for the context then needs approval, as for a new one.
//!
//! Proceed and Cancel answer a manual tunnel the selected row is waiting on. They
//! are the app-wide Proceed with Manual Tunnel and Cancel Manual Tunnel commands
//! ([`crate::ui::manual_tunnel`]), handled here first so the selected row decides
//! which tunnel. With no tunnel waiting on the selected row, the command goes on
//! to the app-wide handler. Every route ends in `ManualConfirmations::resolve`.

use super::rows::{ConnectionRow, HolderLabel};
use super::window::ConnectionsWindow;
use crate::k8s::cluster::session::{AgentId, ClusterRegistry};
use crate::tunnel::manual::{Decision, ManualConfirmations};
use crate::ui::confirm_dialog::{self, Confirmation, Severity};
use crate::ui::confirm_text::ConfirmText;
use gpui_kit::{Context, Window};

/// The Disconnect confirmation's id prefix: its buttons are
/// `connections-disconnect-cancel` and `connections-disconnect-confirm`.
pub(super) const DISCONNECT_ID_PREFIX: &str = "connections-disconnect";

/// The Disconnect question for `row`: how many windows' panels close, and the
/// agents that lose the context, each named. An agent is named as it reported
/// itself, and says so.
pub(super) fn disconnect_body(row: &ConnectionRow) -> ConfirmText {
    let mut body = ConfirmText::new()
        .name(&row.context)
        .text(" will disconnect.");
    // Counted, not named: a window's label is for telling rows apart, and
    // reads badly inside a sentence (App#543).
    match row.window_labels().len() {
        0 => {}
        1 => body = body.text(" It closes the panels for it in its window."),
        windows => {
            body = body.text(&format!(
                " It closes the panels for it in {windows} windows."
            ));
        }
    }
    let agents: Vec<&HolderLabel> = row
        .holders
        .iter()
        .filter(|holder| matches!(holder, HolderLabel::Agent { .. }))
        .collect();
    if !agents.is_empty() {
        body = body.text(" It ends the hold of ");
        for (index, agent) in agents.into_iter().enumerate() {
            if index > 0 {
                body = body.text(", ");
            }
            body = match agent {
                HolderLabel::Agent {
                    name: Some(name), ..
                } => body.name(name).text(" (self-reported)"),
                _ => body.text("an unnamed agent"),
            };
        }
        body = body.text(".");
    }
    body
}

/// The id of the manual tunnel `context` is waiting on for the user's answer.
pub(super) fn waiting_tunnel(context: &str, cx: &gpui_kit::App) -> Option<String> {
    let confirmations = ManualConfirmations::entity(cx)?;
    confirmations
        .read(cx)
        .for_context(context)
        .map(|pending| pending.tunnel_id.clone())
}

impl ConnectionsWindow {
    /// Open in Window: adds the selected context to the frontmost workspace
    /// window - or opens one - reusing the connection, with no approval.
    pub(super) fn open_in_window(&mut self, cx: &mut Context<Self>) {
        if let Some(row) = self.selected_row(cx) {
            crate::util::shell::open_context_in_window(row.context, cx);
        }
    }

    /// Disconnect: asks first, naming the windows and agents it affects, then
    /// releases every holder. Recoverable: Enter confirms, Escape cancels.
    pub(super) fn disconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let context = row.context.clone();
        confirm_dialog::open(
            Confirmation {
                title: "Disconnect Context?".into(),
                body: disconnect_body(&row),
                confirm: "Disconnect".into(),
                id_prefix: DISCONNECT_ID_PREFIX,
                severity: Severity::Recoverable,
            },
            move |_window, cx| crate::util::shell::disconnect_everywhere(&context, cx),
            window,
            cx,
        );
    }

    /// End Agent's Hold from the keyboard: ends the hold of the selected row's
    /// one agent, without asking; with several agents, asks which one
    /// ([`super::agent_picker`]) so only that agent's hold ends. The connection
    /// closes if nothing else holds it.
    pub(super) fn end_agent_hold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let mut agents = row.agent_labels();
        match agents.len() {
            0 => {}
            1 => {
                let (agent, _) = agents.remove(0);
                ClusterRegistry::release(cx, &row.context, agent);
            }
            _ => super::agent_picker::open(row.context, agents, window, cx),
        }
    }

    /// One agent's End button: ends only `agent`'s hold on `context`.
    pub(super) fn end_one(&mut self, context: &str, agent: AgentId, cx: &mut Context<Self>) {
        ClusterRegistry::release(cx, context, agent);
    }

    /// Proceed or Cancel for the tunnel the selected row is waiting on. Returns
    /// false when it waits on none, so the caller lets the command go on to the
    /// app-wide handler.
    pub(super) fn answer_tunnel(&mut self, decision: Decision, cx: &mut Context<Self>) -> bool {
        let Some(tunnel_id) = self
            .selected
            .as_deref()
            .and_then(|context| waiting_tunnel(context, cx))
        else {
            return false;
        };
        // Deferred, as the app-wide handler is: resolving updates the
        // connections this window is drawing from while it is mid-update.
        cx.defer(move |cx| {
            ManualConfirmations::resolve(cx, &tunnel_id, decision);
        });
        true
    }
}
