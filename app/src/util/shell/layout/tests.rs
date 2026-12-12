// Named imports rather than `use super::*`: a glob re-import of `gpui_kit::*`
// next to `#[gpui_kit::test]` items blows the macro-expansion budget (see
// `util/shell.rs`), and would shadow the built-in `#[test]`.
use crate::k8s::cluster::session::ClusterRegistry;
use crate::util::shell::test_support::*;
use crate::util::shell::{
    ClosedWindowLayouts, MainWindow, PanelDescriptor, WindowLayout, WindowMode, WorkspaceConfig,
    close_window, config, init, open_window, restorable_panels, restored_contexts,
    restored_resource_width, save,
};
use gpui_kit::{AppContext as _, TestAppContext};

#[test]
fn restorable_panels_skips_unknown_kinds() {
    let layout = WindowLayout {
        panels: vec![
            PanelDescriptor::Unknown,
            PanelDescriptor::Pods {
                cluster_context: "kind-dev".into(),
                namespace: crate::config::workspace::NamespaceScope::All,
                filter: String::new(),
                sort: crate::config::workspace::SortState {
                    column: "name".into(),
                    ascending: true,
                },
            },
            PanelDescriptor::Unknown,
        ],
        ..Default::default()
    };

    let kept = restorable_panels(&layout);

    assert_eq!(kept.len(), 1);
    assert!(matches!(kept[0], PanelDescriptor::Pods { .. }));
}

/// Tasks.md 2.1: an explicit `contexts` list wins outright, whatever the saved
/// panels say - a window that explicitly holds a context with no panels (yet)
/// must not lose it to derivation.
#[test]
fn restored_contexts_prefers_the_explicit_list_over_derivation() {
    let layout = WindowLayout {
        contexts: vec!["kind-dev".to_string(), "staging".to_string()],
        panels: vec![pods_panel_descriptor("kind-dev")],
        ..Default::default()
    };

    assert_eq!(
        restored_contexts(&layout),
        vec!["kind-dev".to_string(), "staging".to_string()]
    );
}

/// Tasks.md 2.1 / design.md decision 3: a legacy file with no `contexts` derives
/// the list from its saved panels' `cluster_context`s, first-seen order, with no
/// duplicates for two panels on the same context.
#[test]
fn restored_contexts_derives_from_panels_in_first_seen_order_when_absent() {
    let layout = WindowLayout {
        contexts: Vec::new(),
        panels: vec![
            pods_panel_descriptor("staging"),
            pods_panel_descriptor("kind-dev"),
            pods_panel_descriptor("staging"),
        ],
        ..Default::default()
    };

    assert_eq!(
        restored_contexts(&layout),
        vec!["staging".to_string(), "kind-dev".to_string()]
    );
}

/// A layout with neither an explicit list nor any restorable panel derives to
/// nothing - that window opens in `Picker` mode, not a workspace with no context.
#[test]
fn restored_contexts_is_empty_for_a_layout_with_no_panels() {
    assert!(restored_contexts(&WindowLayout::default()).is_empty());
}

