//! #136: `s` and `shift-f` on a Running pod in a real window - the Pods panel
//! inside `MainWindow`'s dock, with the app's keymap, over a fake cluster -
//! and the hint row listing both while they apply, then reaching its
//! collapsed overflow control from the keyboard.

use super::actions::FAILURE_ID;
use super::hints::hint_selector;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::port_forwards::PortForwards;
use crate::k8s::cluster::session::ClusterRegistry;
use crate::k8s::resource::pods::test_window::{PODS, temp_path};
use crate::k8s::test_cluster::FakeCluster;
use crate::ui::nav::NavTarget;
use crate::util::shell::MainWindow;
use gpui_kit::component::Root;
use gpui_kit::component::WindowExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

const CONTEXT: &str = "real-window";

/// Running `shop/web-1`, one container, declaring `ports`.
fn running_pod(ports: &[u16]) -> Value {
    let ports: Vec<Value> = ports
        .iter()
        .map(|port| json!({ "containerPort": port }))
        .collect();
    json!({ "apiVersion": "v1", "kind": "Pod",
        "metadata": { "name": "web-1", "namespace": "shop", "uid": "u1" },
        "spec": { "containers": [{ "name": "app", "image": "nginx", "ports": ports }] },
        "status": { "phase": "Running", "containerStatuses": [{
            "name": "app", "image": "nginx", "imageID": "", "ready": true,
            "restartCount": 0, "state": { "running": {} } }] } })
}

struct Harness {
    main: Entity<MainWindow>,
    vcx: VisualTestContext,
}

impl Harness {
    fn press(&mut self, key: &str) {
        self.vcx.simulate_keystrokes(
            &crate::util::keystroke::parse(key)
                .expect("valid")
                .unparse(crate::util::keystroke::HOST_OS),
        );
        self.vcx.run_until_parked();
    }

    fn drawn(&mut self, selector: String) -> bool {
        self.vcx.update(|window, cx| window.render_frame(cx));
        self.vcx.debug_bounds(selector.leak()).is_some()
    }

    fn forwards(&mut self) -> usize {
        self.vcx
            .update(|_, cx| PortForwards::entity(cx).read(cx).list().len())
    }

    fn open_targets(&mut self) -> Vec<NavTarget> {
        let main = self.main.clone();
        self.vcx.update(|_, cx| main.read(cx).test_open_targets())
    }
}

/// A window on the fake cluster holding `pod`, its Pods panel shown and
/// focused and the pod listed - not yet selected.
fn harness(cx: &mut TestAppContext, pod: Value) -> Harness {
    cx.executor().allow_parking();
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        crate::util::shell::init(cx, temp_path(), &temp_path());
    });
    let (cluster, client) = FakeCluster::start(cx);
    cluster.apply(PODS.0, PODS.1, pod);
    cx.update(|cx| {
        ClusterRegistry::insert_test_session(cx, CONTEXT, ConnectionState::Connected(client))
    });
    let mut built = None;
    let window = cx.add_window(|window, cx| {
        let main = cx.new(|cx| MainWindow::test_workspace(vec![CONTEXT.into()], window, cx));
        built = Some(main.clone());
        Root::new(main, window, cx)
    });
    let main = built.expect("the window built its view");
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    vcx.update(|window, cx| {
        window.activate_window();
        main.update(cx, |main, cx| main.test_focus(window, cx));
    });
    let mut h = Harness { main, vcx };
    h.press("cmd-1");
    for _ in 0..400 {
        h.vcx.run_until_parked();
        if h.row_drawn() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h
}

impl Harness {
    fn row_drawn(&mut self) -> bool {
        self.vcx.update(|window, cx| {
            window.render_frame(cx);
            window
                .try_find(gpui_kit::ElementId::NamedInteger("row".into(), 0))
                .is_some()
        })
    }
}

#[gpui_kit::test]
async fn shift_f_on_a_running_pod_forwards_its_port(cx: &mut TestAppContext) {
    let mut h = harness(cx, running_pod(&[18_084]));
    assert!(h.row_drawn(), "the pod is listed");
    assert!(
        !h.drawn(hint_selector("Port forward")),
        "nothing selected yet"
    );
    h.press("down");
    assert!(h.drawn(hint_selector("Port forward")), "the hint shows");
    assert!(
        h.drawn(hint_selector("Shell")),
        "a running container: Shell too"
    );
    assert!(
        !h.vcx
            .update(|window, _| crate::util::test_ui::drew_an_unbound_key(window)),
        "every hint finds its key"
    );
    h.press("shift-f");
    assert_eq!(h.forwards(), 1, "shift-f started the forward");
}

/// A running pod that declares no port says why it can't forward - in a
/// notification, not inside the panel (`port-forward-indicators` 2.2).
#[gpui_kit::test]
async fn shift_f_on_a_running_pod_without_ports_says_why(cx: &mut TestAppContext) {
    let mut h = harness(cx, running_pod(&[]));
    h.press("down");
    assert!(h.drawn(hint_selector("Port forward")));
    h.press("shift-f");
    assert_eq!(h.forwards(), 0);
    assert!(!h.vcx.update(|window, cx| window.has_active_dialog(cx)));
    let notified = h.vcx.update(|_, cx| {
        cx.try_global::<crate::k8s::resource::port_forwarding::NotifiedFailures>()
            .map(|failures| failures.0.clone())
            .unwrap_or_default()
    });
    assert!(
        notified
            .iter()
            .any(|(_, reason)| reason.contains("declares no container ports")),
        "it says it has no ports: {notified:?}"
    );
    assert!(!h.drawn(FAILURE_ID.to_string()), "and nothing in the panel");
}

#[gpui_kit::test]
async fn s_on_a_running_pod_opens_a_shell(cx: &mut TestAppContext) {
    let mut h = harness(cx, running_pod(&[]));
    h.press("down");
    h.press("s");
    assert!(
        h.open_targets()
            .iter()
            .any(|target| matches!(target, NavTarget::Exec(exec) if exec.pod == "web-1")),
        "a shell panel opened: {:?}",
        h.open_targets()
    );
}

/// `key-hint-rows`: in a window too narrow for the Pods panel's hints, Tab
/// reaches the overflow control, and Enter or Space on it - a real key press
/// and release, which is when a button acts - opens the Key Hints overlay.
#[gpui_kit::test]
async fn tab_then_enter_or_space_on_the_overflow_control_opens_key_hints(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let mut h = harness(cx, running_pod(&[18_084]));
        h.press("down");
        h.vcx
            .simulate_resize(gpui_kit::size(gpui_kit::px(360.), gpui_kit::px(700.)));
        for _ in 0..3 {
            h.vcx.update(|window, cx| window.render_frame(cx));
            h.vcx.run_until_parked();
        }
        assert!(
            h.drawn(crate::ui::key_hint_row::row_selector("pods-hints", true)),
            "the row collapsed"
        );
        h.press("tab");
        assert!(!h.vcx.update(|window, cx| window.has_active_dialog(cx)));
        let keystroke = crate::util::keystroke::parse(key).expect("valid");
        h.vcx.simulate_event(gpui_kit::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        h.vcx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
        h.vcx.run_until_parked();
        assert!(
            h.vcx.update(|window, cx| window.has_active_dialog(cx)),
            "{key} on the control opens Key Hints"
        );
        assert_eq!(h.open_targets().len(), 1, "and opened no panel");
    }
}
