//! Window geometry and restore: turning a saved `WindowLayout` into a window's bounds, contexts and dock, and recording a closing window's layout.

use super::*;

/// Descriptors this build knows how to restore, in persisted order. A
/// descriptor whose `kind` this build doesn't recognize deserializes as
/// [`PanelDescriptor::Unknown`] (see `config::workspace`) and is skipped here
/// with a log line, rather than failing the whole layout.
pub fn restorable_panels(layout: &WindowLayout) -> Vec<&PanelDescriptor> {
    layout
        .panels
        .iter()
        .filter(|descriptor| match descriptor {
            PanelDescriptor::Unknown => {
                log::warn!("skipping unknown panel kind on workspace restore");
                false
            }
            _ => true,
        })
        .collect()
}

/// Where a window opened from `layout` goes: the display it was saved on if
/// that display is connected (#429), else its saved frame brought back onto a
/// connected display by [`onto_connected_display`] when its display has since
/// gone (#377), or centred on the main display when no position was saved.
/// Either way a frame partly off its display is moved wholly onto it (#489).
pub(super) fn window_placement(layout: &WindowLayout, cx: &mut App) -> Placement<DisplayId> {
    let size = size(px(layout.width), px(layout.height));
    match (layout.x, layout.y) {
        (Some(x), Some(y)) => {
            let saved = Bounds::new(Point::new(px(x), px(y)), size);
            let connected = connected_displays(cx);
            if let Some(placement) =
                on_saved_display(saved, layout.display_uuid.as_deref(), &connected)
            {
                return placement;
            }
            let displays = placement_displays(cx);
            let main = cx.primary_display().map(|display| display.visible_bounds());
            Placement {
                bounds: onto_connected_display(saved, &displays, main),
                display: None,
            }
        }
        _ => Placement {
            bounds: Bounds::centered(None, size, cx),
            display: None,
        },
    }
}

/// Where to open a window: its bounds, and the display to open it on. With no
/// `display` the platform uses the primary display.
#[derive(Debug, PartialEq)]
pub(super) struct Placement<I> {
    pub(super) bounds: Bounds<Pixels>,
    pub(super) display: Option<I>,
}

/// A connected display as placement sees it, with `id` the platform's handle
/// for it (a `DisplayId`; any `Copy` value in tests). `bounds` and `visible`
/// are in the coordinates `open_window` places a frame in on that display.
#[derive(Debug, Clone)]
pub(super) struct ConnectedDisplay<I> {
    pub(super) id: I,
    pub(super) uuid: Option<String>,
    pub(super) bounds: Bounds<Pixels>,
    pub(super) visible: Bounds<Pixels>,
}

fn connected_displays(cx: &App) -> Vec<ConnectedDisplay<DisplayId>> {
    cx.displays()
        .iter()
        .map(|display| ConnectedDisplay {
            id: display.id(),
            uuid: display_uuid(display.as_ref()),
            bounds: display.bounds(),
            visible: display.visible_bounds(),
        })
        .collect()
}

/// The persistable UUID of `display`, as text; `None` if the platform can't
/// name it.
pub(super) fn display_uuid(display: &dyn PlatformDisplay) -> Option<String> {
    display.uuid().ok().map(|uuid| uuid.to_string())
}

/// `saved` on the connected display whose UUID is `saved_uuid`, so the window
/// returns to the monitor it was on (#429). `saved` is display-local on macOS
/// (see [`placement_displays`]) and global elsewhere; either way it is checked
/// against that display's own `bounds`, and a frame that no longer lands on it
/// (the display's resolution changed) is centred in its visible area, with the
/// size kept where it fits. None - leaving the caller to its own clamp - when
/// no UUID was saved or no connected display has it.
pub(super) fn on_saved_display<I: Copy>(
    saved: Bounds<Pixels>,
    saved_uuid: Option<&str>,
    displays: &[ConnectedDisplay<I>],
) -> Option<Placement<I>> {
    let saved_uuid = saved_uuid?;
    let display = displays
        .iter()
        .find(|display| display.uuid.as_deref() == Some(saved_uuid))?;
    Some(Placement {
        bounds: onto_connected_display(
            saved,
            &[DisplayArea {
                bounds: display.bounds,
                visible: display.visible,
            }],
            Some(display.visible),
        ),
        display: Some(display.id),
    })
}

/// The displays a saved frame is checked against, in the coordinates
/// `open_window` places it in. On macOS that's the primary display alone:
/// gpui's Mac backend is display-local - every display's `bounds()` has origin
/// (0, 0), a window's `bounds()` is relative to its own screen, and a window
/// opened with no `display_id` is placed relative to the primary screen - so
/// only the primary's frame says whether the saved origin lands on a display.
#[cfg(target_os = "macos")]
fn placement_displays(cx: &App) -> Vec<DisplayArea> {
    cx.primary_display()
        .map(|display| DisplayArea::of(display.as_ref()))
        .into_iter()
        .collect()
}

