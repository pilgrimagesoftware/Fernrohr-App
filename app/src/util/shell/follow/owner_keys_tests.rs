//! #535 through a real window: a ReplicaSets list whose rows a Deployment owns,
//! driven with the app's own keymap - Down selects a row, `g` opens the "Go
//! to…" picker over its owners, Enter follows the owner into its detail panel
//! through the window's open path. `g` typed into the list's filter types.

use crate::k8s::cluster::discovery::DiscoveredKind;
use crate::k8s::cluster::discovery_registry::DiscoveryRegistry;
use crate::k8s::resource::object_list::{ObjectListPanel, ObjectsTable};
use crate::ui::nav::{NavTarget, ObjectTarget, OpenedPanel};
use crate::ui::panel_title::PanelScope;
use crate::util::shell::panels::{OpenPanel, PanelKey};
use crate::util::shell::test_support::{press, workspace_in_root};
use crate::util::shell::{MainWindow, WindowMode};
use gpui_kit::component::dock::{DockPlacement, PanelId, panel_handle};
use gpui_kit::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};
use kube::api::DynamicObject;
use kube::core::GroupVersionKind;
use kube_runtime::watcher;

fn kind(group: &str, kind: &str, plural: &str) -> DiscoveredKind {
    DiscoveredKind {
        gvk: GroupVersionKind::gvk(group, "v1", kind),
        plural: plural.into(),
        namespaced: true,
        verbs: Default::default(),
    }
}

fn replica_sets() -> DiscoveredKind {
    kind("apps", "ReplicaSet", "replicasets")
}

fn deployments() -> DiscoveredKind {
    kind("apps", "Deployment", "deployments")
}

/// A ReplicaSet `name` in `default`, owned by the Deployment `owner`.
fn replica_set(name: &str, owner: &str) -> DynamicObject {
    serde_json::from_value(serde_json::json!({
        "apiVersion": "apps/v1", "kind": "ReplicaSet",
        "metadata": {
            "name": name, "namespace": "default", "uid": format!("uid-{name}"),
            "ownerReferences": [{
                "apiVersion": "apps/v1", "kind": "Deployment", "name": owner,
                "uid": format!("uid-{owner}"), "controller": true,
            }],
        },
    }))
    .unwrap()
}

struct Harness {
    main: Entity<MainWindow>,
    vcx: VisualTestContext,
    list: Entity<ObjectListPanel>,
}

/// A workspace in a `Root` - the picker is a dialog - with a ReplicaSets list
/// over `web-7d9f` (owned by the Deployment `web`), docked and focused -
/// nothing selected. Discovery knows Deployments, so the owner has a panel to
/// open.
fn harness(cx: &mut TestAppContext) -> Harness {
    let (main, mut vcx) = workspace_in_root(cx);
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        DiscoveryRegistry::insert_test(cx, "kind-dev", vec![replica_sets(), deployments()])
    });
    let client = {
        let handle = vcx.update(|_, cx| crate::runtime::handle(cx));
        let _guard = handle.enter();
        kube::Client::try_from(kube::Config::new("http://127.0.0.1:0".parse().unwrap())).unwrap()
    };
    let list = vcx.update(|window, cx| {
        main.update(cx, |main_window, cx| {
            let objects = cx.new(|_| {
                let mut table = ObjectsTable::default();
                table.apply(watcher::Event::Init);
                table.apply(watcher::Event::InitApply(replica_set("web-7d9f", "web")));
                table.apply(watcher::Event::InitDone);
                table
            });
            let scope = PanelScope::new(NavTarget::Kind(replica_sets()), "kind-dev".into());
            let list = cx.new(|cx| {
                ObjectListPanel::with_table(replica_sets(), scope.clone(), objects, client, cx)
            });
            let WindowMode::Workspace {
                dock_area,
                open_panels,
                ..
            } = &mut main_window.mode
            else {
                panic!("a connected window is in workspace mode")
            };
            dock_area.update(cx, |area, cx| {
                area.add_panel_view(
                    panel_handle(list.clone()),
                    DockPlacement::Center,
                    None,
                    window,
                    cx,
                )
            });
            open_panels.push(OpenPanel {
                key: PanelKey::from(&scope),
                id: PanelId::from(list.entity_id()),
                panel: Some(OpenedPanel::ObjectList(list.clone())),
                group: None,
                _focus_watch: None,
            });
            list.read(cx).focus_handle(cx).focus(window, cx);
            list
        })
    });
    vcx.run_until_parked();
    Harness { main, vcx, list }
}

/// Whether the Deployment `web`'s detail panel is open.
fn owner_open(h: &mut Harness) -> bool {
    let owner = NavTarget::Object(ObjectTarget {
        kind: deployments(),
        namespace: Some("default".into()),
        name: "web".into(),
    });
    h.vcx.update(|_, cx| {
        let WindowMode::Workspace { open_panels, .. } = &h.main.read(cx).mode else {
            return false;
        };
        open_panels.iter().any(|open| open.key.target == owner)
    })
}

#[gpui_kit::test]
async fn g_on_a_row_goes_to_its_owner(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    press(&mut h.vcx, "down");
    press(&mut h.vcx, "g");
    assert!(!owner_open(&mut h), "`g` opens the picker, not the owner");
    press(&mut h.vcx, "enter");
    assert!(owner_open(&mut h), "Enter in the picker opens the owner");
}

#[gpui_kit::test]
async fn g_typed_into_the_filter_types(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    press(&mut h.vcx, "down");
    press(&mut h.vcx, "/");
    press(&mut h.vcx, "g");
    press(&mut h.vcx, "enter");
    assert!(!owner_open(&mut h), "`g` in the filter isn't Go to");
    let query = h.vcx.update(|_, cx| h.list.read(cx).test_filter_query(cx));
    assert_eq!(query, "g");
}

/// Both lists' Go to Owner is a palette command on `g`, scoped to the list
/// outside its text fields, and out of the menu bar like the rest of the
/// lists' commands.
#[test]
fn go_to_owner_is_a_list_scoped_command_in_both_lists() {
    use crate::command::CommandRegistry;
    let mut registry = CommandRegistry::new();
    crate::util::shell::register_commands(&mut registry);
    for (id, context) in [
        (
            "object_list.go_to_owner",
            crate::k8s::resource::object_list::LIST_KEY_CONTEXT,
        ),
        (
            "pods.go_to_owner",
            crate::k8s::resource::pods::LIST_KEY_CONTEXT,
        ),
    ] {
        let command = registry
            .get(id)
            .unwrap_or_else(|| panic!("{id} registered"));
        assert_eq!(command.default_binding, "g");
        assert_eq!(command.context, Some(context));
        assert_eq!(command.menu, None);
    }
}