/// Tasks.md 1.3: entering a workspace takes this window's hold, and closing the
/// window releases it - two windows on one context share the session until both
/// close, matching `ClusterRegistry`'s own hold/release tests one layer down.
#[gpui_kit::test]
async fn closing_a_window_releases_only_its_own_hold(cx: &mut TestAppContext) {
    let workspace = temp_workspace_path();
    let keymap = temp_workspace_path();
    // See `connected_window`'s doc comment: `enter_workspace` starts a real
    // connect whose completion wakes GPUI from a tokio thread.
    cx.executor().allow_parking();
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        // `init` registers the `on_window_closed` hook that releases a closed
        // window's holds - the thing under test.
        init(cx, workspace.clone(), &keymap);
    });

    fn open(cx: &mut TestAppContext) -> gpui_kit::WindowHandle<MainWindow> {
        cx.add_window(|window, cx| {
            let mut main_window = MainWindow {
                mode: WindowMode::Picker(
                    cx.new(|cx| crate::ui::picker::ClusterPicker::new(window, cx)),
                ),
                focus_handle: cx.focus_handle(),
                tab_menu: Default::default(),
            };
            main_window.enter_workspace(vec!["kind-dev".to_string()], window, cx);
            main_window
        })
    }

    let window_a = open(cx);
    let window_b = open(cx);
    cx.run_until_parked();

    assert_eq!(
        cx.update(|cx| ClusterRegistry::window_holder_count(cx, "kind-dev")),
        2,
        "both windows took a hold on entering their workspace"
    );

    window_a
        .update(cx, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| ClusterRegistry::window_holder_count(cx, "kind-dev")),
        1,
        "closing one window must release only its own hold"
    );

    window_b
        .update(cx, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| ClusterRegistry::window_holder_count(cx, "kind-dev")),
        0,
        "closing the last window must release the session entirely"
    );

    let _ = std::fs::remove_file(&workspace);
    let _ = std::fs::remove_file(&keymap);
}

/// A window closed while another stays open is forgotten; only the last one to close
/// is remembered (closing it quits the app), so relaunch reopens what was open at
/// quit - not every window ever closed this run.
#[gpui_kit::test]
async fn closing_a_window_while_others_stay_open_forgets_it(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let path = temp_workspace_path();
    let keymap_path = temp_workspace_path();
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        init(cx, path.clone(), &keymap_path);
        open_window(cx, WindowLayout::default()).detach();
        open_window(cx, WindowLayout::default()).detach();
    });
    cx.run_until_parked();

    let windows = cx.update(|cx| cx.windows());
    assert_eq!(windows.len(), 2);
    windows[0]
        .update(cx, |_, window, cx| close_window(window, cx))
        .unwrap();
    cx.run_until_parked();
    let recorded = cx.update(|cx| {
        cx.try_global::<ClosedWindowLayouts>()
            .map_or(0, |closed| closed.0.len())
    });
    assert_eq!(
        recorded, 0,
        "a window closed while another is open is forgotten"
    );

    windows[1]
        .update(cx, |_, window, cx| close_window(window, cx))
        .unwrap();
    cx.run_until_parked();
    cx.update(|cx| save(cx, &path));
    let saved: WorkspaceConfig = config::load(&path);
    assert_eq!(
        saved.windows.len(),
        1,
        "only the last window closed is restored"
    );

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&keymap_path);
}

/// A saved width outside the divider's range is clamped, and a layout with none (an
/// older file) starts at the default.
#[test]
fn a_restored_resource_panel_width_is_clamped_or_defaulted() {
    use crate::consts::{RESOURCE_PANEL_MAX_WIDTH, RESOURCE_PANEL_MIN_WIDTH, RESOURCE_PANEL_WIDTH};
    let with = |width: Option<f32>| WindowLayout {
        resource_panel_width: width,
        ..Default::default()
    };
    assert_eq!(
        restored_resource_width(&with(Some(9999.0))),
        RESOURCE_PANEL_MAX_WIDTH
    );
    assert_eq!(
        restored_resource_width(&with(Some(10.0))),
        RESOURCE_PANEL_MIN_WIDTH
    );
    assert_eq!(restored_resource_width(&with(None)), RESOURCE_PANEL_WIDTH);
}

/// Fernrohr#51: a save records the frame's origin with the *content* size. On
/// macOS `window.bounds()` is the outer frame, 32px taller than the content
/// here, and `open_window` sizes the content area - so saving the frame's own
/// size grew the window by the title bar on every relaunch.
#[test]
fn restorable_bounds_keeps_the_frame_origin_and_the_content_size() {
    use gpui_kit::{Bounds, point, px, size};
    let frame = Bounds::new(point(px(300.), px(200.)), size(px(1000.), px(792.)));
    let content = size(px(1000.), px(760.));
    assert_eq!(
        super::restorable_bounds(frame, content),
        Bounds::new(point(px(300.), px(200.)), size(px(1000.), px(760.)))
    );
}

