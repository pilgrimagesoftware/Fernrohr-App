//! Helpers the shell's tests share: a connected window, scratch paths, and
//! fixture kinds.

// Named imports rather than `use super::*`: a glob re-import of `gpui_kit::*`
// next to `#[gpui_kit::test]` items blows the macro-expansion budget (see
// `util/shell.rs`), and would shadow the built-in `#[test]`.
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::discovery::DiscoveredKind;
use crate::k8s::cluster::session::ClusterRegistry;
use crate::util::shell::{MainWindow, OpenedPanel, PanelDescriptor, WindowMode, init};
use gpui_kit::component::dock::{self, PanelView as _};
use gpui_kit::{
    App, AppContext as _, Entity, FocusHandle, Focusable as _, SharedString, TestAppContext,
    VisualTestContext, Window, WindowHandle,
};
use kube::core::GroupVersionKind;
use std::path::PathBuf;

/// A scratch path for a workspace or keymap file: unique to this process and
/// call, with nothing at it (`util::test_paths`). The old counter-only name
/// was reused by every run, so a stale `keymap.toml` was read back.
pub(super) fn temp_workspace_path() -> PathBuf {
    crate::util::test_paths::temp_path("shell")
}

/// A scratch path for a tunnels file, as [`temp_workspace_path`].
pub(super) fn temp_tunnels_path() -> PathBuf {
    crate::util::test_paths::temp_path("shell-tunnels")
}

/// A scratch directory for saved layouts, as [`temp_workspace_path`] - set as
/// the `SavedLayoutsDir` global (`saved_layouts::layouts_dir`) so a test
/// never writes under the real `state_dir()/layouts/`.
pub(super) fn temp_layouts_dir() -> PathBuf {
    crate::util::test_paths::temp_path("shell-layouts")
}

/// A connected window on `context_name`, for the panel-opening tests.
///
/// `enter_workspace` opens a real Pods panel (`nav::add_panel` always
/// builds one via `PodsPanel::new`, not the `with_stubs` seam
/// `pods::tests` uses), which starts a genuine `ClusterConnection::connect`,
/// a tokio task that resolves a kubeconfig and probes a server, then
/// wakes its GPUI observer from that tokio thread. `allow_parking` is the
/// same seam `cluster::session`'s and `cluster::connection`'s own tests
/// use for this exact reason: without it, the wakeup races the test
/// scheduler's thread-confinement check non-deterministically, since it
/// depends on real wall-clock I/O timing rather than anything these tests
/// control.
pub(super) async fn connected_window(
    cx: &mut TestAppContext,
    context_name: &str,
) -> gpui_kit::WindowHandle<MainWindow> {
    cx.executor().allow_parking();
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
    });
    cx.add_window(|window, cx| {
        let mut main_window = MainWindow {
            mode: WindowMode::Picker(
                cx.new(|cx| crate::ui::picker::ClusterPicker::new(window, cx)),
            ),
            focus_handle: cx.focus_handle(),
            tab_menu: Default::default(),
        };
        main_window.enter_workspace(vec![context_name.to_string()], window, cx);
        main_window
    })
}

/// A kind with no concrete panel, as discovery would report a CRD's.
pub(super) fn crd_kind() -> DiscoveredKind {
    DiscoveredKind {
        gvk: GroupVersionKind::gvk("ferns.example.com", "v1", "Fern"),
        plural: "ferns".to_string(),
        namespaced: true,
        verbs: Default::default(),
    }
}

/// A cluster-scoped CRD, the kind 10.2 says must not grow a namespace picker.
pub(super) fn cluster_scoped_kind() -> DiscoveredKind {
    DiscoveredKind {
        gvk: GroupVersionKind::gvk("widgets.example.com", "v1", "Widget"),
        plural: "widgets".to_string(),
        namespaced: false,
        verbs: Default::default(),
    }
}

/// The title bar the dock builds for `panel`, read back the way the dock
/// reads it: through `PanelView`, which is the object-safe face of `Panel`
/// and takes no panel context.
///
/// Returns the tab name, whether a namespace picker is on the bar, and how
/// many controls sit at its trailing end.
/// The namespace picker moved out of the title bar into each panel's own
/// body (Paul's feedback: a picker shared across a tab group's title bar
/// was ambiguous about which tab it scoped), so this reads only what
/// still lives in the dock's title bar: the name and the toolbar
/// controls.
pub(super) fn title_bar_of<T: dock::Panel>(
    panel: &Entity<T>,
    window: &mut Window,
    cx: &mut App,
) -> (Option<SharedString>, usize) {
    let name = panel.tab_name(cx);
    let controls = panel
        .toolbar_buttons(window, cx)
        .map_or(0, |buttons| buttons.len());
    (name, controls)
}

