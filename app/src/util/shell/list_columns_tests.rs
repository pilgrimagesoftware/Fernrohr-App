//! `list-table-columns` in real windows, with the app's keymap, over fake
//! clusters: one harness for all four lists, as the choice works the same in
//! each. [`live`] is a choice reaching every list of the kind, [`layouts`]
//! what a saved layout and a relaunch bring back, [`chooser`] the dialog that
//! edits one.
//!
//! Named imports, not `use super::*`: see `util/shell.rs` on the
//! macro-expansion budget.

mod chooser;
mod layouts;
mod live;

use crate::config::workspace::ColumnChoice;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::discovery::DiscoveredKind;
use crate::k8s::cluster::session::ClusterRegistry;
use crate::k8s::test_cluster::FakeCluster;
use crate::ui::list_columns::test_support::{Drawn, DrawnList as _};
use crate::ui::nav::{NavTarget, OpenMode, OpenedPanel, opened_panel_for};
use crate::util::shell::test_support::{temp_layouts_dir, temp_workspace_path};
use crate::util::shell::{ColumnChoices, MainWindow, SavedLayoutsDir, WindowMode, init};
use gpui_kit::component::Root;
use gpui_kit::component::dock::{PanelInfo, PanelState};
use gpui_kit::{App, AppContext as _, Entity, TestAppContext, VisualTestContext, Window};
use kube::core::GroupVersionKind;
use serde_json::{Value, json};
use std::path::PathBuf;

const A: &str = "cluster-a";
const B: &str = "cluster-b";

/// One of the four lists whose columns can be chosen, and what the tests
/// shared by all four need to know of it.
#[derive(Clone, Copy, Debug)]
struct List {
    /// Its key among the choices.
    key: &'static str,
    /// The name its panel saves under.
    panel_name: &'static str,
    /// A column to hide, and text its search finds only there.
    column: &'static str,
    only_there: &'static str,
    /// The sort it opens with, whose column always shows.
    default_sort: (&'static str, bool),
}

const PODS: List = List {
    key: "/Pod",
    panel_name: "Pods",
    column: "node",
    only_there: "node-a",
    default_sort: ("name", false),
};
const DEPLOYMENTS: List = List {
    key: "apps/Deployment",
    panel_name: "ObjectList",
    column: "namespace",
    only_there: "shop",
    default_sort: ("name", false),
};
const EVENTS: List = List {
    key: "events",
    panel_name: "Events",
    column: "reason",
    only_there: "BackOff",
    default_sort: ("last_seen", false),
};
const HELM: List = List {
    key: "helm-releases",
    panel_name: "HelmReleases",
    column: "chart",
    only_there: "web-9.9.9",
    default_sort: ("name", false),
};
const LISTS: [List; 4] = [PODS, DEPLOYMENTS, EVENTS, HELM];

impl List {
    fn target(self) -> NavTarget {
        match self.key {
            "/Pod" => NavTarget::pods(),
            "apps/Deployment" => NavTarget::Kind(DiscoveredKind {
                gvk: GroupVersionKind::gvk("apps", "v1", "Deployment"),
                plural: "deployments".into(),
                namespaced: true,
                verbs: Default::default(),
            }),
            "events" => NavTarget::Kind(DiscoveredKind::events()),
            "helm-releases" => NavTarget::HelmReleases,
            other => panic!("no list {other}"),
        }
    }
}

/// Starts the app, with a scratch workspace file and layouts directory, and
/// `cluster-a` and `cluster-b` each holding one row for every list. Returns
/// the workspace file and the layouts directory.
fn start(cx: &mut TestAppContext) -> (PathBuf, PathBuf) {
    cx.executor().allow_parking();
    let (workspace, keymap) = (temp_workspace_path(), temp_workspace_path());
    let layouts = temp_layouts_dir();
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        init(cx, workspace.clone(), &keymap);
        cx.set_global(SavedLayoutsDir(layouts.clone()));
    });
    for context in [A, B] {
        let (cluster, client) = FakeCluster::start(cx);
        seed(&cluster);
        cx.update(|cx| {
            ClusterRegistry::insert_test_session(cx, context, ConnectionState::Connected(client));
        });
    }
    (workspace, layouts)
}

