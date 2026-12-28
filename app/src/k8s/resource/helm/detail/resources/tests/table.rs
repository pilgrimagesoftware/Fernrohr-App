//! The Resources table (#567) over a fake cluster: what it marks, and its
//! sort, filter and selection by keys and by clicks, Enter always opening the
//! highlighted object.

use super::kinds;
use crate::command::CommandRegistry;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::discovery_registry::DiscoveryRegistry;
use crate::k8s::cluster::session::ClusterRegistry;
use crate::k8s::object_ref::ObjectRef;
use crate::k8s::resource::delete_flow::refusal::Refusal;
use crate::k8s::resource::helm::ReleaseKey;
use crate::k8s::resource::helm::detail::resources::view::UNREADABLE_NOTE;
use crate::k8s::resource::helm::detail::resources::{Presence, ResourceColumn};
use crate::k8s::resource::helm::detail::{HelmReleasePanel, ReleaseTab};
use crate::k8s::resource::resource_actions::ActionFailure;
use crate::k8s::test_cluster::FakeCluster;
use crate::keymap::{self, KeymapConfig};
use crate::ui::link::FollowReference;
use crate::ui::nav::NavTarget;
use crate::ui::panel_title::PanelScope;
use base64::Engine as _;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    App, AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext,
};
use serde_json::json;
use std::cell::RefCell;
use std::io::Write as _;
use std::rc::Rc;
use std::time::{Duration, Instant};

const CONTEXT: &str = "kind-dev";

/// A Service (named twice) and Deployment that exist, a ConfigMap and a
/// cluster-scoped ClusterRole that don't, and a document that isn't YAML.
const MANIFEST: &str = "---\napiVersion: v1\nkind: Service\nmetadata:\n  name: web\n---\n\
apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web-app\n---\napiVersion: v1\n\
kind: ConfigMap\nmetadata:\n  name: a-config\n---\n\
apiVersion: rbac.authorization.k8s.io/v1\nkind: ClusterRole\nmetadata:\n  name: web-reader\n---\n\
apiVersion: v1\nkind: Service\nmetadata:\n  name: web\n---\n: not yaml: [\n";

fn put_revision(cluster: &FakeCluster, version: u32, status: &str, manifest: &str) {
    let release = json!({
        "name": "web", "namespace": "shop", "version": version,
        "info": { "status": status },
        "chart": { "metadata": { "name": "web", "version": "1.0.0" } },
        "manifest": manifest,
    });
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(release.to_string().as_bytes()).unwrap();
    let helm = base64::engine::general_purpose::STANDARD.encode(gz.finish().unwrap());
    let secret = json!({
        "apiVersion": "v1", "kind": "Secret", "type": "helm.sh/release.v1",
        "metadata": {
            "name": format!("sh.helm.release.v1.web.v{version}"), "namespace": "shop",
            "labels": {
                "owner": "helm", "name": "web",
                "version": version.to_string(), "status": status,
            },
        },
        "data": { "release": base64::engine::general_purpose::STANDARD.encode(helm) },
    });
    cluster.apply("/api/v1", "secrets", secret);
}

struct Harness {
    cluster: FakeCluster,
    panel: Entity<HelmReleasePanel>,
    followed: Rc<RefCell<Vec<ObjectRef>>>,
    vcx: VisualTestContext,
}

