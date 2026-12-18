//! App#490's two approval scopes through `connect_context`: allowed for the
//! asking session (the default), a sibling or later session of the same
//! client asks again; allowed until the client exits, the client's sessions
//! use it without asking. The second choice is offered only for a client the
//! kernel named.

use super::{connect, content, known, staging};
use crate::consts::MCP_SESSION_GRACE;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::session::{AgentId, ClientProcess, LiveAgents};
use crate::mcp::approval::scripted::{Script, Scripted};
use crate::mcp::approval::{Asking, ConnectClient};
use crate::mcp::navigate::test_support::{Harness, workspace};
use crate::mcp::session::Caller;
use crate::mcp::tools::ToolContext;
use gpui_kit::TestAppContext;
use serde_json::json;
use std::sync::Arc;

/// A live session of `client`, its questions answered by `script`.
fn session_of(
    cx: &mut TestAppContext,
    h: &Harness,
    client: Option<ClientProcess>,
    script: Script,
) -> (ToolContext, Arc<Scripted>, AgentId) {
    let user = Scripted::new(script);
    let agent = AgentId::next();
    cx.update(|cx| LiveAgents::open_for(cx, agent, None, client));
    let tools = ToolContext {
        approvals: user.gate(),
        caller: Some(Caller {
            agent,
            client_name: None,
        }),
        ..h.tools.clone()
    };
    (tools, user, agent)
}

fn end(cx: &mut TestAppContext, agent: AgentId) {
    cx.update(|cx| LiveAgents::end(cx, agent, MCP_SESSION_GRACE));
}

/// This test process: a client that is certainly still running.
fn running_client() -> Option<ClientProcess> {
    ClientProcess::of(std::process::id())
}

#[gpui_kit::test]
async fn allowed_for_the_session_its_clients_other_sessions_ask_again(cx: &mut TestAppContext) {
    let h = known(cx);
    let _ = workspace(cx, &["dev"]);
    staging(cx, ConnectionState::Connected(h.client.clone()));
    let client = running_client();

    let (first, first_user, first_agent) = session_of(cx, &h, client, Script::Allow);
    content(connect(cx, &first, "staging").await);
    assert_eq!(
        first_user.asked()[0].asking,
        Asking::Connect {
            client: ConnectClient::Known
        },
        "both choices offered for a known client"
    );
    // Security pass 2, S8: and the question names that client.
    let named = first_user.asked()[0]
        .parameters
        .iter()
        .find(|(label, _)| label == "Client")
        .map(|(_, value)| value.clone())
        .expect("a Client row");
    assert!(
        named.ends_with(&format!("(pid {})", std::process::id())),
        "{named}"
    );

    let (parallel, parallel_user, _) = session_of(cx, &h, client, Script::Allow);
    content(connect(cx, &parallel, "staging").await);
    assert_eq!(parallel_user.asked().len(), 1, "a sibling session asks");

    end(cx, first_agent);
    let (later, later_user, _) = session_of(cx, &h, client, Script::Deny);
    assert!(connect(cx, &later, "staging").await.is_err());
    assert_eq!(later_user.asked().len(), 1, "a later session asks");
}

#[gpui_kit::test]
async fn allowed_until_the_client_exits_its_sessions_ask_nothing(cx: &mut TestAppContext) {
    let h = known(cx);
    let _ = workspace(cx, &["dev"]);
    staging(cx, ConnectionState::Connected(h.client.clone()));
    let client = running_client();

    let (first, _, first_agent) = session_of(cx, &h, client, Script::AllowForClient);
    content(connect(cx, &first, "staging").await);

    let (parallel, parallel_user, parallel_agent) = session_of(cx, &h, client, Script::Deny);
    let output = content(connect(cx, &parallel, "staging").await);
    assert_eq!(output["already_open"], json!(true));
    assert!(
        parallel_user.asked().is_empty(),
        "a sibling session asks nothing"
    );

    end(cx, first_agent);
    end(cx, parallel_agent);
    let (later, later_user, _) = session_of(cx, &h, client, Script::Deny);
    let output = content(connect(cx, &later, "staging").await);
    assert_eq!(output["already_open"], json!(true));
    assert!(
        later_user.asked().is_empty(),
        "a later session asks nothing"
    );

    // Another client still asks.
    let (other, other_user, _) = session_of(cx, &h, None, Script::Deny);
    assert!(connect(cx, &other, "staging").await.is_err());
    assert_eq!(other_user.asked().len(), 1);
}

