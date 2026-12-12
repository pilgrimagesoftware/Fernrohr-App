//! The registry against a recording backend: one post per item, nothing
//! while Fernrohr is in front or notifications are off, withdrawal on
//! resolve, and where a click goes - including a stale one, and one with no
//! window to go to, which never reopens one - and withdrawal on quit.

use super::testing::{Call, Recorder, record};
use super::*;
use crate::config::ui::DesktopNotifications;
use gpui_kit::{
    AnyWindowHandle, App, Context, IntoElement, Render, TestAppContext, Window, WindowHandle, div,
};
use std::sync::Arc;

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn app(cx: &mut TestAppContext) -> Arc<Recorder> {
    cx.executor().allow_parking();
    cx.update(crate::runtime::init);
    cx.update(record)
}

fn window(cx: &mut TestAppContext) -> WindowHandle<Blank> {
    let window = cx.add_window(|_, _| Blank);
    cx.run_until_parked();
    window
}

fn prompt(window: Option<AnyWindowHandle>) -> Prompt {
    Prompt {
        title: "cluster-a needs you".into(),
        body: "An agent is asking to connect cluster-a.".into(),
        target: FocusTarget {
            window,
            context: None,
        },
    }
}

fn agent(id: u64) -> AttentionKey {
    AttentionKey::AgentRequest(id)
}

/// Lets the worker run, then the main thread handle what it woke.
fn settle(cx: &mut TestAppContext) {
    cx.update(|cx| test_flush(cx));
    cx.run_until_parked();
}

fn active_window(cx: &mut TestAppContext) -> Option<gpui_kit::WindowId> {
    cx.update(|cx| cx.active_window()).map(|w| w.window_id())
}