/// `web`'s Resources tab, opened by its key, every object checked.
fn open(cx: &mut TestAppContext) -> Harness {
    cx.executor().allow_parking();
    let followed: Rc<RefCell<Vec<ObjectRef>>> = Rc::default();
    let sink = followed.clone();
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        let mut registry = CommandRegistry::new();
        crate::k8s::resource::helm::detail::register_commands(&mut registry);
        crate::ui::list_sort::register_commands(&mut registry);
        let bindings = keymap::bindings(&registry, &KeymapConfig::default(), cx);
        cx.bind_keys(bindings);
        let tab = crate::ui::panel::focus::tab_bindings(cx);
        cx.bind_keys(tab);
        cx.on_action(move |action: &FollowReference, _cx| {
            sink.borrow_mut().push(action.target.clone())
        });
        DiscoveryRegistry::insert_test(cx, CONTEXT, kinds());
    });
    let (cluster, client) = FakeCluster::start(cx);
    put_revision(&cluster, 1, "deployed", MANIFEST);
    cluster.apply(
        "/api/v1",
        "services",
        json!({ "apiVersion": "v1", "kind": "Service", "metadata": { "name": "web", "namespace": "shop" } }),
    );
    cluster.apply(
        "/apis/apps/v1",
        "deployments",
        json!({ "apiVersion": "apps/v1", "kind": "Deployment", "metadata": { "name": "web-app", "namespace": "shop" } }),
    );
    cx.update(|cx| {
        ClusterRegistry::insert_test_session(cx, CONTEXT, ConnectionState::Connected(client));
    });
    let key = ReleaseKey {
        namespace: "shop".into(),
        name: "web".into(),
    };
    let scope = PanelScope::new(NavTarget::HelmRelease(key.clone()), CONTEXT.into());
    let mut built = None;
    let window = cx.add_window(|window, cx| {
        let panel = cx.new(|cx| HelmReleasePanel::new(key, scope, cx));
        built = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = built.expect("the window built its panel");
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let focus = panel.clone();
    vcx.update(|window, cx| focus.read(cx).focus_handle(cx).focus(window, cx));
    let mut h = Harness {
        cluster,
        panel,
        followed,
        vcx,
    };
    h.press("6");
    h.wait_for("listed the objects", |panel, _| {
        panel.resource_rows().len() == 4
    });
    h
}

impl Harness {
    fn draw(&mut self) {
        self.vcx.run_until_parked();
        self.vcx.update(|window, cx| window.render_frame(cx));
        self.vcx.run_until_parked();
    }

    fn press(&mut self, keys: &str) {
        self.vcx.simulate_keystrokes(keys);
        self.draw();
    }

    fn read<R>(&mut self, read: impl Fn(&HelmReleasePanel, &App) -> R) -> R {
        let panel = self.panel.clone();
        self.vcx.update(|_, cx| read(panel.read(cx), cx))
    }

    /// Generous: a whole `cargo test` runs many fake clusters at once.
    fn wait_for(&mut self, what: &str, done: impl Fn(&HelmReleasePanel, &App) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !self.read(&done) {
            assert!(Instant::now() < deadline, "never {what}");
            self.vcx.run_until_parked();
            std::thread::sleep(Duration::from_millis(5));
        }
        self.draw();
    }

    fn displayed(&mut self) -> Vec<String> {
        self.read(|panel, cx| {
            let rows = panel.resources_tab.displayed(cx);
            rows.into_iter().map(|row| row.kind).collect()
        })
    }

    /// The highlighted object's kind, having checked it's what Enter opens.
    fn highlighted(&mut self) -> Option<String> {
        let (highlighted, opens) = self.read(|panel, cx| {
            (
                panel.resources_tab.highlighted(cx),
                panel.shown_row::<ResourceColumn>(cx),
            )
        });
        assert_eq!(highlighted, opens, "the highlight is what Enter opens");
        highlighted.map(|object| object.kind)
    }

    /// Presses Enter and returns the kind it opened, if it opened anything.
    fn enter(&mut self) -> Option<String> {
        self.followed.borrow_mut().clear();
        self.press("enter");
        let followed = self.followed.borrow();
        assert!(followed.len() <= 1, "opened once: {followed:?}");
        followed.first().map(|object| object.kind.clone())
    }

    fn refusal(&mut self) -> Option<String> {
        self.read(|panel, _| panel.refused_why().map(str::to_string))
    }

    /// Whether the panel shows why Enter opened nothing.
    fn shows_a_refusal(&mut self) -> bool {
        self.vcx.debug_bounds("helm-release-refused").is_some()
    }

    fn click(&mut self, selector: &'static str) {
        let at = self.vcx.debug_bounds(selector).expect("drawn").center();
        self.vcx.simulate_click(at, Modifiers::none());
        self.draw();
    }
}

/// Each object once, by kind, under a header, with whether it exists; and the
/// broken document noted, so the list doesn't pass for complete.
#[gpui_kit::test]
async fn it_lists_and_marks_the_objects(cx: &mut TestAppContext) {
    let mut h = open(cx);
    assert_eq!(
        h.displayed(),
        ["ClusterRole", "ConfigMap", "Deployment", "Service"]
    );
    assert!(h.vcx.debug_bounds("table-header-3").is_some(), "a header");
    let presence = |h: &mut Harness, kind: &'static str| {
        h.read(|panel, _| {
            let mut rows = panel.resource_rows().iter();
            let row = rows.find(|row| row.target.kind == kind).expect("listed");
            (row.target.namespace.clone(), row.presence)
        })
    };
    let shop = || Some("shop".to_string());
    assert_eq!(presence(&mut h, "Service"), (shop(), Presence::Present));
    assert_eq!(presence(&mut h, "Deployment"), (shop(), Presence::Present));
    assert_eq!(presence(&mut h, "ConfigMap"), (shop(), Presence::Missing));
    assert_eq!(presence(&mut h, "ClusterRole").0, None, "cluster-scoped");
    assert!(h.vcx.debug_bounds(UNREADABLE_NOTE).is_some());

    h.press("/");
    h.press("m i s s i n g");
    assert_eq!(
        h.displayed(),
        ["ClusterRole", "ConfigMap"],
        "the missing ones say so"
    );
}