/// Each of `displays` as a [`super::DisplayArea`] whose visible area is all of it.
fn areas(displays: &[gpui_kit::Bounds<gpui_kit::Pixels>]) -> Vec<super::DisplayArea> {
    displays
        .iter()
        .map(|&bounds| super::DisplayArea {
            bounds,
            visible: bounds,
        })
        .collect()
}

/// #377: a saved frame wholly on a connected display - the main one, or a
/// second display left of it - is restored exactly as saved. This is the
/// global-coordinate model (X11), where displays have distinct origins.
#[test]
fn a_saved_frame_on_a_connected_display_is_kept() {
    use gpui_kit::{Bounds, point, px, size};
    let main = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
    let left = Bounds::new(point(px(-2560.), px(0.)), size(px(2560.), px(1440.)));
    for saved in [
        Bounds::new(point(px(300.), px(200.)), size(px(1000.), px(760.))),
        Bounds::new(point(px(-2000.), px(100.)), size(px(1000.), px(760.))),
    ] {
        assert_eq!(
            super::onto_connected_display(saved, &areas(&[main, left]), Some(main)),
            saved
        );
    }
}

/// #489: a frame hanging mostly off a display's corner - only its top-left
/// on screen - moves just far enough to be wholly on it, keeping its size, so
/// its title bar and any dialog centred in it can be reached.
#[test]
fn a_frame_hanging_off_a_display_moves_wholly_onto_it() {
    use gpui_kit::{Bounds, point, px, size};
    let main = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
    let saved = Bounds::new(point(px(1800.), px(900.)), size(px(1000.), px(760.)));
    assert_eq!(
        super::onto_connected_display(saved, &areas(&[main]), Some(main)),
        Bounds::new(point(px(920.), px(320.)), size(px(1000.), px(760.)))
    );
}

/// #489: the clamp is to the visible area, so a frame saved under the menu
/// bar (or behind the Dock) comes out from under it.
#[test]
fn a_frame_under_the_menu_bar_moves_below_it() {
    use gpui_kit::{Bounds, point, px, size};
    let display = super::DisplayArea {
        bounds: Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.))),
        visible: Bounds::new(point(px(0.), px(25.)), size(px(1920.), px(980.))),
    };
    let saved = Bounds::new(point(px(100.), px(0.)), size(px(800.), px(600.)));
    assert_eq!(
        super::onto_connected_display(saved, &[display], None),
        Bounds::new(point(px(100.), px(25.)), size(px(800.), px(600.)))
    );
}

/// #489: a frame straddling two displays goes onto the one it overlaps most,
/// and shrinks to fit it where it is taller than that display.
#[test]
fn a_frame_straddling_displays_goes_onto_the_one_it_overlaps_most() {
    use gpui_kit::{Bounds, point, px, size};
    let main = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
    let right = Bounds::new(point(px(1920.), px(0.)), size(px(1280.), px(720.)));
    let saved = Bounds::new(point(px(1700.), px(0.)), size(px(1000.), px(800.)));
    assert_eq!(
        super::onto_connected_display(saved, &areas(&[main, right]), Some(main)),
        Bounds::new(point(px(1920.), px(0.)), size(px(1000.), px(720.)))
    );
}

/// #377, macOS's display-local model (review of #425): every display reports
/// origin (0, 0) and a window is placed relative to the primary, so only the
/// primary is checked. A frame saved at x=3000 on a 5K display left of a
/// 1440-wide laptop would otherwise "overlap" the 5K's (0, 0, 5120, 2880) and
/// open at primary-relative x=3000, off every display; checked against the
/// primary alone it's moved.
#[test]
fn display_local_bounds_check_the_primary_only() {
    use gpui_kit::{Bounds, point, px, size};
    let laptop = Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.)));
    let external = Bounds::new(point(px(0.), px(0.)), size(px(5120.), px(2880.)));
    let saved = Bounds::new(point(px(3000.), px(400.)), size(px(1000.), px(700.)));
    assert_eq!(
        super::onto_connected_display(saved, &areas(&[laptop, external]), Some(laptop)),
        saved,
        "checked against every display-local frame, the bug: kept"
    );
    assert_eq!(
        super::onto_connected_display(saved, &areas(&[laptop]), Some(laptop)),
        Bounds::new(point(px(220.), px(100.)), size(px(1000.), px(700.))),
        "checked against the primary alone: centred on it"
    );
}

