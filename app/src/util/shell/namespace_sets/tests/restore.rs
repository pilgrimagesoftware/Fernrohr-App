//! `namespace-set-reference` 2.3-2.4 through the automatic restore: the
//! window's own dock, saved, with its Pods panel's state edited to each case,
//! then restored into a second window on the same contexts.

use super::*;
use crate::config::namespaces::SetId;
use crate::util::shell::SavedDockLayouts;
use gpui_kit::component::dock::{PanelInfo, PanelState};

/// A namespace per number, `ns-01` to `ns-<n>`.
fn many(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("ns-{i:02}")).collect()
}

/// Finds the Pods leaf in `state` and hands its saved data to `edit`.
fn edit_pods(state: &mut PanelState, edit: &dyn Fn(&mut serde_json::Value)) -> bool {
    if state.panel_name == "Pods"
        && let PanelInfo::Panel(data) = &mut state.info
    {
        edit(data);
        return true;
    }
    state
        .children
        .iter_mut()
        .any(|child| edit_pods(child, edit))
}

/// What a test reads of a restored Pods panel: its own scope (namespaces,
/// set), the window's key for it, and its namespace button's label.
type Restored = (
    (Vec<String>, Option<SetId>),
    (Vec<String>, Option<SetId>),
    String,
);

/// Saves the harness window's dock with its Pods panel edited by `edit`,
/// restores it into a new window, and reads that window's Pods panel.
fn restored(
    cx: &mut TestAppContext,
    h: &mut Harness,
    edit: impl Fn(&mut serde_json::Value),
) -> Restored {
    let window = restore_window(cx, h, edit);
    pods_in(cx, window)
}

/// The second window, restored from the harness window's dock as `edit` left it.
fn restore_window(
    cx: &mut TestAppContext,
    h: &mut Harness,
    edit: impl Fn(&mut serde_json::Value),
) -> gpui_kit::WindowHandle<MainWindow> {
    let main = h.main.clone();
    let mut state = h.vcx.update(|_, cx| {
        let WindowMode::Workspace { dock_area, .. } = &main.read(cx).mode else {
            panic!("a workspace window");
        };
        dock_area.read(cx).dump(cx)
    });
    assert!(edit_pods(&mut state.center, &edit), "the dock has Pods");
    let contexts = vec!["demo".to_string(), "other".to_string()];
    cx.update(|cx| {
        let mut layouts = crate::config::dock_layouts::DockLayouts::default();
        layouts.insert(
            crate::util::context_lifecycle::dock_layout_key(&contexts),
            state,
        );
        cx.set_global(SavedDockLayouts(layouts));
    });
    let window = cx.add_window(|window, cx| MainWindow::test_workspace(contexts, window, cx));
    cx.run_until_parked();
    window
}

/// `window`'s Pods panel: its own scope, the window's key for it, its label.
fn pods_in(cx: &mut TestAppContext, window: gpui_kit::WindowHandle<MainWindow>) -> Restored {
    window
        .update(cx, |main, _window, cx| {
            use crate::ui::panel_title::ScopedPanel as _;
            let WindowMode::Workspace {
                open_panels,
                dock_area,
                ..
            } = &main.mode
            else {
                panic!("a restored workspace");
            };
            let open = open_panels
                .iter()
                .find(|open| open.key.target == NavTarget::pods())
                .expect("Pods restored and keyed");
            let Some(OpenedPanel::Pods(pods)) =
                crate::ui::nav::opened_panel_for(dock_area.read(cx), open.id, cx)
            else {
                panic!("the restored panel is Pods");
            };
            let scope = pods.read(cx).scope();
            let label = crate::ui::namespace_picker::scope_label(&scope.namespaces, scope.set, cx);
            (
                (scope.namespaces.clone(), scope.set),
                (open.key.namespaces.clone(), open.key.set),
                label,
            )
        })
        .unwrap()
}

/// 2.3, the acceptance case, and "The set grew while the panel was saved": a
/// list saved following a 16-namespace set restores on all 18 the set holds
/// now, still following it and naming it.
#[gpui_kit::test]
async fn a_list_saved_on_a_set_restores_on_the_set_as_it_now_stands(cx: &mut TestAppContext) {
    let sixteen = many(16);
    let names: Vec<&str> = sixteen.iter().map(String::as_str).collect();
    let mut h = harness_with(cx, vec![set("big", &names)], "");
    press(&mut h.vcx, "cmd-shift-n");
    press(&mut h.vcx, "1");
    assert_eq!(scope_of(&mut h, "demo", &NavTarget::pods()), sixteen);
    let big = id_of(&mut h, "big");

    // Saved as switched to `big`; then `big` gains two before the restore.
    let saved = |data: &mut serde_json::Value| {
        assert_eq!(data["namespace_set"], serde_json::json!(big.0), "saved");
    };
    for extra in ["ns-17", "ns-18"] {
        h.vcx
            .update(|_, cx| NamespaceSets::update(cx, |sets| sets.apply_to("big", extra, true)))
            .unwrap();
    }
    // The harness window follows too, so put its saved list back to 16 - as a
    // layout written before the edit would hold.
    let sixteen_saved = sixteen.clone();
    let (panel, key, label) = restored(cx, &mut h, move |data| {
        saved(data);
        data["namespaces"] = serde_json::json!(sixteen_saved);
    });
    assert_eq!(panel, (many(18), Some(big)));
    assert_eq!(key, panel, "the window keys it as it shows");
    assert_eq!(label, "big");
}

/// 2.4 and "A pre-change layout loads": state with no `namespace_set` restores
/// as a static list even though a set holds exactly its namespaces.
#[gpui_kit::test]
async fn a_pre_change_layout_restores_as_a_static_list(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    let (panel, key, label) = restored(cx, &mut h, |data| {
        data["namespaces"] = serde_json::json!(["team-a", "team-b"]);
        assert!(data.get("namespace_set").is_none());
    });
    assert_eq!(panel, (strings(&["team-a", "team-b"]), None));
    assert_eq!(key, panel);
    assert_eq!(label, "2 namespaces");
}

/// 2.4 and "A set removed while the application was closed": a saved set id
/// that no set has restores the saved namespaces, static.
#[gpui_kit::test]
async fn a_set_gone_while_closed_restores_the_saved_list(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    let (panel, key, label) = restored(cx, &mut h, |data| {
        data["namespaces"] = serde_json::json!(["team-a", "team-c"]);
        data["namespace_set"] = serde_json::json!(99);
    });
    assert_eq!(panel, (strings(&["team-a", "team-c"]), None));
    assert_eq!(key, panel);
    assert_eq!(label, "2 namespaces");
}

/// 3.3 and "Every switched panel follows": lists switched to one set in two
/// windows both drop a namespace removed from it.
#[gpui_kit::test]
async fn lists_in_two_windows_follow_one_edit(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    press(&mut h.vcx, "cmd-shift-n");
    press(&mut h.vcx, "1");
    let team = id_of(&mut h, "team-workloads");
    let second = restore_window(cx, &mut h, |_| {});
    assert_eq!(
        pods_in(cx, second).0,
        (strings(&["team-a", "team-b"]), Some(team))
    );

    h.vcx
        .update(|_, cx| {
            NamespaceSets::update(cx, |sets| sets.apply_to("team-workloads", "team-b", false))
        })
        .unwrap();
    cx.run_until_parked();
    h.vcx.run_until_parked();
    assert_eq!(scope_of(&mut h, "demo", &NavTarget::pods()), ["team-a"]);
    assert_eq!(pods_in(cx, second).0, (strings(&["team-a"]), Some(team)));
}