/// Enter opens what the arrows highlight, a missing object included - to its
/// not-found panel - and with nothing highlighted opens nothing and says so.
#[gpui_kit::test]
async fn enter_opens_the_highlighted_object(cx: &mut TestAppContext) {
    let mut h = open(cx);
    assert_eq!(h.highlighted(), None);
    assert_eq!(h.enter(), None);
    assert!(h.refusal().is_some());
    h.press("down down");
    assert_eq!(h.highlighted().as_deref(), Some("ConfigMap"));
    assert_eq!(h.enter().as_deref(), Some("ConfigMap"), "a missing one");
    assert_eq!(h.refusal(), None, "the refusal no longer holds");
    h.press("down");
    assert_eq!(h.enter().as_deref(), Some("Deployment"));
}

/// #567's acceptance: sorted and filtered by keyboard, Enter opens the
/// highlighted object.
#[gpui_kit::test]
async fn enter_opens_the_highlighted_object_sorted_and_filtered(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.press("down");
    h.press("shift-.");
    assert_eq!(
        h.displayed(),
        ["ConfigMap", "Service", "Deployment", "ClusterRole"],
        "by name"
    );
    assert_eq!(h.highlighted().as_deref(), Some("ClusterRole"));
    h.press("o");
    assert_eq!(
        h.displayed(),
        ["ClusterRole", "Deployment", "Service", "ConfigMap"]
    );
    h.press("/");
    h.press("s h o p");
    assert_eq!(h.displayed(), ["Deployment", "Service", "ConfigMap"]);
    h.press("tab");
    h.press("down down");
    assert_eq!(h.highlighted().as_deref(), Some("Service"));
    assert_eq!(h.enter().as_deref(), Some("Service"));
}

/// A selection the filter hides isn't opened, and the panel says why; clearing
/// the filter brings it back.
#[gpui_kit::test]
async fn a_hidden_selection_is_not_opened(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.press("down");
    h.press("/");
    h.press("c o n f i g");
    assert_eq!(h.highlighted(), None);
    h.press("tab");
    assert_eq!(h.enter(), None);
    assert!(h.refusal().is_some_and(|why| why.contains("hidden")));
    h.press("/");
    h.press("escape");
    assert_eq!(h.highlighted().as_deref(), Some("ClusterRole"));
    assert_eq!(h.enter().as_deref(), Some("ClusterRole"));
}

/// The search box takes the panel's own keys as text.
#[gpui_kit::test]
async fn the_search_takes_the_panels_keys_as_text(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.press("/");
    h.press("1 o =");
    assert_eq!(h.read(|panel, _| panel.tab), ReleaseTab::Resources);
    assert!(h.displayed().is_empty());
}

/// An upgrade re-reads the objects under the user: the table and the focus in
/// its search box stay, and so does the selected object, wherever it moves.
#[gpui_kit::test]
async fn an_upgrade_keeps_the_selection_and_the_search(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.press("down down down");
    assert_eq!(h.highlighted().as_deref(), Some("Deployment"));
    h.press("/");
    let manifest = "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web-app\n---\n\
                    apiVersion: v1\nkind: Service\nmetadata:\n  name: web\n";
    put_revision(&h.cluster, 2, "deployed", manifest);
    put_revision(&h.cluster, 1, "superseded", MANIFEST);
    h.wait_for("listed the upgrade", |panel, _| {
        panel.resource_rows().len() == 2
    });
    assert_eq!(h.displayed(), ["Deployment", "Service"]);
    assert_eq!(h.highlighted().as_deref(), Some("Deployment"));
    h.press("5");
    assert_eq!(
        h.read(|panel, _| panel.tab),
        ReleaseTab::Resources,
        "still typing in the search box"
    );
}

/// An upgrade that drops the selected object selects no other in its place.
#[gpui_kit::test]
async fn a_dropped_object_is_no_longer_selected(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.press("down");
    let manifest = "apiVersion: v1\nkind: Service\nmetadata:\n  name: web\n";
    put_revision(&h.cluster, 2, "deployed", manifest);
    put_revision(&h.cluster, 1, "superseded", MANIFEST);
    h.wait_for("listed the upgrade", |panel, _| {
        panel.resource_rows().len() == 1
    });
    assert_eq!(h.highlighted(), None);
    assert_eq!(h.enter(), None);
}

/// Leaving the tab takes its focused table off the screen: the panel's keys
/// must still work.
#[gpui_kit::test]
async fn the_panels_keys_work_after_leaving_the_tab(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.press("down");
    h.press("2");
    assert_eq!(h.read(|panel, _| panel.tab), ReleaseTab::History);
    h.press("5");
    assert_eq!(h.read(|panel, _| panel.tab), ReleaseTab::Notes);
}

