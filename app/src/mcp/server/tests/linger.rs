//! How an ended session's holds linger, end to end: for its client's next
//! session (App#490), and when the server stops.

use super::*;

/// `agent-mcp` "Client exits" and App#490, end to end over the socket: a
/// session holds a context (as `connect_context` does), its adapter goes away,
/// and the hold lingers on the app's main thread. The adapter here is this test
/// process, so its launcher - the test runner - keeps running. Held as a hold
/// allowed until the client exits: a new adapter it launches takes the hold
/// back without asking, and once that one ends too the hold lingers, with no
/// idle limit, while the client runs (App#534); the user can end it.
#[gpui_kit::test]
async fn an_ended_sessions_holds_linger_for_its_client_then_go(cx: &mut gpui_kit::TestAppContext) {
    use crate::k8s::cluster::connection::ConnectionState;
    use crate::k8s::cluster::session::Holder;
    use crate::mcp::client::{AppClient, Call};
    use crate::mcp::test_support::test_context;

    cx.executor().allow_parking();
    cx.update(crate::runtime::init);
    cx.update(|cx| {
        ClusterRegistry::insert_test_session(cx, "demo", ConnectionState::Connecting);
    });
    let mut registry = ToolRegistry::default();
    registry.register(
        spec("hold_demo"),
        |_: Value, context: ToolContext| async move {
            let agent = context.caller.expect("called in a session").agent;
            // As connect_context leaves a hold allowed until the client exits.
            context
                .foreground
                .run(move |cx| {
                    ClusterRegistry::hold(cx, "demo", agent);
                    LiveAgents::hold_for_client(cx, agent, "demo");
                })
                .await?;
            Ok(ToolOutput::new(Map::new()))
        },
    );
    let context = ToolContext {
        foreground: cx.update(crate::mcp::foreground::Foreground::spawn_on),
        ..test_context()
    };
    let runtime = cx.update(|cx| crate::runtime::handle(cx));
    let paths = temp_endpoint_paths();
    let _app = {
        let _entered = runtime.enter();
        TestServer::start_with(paths.clone(), registry, context)
    };

    let client = AppClient::new(paths.clone());
    let call = Call::CallTool {
        name: "hold_demo".into(),
        arguments: Map::new(),
    };
    let calling = runtime.spawn(async move {
        let reply = client.request(&call, Some("assistant")).await;
        (client, reply)
    });
    let (client, reply) = loop {
        cx.run_until_parked();
        if calling.is_finished() {
            break calling.await.expect("the call ran");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(
        matches!(reply, Ok(Reply::Called { result: Ok(_) })),
        "{reply:?}"
    );
    assert!(matches!(
        cx.update(|cx| ClusterRegistry::holders(cx, "demo"))
            .as_slice(),
        [Holder::Agent(_)]
    ));

    // The adapter exits: its session link closes.
    drop(client);
    for _ in 0..400 {
        cx.run_until_parked();
        if matches!(
            cx.update(|cx| ClusterRegistry::holders(cx, "demo"))
                .as_slice(),
            [Holder::Lingering(_)]
        ) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        matches!(
            cx.update(|cx| ClusterRegistry::holders(cx, "demo"))
                .as_slice(),
            [Holder::Lingering(_)]
        ),
        "the ended session's hold lingers"
    );
    assert!(cx.update(|cx| ClusterRegistry::existing_connection(cx, "demo").is_some()));

    // The same client's next adapter: opening its session takes the hold back.
    let next = AppClient::new(paths);
    let listing = runtime.spawn(async move {
        let reply = next.request(&Call::ListTools, None).await;
        (next, reply)
    });
    let (next, reply) = loop {
        cx.run_until_parked();
        if listing.is_finished() {
            break listing.await.expect("the listing ran");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(matches!(reply, Ok(Reply::Tools { .. })), "{reply:?}");
    assert!(
        matches!(
            cx.update(|cx| ClusterRegistry::holders(cx, "demo"))
                .as_slice(),
            [Holder::Agent(_)]
        ),
        "the client's next session holds it again"
    );

    drop(next);
    for _ in 0..400 {
        cx.run_until_parked();
        if matches!(
            cx.update(|cx| ClusterRegistry::holders(cx, "demo"))
                .as_slice(),
            [Holder::Lingering(_)]
        ) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    cx.executor()
        .advance_clock(MCP_SESSION_GRACE + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(
        cx.update(|cx| ClusterRegistry::existing_connection(cx, "demo").is_some()),
        "a running client's hold outlasts the short grace"
    );
    // Long past the 15-minute idle cap the app used to have.
    cx.executor().advance_clock(Duration::from_secs(60 * 60));
    cx.run_until_parked();
    let holders = cx.update(|cx| ClusterRegistry::holders(cx, "demo"));
    let [Holder::Lingering(hold)] = holders.as_slice() else {
        panic!("still kept for the running client: {holders:?}");
    };
    // The user ends it in the Connections window.
    let hold = *hold;
    cx.update(|cx| ClusterRegistry::end_lingering(cx, hold));
    assert!(
        cx.update(|cx| ClusterRegistry::existing_connection(cx, "demo").is_none()),
        "released when the user ends it"
    );
}

/// `agent-mcp` "Stop serving with the last window": stopping ends every
/// session - its id stops working and its holds linger, then go.
#[gpui_kit::test]
async fn stopping_ends_every_session(cx: &mut gpui_kit::TestAppContext) {
    use crate::k8s::cluster::connection::ConnectionState;
    use crate::k8s::cluster::session::Holder;
    use crate::mcp::session::Sessions;

    cx.update(|cx| {
        ClusterRegistry::insert_test_session(cx, "demo", ConnectionState::Connecting);
    });
    let sessions = Sessions::default();
    let (id, caller) = sessions.open(Some("assistant".into())).unwrap();
    // A second agent whose own end was cut short (review of App#434, F2): the
    // endpoint already closed its session, but its end never reached the main
    // thread, so it is still live and still holds "demo".
    let (_, cut_short) = sessions.open(None).unwrap();
    cx.update(|cx| {
        for agent in [caller.agent, cut_short.agent] {
            LiveAgents::open(cx, agent, None);
            assert!(ClusterRegistry::hold(cx, "demo", agent));
        }
    });
    sessions.close(cut_short.agent);

    cx.update(|cx| end_every_session(cx, &sessions, MCP_SESSION_GRACE));
    assert!(sessions.caller(&id).is_none(), "its id stopped working");
    let holders = cx.update(|cx| ClusterRegistry::holders(cx, "demo"));
    assert!(
        holders
            .iter()
            .all(|holder| matches!(holder, Holder::Lingering(_))),
        "both agents' holds linger, the cut-short one's too: {holders:?}"
    );
    assert!(
        !cx.update(|cx| LiveAgents::is_live(cx, cut_short.agent)),
        "and neither is live any more"
    );
    cx.executor()
        .advance_clock(MCP_SESSION_GRACE + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(cx.update(|cx| ClusterRegistry::existing_connection(cx, "demo").is_none()));
}
