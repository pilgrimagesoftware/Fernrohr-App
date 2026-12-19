//! Security pass 2026-12-18, S1: a hold allowed until its client exits has no
//! time limit, so its row says how long ago the user allowed it - on the live
//! session's holder and on the hold kept after that session ended - and the
//! age carries over to the client's next session. A hold allowed for its
//! session only shows no age, and the window redraws only while some row does.

use super::support::{init, open, session};
use crate::consts::MCP_SESSION_GRACE;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::session::{AgentId, ClientProcess, ClusterRegistry, LiveAgents};
use crate::ui::connections::rows::{HolderLabel, age_text};
use crate::ui::connections::window::test_view;
use gpui_kit::TestAppContext;
use std::time::Duration;

const TWO_HOURS_FIVE: Duration = Duration::from_secs(2 * 3600 + 5 * 60);

/// A live session of this test process - a client certainly running -
/// holding `context`, allowed until the client exits when `for_client`.
fn live(cx: &mut TestAppContext, context: &str, for_client: bool) -> AgentId {
    let agent = AgentId::next();
    cx.update(|cx| {
        LiveAgents::open_for(
            cx,
            agent,
            Some("assistant".into()),
            Some(ClientProcess::this_process()),
        );
        assert!(ClusterRegistry::hold(cx, context, agent));
        if for_client {
            LiveAgents::hold_for_client(cx, agent, context);
        }
    });
    agent
}

fn ticks(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| {
        test_view(cx)
            .expect("the window is open")
            .read(cx)
            .ticks_age()
    })
}

#[gpui_kit::test]
async fn a_client_scoped_hold_shows_how_long_it_has_been_held(cx: &mut TestAppContext) {
    init(cx);
    session(cx, "cluster-a", ConnectionState::Connecting);
    live(cx, "cluster-a", true);
    cx.update(|cx| LiveAgents::backdate(cx, TWO_HOURS_FIVE));
    let mut vcx = open(cx);

    let rows = vcx.rows();
    assert!(
        matches!(
            rows[0].holders[0],
            HolderLabel::Agent {
                held_for: Some(age),
                ..
            } if age >= TWO_HOURS_FIVE
        ),
        "{:?}",
        rows[0].holders
    );
    assert_eq!(
        rows[0].holders[0].text(),
        "Agent (MCP client reporting itself as \u{201c}assistant\u{201d}) \u{00b7} allowed until \
         the client exits \u{00b7} held for 2 h 5 min"
    );
    assert!(ticks(cx), "the age stays current");
}

/// The allowance's age, not the session's: the hold kept after the session
/// ends, and the next session that takes it back, keep the original grant.
#[gpui_kit::test]
async fn the_age_follows_the_allowance_across_sessions(cx: &mut TestAppContext) {
    init(cx);
    session(cx, "cluster-a", ConnectionState::Connecting);
    let first = live(cx, "cluster-a", true);
    cx.update(|cx| {
        LiveAgents::backdate(cx, TWO_HOURS_FIVE);
        LiveAgents::end(cx, first, MCP_SESSION_GRACE);
    });
    let mut vcx = open(cx);
    assert!(
        vcx.rows()[0].holders[0]
            .text()
            .ends_with("stays open while the client runs \u{00b7} held for 2 h 5 min"),
        "{}",
        vcx.rows()[0].holders[0].text()
    );

    // The client's next session takes the kept hold back, with its age.
    let next = AgentId::next();
    cx.update(|cx| {
        LiveAgents::open_for(
            cx,
            next,
            Some("assistant".into()),
            Some(ClientProcess::this_process()),
        );
    });
    assert!(
        vcx.rows()[0].holders[0]
            .text()
            .ends_with("allowed until the client exits \u{00b7} held for 2 h 5 min"),
        "{}",
        vcx.rows()[0].holders[0].text()
    );
}

#[gpui_kit::test]
async fn a_session_scoped_hold_shows_no_age(cx: &mut TestAppContext) {
    init(cx);
    session(cx, "cluster-a", ConnectionState::Connecting);
    live(cx, "cluster-a", false);
    let mut vcx = open(cx);

    assert!(matches!(
        vcx.rows()[0].holders[0],
        HolderLabel::Agent { held_for: None, .. }
    ));
    assert!(!vcx.rows()[0].holders[0].text().contains("held for"));
    assert!(!ticks(cx), "nothing to keep current, so no timer");
}

/// Rounded down, in the largest units that read well.
#[test]
fn age_text_reads_in_whole_units() {
    for (secs, text) in [
        (0, "under a minute"),
        (59, "under a minute"),
        (60, "1 min"),
        (59 * 60 + 59, "59 min"),
        (3600, "1 h"),
        (2 * 3600 + 5 * 60 + 59, "2 h 5 min"),
        (24 * 3600 + 59 * 60, "1 d"),
        (3 * 24 * 3600 + 4 * 3600 + 30 * 60, "3 d 4 h"),
    ] {
        assert_eq!(age_text(Duration::from_secs(secs)), text, "{secs} s");
    }
}