/// Escape in the table leaves its target highlighted, as what Enter opens.
#[gpui_kit::test]
async fn escape_keeps_the_highlight_on_enters_target(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.press("down");
    h.press("escape");
    assert_eq!(h.highlighted().as_deref(), Some("ClusterRole"));
}

/// By mouse: a click on a row selects it, on a name opens it, and on a
/// header's sort icon sorts; `=` fits the columns.
#[gpui_kit::test]
async fn clicks_select_open_and_sort(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.click("helm-resource-Deployment-web-app-kind");
    assert_eq!(h.highlighted().as_deref(), Some("Deployment"));
    assert!(h.followed.borrow().is_empty(), "only selected");

    let name = h
        .vcx
        .debug_bounds("helm-resource-Service-web-name")
        .expect("drawn");
    let link = gpui_kit::point(name.left() + gpui_kit::px(24.), name.center().y);
    h.vcx.simulate_click(link, Modifiers::none());
    h.draw();
    assert_eq!(
        h.followed.borrow().as_slice(),
        [ObjectRef::namespaced("", "Service", "shop", "web")]
    );

    let header = h.vcx.debug_bounds("table-header-1").expect("drawn");
    // The sort icon sits just right of the label.
    let icon = gpui_kit::point(header.right() + gpui_kit::px(8.), header.center().y);
    h.vcx.simulate_click(icon, Modifiers::none());
    h.draw();
    assert_eq!(h.displayed()[0], "ConfigMap", "by name");

    let width = |h: &mut Harness| h.vcx.debug_bounds("table-header-1").unwrap().size.width;
    let fitted = width(&mut h);
    let panel = h.panel.clone();
    panel.update(&mut h.vcx, |panel, cx| {
        panel.resources_tab.set_widths(gpui_kit::px(300.), cx);
        cx.notify();
    });
    h.draw();
    assert_ne!(width(&mut h), fitted);
    h.press("=");
    assert_eq!(width(&mut h), fitted);
}

/// Why Enter opened nothing goes away once an object is selected.
#[gpui_kit::test]
async fn selecting_an_object_clears_why_enter_opened_nothing(cx: &mut TestAppContext) {
    let mut h = open(cx);
    assert_eq!(h.enter(), None);
    assert!(h.shows_a_refusal());
    h.press("down");
    assert!(!h.shows_a_refusal(), "one is selected now");
}

/// A rollback or uninstall that failed stays on the panel when Enter then
/// opens nothing.
#[gpui_kit::test]
async fn enter_never_hides_a_failed_action(cx: &mut TestAppContext) {
    let mut h = open(cx);
    let panel = h.panel.clone();
    panel.update(&mut h.vcx, |panel, _| {
        panel.actions.refusal = Some(Refusal {
            action: "Roll back web".into(),
            failure: ActionFailure {
                message: "helm exited with status 1".into(),
                detail: String::new(),
            },
        });
    });
    let failed = |h: &mut Harness| {
        h.read(|panel, _| {
            let refusal = panel.actions.refusal.as_ref();
            refusal.map(|refusal| refusal.action.clone())
        })
    };
    assert_eq!(h.enter(), None);
    assert_eq!(failed(&mut h).as_deref(), Some("Roll back web"));
    h.press("down");
    assert!(h.enter().is_some());
    assert_eq!(failed(&mut h).as_deref(), Some("Roll back web"));
}

/// An object of a kind Fernrohr didn't find in the cluster has no panel: Enter and the
/// palette say so.
#[gpui_kit::test]
async fn an_unserved_kind_says_why_it_cant_be_opened(cx: &mut TestAppContext) {
    let mut h = open(cx);
    let manifest = "apiVersion: example.com/v1\nkind: Widget\nmetadata:\n  name: gear\n";
    put_revision(&h.cluster, 2, "deployed", manifest);
    put_revision(&h.cluster, 1, "superseded", MANIFEST);
    h.wait_for("listed the widget", |panel, _| {
        panel.resource_rows().len() == 1
    });
    h.press("down");
    assert_eq!(h.highlighted().as_deref(), Some("Widget"));
    assert_eq!(h.enter(), None);
    assert!(h.shows_a_refusal());
    let palette = h.vcx.update(|window, cx| {
        let open = crate::k8s::resource::helm::detail::commands::OpenResource;
        crate::command::unavailable::reason(&open, window, cx)
    });
    let palette = palette.expect("the palette says why").to_string();
    // One API group failing discovery looks the same as a kind not served.
    assert!(palette.contains("didn't find"), "{palette}");
}
