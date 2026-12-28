//! The spec's "Uninstall from the list": select `web`, Uninstall by its key,
//! confirm with the deliberate shortcut - and how many objects the
//! confirmation counts.

use super::fixture::{CONTEXT, FakeHelm, expected, normalized, start, wait_until};
use crate::k8s::resource::helm::list::HelmReleasesPanel;
use crate::k8s::test_cluster::FakeCluster;
use crate::ui::confirm_dialog::deliver_first_frame;
use crate::ui::nav::NavTarget;
use crate::ui::panel_title::PanelScope;
use gpui_kit::component::Root;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

/// The list, focused, with `web` listed.
fn open(
    cx: &mut TestAppContext,
    label: &str,
    helm_then: &str,
) -> (
    FakeCluster,
    FakeHelm,
    Entity<HelmReleasesPanel>,
    VisualTestContext,
) {
    let (cluster, helm) = start(cx, label, helm_then);
    let scope = PanelScope::new(NavTarget::HelmReleases, CONTEXT.into());
    let mut built = None;
    let window = cx.add_window(|window, cx| {
        let panel = cx.new(|cx| HelmReleasesPanel::new(scope, cx));
        built = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = built.expect("the window built its panel");
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let focus = panel.clone();
    vcx.update(|window, cx| focus.read(cx).focus_handle(cx).focus(window, cx));
    let listed = panel.clone();
    wait_until(&mut vcx, "listed web", |vcx| {
        vcx.update(|window, cx| {
            let _ = window.draw(cx);
            !listed.read(cx).displayed(cx).is_empty()
        })
    });
    (cluster, helm, panel, vcx)
}

/// Without `helm`, Uninstall's key says why it can't, for as long as that
/// holds, and leaves the message of an uninstall that failed.
#[gpui_kit::test]
async fn without_helm_uninstall_says_why(cx: &mut TestAppContext) {
    use crate::helm_cli::{HelmStatus, set_status, status};
    use crate::k8s::resource::helm::actions::ActionHost as _;
    use gpui_kit::test::TestWindowExt as _;
    const REASON: &str = "helm-releases-action-unavailable";
    const FAILURE: &str = "helm-releases-action-refusal";
    let (_cluster, helm, panel, mut vcx) = open(cx, "s585-list", "exit 1");
    let shows = |vcx: &mut VisualTestContext, selector: &'static str| {
        vcx.run_until_parked();
        vcx.update(|window, cx| window.render_frame(cx));
        vcx.debug_bounds(selector).is_some()
    };
    vcx.simulate_keystrokes("down ctrl-d");
    wait_until(&mut vcx, "asked", |vcx| {
        vcx.update(|window, cx| window.has_active_dialog(cx))
    });
    deliver_first_frame(&mut vcx);
    vcx.simulate_keystrokes("secondary-backspace");
    let failed = panel.clone();
    wait_until(&mut vcx, "failed", |vcx| {
        vcx.update(|_, cx| failed.update(cx, |panel, _| panel.action_state().refusal.is_some()))
    });
    assert!(helm.seen.exists());
    assert!(shows(&mut vcx, FAILURE) && !shows(&mut vcx, REASON));

    let ready = vcx.update(|_, cx| {
        let ready = status(cx);
        set_status(HelmStatus::Unusable("helm isn't there.".into()), cx);
        ready
    });
    vcx.simulate_keystrokes("ctrl-d");
    assert!(shows(&mut vcx, REASON) && shows(&mut vcx, FAILURE));
    let message = vcx.update(|_, cx| {
        panel.update(cx, |panel, _| {
            let refusal = panel.action_state().refusal.clone();
            refusal.map(|refusal| refusal.failure.message)
        })
    });
    assert_eq!(message.as_deref(), Some("helm exited with status 1"));

    vcx.update(|_, cx| set_status(ready, cx));
    vcx.update(|_, cx| panel.update(cx, |_, cx| cx.notify()));
    assert!(!shows(&mut vcx, REASON), "helm is back");
    assert!(shows(&mut vcx, FAILURE), "until it's dismissed");
}

#[gpui_kit::test]
async fn uninstall_from_the_list_by_keys(cx: &mut TestAppContext) {
    let (_cluster, helm, panel, mut vcx) = open(cx, "s8-uninstall-list", "exit 0");

    // #406: until a release is selected, the palette is told why Uninstall
    // can't run; once one is, it can.
    let uninstall = crate::k8s::resource::helm::actions::UninstallRelease;
    assert_eq!(
        vcx.update(|window, cx| crate::command::unavailable::reason(&uninstall, window, cx)),
        Some("No release is selected.".into())
    );
    vcx.simulate_keystrokes("down");
    vcx.run_until_parked();
    assert_eq!(
        vcx.update(|window, cx| crate::command::unavailable::reason(&uninstall, window, cx)),
        None
    );
    let selected = panel.clone();
    assert_eq!(
        vcx.update(|_, cx| selected.read(cx).selected_release(cx)),
        Some("web".into())
    );
    vcx.simulate_keystrokes("ctrl-d");
    wait_until(&mut vcx, "asked", |vcx| {
        vcx.update(|window, cx| window.has_active_dialog(cx))
    });
    deliver_first_frame(&mut vcx);
    vcx.simulate_keystrokes("secondary-backspace");
    let seen = helm.seen.clone();
    wait_until(&mut vcx, "ran helm", |_| seen.exists());
    assert_eq!(
        normalized(helm.args().expect("helm ran")),
        expected("uninstall", &["web"])
    );
}

/// The confirmation's count: the deployed revision's manifest, two objects.
#[gpui_kit::test]
async fn the_deployed_manifests_objects_are_counted(cx: &mut TestAppContext) {
    use crate::k8s::cluster::connection::ConnectionState;
    use crate::k8s::cluster::session::ClusterRegistry;
    let (_cluster, _helm) = start(cx, "s8-count", "exit 0");
    let client = cx.update(|cx| {
        let connection = ClusterRegistry::existing_connection(cx, CONTEXT).unwrap();
        match &connection.read(cx).state {
            ConnectionState::Connected(client) => client.clone(),
            _ => unreachable!("the fixture connects"),
        }
    });
    let counted = cx.update(|cx| {
        super::super::manifest::fetch_count(
            client,
            crate::k8s::resource::helm::table::ReleaseKey {
                namespace: "shop".into(),
                name: "web".into(),
            },
            "sh.helm.release.v1.web.v3".into(),
            cx,
        )
    });
    assert_eq!(counted.await, Some(2));
}