/// The displays a saved frame is checked against: every connected one, whose
/// bounds share one global coordinate space with window positions here.
#[cfg(not(target_os = "macos"))]
fn placement_displays(cx: &App) -> Vec<DisplayArea> {
    cx.displays()
        .iter()
        .map(|display| DisplayArea::of(display.as_ref()))
        .collect()
}

/// A display's whole frame and the part of it windows may use (less the menu
/// bar and Dock), in the coordinates a saved frame is placed in.
#[derive(Debug, Clone, Copy)]
pub(super) struct DisplayArea {
    pub(super) bounds: Bounds<Pixels>,
    pub(super) visible: Bounds<Pixels>,
}

impl DisplayArea {
    fn of(display: &dyn PlatformDisplay) -> Self {
        Self {
            bounds: display.bounds(),
            visible: display.visible_bounds(),
        }
    }
}

/// `saved` brought wholly onto a display. While it overlaps any of `displays`
/// it moves - only as far as it must - into the visible area of the one it
/// overlaps most, so a frame left hanging off an edge opens with its title bar
/// and any dialog it centres on screen (#489). Otherwise (the display it was
/// last on is disconnected, #377) it is centred in `main`'s visible area.
/// Either way it keeps its size where that fits and shrinks each dimension
/// that doesn't. With no main display to move it to, `saved` is returned as
/// is - the platform then places it.
pub(super) fn onto_connected_display(
    saved: Bounds<Pixels>,
    displays: &[DisplayArea],
    main: Option<Bounds<Pixels>>,
) -> Bounds<Pixels> {
    let most_overlapped = displays
        .iter()
        .filter(|display| display.bounds.intersects(&saved))
        .max_by(|a, b| overlap_area(a.bounds, saved).total_cmp(&overlap_area(b.bounds, saved)));
    if let Some(display) = most_overlapped {
        return clamped_into(saved, display.visible);
    }
    let Some(main) = main else {
        return saved;
    };
    let size = saved.size.min(&main.size);
    let origin = Point::new(
        main.origin.x + (main.size.width - size.width) / 2.,
        main.origin.y + (main.size.height - size.height) / 2.,
    );
    Bounds::new(origin, size)
}

/// How much of `a` and `b` overlap, in square pixels.
fn overlap_area(a: Bounds<Pixels>, b: Bounds<Pixels>) -> f32 {
    let overlap = a.intersect(&b);
    f32::from(overlap.size.width) * f32::from(overlap.size.height)
}

/// `frame` moved the least distance that puts it wholly inside `area`, after
/// shrinking any dimension larger than `area`'s.
fn clamped_into(frame: Bounds<Pixels>, area: Bounds<Pixels>) -> Bounds<Pixels> {
    let size = frame.size.min(&area.size);
    let origin = Point::new(
        frame
            .origin
            .x
            .clamp(area.origin.x, area.origin.x + area.size.width - size.width),
        frame.origin.y.clamp(
            area.origin.y,
            area.origin.y + area.size.height - size.height,
        ),
    );
    Bounds::new(origin, size)
}

/// The geometry a save records, from a live window's outer `frame`
/// (`window.bounds()`) and its `content` size (`window.viewport_size()`): the
/// frame's top-left origin, which is where `open_window` places the frame, with
/// the content size, which is what `WindowBounds::Windowed` sizes. On macOS the
/// frame includes the title bar, so saving its size grew each restored window
/// by the title bar's height on every relaunch (Fernrohr#51).
pub(super) fn restorable_bounds(frame: Bounds<Pixels>, content: Size<Pixels>) -> Bounds<Pixels> {
    Bounds::new(frame.origin, content)
}

/// A live window's [`WindowLayout`], as both save sites record it: its
/// [`restorable_bounds`] and [`workspace_contexts`].
pub(super) fn layout_from_window(window: &mut Window, cx: &mut App) -> WindowLayout {
    let bounds = restorable_bounds(window.bounds(), window.viewport_size());
    let mut live = workspace_contexts(window, cx);
    live.display_uuid = window
        .display(cx)
        .and_then(|display| display_uuid(display.as_ref()));
    layout_from_bounds(bounds, live)
}