/// With no client named, only "for this session" is offered - and an answer
/// that wasn't offered grants no more than that.
#[gpui_kit::test]
async fn an_unknown_client_is_offered_this_session_only(cx: &mut TestAppContext) {
    let h = known(cx);
    let _ = workspace(cx, &["dev"]);
    staging(cx, ConnectionState::Connected(h.client.clone()));

    let (tools, user, agent) = session_of(cx, &h, None, Script::AllowForClient);
    content(connect(cx, &tools, "staging").await);
    assert_eq!(
        user.asked()[0].asking,
        Asking::Connect {
            client: ConnectClient::Unknown
        }
    );
    assert!(
        cx.update(|cx| LiveAgents::client(cx, agent)).is_none(),
        "no client to hold it for"
    );
}

/// Security pass 2, S4: the user's Disconnect revokes a client's allowance.
/// A later hold the agent takes through a window is its own again, so once the
/// window and the session let go, the client's next session asks.
#[gpui_kit::test]
async fn a_disconnect_revokes_the_clients_allowance(cx: &mut TestAppContext) {
    use crate::k8s::cluster::session::ClusterRegistry;
    let h = known(cx);
    let (window, _) = workspace(cx, &["dev"]);
    staging(cx, ConnectionState::Connected(h.client.clone()));
    let client = running_client();

    let (first, _, first_agent) = session_of(cx, &h, client, Script::AllowForClient);
    content(connect(cx, &first, "staging").await);

    // Disconnect, then a window connects it again and the agent joins it -
    // no question, as a window holds it.
    cx.update(|cx| ClusterRegistry::release_all(cx, "staging"));
    staging(cx, ConnectionState::Connected(h.client.clone()));
    let window_id = window.window_id();
    cx.update(|cx| ClusterRegistry::hold(cx, "staging", window_id));
    content(connect(cx, &first, "staging").await);

    // The window and the session let go.
    cx.update(|cx| ClusterRegistry::release(cx, "staging", window_id));
    end(cx, first_agent);

    let (later, later_user, _) = session_of(cx, &h, client, Script::Deny);
    assert!(connect(cx, &later, "staging").await.is_err());
    assert_eq!(
        later_user.asked().len(),
        1,
        "the client's allowance went with the Disconnect: it asks"
    );
}

/// Review of #509: ending a client's lingering hold - Close and End Agent's
/// Hold, or the Connections window's End - ends its allowance too, so the
/// client's next session inherits nothing to take back.
#[gpui_kit::test]
async fn ending_a_lingering_hold_leaves_nothing_to_take_back(cx: &mut TestAppContext) {
    use crate::k8s::cluster::session::{ClusterRegistry, Holder};
    let h = known(cx);
    let _ = workspace(cx, &["dev"]);
    staging(cx, ConnectionState::Connected(h.client.clone()));
    let client = running_client();

    let (first, _, first_agent) = session_of(cx, &h, client, Script::AllowForClient);
    content(connect(cx, &first, "staging").await);
    end(cx, first_agent);
    let lingering = cx
        .update(|cx| ClusterRegistry::holders(cx, "staging"))
        .into_iter()
        .find(|holder| matches!(holder, Holder::Lingering(_)))
        .expect("the client's hold lingers");
    cx.update(|cx| ClusterRegistry::release(cx, "staging", lingering));

    let (_, _, later_agent) = session_of(cx, &h, client, Script::Deny);
    assert_eq!(
        cx.update(|cx| LiveAgents::for_client(cx, later_agent)),
        Vec::<String>::new(),
        "nothing left for the client's next session to take back"
    );
}
