//! What Open in Window, Disconnect and End Agent's Hold do to a row. Each acts on
//! the selected row; a row's icon button selects its row first, so the click and
//! the key do the same thing.
//!
//! End Agent's Hold ends exactly one holder's hold: an agent's, or one kept
//! while an ended session's client runs (App#534). By mouse, each such holder
//! on the row has its own button. By key, a row with one ends its hold at once,
//! and a row with several opens a picker ([`super::agent_picker`]) so the user
//! chooses which; the others keep the context. That client's later request for
//! the context then needs approval, as for a new one.
//!
//! Proceed and Cancel answer a manual tunnel the selected row is waiting on. They
//! are the app-wide Proceed with Manual Tunnel and Cancel Manual Tunnel commands
//! ([`crate::ui::manual_tunnel`]), handled here first so the selected row decides
//! which tunnel. With no tunnel waiting on the selected row, the command goes on
//! to the app-wide handler. Every route ends in `ManualConfirmations::resolve`.

use super::rows::{ConnectionRow, EndTarget, HolderLabel};
use super::window::ConnectionsWindow;
use crate::k8s::cluster::session::LingerUntil;
use crate::tunnel::manual::{Decision, ManualConfirmations};
use crate::ui::confirm_dialog::{self, Confirmation, Severity};
use crate::ui::confirm_text::ConfirmText;
use gpui_kit::{Context, Window};

/// The Disconnect confirmation's id prefix: its buttons are
/// `connections-disconnect-cancel` and `connections-disconnect-confirm`.
pub(super) const DISCONNECT_ID_PREFIX: &str = "connections-disconnect";

/// The Disconnect question for `row`: how many windows' panels close, the
/// agents that lose the context, and the holds kept for an ended session's
/// client while it runs (App#534), which Disconnect ends too. Each agent is
/// named as it reported itself, and says so.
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
    let agents: Vec<Option<&str>> = row
        .holders
        .iter()
        .filter_map(|holder| match holder {
            HolderLabel::Agent { name, .. } => Some(name.as_deref()),
            _ => None,
        })
        .collect();
    let kept: Vec<Option<&str>> = row
        .holders
        .iter()
        .filter_map(|holder| match holder {
            HolderLabel::Ended {
                name,
                until: LingerUntil::ClientExits,
                ..
            } => Some(name.as_deref()),
            _ => None,
        })
        .collect();
    if !agents.is_empty() {
        body = agent_list(body.text(" It ends the hold of "), &agents).text(".");
    }
    if !kept.is_empty() {
        let (also, holds, runs) = match (agents.is_empty(), kept.len()) {
            (true, 1) => ("", "hold", "its client runs"),
            (true, _) => ("", "holds", "their clients run"),
            (false, 1) => (" also", "hold", "its client runs"),
            (false, _) => (" also", "holds", "their clients run"),
        };
        body = agent_list(
            body.text(&format!(" It{also} ends the {holds} kept for ")),
            &kept,
        )
        .text(&format!(" while {runs}."));
    }
    body
}

/// `agents` in a sentence, separated by ", ": "agent “x” (self-reported)" as
/// an agent reported itself, or "an unnamed agent".
fn agent_list(mut body: ConfirmText, agents: &[Option<&str>]) -> ConfirmText {
    for (index, name) in agents.iter().enumerate() {
        if index > 0 {
            body = body.text(", ");
        }
        body = match name {
            Some(name) => body.text("agent ").name(name).text(" (self-reported)"),
            None => body.text("an unnamed agent"),
        };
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
    /// one endable holder, without asking; with several, asks which one
    /// ([`super::agent_picker`]) so only that hold ends. The connection closes
    /// if nothing else holds it.
    pub(super) fn end_agent_hold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let mut targets = row.end_targets();
        match targets.len() {
            0 => {}
            1 => {
                let (target, _) = targets.remove(0);
                target.end(&row.context, cx);
            }
            _ => super::agent_picker::open(row.context, targets, window, cx),
        }
    }

    /// One holder's End button: ends only `target`'s hold on `context`.
    pub(super) fn end_one(&mut self, context: &str, target: EndTarget, cx: &mut Context<Self>) {
        target.end(context, cx);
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