/// Task 2.2's save side: `contexts` is the live window's own `WindowMode::Workspace`
/// list (empty for a `Picker`-mode window, which has none yet), read by
/// [`workspace_contexts`] just before this is called. `panels` stays empty - turning
/// a window's actual open panels into `PanelDescriptor`s is a later change's job; on
/// restore, `contexts` alone is enough to reconnect every context a window used
/// (the spec's "Multi-context window restored" scenario), even before that job lands.
pub(super) fn layout_from_bounds(bounds: Bounds<Pixels>, live: LiveWorkspace) -> WindowLayout {
    WindowLayout {
        width: f32::from(bounds.size.width),
        height: f32::from(bounds.size.height),
        x: Some(f32::from(bounds.origin.x)),
        y: Some(f32::from(bounds.origin.y)),
        contexts: live.contexts,
        panels: Vec::new(),
        resource_panel_width: live.resource_width.map(f32::from),
        display_uuid: live.display_uuid,
    }
}

/// What a save reads off a live window beyond its geometry.
#[derive(Default)]
pub(super) struct LiveWorkspace {
    pub(super) contexts: Vec<String>,
    pub(super) resource_width: Option<Pixels>,
    /// The UUID of the display the window is on (#429).
    pub(super) display_uuid: Option<String>,
}

/// The live contexts a window uses, read back through its `Root` - empty for a
/// `Picker`-mode window (nothing to save yet) or one whose `Root`/`MainWindow` can't
/// be found (shouldn't happen for a window this module opened, but geometry alone is
/// still worth saving over failing the whole snapshot).
pub(super) fn workspace_contexts(window: &mut Window, cx: &mut App) -> LiveWorkspace {
    let Some(Some(root)) = window.root::<Root>() else {
        return LiveWorkspace::default();
    };
    let Ok(main_window) = root.read(cx).view().clone().downcast::<MainWindow>() else {
        return LiveWorkspace::default();
    };
    let main_window = main_window.read(cx);
    LiveWorkspace {
        contexts: main_window.contexts(),
        resource_width: main_window.resource_width(),
        display_uuid: None,
    }
}

/// Refreshes the saved dock arrangement of the main window `window` holds, from
/// its dock as last drawn - see [`MainWindow::save_dock_layout`] for why the
/// `LayoutChanged` save alone is not enough. A no-op for any other window.
pub(super) fn save_window_dock_layout(window: &mut Window, cx: &mut App) {
    let Some(Some(root)) = window.root::<Root>() else {
        return;
    };
    let Ok(main_window) = root.read(cx).view().clone().downcast::<MainWindow>() else {
        return;
    };
    main_window.update(cx, |main_window, cx| main_window.save_dock_layout(cx));
}

/// Remembers a closing main window's layout so `save` still writes it after the window
/// is gone (see [`ClosedWindowLayouts`]).
///
/// Only the *last* main window is recorded. A window closed while others stay open
/// is one the user is done with, so it's dropped rather than restored at the next
/// launch. The last one is recorded because closing it quits the app
/// (`QuitMode::LastWindowClosed`) before `save` can read any open window.
pub(super) fn record_closing_layout(window_id: WindowId, window: &mut Window, cx: &mut App) {
    if other_open_main_windows(window_id, cx) > 0 {
        if cx.has_global::<ClosedWindowLayouts>() {
            cx.global_mut::<ClosedWindowLayouts>().0.remove(&window_id);
        }
        return;
    }
    let layout = layout_from_window(window, cx);
    if !cx.has_global::<ClosedWindowLayouts>() {
        cx.set_global(ClosedWindowLayouts::default());
    }
    cx.global_mut::<ClosedWindowLayouts>()
        .0
        .insert(window_id, layout);
}

/// Whether `handle` is a main (workspace or picker) window - one with a
/// layout worth saving, unlike Settings, Tunnels or About.
pub(crate) fn is_main_window(handle: AnyWindowHandle, cx: &App) -> bool {
    handle
        .downcast::<Root>()
        .and_then(|root| root.read(cx).ok())
        .is_some_and(|root| root.view().clone().downcast::<MainWindow>().is_ok())
}

/// How many main (workspace or picker) windows other than `except` are open.
pub(super) fn other_open_main_windows(except: WindowId, cx: &App) -> usize {
    cx.windows()
        .into_iter()
        .filter(|handle| handle.window_id() != except)
        .filter(|handle| is_main_window(*handle, cx))
        .count()
}

/// Closes `window` the way its close button does. `remove_window` skips the
/// platform's should-close hook, so a main window's dock arrangement is saved
/// and its layout recorded here first, as that hook does - "Close Window?"'s
/// confirm closes through here (#341); other windows (Tunnels, About) have no
/// layout to keep. Never call it inside the window's `MainWindow` update: the
/// save reads it (#135), which is why `Cmd-W` defers it.
pub(crate) fn close_window(window: &mut Window, cx: &mut App) {
    let is_main = window.root::<Root>().flatten().is_some_and(|root| {
        root.read(cx)
            .view()
            .clone()
            .downcast::<MainWindow>()
            .is_ok()
    });
    if is_main {
        save_window_dock_layout(window, cx);
        record_closing_layout(window.window_handle().window_id(), window, cx);
    }
    window.remove_window();
}

