//! A session's own connection (`mcp-connections` design decision 3): taking a
//! session slot, opening the session, and holding the connection until the
//! adapter hangs up, which ends it. Request connections are `server`'s.

use super::{LOG_TARGET, ServerState, hang_up};
use crate::consts::MCP_MAX_REPLY_BYTES;
use crate::k8s::cluster::session::{AgentId, ClientProcess, LiveAgents};
use crate::mcp::error::{ToolError, Unavailability};
use crate::mcp::frame;
use crate::mcp::protocol::Reply;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::OwnedSemaphorePermit;

/// Refuses a session with `error`, best effort: the connection ends either way.
async fn refuse_session(writer: &mut OwnedWriteHalf, error: ToolError) {
    let _ = frame::write(writer, &Reply::Refused { error }, MCP_MAX_REPLY_BYTES).await;
}

/// A session's connection (`mcp-connections` design decision 3): opens the
/// session, hands the adapter its identifier, and holds the connection until
/// the adapter closes it - which ends the session.
pub(super) async fn serve_session(
    client_name: Option<String>,
    client: Option<ClientProcess>,
    mut reader: OwnedReadHalf,
    mut writer: OwnedWriteHalf,
    state: &ServerState,
    connection_slot: OwnedSemaphorePermit,
) {
    let Some(session_slot) = state.session_slots.try_take(client) else {
        log::warn!(target: LOG_TARGET, "refused a session: all session slots busy");
        let error = ToolError::Unavailable {
            reason: Unavailability::TooManySessions,
        };
        refuse_session(&mut writer, error).await;
        return;
    };
    // A session lasts the client's lifetime; it mustn't keep a request slot.
    drop(connection_slot);
    let (id, caller) = match state.sessions.open(client_name) {
        Ok(opened) => opened,
        Err(error) => {
            log::warn!(target: LOG_TARGET, "could not open a session: {error}");
            refuse_session(&mut writer, ToolError::Internal).await;
            return;
        }
    };
    let agent = caller.agent;
    // Live on the main thread before the identifier is handed out, so nothing
    // the session asks for can find it not live.
    let name = caller.client_name.clone();
    // Fails only with no main thread (the app quitting): the session is still
    // served, and since its agent never became live, `ClusterRegistry::hold`
    // refuses it anything to hold.
    let _ = state
        .context
        .foreground
        .run(move |cx| LiveAgents::open_for(cx, agent, name, client))
        .await;
    // Never the identifier, nor the self-reported name: the in-app handle only.
    log::info!(target: LOG_TARGET, "session opened agent={agent:?}");
    let opened = frame::write(
        &mut writer,
        &Reply::Session { session: id },
        MCP_MAX_REPLY_BYTES,
    )
    .await;
    if opened.is_ok() {
        hang_up(&mut reader).await;
    }
    end_session(state, agent).await;
    log::info!(target: LOG_TARGET, "session ended agent={agent:?}");
    drop(session_slot);
}

/// Ends `agent`'s session: its identifier stops working now, and its holds
/// linger on the main thread for the grace period. Awaited rather than posted,
/// so a full main-thread queue delays the hand-off instead of dropping it and
/// leaving the holds in place for good. Fails only when the app is quitting,
/// which drops every hold anyway.
async fn end_session(state: &ServerState, agent: AgentId) {
    state.sessions.close(agent);
    let grace = state.session_grace;
    let _ = state
        .context
        .foreground
        .run(move |cx| LiveAgents::end(cx, agent, grace))
        .await;
}