fn seed(cluster: &FakeCluster) {
    cluster.apply(
        "/api/v1",
        "pods",
        json!({
            "apiVersion": "v1", "kind": "Pod",
            "metadata": { "name": "web-1", "namespace": "shop", "uid": "p1" },
            "spec": { "nodeName": "node-a", "containers": [{ "name": "app", "image": "web:1" }] },
            "status": { "phase": "Running" },
        }),
    );
    cluster.apply(
        "/apis/apps/v1",
        "deployments",
        json!({
            "apiVersion": "apps/v1", "kind": "Deployment",
            "metadata": { "name": "web", "namespace": "shop", "uid": "d1" },
        }),
    );
    cluster.apply(
        "/api/v1",
        "events",
        json!({
            "apiVersion": "v1", "kind": "Event",
            "metadata": { "name": "web-1.e1", "namespace": "shop", "uid": "e1" },
            "involvedObject": {
                "kind": "Pod", "apiVersion": "v1", "namespace": "shop", "name": "web-1",
            },
            "type": "Warning", "reason": "BackOff", "message": "restarting", "count": 1,
            "lastTimestamp": jiff::Timestamp::now().to_string(),
        }),
    );
    cluster.apply("/api/v1", "secrets", release());
}

/// A deployed release `web` of chart `web-9.9.9`, stored as Helm stores it.
fn release() -> Value {
    use base64::Engine as _;
    use std::io::Write as _;
    let base64 = base64::engine::general_purpose::STANDARD;
    let release = json!({
        "name": "web", "namespace": "shop", "version": 1, "info": { "status": "deployed" },
        "chart": { "metadata": { "name": "web", "version": "9.9.9" } },
    });
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(release.to_string().as_bytes())
        .expect("writes to memory");
    let helm = base64.encode(gz.finish().expect("writes to memory"));
    json!({
        "apiVersion": "v1", "kind": "Secret", "type": "helm.sh/release.v1",
        "metadata": {
            "name": "sh.helm.release.v1.web.v1", "namespace": "shop",
            "labels": { "owner": "helm", "name": "web", "version": "1", "status": "deployed" },
        },
        "data": { "release": base64.encode(helm) },
    })
}

/// A window holding `contexts`, as the app opens it: on its saved
/// arrangement, or else on Pods.
struct Shell {
    main: Entity<MainWindow>,
    vcx: VisualTestContext,
}

fn window(cx: &mut TestAppContext, contexts: &[&str]) -> Shell {
    let contexts: Vec<String> = contexts.iter().map(ToString::to_string).collect();
    let mut built = None;
    let window = cx.add_window(|window, cx| {
        let main = cx.new(|cx| MainWindow::test_workspace(contexts, window, cx));
        built = Some(main.clone());
        Root::new(main, window, cx)
    });
    let main = built.expect("the window built its MainWindow");
    let vcx = VisualTestContext::from_window(window.into(), cx);
    vcx.run_until_parked();
    Shell { main, vcx }
}

/// A window on `context`, showing `list` with its rows.
fn listing(cx: &mut TestAppContext, list: List, context: &str) -> Shell {
    let mut shell = window(cx, &[context]);
    shell.show(list, context);
    shell
}

/// A call on a list's panel, whichever type that is.
macro_rules! on_list {
    ($panel:expr, $list:ident => $call:expr) => {
        match $panel {
            OpenedPanel::Pods($list) => $call,
            OpenedPanel::ObjectList($list) => $call,
            OpenedPanel::Events($list) => $call,
            OpenedPanel::HelmReleases($list) => $call,
            _ => panic!("not a list with columns to choose"),
        }
    };
}