/// #377: a frame left on a display that's since been disconnected is centred on
/// the main display's visible area, at its saved size since that fits.
#[test]
fn a_frame_on_a_disconnected_display_moves_to_the_main_display_keeping_its_size() {
    use gpui_kit::{Bounds, point, px, size};
    let main = Bounds::new(point(px(0.), px(25.)), size(px(1920.), px(1055.)));
    let saved = Bounds::new(point(px(-2000.), px(100.)), size(px(1000.), px(755.)));
    assert_eq!(
        super::onto_connected_display(saved, &areas(&[main]), Some(main)),
        Bounds::new(point(px(460.), px(175.)), size(px(1000.), px(755.)))
    );
}

/// #377: a frame bigger than the main display in either dimension shrinks to fit
/// it in that dimension only.
#[test]
fn a_frame_too_big_for_the_main_display_shrinks_to_it() {
    use gpui_kit::{Bounds, point, px, size};
    let main = Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.)));
    let saved = Bounds::new(point(px(3000.), px(0.)), size(px(2400.), px(800.)));
    assert_eq!(
        super::onto_connected_display(saved, &areas(&[main]), Some(main)),
        Bounds::new(point(px(0.), px(50.)), size(px(1440.), px(800.)))
    );
}

/// Touching a display's edge isn't overlapping it: nothing of the window would be
/// on screen, so it is moved.
#[test]
fn a_frame_only_touching_a_display_edge_is_moved() {
    use gpui_kit::{Bounds, point, px, size};
    let main = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
    let saved = Bounds::new(point(px(1920.), px(0.)), size(px(800.), px(600.)));
    assert_ne!(
        super::onto_connected_display(saved, &areas(&[main]), Some(main)),
        saved
    );
}

/// With no main display reported there is nowhere to move the frame, so it is
/// left for the platform to place.
#[test]
fn with_no_main_display_the_saved_frame_is_kept() {
    use gpui_kit::{Bounds, point, px, size};
    let saved = Bounds::new(point(px(-5000.), px(0.)), size(px(800.), px(600.)));
    assert_eq!(super::onto_connected_display(saved, &[], None), saved);
}

/// #429: a connected display as `on_saved_display` sees it, a 1920x1080 one
/// with a 25px menu bar, in macOS's display-local coordinates.
fn display(id: u32, uuid: Option<&str>) -> super::ConnectedDisplay<u32> {
    use gpui_kit::{Bounds, point, px, size};
    super::ConnectedDisplay {
        id,
        uuid: uuid.map(str::to_string),
        bounds: Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.))),
        visible: Bounds::new(point(px(0.), px(25.)), size(px(1920.), px(1055.))),
    }
}

/// #429: a window saved on the external monitor reopens on it, at its saved
/// frame, though the primary is first in the list - the id comes from the
/// display whose UUID matches, not from the primary.
#[test]
fn a_window_returns_to_its_saved_display_when_connected() {
    use gpui_kit::{Bounds, point, px, size};
    let displays = [display(1, Some("primary")), display(2, Some("external"))];
    let saved = Bounds::new(point(px(300.), px(200.)), size(px(1000.), px(700.)));
    assert_eq!(
        super::on_saved_display(saved, Some("external"), &displays),
        Some(super::Placement {
            bounds: saved,
            display: Some(2)
        })
    );
}