fn activate(window: WindowHandle<Blank>, cx: &mut TestAppContext) {
    cx.update(|cx| {
        window
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
async fn an_item_posts_one_notification_however_often_it_is_raised(cx: &mut TestAppContext) {
    let recorder = app(cx);
    cx.update(|cx| {
        raise(agent(1), prompt(None), false, cx);
        raise(agent(1), prompt(None), false, cx);
    });
    settle(cx);

    assert_eq!(
        recorder.posted(),
        [Note {
            title: "cluster-a needs you".into(),
            body: "An agent is asking to connect cluster-a.".into(),
        }]
    );
    let id = cx.update(|cx| attention::test_id(&agent(1), cx));
    assert_eq!(recorder.posted_ids(), std::slice::from_ref(&id));
    assert!(
        id.ends_with(".agent.1"),
        "the key, after the launch nonce: {id}"
    );
}

#[gpui_kit::test]
async fn resolving_withdraws_the_notification(cx: &mut TestAppContext) {
    let recorder = app(cx);
    cx.update(|cx| raise(agent(1), prompt(None), false, cx));
    cx.update(|cx| resolve(&agent(1), cx));
    // Resolving again, or something never raised, does nothing.
    cx.update(|cx| resolve(&agent(1), cx));
    cx.update(|cx| resolve(&agent(2), cx));
    settle(cx);

    let id = cx.update(|cx| attention::test_id(&agent(1), cx));
    assert_eq!(
        recorder.calls(),
        [
            Call::Post {
                id: id.clone(),
                note: recorder.posted()[0].clone(),
            },
            Call::Withdraw(id),
        ]
    );
    // Resolved, it can be raised - and posted - again.
    cx.update(|cx| raise(agent(1), prompt(None), false, cx));
    settle(cx);
    assert_eq!(recorder.posted().len(), 2);
}

#[gpui_kit::test]
async fn nothing_is_posted_while_fernrohr_was_in_front(cx: &mut TestAppContext) {
    let recorder = app(cx);
    cx.update(|cx| raise(agent(1), prompt(None), true, cx));
    // Raised again once the user is elsewhere, it is still the same item.
    cx.update(|cx| raise(agent(1), prompt(None), false, cx));
    // Fernrohr going to the background later doesn't post it either.
    cx.update(|cx| set_test_active(false, cx));
    settle(cx);
    assert_eq!(recorder.calls(), []);
    cx.update(|cx| resolve(&agent(1), cx));
    settle(cx);

    assert_eq!(recorder.calls(), [], "no post, so nothing to withdraw");
}

#[gpui_kit::test]
async fn turning_notifications_off_withdraws_them_and_on_posts_nothing(cx: &mut TestAppContext) {
    let recorder = app(cx);
    let off = |cx: &mut App| crate::ui::desktop_notifications::set(DesktopNotifications::Off, cx);
    let on = |cx: &mut App| crate::ui::desktop_notifications::set(DesktopNotifications::On, cx);

    cx.update(|cx| raise(agent(1), prompt(None), false, cx));
    cx.update(off);
    cx.update(|cx| raise(agent(2), prompt(None), false, cx));
    cx.update(on);
    settle(cx);

    let first = cx.update(|cx| attention::test_id(&agent(1), cx));
    assert_eq!(
        recorder.posted_ids(),
        std::slice::from_ref(&first),
        "only before it was off"
    );
    assert_eq!(recorder.withdrawn(), [first], "turning it off withdrew it");

    // Still pending, so resolving withdraws nothing more.
    cx.update(|cx| resolve_where(|_| true, cx));
    settle(cx);
    assert_eq!(recorder.withdrawn().len(), 1);
}

#[gpui_kit::test]
async fn a_click_focuses_the_items_window(cx: &mut TestAppContext) {
    let recorder = app(cx);
    let asking = window(cx);
    let other = window(cx);
    activate(other, cx);

    cx.update(|cx| raise(agent(1), prompt(Some(asking.into())), false, cx));
    settle(cx);
    recorder.click(&recorder.posted_ids()[0]);
    settle(cx);

    assert_eq!(active_window(cx), Some(asking.window_id()));
}

#[gpui_kit::test]
async fn a_stale_click_only_activates_the_app(cx: &mut TestAppContext) {
    let recorder = app(cx);
    let asking = window(cx);
    let other = window(cx);
    activate(other, cx);

    cx.update(|cx| raise(agent(1), prompt(Some(asking.into())), false, cx));
    settle(cx);
    let id = recorder.posted_ids()[0].clone();
    cx.update(|cx| resolve(&agent(1), cx));
    recorder.click(&id);
    // One from an earlier launch, for a key pending now.
    cx.update(|cx| raise(agent(2), prompt(Some(asking.into())), false, cx));
    recorder.click("0.agent.2");
    settle(cx);

    assert_eq!(
        active_window(cx),
        Some(other.window_id()),
        "no window moved"
    );
}

#[gpui_kit::test]
async fn a_click_with_its_window_closed_reopens_none(cx: &mut TestAppContext) {
    let recorder = app(cx);
    let asking = window(cx);
    cx.update(|cx| raise(agent(1), prompt(Some(asking.into())), false, cx));
    settle(cx);
    cx.update(|cx| {
        asking
            .update(cx, |_, window, _| window.remove_window())
            .unwrap()
    });
    cx.run_until_parked();
    let before = cx.update(|cx| cx.windows().len());

    recorder.click(&recorder.posted_ids()[0]);
    settle(cx);

    assert_eq!(
        cx.update(|cx| cx.windows().len()),
        before,
        "no window opened"
    );
}

#[gpui_kit::test]
async fn quitting_withdraws_every_delivered_notification(cx: &mut TestAppContext) {
    let recorder = app(cx);
    cx.update(|cx| {
        raise(agent(1), prompt(None), false, cx);
        raise(agent(2), prompt(None), false, cx);
    });
    settle(cx);

    cx.quit();

    // In no particular order: the registry is a map.
    let mut withdrawn = recorder.withdrawn();
    withdrawn.sort();
    let mut posted = recorder.posted_ids();
    posted.sort();
    assert_eq!(withdrawn, posted);
}