/// How many contexts the window currently uses, read live from its `MainWindow` - 1
/// for a picker-mode window or one this module didn't open. Read, not cached: the
/// count changes on add and disconnect, and dock panels are drawn after
/// `MainWindow`'s own render has returned, so reading it here never re-enters it.
pub(crate) fn window_context_count(window: &mut Window, cx: &App) -> usize {
    let Some(Some(root)) = window.root::<Root>() else {
        return 1;
    };
    let Ok(main_window) = root.read(cx).view().clone().downcast::<MainWindow>() else {
        return 1;
    };
    main_window.read(cx).contexts().len().max(1)
}

/// The contexts the window drawing a dock panel holds, in the window's order -
/// what a typed label Logs panel's context control offers
/// (`selector-logs-context-picker`). Empty for a picker-mode window or one this
/// module didn't open. Read, not cached, as [`window_context_count`] is.
pub(crate) fn window_contexts(window: &mut Window, cx: &App) -> Vec<String> {
    let Some(Some(root)) = window.root::<Root>() else {
        return Vec::new();
    };
    let Ok(main_window) = root.read(cx).view().clone().downcast::<MainWindow>() else {
        return Vec::new();
    };
    main_window.read(cx).contexts()
}

/// A saved Resource panel width, clamped to the range its divider allows; the
/// default when the layout has none.
pub(super) fn restored_resource_width(layout: &WindowLayout) -> Pixels {
    layout
        .resource_panel_width
        .map(px)
        .map(|width| width.clamp(RESOURCE_PANEL_MIN_WIDTH, RESOURCE_PANEL_MAX_WIDTH))
        .unwrap_or(RESOURCE_PANEL_WIDTH)
}

/// Builds the workspace dock for `context_name` and opens its first panel:
/// Pods, the default view for a freshly connected cluster. Every later panel
/// goes through `MainWindow::open_target`, which reuses this dock - and the
/// window's `ClusterSession` - rather than rebuilding either.
pub(super) fn build_workspace(
    context_name: String,
    connection_count: usize,
    window: &mut Window,
    cx: &mut App,
) -> (
    Entity<DockArea>,
    Rc<DockSkin>,
    PanelScope,
    (PanelId, nav::OpenedPanel),
) {
    let (dock_area, dock_skin) = DockSkin::dock_area("main", Some(1), window, cx);
    // Always draw a tab strip, even for a group of one panel. gpui-kit 0.7
    // (`dock/tab_panel.rs`) draws a lone panel's group as `render_title`, a
    // title bar that registers no `drag_over`/`on_drop` - the drop targets live
    // only in `render_tabs`, on each tab and on the strip's empty space - so a
    // tab dropped on a lone group's title did nothing. The strip also keeps a
    // lone panel looking like the tab it is. Revisit once `render_title` takes
    // drops upstream.
    dock_skin.set_panel_style(gpui_kit::component::dock::PanelStyle::TabBar, cx);
    let scope = PanelScope {
        connection_count,
        ..PanelScope::new(NavTarget::pods(), context_name)
    };
    // Returned so the window records it in `open_panels` like any other: a
    // window that opened Pods at startup must still recognise Pods as open,
    // or the first click on the Pod row would duplicate it (spec 9.3). The
    // scope comes back too, so the key is derived from the very scope the panel
    // was built with rather than restated beside it.
    let first = dock_area.update(cx, |area, cx| {
        nav::add_panel(area, &scope, None, window, cx)
    });
    (dock_area, dock_skin, scope, first)
}

/// Every context a restored (non-empty) layout's workspace should reconnect, in the
/// order the window used them: `layout.contexts` when it says anything, otherwise
/// (`window-context-bar` design.md decision 3, an older file with no `contexts` at
/// all) the distinct `cluster_context`s named by its saved panels, first-seen order.
/// Empty for a layout with no restorable panels - that window opens in `Picker` mode.
pub(super) fn restored_contexts(layout: &WindowLayout) -> Vec<String> {
    if !layout.contexts.is_empty() {
        return layout.contexts.clone();
    }
    let mut contexts = Vec::new();
    for descriptor in restorable_panels(layout) {
        let context_name = match descriptor {
            PanelDescriptor::Pods {
                cluster_context, ..
            }
            | PanelDescriptor::Logs {
                cluster_context, ..
            } => cluster_context,
            PanelDescriptor::Unknown => continue,
        };
        if !contexts.contains(context_name) {
            contexts.push(context_name.clone());
        }
    }
    contexts
}

#[cfg(test)]
mod tests;
