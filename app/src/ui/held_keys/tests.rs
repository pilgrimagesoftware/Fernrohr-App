//! The port and port-forward choosers, and a chooser opened by another
//! dialog's answer. Choosers private to their modules are checked there.

use super::test_support::{drawn, held_keys_press_nothing, host_window, key_down, key_up, tap};
use crate::forward::managed::ForwardState;
use crate::k8s::cluster::port_forwards::{ForwardSummary, PortForwardRequest};
use crate::k8s::resource::port_forwarding::{PortChoice, ask_port, port_button_id};
use crate::ui::confirm_dialog::{Confirmation, Severity, deliver_first_frame, open};
use crate::ui::confirm_text::ConfirmText;
use crate::ui::forward_stop::{pick_button_id, stop_one_of};
use crate::ui::held_keys::OpenGuardedDialog as _;
use gpui_kit::{App, TestAppContext, Window};
use std::cell::RefCell;
use std::rc::Rc;

fn ports() -> Vec<PortChoice> {
    [8080, 9090]
        .map(|port| PortChoice {
            port,
            label: port.to_string(),
        })
        .into()
}

#[gpui_kit::test]
async fn the_port_chooser_ignores_a_held_key(cx: &mut TestAppContext) {
    let mut vcx = host_window(cx);
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let record = chosen.clone();
    held_keys_press_nothing(&mut vcx, &port_button_id(8080), move |window, cx| {
        let record = record.clone();
        ask_port(
            "Forward Which Port?",
            ports(),
            move |port, _, _| record.borrow_mut().push(port),
            window,
            cx,
        );
    });
    assert_eq!(*chosen.borrow(), [8080, 8080, 8080], "once per fresh press");
}

#[gpui_kit::test]
async fn the_port_forward_chooser_ignores_a_held_key(cx: &mut TestAppContext) {
    let mut vcx = host_window(cx);
    let forwards = [8080, 9090].map(|port| ForwardSummary {
        request: PortForwardRequest {
            context_name: "dev".into(),
            namespace: "team-a".into(),
            pod: "web-1".into(),
            remote_port: port,
        },
        local_addr: ([127, 0, 0, 1], port + 10_000).into(),
        target_port: port,
        state: ForwardState::Up,
    });
    held_keys_press_nothing(&mut vcx, &pick_button_id(0), move |window, cx| {
        stop_one_of("Pod", "web-1".into(), forwards.to_vec(), window, cx);
    });
}

fn confirm_then_ask_port(window: &mut Window, cx: &mut App) {
    open(
        Confirmation {
            title: "Continue?".into(),
            body: ConfirmText::from("Continue?"),
            confirm: "Continue".into(),
            id_prefix: "test-first",
            severity: Severity::Recoverable,
        },
        |window, cx| ask_port("Which?", ports(), |_, _, _| {}, window, cx),
        window,
        cx,
    );
}

/// The Enter that answers one dialog, kept down, doesn't answer the next.
#[gpui_kit::test]
async fn a_dialog_opened_from_another_ignores_its_enter(cx: &mut TestAppContext) {
    let mut vcx = host_window(cx);
    let port = port_button_id(8080);
    vcx.update(confirm_then_ask_port);
    deliver_first_frame(&mut vcx);

    key_down(&mut vcx, "enter", false);
    deliver_first_frame(&mut vcx);
    assert!(drawn(&mut vcx, &port), "the second dialog asks");
    key_down(&mut vcx, "enter", true);
    key_down(&mut vcx, "enter", true);
    key_up(&mut vcx, "enter");
    assert!(drawn(&mut vcx, &port), "still asking");

    tap(&mut vcx, "enter");
    assert!(!drawn(&mut vcx, &port), "a fresh Enter chooses");
}

/// A dialog with nothing else to focus opens on its own close button, which
/// gpui-kit draws and the fork guards.
#[gpui_kit::test]
async fn the_close_button_ignores_a_held_key(cx: &mut TestAppContext) {
    let mut vcx = host_window(cx);
    held_keys_press_nothing(&mut vcx, "close", |window, cx| {
        window.open_guarded_dialog(cx, |dialog, _, _| dialog.title("Keys"));
    });
}