pub(super) fn pods_panel_descriptor(cluster_context: &str) -> PanelDescriptor {
    PanelDescriptor::Pods {
        cluster_context: cluster_context.to_string(),
        namespace: crate::config::workspace::NamespaceScope::All,
        filter: String::new(),
        sort: crate::config::workspace::SortState {
            column: "name".into(),
            ascending: true,
        },
    }
}

/// A connected single-context window with the app's real bindings, focused on
/// its Resource panel the way `resource.focus` leaves it.
pub(super) fn workspace(cx: &mut TestAppContext) -> WindowHandle<MainWindow> {
    cx.executor().allow_parking();
    let path = temp_workspace_path();
    let keymap_path = temp_workspace_path();
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        init(cx, path, &keymap_path);
        ClusterRegistry::insert_test_session(cx, "kind-dev", ConnectionState::Connecting);
    });
    let window = cx.add_window(|window, cx| {
        MainWindow::test_workspace(vec!["kind-dev".to_string()], window, cx)
    });
    window
        .update(cx, |main_window, window, cx| {
            let resource = main_window
                .test_resource_panel()
                .expect("a workspace window");
            resource.read(cx).focus_handle().focus(window, cx);
        })
        .unwrap();
    window
}

/// [`workspace`] inside a [`gpui_kit::component::Root`], as the app's windows
/// are - for a test that opens a dialog (the "Go to…" picker) - with the
/// window's [`MainWindow`] and a context driving it.
pub(super) fn workspace_in_root(
    cx: &mut TestAppContext,
) -> (Entity<MainWindow>, VisualTestContext) {
    cx.executor().allow_parking();
    let path = temp_workspace_path();
    let keymap_path = temp_workspace_path();
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        init(cx, path, &keymap_path);
        ClusterRegistry::insert_test_session(cx, "kind-dev", ConnectionState::Connecting);
    });
    let mut built = None;
    let window = cx.add_window(|window, cx| {
        let main =
            cx.new(|cx| MainWindow::test_workspace(vec!["kind-dev".to_string()], window, cx));
        built = Some(main.clone());
        gpui_kit::component::Root::new(main, window, cx)
    });
    let main = built.expect("built");
    let vcx = VisualTestContext::from_window(window.into(), cx);
    (main, vcx)
}

pub(super) fn press(cx: &mut VisualTestContext, keys: &str) {
    let keys = crate::util::keystroke::parse(keys)
        .expect("valid")
        .unparse(crate::util::keystroke::HOST_OS);
    cx.simulate_keystrokes(&keys);
    cx.run_until_parked();
}

/// The focus handles a test checks, read off the live window.
pub(super) struct Handles {
    pub(super) resource: FocusHandle,
    pub(super) pods: FocusHandle,
}

pub(super) fn handles(window: WindowHandle<MainWindow>, cx: &mut VisualTestContext) -> Handles {
    window
        .update(cx, |main_window, _window, cx| {
            let WindowMode::Workspace { open_panels, .. } = &main_window.mode else {
                panic!("a connected window is in workspace mode")
            };
            let Some(OpenedPanel::Pods(pods)) = open_panels[0].panel.clone() else {
                panic!("a new workspace opens on the pods list")
            };
            Handles {
                resource: main_window
                    .test_resource_panel()
                    .expect("a workspace window")
                    .read(cx)
                    .focus_handle(),
                pods: pods.read(cx).focus_handle(cx),
            }
        })
        .unwrap()
}

pub(super) fn focused(
    window: WindowHandle<MainWindow>,
    handle: &FocusHandle,
    cx: &mut VisualTestContext,
) -> bool {
    window
        .update(cx, |_, window, cx| handle.contains_focused(window, cx))
        .unwrap()
}

/// What `window` last passed to `set_window_title`. `Window::window_title`
/// reads the platform back and is empty on the test platform, which only
/// stores the title for `VisualTestContext` to read.
pub(super) fn window_title<V: 'static>(
    window: &WindowHandle<V>,
    cx: &mut TestAppContext,
) -> Option<String> {
    VisualTestContext::from_window((*window).into(), cx).window_title()
}

#[cfg(test)]
mod tests;
