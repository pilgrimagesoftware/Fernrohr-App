//! A window's two modes - the cluster picker or a connected workspace - and opening a window and wiring up the view it starts in.

use super::*;

/// A window's body: the cluster picker (no connected context yet) or a connected
/// workspace. A window opens in `Picker` whenever it has no restored panels, per the
/// `cluster-picker` and `app-shell` specs.
// One per window, held in place and never in a collection, so the gap between
// the two variants' sizes costs nothing; boxing the workspace would only add an
// indirection to every access.
#[allow(clippy::large_enum_variant)]
pub(super) enum WindowMode {
    Picker(Entity<crate::ui::picker::ClusterPicker>),
    Workspace {
        dock_area: Entity<DockArea>,
        /// Keeps the dock's renderer alive. The default skin uses GPUI focus
        /// state for active panel chrome and provides its zoom control.
        _dock_skin: Rc<DockSkin>,
        /// Every context this window uses, in the order they were added
        /// (`window-context-bar` design.md decision 1). A restored window can
        /// already carry more than one; adding a second interactively (the "+"
        /// control, section 3) is still that change's own later sections' job.
        /// `connection_count` (how many cluster connections the window holds,
        /// which section 10.1's title bar reads) is always `contexts.len()`
        /// rather than a field of its own, so the two can never disagree.
        contexts: Vec<String>,
        /// Index into `contexts` naming which one the Resource panel's cluster
        /// dropdown currently shows, and which one a window-wide action (like
        /// `SetContextTunnel`) applies to. Always `0` while `contexts` has one
        /// entry.
        active: usize,
        /// The discovered-kind list in the window's left edge. It reads the
        /// same `ClusterSession` as `dock_area`, so picking a kind opens a
        /// panel without reconnecting.
        resource_panel: Entity<crate::ui::resource_panel::ResourcePanel>,
        /// Every panel this window has opened, in the order it opened them.
        /// The dock does not report which panel a `PanelId` belongs to, so
        /// this is also how a closed panel is recognised as closed.
        open_panels: Vec<OpenPanel>,
        /// What the Resource panel's row should mark. The window's most
        /// recently opened or focused kind, which is not the same as the
        /// dock's active panel once the user clicks tabs directly (section 12
        /// tracks that).
        nav: Box<NavTarget>,
        /// `connection-status-bar`: one capsule per context this window uses, shown
        /// along the workspace's bottom edge, then the add control. Absent in `Picker`
        /// mode - the picker shows its own connect progress. `contexts` and `active`
        /// above are its source of truth - every edit to either goes through
        /// [`MainWindow::sync_context_children`], which keeps the bar and the Resource
        /// panel's dropdown from disagreeing.
        status_bar: Entity<crate::ui::status_bar::StatusBarView>,
        /// The Resource panel's current width: seeded from the saved layout, updated
        /// on every divider drag, and written back by [`save`].
        resource_width: Pixels,
        /// Which window edge the Resource panel is on (11.2). Per window and not
        /// saved: moving it here doesn't move it in other windows or the next one.
        resource_side: crate::ui::resource_panel::ResourceSide,
        /// Whether the Resource panel is collapsed to a strip on its edge (11.3).
        /// Per window and not saved; a new window always starts expanded.
        resource_collapsed: bool,
        /// The dock panel that last held focus. A new panel opened while focus is
        /// outside the dock - the Resource panel, the palette - joins this one's
        /// tab group, as it would have joined the focused group.
        last_focused_panel: Option<PanelId>,
        /// Re-scopes the panels following a namespace set when the sets change
        /// (`namespace-set-reference` D4); dropped with the workspace.
        _follow_sets: Subscription,
    },
}

