//! Owns the Connections window's singleton lifecycle (open-or-focus, as the
//! Tunnel Manager's) and its state: the selected row, the cached tunnel names,
//! and what keeps the list live.
//!
//! Live updates: the window observes the [`ClusterRegistry`] global, which
//! notifies on every hold, release and session change, and - since a state change
//! notifies only its own [`ClusterConnection`] - each listed context's
//! connection too, rebuilt whenever the registry changes. Tunnel names are read
//! only on construction and on [`TunnelsRevision`], never from `render`. The
//! one timer redraws every [`CONNECTIONS_AGE_TICK`] while a row shows how long
//! a client-scoped allowance has been held, and stops once none does.
//!
//! Selection is by context name, so it stays on its row as others come and go;
//! when its row closes it moves to the row now in its place. It moves only with
//! the arrow keys and clicks - hover does nothing.

use super::rows::{ConnectionRow, TunnelNames, rows};
use crate::consts::CONNECTIONS_AGE_TICK;
use crate::k8s::cluster::connection::ClusterConnection;
use crate::k8s::cluster::session::ClusterRegistry;
use crate::ui::step_index::step_index;
use crate::ui::tunnels::TunnelsRevision;
use crate::util::single_window;
use gpui_kit::component::Root;
use gpui_kit::*;

/// The Connections kind of [`single_window`].
struct ConnectionsKind;

/// Opens the Connections window, or brings the open one forward, with its list
/// focused. Reached from `connections.open` (palette, Window menu, status menu,
/// key) and from `connect_context` after an agent's approved connection.
pub(crate) fn open_or_focus(cx: &mut App) {
    open_or_focus_then(cx, |_, _| {});
}

/// [`open_or_focus`], then `then` with the window once it is up: at once for
/// an open window, after it opens otherwise.
pub(crate) fn open_or_focus_then(
    cx: &mut App,
    then: impl FnOnce(WindowHandle<Root>, &mut App) + 'static,
) {
    if let Some(handle) = single_window::handle::<ConnectionsKind>(cx) {
        let _ = handle.update(cx, |root, window, cx| {
            window.activate_window();
            if let Ok(view) = root.view().clone().downcast::<ConnectionsWindow>() {
                let focus = view.read(cx).focus_handle.clone();
                window.focus(&focus, cx);
            }
        });
        then(handle, cx);
        return;
    }
    let options = WindowOptions {
        app_id: Some(crate::consts::APP_ID.into()),
        titlebar: Some(TitlebarOptions {
            title: Some("Connections".into()),
            ..Default::default()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            crate::consts::CONNECTIONS_WINDOW_SIZE,
            cx,
        ))),
        window_min_size: Some(crate::consts::CONNECTIONS_WINDOW_MIN_SIZE),
        ..Default::default()
    };
    single_window::open::<ConnectionsKind, _>(
        "Connections",
        options,
        |window, cx| {
            crate::ui::theme::watch_window(window, cx);
            let view = cx.new(ConnectionsWindow::new);
            let focus = view.read(cx).focus_handle.clone();
            window.focus(&focus, cx);
            view
        },
        then,
        cx,
    );
}

/// Selects `context`'s row in the open Connections window, if it has one.
pub(crate) fn select_context(context: &str, cx: &mut App) {
    if let Some(view) = view(cx) {
        view.update(cx, |this, cx| this.select(context, cx));
    }
}

/// The open window's view.
fn view(cx: &mut App) -> Option<Entity<ConnectionsWindow>> {
    let handle = single_window::handle::<ConnectionsKind>(cx)?;
    handle
        .update(cx, |root, _, _| {
            root.view().clone().downcast::<ConnectionsWindow>().ok()
        })
        .ok()
        .flatten()
}

/// Test-only: the open window's view.
#[cfg(test)]
pub(super) fn test_view(cx: &mut App) -> Option<Entity<ConnectionsWindow>> {
    view(cx)
}

/// Test-only: the open window.
#[cfg(test)]
pub(super) fn test_handle(cx: &App) -> Option<WindowHandle<Root>> {
    single_window::handle::<ConnectionsKind>(cx)
}