impl Shell {
    /// Opens `list` in `context`, or goes to it, and waits for its row.
    fn show(&mut self, list: List, context: &str) {
        let main = self.main.clone();
        self.vcx.update(|window, cx| {
            window.activate_window();
            main.update(cx, |main, cx| {
                main.open_target_in(
                    list.target(),
                    None,
                    Some(context.to_string()),
                    Vec::new(),
                    OpenMode::Foreground,
                    window,
                    cx,
                )
            });
        });
        for _ in 0..400 {
            self.vcx.run_until_parked();
            if self.try_drawn(list, context).is_some_and(|d| d.rows == 1) {
                let panel = self.panel(list, context);
                self.vcx.update(|window, cx| {
                    let focus = on_list!(panel, list => list_focus(&list, cx));
                    focus.focus(window, cx);
                });
                self.vcx.run_until_parked();
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("{list:?} in {context} never listed its row");
    }

    fn panel(&mut self, list: List, context: &str) -> OpenedPanel {
        let main = self.main.clone();
        self.vcx.update(|_, cx| {
            let WindowMode::Workspace {
                open_panels,
                dock_area,
                ..
            } = &main.read(cx).mode
            else {
                panic!("a workspace window")
            };
            let open = open_panels
                .iter()
                .find(|open| open.key.target == list.target() && open.key.context_name == context)
                .expect("the list is open");
            opened_panel_for(dock_area.read(cx), open.id, cx).expect("a panel the app knows")
        })
    }

    fn try_drawn(&mut self, list: List, context: &str) -> Option<Drawn> {
        let panel = self.panel(list, context);
        self.vcx
            .update(|_, cx| on_list!(panel, list => list.read(cx).drawn(cx)))
    }

    /// The table as the window last drew it. Drawing it here would hide a list
    /// that wasn't told to redraw.
    fn drawn(&mut self, list: List, context: &str) -> Drawn {
        self.vcx.run_until_parked();
        self.try_drawn(list, context).expect("the table is drawn")
    }

    fn columns(&mut self, list: List, context: &str) -> Vec<String> {
        self.drawn(list, context).columns
    }

    /// Drags the header of the column at `from` to `to`.
    fn drag(&mut self, list: List, context: &str, from: usize, to: usize) {
        let panel = self.panel(list, context);
        self.vcx.update(|window, cx| {
            on_list!(panel, list => drag_header(&list, from, to, window, cx));
        });
        self.vcx.run_until_parked();
    }

    fn close(&mut self, list: List, context: &str) {
        let panel = self.panel(list, context);
        self.vcx.update(|window, cx| {
            on_list!(panel, list => crate::util::shell::close_panel(list, window, cx));
        });
        self.vcx.run_until_parked();
    }

    fn press(&mut self, keys: &str) {
        for key in keys.split(' ') {
            super::test_support::press(&mut self.vcx, key);
        }
    }

    /// What `list`'s panel in `context` saves.
    fn saved(&mut self, list: List, context: &str) -> Value {
        let main = self.main.clone();
        let dock = self.vcx.update(|_, cx| main.read(cx).test_dock_dump(cx));
        leaves(&dock.center)
            .into_iter()
            .find(|(name, state)| name == list.panel_name && state["context_name"] == context)
            .expect("the list is in the dock")
            .1
    }
}

fn list_focus<P: crate::ui::list_columns::ColumnHost>(
    panel: &Entity<P>,
    cx: &App,
) -> gpui_kit::FocusHandle {
    panel.read(cx).list_focus(cx)
}

fn drag_header<P: crate::ui::list_columns::test_support::DrawnList>(
    panel: &Entity<P>,
    from: usize,
    to: usize,
    window: &mut Window,
    cx: &mut App,
) {
    P::drag_header(panel, from, to, window, cx);
}

/// Every panel saved in `state`'s tree: its name and its own state.
fn leaves(state: &PanelState) -> Vec<(String, Value)> {
    match &state.info {
        PanelInfo::Panel(saved) if state.children.is_empty() => {
            vec![(state.panel_name.clone(), saved.clone())]
        }
        _ => state.children.iter().flat_map(leaves).collect(),
    }
}

fn choice(order: &[&str], hidden: &[&str]) -> ColumnChoice {
    let owned = |ids: &[&str]| ids.iter().map(ToString::to_string).collect();
    ColumnChoice {
        order: owned(order),
        hidden: owned(hidden),
    }
}

fn recorded(cx: &mut TestAppContext, list: List) -> Option<ColumnChoice> {
    cx.update(|cx| ColumnChoices::get(cx, list.key).cloned())
}

/// Chooses columns for `list`'s kind, as an edit in any list of it does.
fn choose(cx: &mut TestAppContext, list: List, choice: ColumnChoice) {
    cx.update(|cx| ColumnChoices::record(cx, list.key, choice));
    cx.run_until_parked();
}

fn without(columns: &[String], column: &str) -> Vec<String> {
    let kept = columns.iter().filter(|id| *id != column);
    kept.cloned().collect()
}
