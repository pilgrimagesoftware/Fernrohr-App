//! Ended sessions' holds on a row (App#534, App#543): one kept while its
//! client runs says so and can be ended like an agent's, by key or click;
//! one in its grace period says how long and goes by itself; ended holders
//! list in the order their sessions ended.

use super::buttons::tooltip_shows;
use super::support::{init, open, session};
use crate::consts::MCP_SESSION_GRACE;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::session::{
    AgentId, ClientProcess, ClusterRegistry, Holder, LingerId, LingerUntil, LiveAgents,
};
use crate::ui::connections::render::{END_HOLD_TOOLTIP, end_hold_button_id};
use crate::ui::connections::rows::{EndTarget, HolderLabel, grace_text};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::time::Duration;

fn waiting() -> ConnectionState {
    ConnectionState::Connecting
}

/// A session of this test process - a client that is certainly running -
/// holding `context` until the client exits, then ending.
fn kept(cx: &mut TestAppContext, context: &str, name: &str) -> LingerId {
    let agent = AgentId::next();
    cx.update(|cx| {
        LiveAgents::open_for(
            cx,
            agent,
            Some(name.into()),
            Some(ClientProcess::this_process()),
        );
        assert!(ClusterRegistry::hold(cx, context, agent));
        LiveAgents::hold_for_client(cx, agent, context);
        LiveAgents::end(cx, agent, MCP_SESSION_GRACE);
    });
    lingering(cx, context)
        .last()
        .copied()
        .expect("the hold lingers")
}

fn lingering(cx: &mut TestAppContext, context: &str) -> Vec<LingerId> {
    cx.update(|cx| ClusterRegistry::holders(cx, context))
        .into_iter()
        .filter_map(|holder| match holder {
            Holder::Lingering(hold) => Some(hold),
            Holder::Window(_) | Holder::Agent(_) => None,
        })
        .collect()
}

#[gpui_kit::test]
async fn a_hold_kept_while_its_client_runs_says_so_and_can_be_ended(cx: &mut TestAppContext) {
    init(cx);
    session(cx, "cluster-a", waiting());
    let hold = kept(cx, "cluster-a", "assistant");
    let mut vcx = open(cx);

    let rows = vcx.rows();
    assert_eq!(
        rows[0].holders[0].text(),
        "Agent (MCP client reporting itself as \u{201c}assistant\u{201d}), session ended \u{00b7} \
         stays open while the client runs \u{00b7} held for under a minute"
    );
    assert_eq!(
        rows[0]
            .end_targets()
            .into_iter()
            .map(|(target, _)| target)
            .collect::<Vec<_>>(),
        [EndTarget::Kept(hold)]
    );
    // Wraps rather than pushing its End button out of the window.
    assert!(
        tooltip_shows(
            &mut vcx,
            &end_hold_button_id("cluster-a", 0),
            END_HOLD_TOOLTIP
        ),
        "its End button, with its tooltip"
    );

    // End Agent's Hold by its key, as for an agent's hold.
    vcx.press("e");

    assert!(!vcx.dialog_open(), "no confirmation");
    assert!(
        cx.update(|cx| ClusterRegistry::existing_connection(cx, "cluster-a"))
            .is_none(),
        "the connection closed"
    );
    // The client's next session can't take it back.
    session(cx, "cluster-a", waiting());
    let next = AgentId::next();
    cx.update(|cx| {
        LiveAgents::open_for(cx, next, None, Some(ClientProcess::this_process()));
    });
    assert!(
        cx.update(|cx| ClusterRegistry::holders(cx, "cluster-a"))
            .is_empty()
    );
}

