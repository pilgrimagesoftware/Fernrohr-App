//! App#534: telling a client that starts a session per request from one that
//! keeps a single session for its whole life.

// Named imports only: a `use super::*` here would re-glob gpui_kit test macro internals.
use crate::consts::MCP_SESSION_GRACE;
use crate::k8s::cluster::session::{AgentId, ClientProcess, LiveAgents};
use gpui_kit::TestAppContext;

/// This test process: a client that is certainly still running.
fn running() -> Option<ClientProcess> {
    Some(ClientProcess::this_process())
}

#[gpui_kit::test]
fn a_clients_first_lone_session_is_not_per_request(cx: &mut TestAppContext) {
    let agent = AgentId::next();
    cx.update(|cx| LiveAgents::open_for(cx, agent, None, running()));
    assert!(!cx.update(|cx| LiveAgents::starts_session_per_request(cx, agent)));
}

#[gpui_kit::test]
fn a_client_that_outlived_a_session_is_per_request(cx: &mut TestAppContext) {
    let (first, next) = (AgentId::next(), AgentId::next());
    cx.update(|cx| {
        LiveAgents::open_for(cx, first, None, running());
        LiveAgents::end(cx, first, MCP_SESSION_GRACE);
        LiveAgents::open_for(cx, next, None, running());
    });
    assert!(cx.update(|cx| LiveAgents::starts_session_per_request(cx, next)));
}

#[gpui_kit::test]
fn a_client_with_a_live_sibling_session_is_per_request(cx: &mut TestAppContext) {
    let (one, other) = (AgentId::next(), AgentId::next());
    cx.update(|cx| {
        LiveAgents::open_for(cx, one, None, running());
        LiveAgents::open_for(cx, other, None, running());
    });
    assert!(cx.update(|cx| LiveAgents::starts_session_per_request(cx, other)));
    assert!(cx.update(|cx| LiveAgents::starts_session_per_request(cx, one)));
}

/// A session that ended with its client - the client exited, its pid since
/// reused - says nothing about the new process, nor does another client's.
#[gpui_kit::test]
fn an_exited_or_other_client_is_not_per_request(cx: &mut TestAppContext) {
    let (gone, other, now) = (AgentId::next(), AgentId::next(), AgentId::next());
    cx.update(|cx| {
        LiveAgents::open_for(cx, gone, None, Some(ClientProcess::exited()));
        LiveAgents::end(cx, gone, MCP_SESSION_GRACE);
        LiveAgents::open_for(cx, other, None, Some(ClientProcess::for_test(1, 1)));
        LiveAgents::end(cx, other, MCP_SESSION_GRACE);
        LiveAgents::open_for(cx, now, None, running());
    });
    assert!(!cx.update(|cx| LiveAgents::starts_session_per_request(cx, now)));
}

/// Stopping the MCP server ends every session without its client exiting;
/// that isn't the client starting a session per request.
#[gpui_kit::test]
fn stopping_the_server_is_not_a_sign(cx: &mut TestAppContext) {
    let (first, next) = (AgentId::next(), AgentId::next());
    cx.update(|cx| {
        LiveAgents::open_for(cx, first, None, running());
        LiveAgents::end_all(cx, MCP_SESSION_GRACE);
        LiveAgents::open_for(cx, next, None, running());
    });
    assert!(!cx.update(|cx| LiveAgents::starts_session_per_request(cx, next)));
}

/// An unnamed client is never flagged: there's no client-wide choice to point to.
#[gpui_kit::test]
fn an_unknown_client_is_not_per_request(cx: &mut TestAppContext) {
    let (one, other) = (AgentId::next(), AgentId::next());
    cx.update(|cx| {
        LiveAgents::open_for(cx, one, None, None);
        LiveAgents::open_for(cx, other, None, None);
    });
    assert!(!cx.update(|cx| LiveAgents::starts_session_per_request(cx, other)));
}

mod client_exit;