pub(super) struct ConnectionsWindow {
    tunnels: TunnelNames,
    /// The selected row's context.
    pub(super) selected: Option<String>,
    /// The listed contexts as of the last change, in order: where a vanished
    /// selection's neighbour is.
    listed: Vec<String>,
    pub(super) focus_handle: FocusHandle,
    /// Redraws while a row shows an allowance's age; dropping it stops it.
    age_tick: Option<Task<()>>,
    _connections: Vec<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl ConnectionsWindow {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut subscriptions = vec![
            cx.observe_global::<ClusterRegistry>(|this, cx| this.sync(cx)),
            cx.observe_global::<TunnelsRevision>(|this, cx| {
                this.load_tunnels();
                cx.notify();
            }),
        ];
        // A tunnel starting or stopping waiting shows or hides a row's Proceed
        // and Cancel.
        if let Some(confirmations) = crate::tunnel::manual::ManualConfirmations::entity(cx) {
            subscriptions.push(cx.observe(&confirmations, |_, _, cx| cx.notify()));
        }
        let mut this = Self {
            tunnels: TunnelNames::default(),
            selected: None,
            listed: Vec::new(),
            focus_handle: cx.focus_handle(),
            age_tick: None,
            _connections: Vec::new(),
            _subscriptions: subscriptions,
        };
        this.load_tunnels();
        this.sync(cx);
        this
    }

    fn load_tunnels(&mut self) {
        let path = crate::util::paths::preference_dir().join("tunnels.toml");
        let (choices, bindings) = crate::ui::picker::load_tunnels(&path);
        self.tunnels = TunnelNames { choices, bindings };
    }

    /// The listed rows, read from the registry now.
    pub(super) fn rows(&self, cx: &App) -> Vec<ConnectionRow> {
        rows(cx, &self.tunnels)
    }

    /// The selected row, if one is.
    pub(super) fn selected_row(&self, cx: &App) -> Option<ConnectionRow> {
        let selected = self.selected.as_deref()?;
        self.rows(cx)
            .into_iter()
            .find(|row| row.context == selected)
    }

    /// The registry or a connection changed: watch the connections now listed,
    /// keep the selection on a row that exists, and redraw.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        let connections: Vec<Entity<ClusterConnection>> = rows
            .iter()
            .filter_map(|row| ClusterRegistry::existing_connection(cx, &row.context))
            .collect();
        self._connections = connections
            .iter()
            .map(|connection| cx.observe(connection, |_, _, cx| cx.notify()))
            .collect();
        self.ensure_age_tick(rows.iter().any(ConnectionRow::shows_age), cx);
        let contexts: Vec<String> = rows.into_iter().map(|row| row.context).collect();
        let still_listed = self
            .selected
            .as_ref()
            .is_some_and(|selected| contexts.contains(selected));
        if !still_listed {
            let at = self
                .selected
                .as_ref()
                .and_then(|selected| self.listed.iter().position(|c| c == selected))
                .unwrap_or(0);
            self.selected = contexts
                .get(at.min(contexts.len().saturating_sub(1)))
                .cloned();
        }
        self.listed = contexts;
        cx.notify();
    }

    /// Starts the age tick when a row shows an allowance's age and none is
    /// running, or stops it once no row does. Called on every [`Self::sync`],
    /// so the tick never outlives the rows that need it.
    fn ensure_age_tick(&mut self, needed: bool, cx: &mut Context<Self>) {
        if !needed {
            self.age_tick = None;
            return;
        }
        if self.age_tick.is_some() {
            return;
        }
        self.age_tick = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(CONNECTIONS_AGE_TICK).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        }));
    }

    /// Test-only: whether the age tick is running.
    #[cfg(test)]
    pub(super) fn ticks_age(&self) -> bool {
        self.age_tick.is_some()
    }

    /// Selects `context`'s row. Not checked against the list: a row just added
    /// reaches it on the registry's own notification, which comes after the
    /// caller's update, and a selection with no row falls back in [`Self::sync`].
    pub(super) fn select(&mut self, context: &str, cx: &mut Context<Self>) {
        self.selected = Some(context.to_string());
        cx.notify();
    }

    /// Moves the selection `delta` rows, within the list - the arrow keys.
    pub(super) fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let at = self
            .selected
            .as_ref()
            .and_then(|selected| self.listed.iter().position(|c| c == selected))
            .unwrap_or(0);
        let Some(next) = step_index(self.listed.len(), at, delta) else {
            return;
        };
        self.selected = Some(self.listed[next].clone());
        cx.notify();
    }
}

impl Focusable for ConnectionsWindow {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