#[gpui_kit::test]
async fn a_hold_in_its_grace_period_has_no_end(cx: &mut TestAppContext) {
    init(cx);
    session(cx, "cluster-a", waiting());
    let agent = AgentId::next();
    cx.update(|cx| {
        LiveAgents::open(cx, agent, Some("assistant".into()));
        ClusterRegistry::hold(cx, "cluster-a", agent);
        ClusterRegistry::linger_agent(cx, agent, MCP_SESSION_GRACE);
    });
    let mut vcx = open(cx);

    assert!(vcx.rows()[0].end_targets().is_empty());
    let id: &'static str = end_hold_button_id("cluster-a", 0).to_string().leak();
    vcx.vcx.update(|window, cx| window.render_frame(cx));
    assert!(vcx.vcx.update(|window, _| window.try_find(id)).is_none());
    vcx.press("e");
    assert_eq!(lingering(cx, "cluster-a").len(), 1, "still kept");
}

#[gpui_kit::test]
async fn ended_holders_list_in_the_order_their_sessions_ended(cx: &mut TestAppContext) {
    init(cx);
    session(cx, "cluster-a", waiting());
    let holds: Vec<LingerId> = ["first", "second", "third"]
        .into_iter()
        .map(|name| {
            let agent = AgentId::next();
            cx.update(|cx| {
                LiveAgents::open(cx, agent, Some(name.into()));
                ClusterRegistry::hold(cx, "cluster-a", agent);
                ClusterRegistry::linger_agent(cx, agent, MCP_SESSION_GRACE)[0]
            })
        })
        .collect();
    let mut vcx = open(cx);

    for _ in 0..2 {
        let listed: Vec<LingerId> = vcx.rows()[0]
            .holders
            .iter()
            .filter_map(|holder| match holder {
                HolderLabel::Ended { hold, .. } => Some(*hold),
                HolderLabel::Window { .. } | HolderLabel::Agent { .. } => None,
            })
            .collect();
        assert_eq!(listed, holds);
        vcx.settle();
    }
}

#[gpui_kit::test]
async fn the_label_follows_the_client_exiting(cx: &mut TestAppContext) {
    init(cx);
    session(cx, "cluster-a", waiting());
    let hold = kept(cx, "cluster-a", "assistant");
    // Nothing can take it back any more - as when the client exits - so its
    // grace period starts.
    cx.update(|cx| LiveAgents::end_all(cx, MCP_SESSION_GRACE));
    assert_eq!(lingering(cx, "cluster-a"), [hold]);
    let mut vcx = open(cx);

    assert!(matches!(
        vcx.rows()[0].holders[0],
        HolderLabel::Ended {
            until: LingerUntil::Grace(_),
            ..
        }
    ));
    assert!(
        vcx.rows()[0].holders[0]
            .text()
            .ends_with("stays open up to 30 s")
    );
}

/// After "up to", a duration never reads shorter than it is.
#[test]
fn grace_text_rounds_up() {
    for (secs, text) in [
        (30.0, "30 s"),
        (29.5, "30 s"),
        (59.0, "59 s"),
        (61.0, "2 min"),
        (90.0, "2 min"),
        (900.0, "15 min"),
        (3600.0, "1 h"),
        (3601.0, "2 h"),
    ] {
        assert_eq!(grace_text(Duration::from_secs_f64(secs)), text, "{secs} s");
    }
}

/// Disconnect ends a hold kept while its client runs too, so its question
/// names that hold beside the live agents' (UX pass U2).
#[gpui_kit::test]
async fn disconnect_names_a_hold_kept_while_its_client_runs(cx: &mut TestAppContext) {
    use crate::ui::connections::actions::disconnect_body;

    init(cx);
    session(cx, "cluster-a", waiting());
    kept(cx, "cluster-a", "assistant");
    let mut vcx = open(cx);

    let body = disconnect_body(&vcx.rows().remove(0));
    assert_eq!(
        body.plain(),
        "\u{201c}cluster-a\u{201d} will disconnect. It ends the hold kept for agent \
         \u{201c}assistant\u{201d} (self-reported) while its client runs."
    );

    super::support::agent(cx, "cluster-a", None);
    let body = disconnect_body(&vcx.rows().remove(0));
    assert_eq!(
        body.plain(),
        "\u{201c}cluster-a\u{201d} will disconnect. It ends the hold of an unnamed agent. It \
         also ends the hold kept for agent \u{201c}assistant\u{201d} (self-reported) while its \
         client runs."
    );
}
