//! App#490: a client behind a gateway that starts an adapter per request has a
//! session per call. Its sessions share what it connected - in turn, and side
//! by side - and no other client gets it.

use super::{kinds, names, pod};
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::test_cluster::FakeCluster;
use crate::mcp::error::ToolError;
use crate::mcp::read::test_support::call;
use crate::mcp::tools::ToolContext;
use gpui_kit::TestAppContext;
use serde_json::json;

/// What the client's sessions in App#490's tests share: a connected `dev` with
/// three pods, held by nothing yet. Keep the cluster for the test's length.
fn connected_dev(cx: &mut TestAppContext) -> (ToolContext, FakeCluster) {
    let tools = crate::mcp::read::test_support::tools(cx, &["dev"]);
    let (cluster, client) = FakeCluster::start(cx);
    for (namespace, name) in [("team-a", "api"), ("team-a", "web"), ("team-b", "db")] {
        cluster.apply("/api/v1", "pods", pod(namespace, name));
    }
    crate::mcp::read::test_support::open_unheld(
        cx,
        "dev",
        ConnectionState::Connected(client),
        Some(kinds()),
    );
    (tools, cluster)
}

/// `tools` as `agent`'s session sees them.
fn as_agent(tools: &ToolContext, agent: crate::k8s::cluster::session::AgentId) -> ToolContext {
    ToolContext {
        caller: Some(crate::mcp::session::Caller {
            agent,
            client_name: None,
        }),
        ..tools.clone()
    }
}

/// A live session from `client` that holds `dev`, as `connect_context` leaves
/// it: allowed until the client exits when `for_client`, else for itself.
fn connected(
    cx: &mut TestAppContext,
    client: Option<crate::k8s::cluster::session::ClientProcess>,
    for_client: bool,
) -> crate::k8s::cluster::session::AgentId {
    use crate::k8s::cluster::session::{AgentId, ClusterRegistry, LiveAgents};
    let agent = AgentId::next();
    cx.update(|cx| {
        LiveAgents::open_for(cx, agent, None, client);
        assert!(ClusterRegistry::hold(cx, "dev", agent));
        if for_client {
            LiveAgents::hold_for_client(cx, agent, "dev");
        }
    });
    agent
}

/// [`connected`] allowed until the client exits, then ended.
fn connected_then_ended(
    cx: &mut TestAppContext,
    client: Option<crate::k8s::cluster::session::ClientProcess>,
) {
    let agent = connected(cx, client, true);
    end(cx, agent);
}

fn end(cx: &mut TestAppContext, agent: crate::k8s::cluster::session::AgentId) {
    cx.update(|cx| {
        crate::k8s::cluster::session::LiveAgents::end(cx, agent, crate::consts::MCP_SESSION_GRACE)
    });
}

/// `agent`'s `list_resources` on `dev`.
async fn list(
    cx: &mut TestAppContext,
    tools: &ToolContext,
    agent: crate::k8s::cluster::session::AgentId,
) -> Result<crate::mcp::tools::ToolOutput, ToolError> {
    call(
        cx,
        &as_agent(tools, agent),
        "list_resources",
        json!({"context": "dev", "kind": "pod"}),
    )
    .await
}

/// App#490: a client behind a gateway that starts an adapter per request ends
/// its session after `connect_context`. Its next session - launched by the same,
/// still running process - reads the context without connecting again.
#[gpui_kit::test]
async fn a_clients_next_session_reads_what_its_last_one_connected(cx: &mut TestAppContext) {
    use crate::k8s::cluster::session::{AgentId, ClientProcess, LiveAgents};
    let (tools, _cluster) = connected_dev(cx);
    // This test process: a client that is certainly still running.
    let client = ClientProcess::of(std::process::id());
    connected_then_ended(cx, client);

    let next = AgentId::next();
    cx.update(|cx| LiveAgents::open_for(cx, next, None, client));
    let output = call(
        cx,
        &as_agent(&tools, next),
        "list_resources",
        json!({"context": "dev", "kind": "pod"}),
    )
    .await
    .expect("the same client's next session reads the context");
    let mut listed = names(&output.content);
    listed.sort();
    assert_eq!(listed, ["api", "db", "web"]);
}

/// App#490 keeps `mcp-connections` Security 6: an ended session's hold goes
/// only to the client that launched it, never to another one or to a session
/// with no known launcher; and a client that has exited, its pid reused,
/// takes nothing back.
#[gpui_kit::test]
async fn an_ended_sessions_hold_goes_to_no_other_client(cx: &mut TestAppContext) {
    use crate::k8s::cluster::session::{AgentId, ClientProcess, LiveAgents};
    let (tools, _cluster) = connected_dev(cx);
    connected_then_ended(cx, ClientProcess::of(std::process::id()));
    // A launcher that has exited, its pid since reused.
    connected_then_ended(cx, Some(ClientProcess::exited()));

    for (other, label) in [
        (None, "a client with no known launcher"),
        (Some(ClientProcess::exited()), "a client that has exited"),
    ] {
        let agent = AgentId::next();
        cx.update(|cx| LiveAgents::open_for(cx, agent, None, other));
        let result = call(
            cx,
            &as_agent(&tools, agent),
            "list_resources",
            json!({"context": "dev", "kind": "pod"}),
        )
        .await;
        assert!(
            matches!(result, Err(ToolError::Disconnected { .. })),
            "{label}: {result:?}"
        );
    }
}

/// App#490 review: a gateway runs a client's parallel calls as parallel
/// sessions. With the connecting session ended, two sessions the same client
/// opens together both read the context - not just the one that took the
/// lingering hold back.
#[gpui_kit::test]
async fn a_clients_parallel_sessions_both_read_what_it_connected(cx: &mut TestAppContext) {
    use crate::k8s::cluster::session::{AgentId, ClientProcess, LiveAgents};
    let (tools, _cluster) = connected_dev(cx);
    let client = ClientProcess::of(std::process::id());
    connected_then_ended(cx, client);

    let (first, second) = (AgentId::next(), AgentId::next());
    cx.update(|cx| {
        LiveAgents::open_for(cx, first, None, client);
        LiveAgents::open_for(cx, second, None, client);
    });
    for agent in [second, first] {
        let output = call(
            cx,
            &as_agent(&tools, agent),
            "list_resources",
            json!({"context": "dev", "kind": "pod"}),
        )
        .await
        .expect("each of the client's sessions reads the context");
        assert_eq!(names(&output.content).len(), 3);
    }
}

/// App#490, the default scope: a hold allowed for one session is that
/// session's alone. A sibling session of the same running client can't use
/// it, and once the session ends neither can its client's next one.
#[gpui_kit::test]
async fn a_hold_allowed_for_one_session_serves_no_other(cx: &mut TestAppContext) {
    use crate::k8s::cluster::session::{AgentId, ClientProcess, LiveAgents};
    let (tools, _cluster) = connected_dev(cx);
    let client = ClientProcess::of(std::process::id());
    let first = connected(cx, client, false);

    let sibling = AgentId::next();
    cx.update(|cx| LiveAgents::open_for(cx, sibling, None, client));
    assert!(matches!(
        list(cx, &tools, sibling).await,
        Err(ToolError::Disconnected { .. })
    ));
    assert!(
        list(cx, &tools, first).await.is_ok(),
        "its own session reads"
    );

    end(cx, first);
    let next = AgentId::next();
    cx.update(|cx| LiveAgents::open_for(cx, next, None, client));
    assert!(matches!(
        list(cx, &tools, next).await,
        Err(ToolError::Disconnected { .. })
    ));
}