/// Opens one window, in `Picker` mode if `layout` has no restorable contexts, or
/// directly into a connected workspace (seeded from the restored layout's contexts)
/// otherwise.
///
/// The window opens on a later main-thread turn (gpui-kit 0.13); the task
/// resolves to it. Dropping the task cancels the window, so a caller with no
/// use for the handle detaches it.
#[must_use = "dropping the task cancels the window"]
pub fn open_window(cx: &mut App, layout: WindowLayout) -> Task<Result<AnyWindowHandle>> {
    // A main window opening ends quiet mode (#236), if the app was quiet.
    super::quiet::leave(cx);
    let Placement { bounds, display } = window_placement(&layout, cx);
    let contexts = restored_contexts(&layout);
    let resource_width = restored_resource_width(&layout);
    // Fully qualified: `util::shell` re-exports this function as `open_window`.
    let request = gpui_kit::open_window(
        WindowOptions {
            app_id: Some(crate::consts::APP_ID.into()),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            // The monitor the window was saved on, when it is still connected (#429).
            display_id: display,
            // A restored layout can carry a window smaller than the picker needs
            // - it is whatever size the user last left it, from before the logo
            // grew. Without a floor the picker's centred column overflows and the
            // logo is clipped off the top.
            window_min_size: Some(crate::ui::picker::MIN_WINDOW_SIZE),
            // The window draws its own top bar (`ui::toolbar`): a transparent
            // titlebar whose drag the app owns, so AppKit doesn't also treat it
            // as a move region. The title still names the window in the Window
            // menu and the accessibility tree (`window-title-and-menu` design.md
            // decisions 2 and 3).
            titlebar: Some(crate::ui::toolbar::titlebar_options(
                window_title::initial_title(&contexts).into(),
            )),
            app_owns_titlebar_drag: true,
            ..Default::default()
        },
        cx,
        move |window, cx| {
            crate::ui::theme::watch_window(window, cx);

            let window_id = window.window_handle().window_id();
            window.on_window_should_close(cx, move |window, cx| {
                if !super::tabs::close_requested(window, cx) {
                    return false;
                }
                save_window_dock_layout(window, cx);
                record_closing_layout(window_id, window, cx);
                true
            });

            let view = cx.new(|cx| {
                let mut view = MainWindow {
                    mode: WindowMode::Picker(
                        cx.new(|cx| crate::ui::picker::ClusterPicker::new(window, cx)),
                    ),
                    focus_handle: cx.focus_handle(),
                    tab_menu: Default::default(),
                };
                let WindowMode::Picker(picker) = &view.mode else {
                    unreachable!("just constructed a picker-mode window")
                };
                watch_picker(picker, window, cx);
                view.register_unavailable_reasons(cx);
                cx.observe_window_bounds(window, |_, _, cx| schedule_save(cx))
                    .detach();
                crate::ui::accent::watch_activation(window, cx);
                if !contexts.is_empty() {
                    view.enter_workspace(contexts, window, cx);
                    view.set_resource_width(resource_width);
                }
                view
            });
            view.update(cx, |view, cx| view.focus_initial(window, cx));
            view
        },
    );
    cx.spawn(async move |_| Ok(request.await?.0))
}

/// Subscribes so a successful connect on `picker` swaps this window into
/// `Workspace` mode and arms [`watch_workspace`] on the new dock.
pub(super) fn watch_picker(
    picker: &Entity<crate::ui::picker::ClusterPicker>,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    cx.subscribe_in(
        picker,
        window,
        |this: &mut MainWindow, _picker, event, window, cx| {
            let crate::ui::picker::PickerEvent::Connected { context_name, .. } = event;
            this.enter_workspace(vec![context_name.clone()], window, cx);
            this.focus_displayed_panel(window, cx);
        },
    )
    .detach();
}

/// Subscribes to `dock_area`'s layout changes: saving the arrangement, keeping
/// focus on a panel, and - once the last panel has closed - focusing the
/// Resource panel, with the window still connected (`app-shell`'s "closing
/// the last panel keeps the window connected").
pub(super) fn watch_workspace(
    dock_area: &Entity<DockArea>,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    cx.subscribe_in(
        dock_area,
        window,
        |this: &mut MainWindow, dock_area, event, window, cx| {
            if !matches!(event, DockEvent::LayoutChanged) {
                return;
            }
            // Task 2.2: keyed by every context the window uses (`context_lifecycle::
            // dock_layout_key`), not just the first - a single-context window's key is
            // still its bare context name, so this is the same save it always was for
            // that case, and a new one for a multi-context window (design.md decision 3
            // predates task 2.2's fuller persistence; see that task's own note on why).
            this.save_dock_layout(cx);
            this.keep_focus_on_a_panel(dock_area, window, cx);
            this.forget_closed_panels(dock_area, cx);
            // With its last panel closed the window stays connected (`tab-close-
            // buttons` 4.1): the picker returns only when the last context is
            // disconnected. The Resource panel takes focus, so the next kind
            // is a keystroke away.
            if dock_area.read(cx).is_empty(DockPlacement::Center, cx) {
                this.focus_resource_panel(window, cx);
            }
        },
    )
    .detach();
}

impl MainWindow {
    /// Files a workspace window's dock arrangement in [`SavedDockLayouts`],
    /// under every context it uses (`context_lifecycle::dock_layout_key`).
    /// A no-op for a picker window, which has no dock.
    ///
    /// The dump reads each split's measured sizes, so it is only as good as
    /// the last frame. `LayoutChanged` fires from the edit itself, before any
    /// frame has laid the edit out: a split it just created dumps its slots as
    /// the 100px placeholder (`PANEL_MIN_SIZE`), and the first layout pass's
    /// rescale to fill the container emits nothing. So this also runs
    /// whenever the workspace is persisted ([`super::persist::save`], and a
    /// window closing), when the dock has been drawn as the user sees it.
    pub(super) fn save_dock_layout(&self, cx: &mut App) {
        let WindowMode::Workspace {
            dock_area,
            contexts,
            ..
        } = &self.mode
        else {
            return;
        };
        if !cx.has_global::<SavedDockLayouts>() {
            return;
        }
        let key = context_lifecycle::dock_layout_key(contexts);
        let state = dock_area.read(cx).dump(cx);
        cx.global_mut::<SavedDockLayouts>().0.insert(key, state);
    }
}

#[cfg(test)]
mod tests;