/// #429: when the saved display's resolution shrank so the frame no longer
/// lands on it, the window is centred on that same display, not the primary.
#[test]
fn a_frame_off_its_saved_displays_new_size_is_centred_on_that_display() {
    use gpui_kit::{Bounds, point, px, size};
    let displays = [display(1, Some("primary")), display(2, Some("external"))];
    let saved = Bounds::new(point(px(3000.), px(200.)), size(px(1000.), px(700.)));
    assert_eq!(
        super::on_saved_display(saved, Some("external"), &displays),
        Some(super::Placement {
            bounds: Bounds::new(point(px(460.), px(202.5)), size(px(1000.), px(700.))),
            display: Some(2)
        })
    );
}

/// #429: with the saved display gone, an unknown UUID, or none saved (a layout
/// from before the field existed), there's no placement here, so the caller
/// falls back to the #377 clamp.
#[test]
fn without_a_connected_saved_display_the_clamp_is_left_to_the_caller() {
    use gpui_kit::{Bounds, point, px, size};
    let displays = [display(1, Some("primary")), display(2, None)];
    let saved = Bounds::new(point(px(300.), px(200.)), size(px(1000.), px(700.)));
    assert_eq!(
        super::on_saved_display(saved, Some("gone"), &displays),
        None
    );
    assert_eq!(super::on_saved_display(saved, None, &displays), None);
    assert_eq!(
        super::on_saved_display::<u32>(saved, Some("gone"), &[]),
        None
    );
}

/// #429: a save records the display's UUID with the bounds.
#[test]
fn a_save_records_the_display_with_the_bounds() {
    use gpui_kit::{Bounds, point, px, size};
    let bounds = Bounds::new(point(px(10.), px(20.)), size(px(900.), px(700.)));
    let layout = super::layout_from_bounds(
        bounds,
        super::LiveWorkspace {
            display_uuid: Some("external".into()),
            ..Default::default()
        },
    );
    assert_eq!(layout.display_uuid.as_deref(), Some("external"));
}

/// #429 end to end: a live window's save names the display it is on. The test
/// platform's one display has a UUID, which `open_window` then restores onto.
#[gpui_kit::test]
async fn a_live_windows_layout_names_its_display(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let path = temp_workspace_path();
    let keymap_path = temp_workspace_path();
    let handle = cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        init(cx, path.clone(), &keymap_path);
        open_window(cx, WindowLayout::default())
    });
    let handle = handle.await.expect("the window opens");
    cx.run_until_parked();
    let layout = handle
        .update(cx, |_, window, cx| super::layout_from_window(window, cx))
        .expect("the window is live");
    let uuid = layout.display_uuid.expect("the display has a UUID");
    cx.update(|cx| {
        let placement = super::window_placement(
            &WindowLayout {
                x: Some(10.),
                y: Some(20.),
                display_uuid: Some(uuid),
                ..WindowLayout::default()
            },
            cx,
        );
        assert!(placement.display.is_some(), "restored onto its display");
    });
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&keymap_path);
}

/// #377 end to end: `open_window` with a layout saved on a display that isn't
/// connected (the test platform has one 1920x1080 display at the origin) opens
/// the window on that display, at its saved size.
#[gpui_kit::test]
async fn open_window_brings_an_off_screen_layout_onto_the_main_display(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let path = temp_workspace_path();
    let keymap_path = temp_workspace_path();
    let handle = cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        init(cx, path.clone(), &keymap_path);
        open_window(
            cx,
            WindowLayout {
                width: 1000.,
                height: 700.,
                x: Some(-3000.),
                y: Some(200.),
                ..Default::default()
            },
        )
    });
    let handle = handle.await.expect("the window opens");
    cx.run_until_parked();

    let bounds = handle.update(cx, |_, window, _| window.bounds()).unwrap();
    let display = gpui_kit::Bounds::new(
        gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.)),
        gpui_kit::size(gpui_kit::px(1920.), gpui_kit::px(1080.)),
    );
    assert!(
        display.intersects(&bounds),
        "window opened off-screen at {bounds:?}"
    );
    assert_eq!(
        bounds.size,
        gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.))
    );

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&keymap_path);
}
