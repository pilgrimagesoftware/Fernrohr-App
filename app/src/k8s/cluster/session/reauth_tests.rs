//! `desktop-notifications` D6 against a refresh stream the test feeds: a
//! failure, a stream ending without `Connected`, and a refresh outlasting
//! `REAUTH_NOTIFY_AFTER` each post once; a quick success posts nothing; and
//! the notification goes when the refresh connects or the context
//! disconnects.

// Named imports only: a `use super::*` here would re-glob gpui_kit test macro internals.
use crate::consts::REAUTH_NOTIFY_AFTER;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::health::HealthTransition;
use crate::k8s::cluster::session::ClusterRegistry;
use crate::k8s::cluster::session::test_support::test_client;
use crate::k8s::cluster::watch_registry::PauseReason;
use crate::notify::testing::Recorder;
use gpui_kit::TestAppContext;
use std::sync::Arc;
use tokio::sync::mpsc::{Sender, channel};

const CONTEXT: &str = "cluster-a";

/// A context paused for a credential refresh, and a recording backend.
fn paused(cx: &mut TestAppContext) -> Arc<Recorder> {
    cx.executor().allow_parking();
    cx.update(crate::runtime::init);
    let recorder = cx.update(crate::notify::testing::record);
    let client = test_client(cx);
    cx.update(|cx| {
        ClusterRegistry::insert_test_session(
            cx,
            CONTEXT,
            ConnectionState::Connected(client.clone()),
        )
    });
    cx.update(|cx| ClusterRegistry::subscribe_pods(cx, CONTEXT, client));
    cx.update(|cx| {
        ClusterRegistry::apply_health_transition(
            cx,
            CONTEXT,
            HealthTransition::Pause(PauseReason::CredentialRefresh),
        )
    });
    recorder
}

/// Starts watching a refresh, returning where its states go.
fn refresh(cx: &mut TestAppContext) -> Sender<ConnectionState> {
    let (states, rx) = channel(4);
    cx.update(|cx| ClusterRegistry::watch_refresh(cx, CONTEXT.to_string(), rx, false));
    states
}

fn settle(cx: &mut TestAppContext) {
    cx.run_until_parked();
    cx.update(|cx| crate::notify::test_flush(cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
async fn a_failed_refresh_posts_once(cx: &mut TestAppContext) {
    let recorder = paused(cx);
    let states = refresh(cx);
    states
        .try_send(ConnectionState::Failed("exec plugin failed".into()))
        .unwrap();
    drop(states);
    settle(cx);

    let posted = recorder.posted();
    assert_eq!(
        posted.len(),
        1,
        "the failure and the stream's end are one item"
    );
    assert_eq!(posted[0].title, "cluster-a needs you to sign in again");
    assert!(
        posted[0]
            .body
            .starts_with("Refreshing its credentials failed.")
    );
}

#[gpui_kit::test]
async fn a_refresh_ending_without_connecting_posts_once(cx: &mut TestAppContext) {
    let recorder = paused(cx);
    drop(refresh(cx));
    settle(cx);
    assert_eq!(recorder.posted().len(), 1);
}

#[gpui_kit::test]
async fn a_stalled_refresh_posts_then_withdraws_when_it_connects(cx: &mut TestAppContext) {
    let recorder = paused(cx);
    let states = refresh(cx);
    settle(cx);
    assert!(recorder.posted().is_empty(), "not before the delay");

    cx.executor().advance_clock(REAUTH_NOTIFY_AFTER);
    settle(cx);
    let posted = recorder.posted();
    assert_eq!(posted.len(), 1);
    assert!(posted[0].body.contains("browser"), "{}", posted[0].body);

    let client = test_client(cx);
    states.try_send(ConnectionState::Connected(client)).unwrap();
    drop(states);
    settle(cx);
    assert_eq!(recorder.withdrawn(), recorder.posted_ids());
}

#[gpui_kit::test]
async fn a_quick_refresh_posts_nothing(cx: &mut TestAppContext) {
    let recorder = paused(cx);
    let states = refresh(cx);
    let client = test_client(cx);
    states.try_send(ConnectionState::Connected(client)).unwrap();
    drop(states);
    settle(cx);
    cx.executor().advance_clock(REAUTH_NOTIFY_AFTER);
    settle(cx);
    assert_eq!(recorder.calls(), []);
}

#[gpui_kit::test]
async fn a_second_401_during_a_refresh_posts_nothing_new(cx: &mut TestAppContext) {
    let recorder = paused(cx);
    drop(refresh(cx));
    drop(refresh(cx));
    settle(cx);
    cx.executor().advance_clock(REAUTH_NOTIFY_AFTER);
    settle(cx);
    assert_eq!(recorder.posted().len(), 1);
}

#[gpui_kit::test]
async fn disconnecting_withdraws_the_notification(cx: &mut TestAppContext) {
    let recorder = paused(cx);
    drop(refresh(cx));
    settle(cx);
    cx.update(|cx| ClusterRegistry::release_all(cx, CONTEXT));
    settle(cx);
    assert_eq!(recorder.withdrawn(), recorder.posted_ids());
    assert_eq!(recorder.withdrawn().len(), 1);
}

#[gpui_kit::test]
async fn an_earlier_refreshs_timer_doesnt_fire_during_a_later_refresh(cx: &mut TestAppContext) {
    let recorder = paused(cx);
    let first = refresh(cx);
    let client = test_client(cx);
    first.try_send(ConnectionState::Connected(client)).unwrap();
    drop(first);
    settle(cx);

    // A new 401 halfway through the first refresh's delay.
    cx.executor().advance_clock(REAUTH_NOTIFY_AFTER / 2);
    cx.update(|cx| {
        ClusterRegistry::apply_health_transition(
            cx,
            CONTEXT,
            HealthTransition::Pause(PauseReason::CredentialRefresh),
        )
    });
    let _second = refresh(cx);
    cx.executor().advance_clock(REAUTH_NOTIFY_AFTER / 2);
    settle(cx);
    assert!(
        recorder.posted().is_empty(),
        "the first refresh's timer fired"
    );

    cx.executor().advance_clock(REAUTH_NOTIFY_AFTER / 2);
    settle(cx);
    assert_eq!(recorder.posted().len(), 1, "the second refresh's own timer");
}
