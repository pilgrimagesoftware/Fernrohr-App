//! Closing a window that an agent shares a context with (security pass 2,
//! S7): the agent's hold keeps the connection open after the window goes, as
//! the user decided, so "Close Window?" says so and offers to end the agent's
//! hold too. Owns which contexts an agent keeps, the sentence that names them,
//! and ending those holds; the dialog itself is [`super::tabs`]'s.

use super::*;
use crate::k8s::cluster::session::Holder;
use crate::ui::confirm_text::ConfirmText;

/// The second confirm button's label: close, and end every agent's hold on
/// the contexts this window shares with one.
pub(super) const CLOSE_AND_END_HOLD: &str = "Close and End Agent's Hold";

/// Whether an agent holds `context_name` - so the connection outlives the
/// window's hold. A lingering hold, from a session already over, counts too:
/// it keeps the connection and its tunnel up for its grace period (or, when
/// allowed until the client exits, while the client runs), and the same
/// client's next session can take it
/// back without asking, so "will disconnect" would be false (security review
/// 2026-12-11 S4). [`end_agent_holds`] releases both kinds.
pub(super) fn an_agent_holds(cx: &App, context_name: &str) -> bool {
    ClusterRegistry::holders(cx, context_name)
        .iter()
        .any(|holder| !holder.is_window())
}

/// The sentence naming the contexts an agent keeps connected; `None` for
/// none. `can_end` when the dialog offers [`CLOSE_AND_END_HOLD`], else it
/// points to the Connections window.
pub(super) fn agent_kept_sentence(kept: &[String], can_end: bool) -> Option<ConfirmText> {
    if kept.is_empty() {
        return None;
    }
    let lead = if kept.len() == 1 {
        "An agent keeps "
    } else {
        "Agents keep "
    };
    let text = ConfirmText::new()
        .text(lead)
        .names(kept)
        .text(" connected after this window closes.");
    Some(if can_end {
        text.text(" Close and End Agent's Hold disconnects it too.")
    } else {
        text.text(" End the agent's hold in the Connections window to disconnect it.")
    })
}

/// Ends every agent's hold on `contexts`, live or lingering, before the
/// window closes: once the window lets go too, nothing holds them, and they
/// disconnect. The agents' allowances on them go as well (S4).
pub(super) fn end_agent_holds(contexts: &[String], cx: &mut App) {
    for context_name in contexts {
        let agents: Vec<Holder> = ClusterRegistry::holders(cx, context_name)
            .into_iter()
            .filter(|holder| !holder.is_window())
            .collect();
        for holder in agents {
            ClusterRegistry::release(cx, context_name, holder);
        }
    }
}
