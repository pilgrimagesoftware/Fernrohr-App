//! Proceed and Cancel for a manual tunnel from the Connections window (App#514):
//! the app-wide commands' keys answer the selected row's tunnel, a waiting row's
//! icon buttons do the same, and a row waiting on nothing leaves the command to
//! the app-wide handler.

use super::buttons::tooltip_shows;
use super::support::{Win, agent, init, open, session};
use crate::k8s::cluster::connection::ConnectionState;
use crate::tunnel::manual::{Decision, ManualConfirmations};
use crate::ui::connections::render::{
    CANCEL_TOOLTIP, PROCEED_TOOLTIP, cancel_button_id, proceed_button_id,
};
use crate::ui::manual_tunnel::{CANCEL_KEY, PROCEED_KEY};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use tokio::sync::oneshot::{Receiver, error::TryRecvError};

/// `contexts`, each connected and held by an agent, so each has a row.
fn rows(cx: &mut TestAppContext, contexts: &[&str]) {
    for context in contexts {
        session(cx, context, ConnectionState::WaitingForTunnel);
        agent(cx, context, Some("assistant"));
    }
}

/// `tunnel` waiting for the user's answer, with `context` waiting on it.
fn waiting(cx: &mut TestAppContext, tunnel: &str, context: &str) -> Receiver<Decision> {
    let answer = cx.update(|cx| {
        ManualConfirmations::insert_test_pending(
            cx,
            &format!("{tunnel}-id"),
            tunnel,
            None,
            &[context],
        )
    });
    cx.run_until_parked();
    answer
}

/// Presses a command's default key, written as the keymap writes it.
fn press_key(win: &mut Win, key: &str) {
    let keys = crate::util::keystroke::parse(key)
        .expect("valid")
        .unparse(crate::util::keystroke::HOST_OS);
    win.press(&keys);
}

fn dialog_open(win: &mut Win) -> bool {
    win.dialog_open()
}

/// With two tunnels waiting, the key answers the selected row's at once, where
/// the app-wide handler would ask which.
#[gpui_kit::test]
async fn the_proceed_key_answers_the_selected_rows_tunnel(cx: &mut TestAppContext) {
    init(cx);
    rows(cx, &["cluster-a", "cluster-b"]);
    let mut corp = waiting(cx, "corp-vpn", "cluster-a");
    let mut lab = waiting(cx, "lab-vpn", "cluster-b");
    let mut win = open(cx);

    win.press("down");
    assert_eq!(win.selected().as_deref(), Some("cluster-b"));
    press_key(&mut win, PROCEED_KEY);

    assert_eq!(lab.try_recv(), Ok(Decision::Proceed));
    assert_eq!(corp.try_recv(), Err(TryRecvError::Empty), "the other waits");
    assert!(!dialog_open(&mut win), "nothing to ask");
}

#[gpui_kit::test]
async fn the_cancel_key_answers_the_selected_rows_tunnel(cx: &mut TestAppContext) {
    init(cx);
    rows(cx, &["cluster-a", "cluster-b"]);
    let mut corp = waiting(cx, "corp-vpn", "cluster-a");
    let mut lab = waiting(cx, "lab-vpn", "cluster-b");
    let mut win = open(cx);

    press_key(&mut win, CANCEL_KEY);

    assert_eq!(corp.try_recv(), Ok(Decision::Cancel));
    assert_eq!(lab.try_recv(), Err(TryRecvError::Empty));
}

/// A selected row waiting on nothing leaves the command to the app-wide handler,
/// which answers the one tunnel waiting.
#[gpui_kit::test]
async fn a_row_waiting_on_nothing_leaves_the_command_to_the_app(cx: &mut TestAppContext) {
    init(cx);
    rows(cx, &["cluster-a", "cluster-b"]);
    let mut lab = waiting(cx, "lab-vpn", "cluster-b");
    let mut win = open(cx);
    assert_eq!(win.selected().as_deref(), Some("cluster-a"));

    press_key(&mut win, PROCEED_KEY);

    assert_eq!(lab.try_recv(), Ok(Decision::Proceed));
}

/// Only a waiting row has the buttons, and each names itself in a tooltip.
#[gpui_kit::test]
async fn a_waiting_row_has_proceed_and_cancel_buttons(cx: &mut TestAppContext) {
    init(cx);
    rows(cx, &["cluster-a", "cluster-b"]);
    let _lab = waiting(cx, "lab-vpn", "cluster-b");
    let mut win = open(cx);

    assert!(tooltip_shows(
        &mut win,
        &proceed_button_id("cluster-b"),
        PROCEED_TOOLTIP
    ));
    assert!(tooltip_shows(
        &mut win,
        &cancel_button_id("cluster-b"),
        CANCEL_TOOLTIP
    ));
    for id in [
        proceed_button_id("cluster-a"),
        cancel_button_id("cluster-a"),
    ] {
        let id: &'static str = Box::leak(id.to_string().into_boxed_str());
        let drawn = win.vcx.update(|window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        });
        assert!(!drawn, "{id} only on a waiting row");
    }
}

/// A row's button selects its row, then answers its tunnel.
#[gpui_kit::test]
async fn the_buttons_answer_their_own_rows_tunnel(cx: &mut TestAppContext) {
    init(cx);
    rows(cx, &["cluster-a", "cluster-b"]);
    let mut corp = waiting(cx, "corp-vpn", "cluster-a");
    let mut lab = waiting(cx, "lab-vpn", "cluster-b");
    let mut win = open(cx);

    win.click(&cancel_button_id("cluster-b"));
    assert_eq!(win.selected().as_deref(), Some("cluster-b"));
    assert_eq!(lab.try_recv(), Ok(Decision::Cancel));
    assert_eq!(corp.try_recv(), Err(TryRecvError::Empty));

    win.click(&proceed_button_id("cluster-a"));
    assert_eq!(corp.try_recv(), Ok(Decision::Proceed));
}

/// The hint row shows Proceed and Cancel only while the selected row waits on
/// a tunnel.
#[test]
fn the_hints_show_proceed_and_cancel_only_for_a_waiting_row() {
    use crate::ui::typography::recorder::with_recorded_text;
    with_recorded_text(|cx, recorded| {
        init(cx);
        rows(cx, &["cluster-a", "cluster-b"]);
        let _lab = waiting(cx, "lab-vpn", "cluster-b");
        let mut win = open(cx);
        win.vcx.update(|window, cx| window.render_frame(cx));
        assert_eq!(win.selected().as_deref(), Some("cluster-a"));
        for label in ["Proceed", "Cancel tunnel"] {
            assert!(
                recorded.families_of(label).is_none(),
                "{label:?} while cluster-a waits on nothing"
            );
        }

        win.press("down");
        win.vcx.update(|window, cx| window.render_frame(cx));
        for label in ["Proceed", "Cancel tunnel"] {
            assert!(
                recorded.families_of(label).is_some(),
                "{label:?} while cluster-b waits"
            );
        }
    });
}
