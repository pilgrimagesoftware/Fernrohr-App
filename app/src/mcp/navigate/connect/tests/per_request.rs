//! App#534 through `connect_context`: a client that starts a session per
//! request (a stdio-to-HTTP gateway). Allowed for this session, the connection
//! ends with the call, so the reply says so and how to keep it; allowed until
//! the client exits, the client's later requests find it held, well past the
//! point where a session-scoped hold drops.

use super::{connect, content, known, staging};
use crate::consts::MCP_SESSION_GRACE;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::session::{AgentId, ClientProcess, LiveAgents};
use crate::mcp::approval::scripted::{Script, Scripted};
use crate::mcp::approval::{Asking, ConnectClient};
use crate::mcp::navigate::test_support::{Harness, workspace};
use crate::mcp::read::test_support::call;
use crate::mcp::session::Caller;
use crate::mcp::tools::ToolContext;
use gpui_kit::TestAppContext;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

/// A live session of this test process as client, answered by `script`.
fn session(
    cx: &mut TestAppContext,
    h: &Harness,
    script: Script,
) -> (ToolContext, Arc<Scripted>, AgentId) {
    let user = Scripted::new(script);
    let agent = AgentId::next();
    let client = Some(ClientProcess::this_process());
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

/// A gateway's first request (`list_contexts`, say) in a session of its own,
/// ended: what marks the client as starting a session per request.
fn earlier_request(cx: &mut TestAppContext, h: &Harness) {
    let (_, _, agent) = session(cx, h, Script::Deny);
    end(cx, agent);
}

/// `context`'s status as `tools`' session sees it through `list_contexts`.
async fn status_of(cx: &mut TestAppContext, tools: &ToolContext, context: &str) -> Value {
    let listed = call(cx, tools, "list_contexts", json!({}))
        .await
        .expect("list_contexts succeeded")
        .content;
    listed["contexts"]
        .as_array()
        .and_then(|contexts| contexts.iter().find(|c| c["name"] == json!(context)))
        .map(|c| c["status"].clone())
        .unwrap_or(Value::Null)
}

#[gpui_kit::test]
async fn allowed_for_this_session_the_reply_says_it_ends_with_the_call(cx: &mut TestAppContext) {
    let h = known(cx);
    let _ = workspace(cx, &["dev"]);
    staging(cx, ConnectionState::Connected(h.client.clone()));
    earlier_request(cx, &h);

    let (tools, user, agent) = session(cx, &h, Script::Allow);
    let output = content(connect(cx, &tools, "staging").await);
    assert_eq!(
        user.asked()[0].asking,
        Asking::Connect {
            client: ConnectClient::PerRequest
        },
        "the question warns about this client"
    );
    assert_eq!(output["state"], json!("connected"));
    assert_eq!(output["scope"], json!("session"));
    assert_eq!(output["note"], json!(super::super::PER_REQUEST_NOTE));
    // Security pass 2026-12-18, S2: the note tells the agent what may happen
    // and that the user can reconnect, never which scope to ask for.
    let note = super::super::PER_REQUEST_NOTE;
    assert!(note.contains("The user can connect it again"), "{note}");
    for nudge in ["until this client exits", "choose", "ask the user"] {
        assert!(!note.contains(nudge), "{nudge:?} in {note}");
    }

    // #491's session scope is unchanged: the next request can't use it.
    end(cx, agent);
    let (next, _, _) = session(cx, &h, Script::Deny);
    assert_eq!(status_of(cx, &next, "staging").await, json!("not_open"));
}

/// The brief's acceptance test: the client connects, stays idle past the point
/// a session-scoped hold drops, and its next request finds the connection held.
#[gpui_kit::test]
async fn allowed_until_the_client_exits_it_survives_the_idle_gap(cx: &mut TestAppContext) {
    let h = known(cx);
    let _ = workspace(cx, &["dev"]);
    staging(cx, ConnectionState::Connected(h.client.clone()));
    earlier_request(cx, &h);

    let (tools, _, agent) = session(cx, &h, Script::AllowForClient);
    let output = content(connect(cx, &tools, "staging").await);
    assert_eq!(output["scope"], json!("client"));
    assert!(output.get("note").is_none(), "nothing to warn about");
    end(cx, agent);

    cx.executor()
        .advance_clock(MCP_SESSION_GRACE + Duration::from_secs(1));
    cx.run_until_parked();

    let (next, next_user, _) = session(cx, &h, Script::Deny);
    assert_eq!(status_of(cx, &next, "staging").await, json!("connected"));
    assert!(next_user.asked().is_empty(), "no question");
}

/// A client with no sign of per-request sessions is asked as before, and an
/// allowed connection says which scope it got, with no note.
#[gpui_kit::test]
async fn a_lone_session_gets_no_note(cx: &mut TestAppContext) {
    let h = known(cx);
    let _ = workspace(cx, &["dev"]);
    staging(cx, ConnectionState::Connected(h.client.clone()));

    let (tools, user, _) = session(cx, &h, Script::Allow);
    let output = content(connect(cx, &tools, "staging").await);
    assert_eq!(
        user.asked()[0].asking,
        Asking::Connect {
            client: ConnectClient::Known
        }
    );
    assert_eq!(output["scope"], json!("session"));
    assert!(output.get("note").is_none());
}
