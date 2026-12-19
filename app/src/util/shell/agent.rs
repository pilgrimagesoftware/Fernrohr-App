//! The windows `agent-mcp`'s navigation tools (Fernrohr#189 section 4) act
//! on, and the two things they do there: open or focus a panel, and load a
//! saved layout. Both run on the main thread (the tools reach it through
//! `mcp::foreground`) and go through the same [`MainWindow`] methods the
//! app's own commands do - [`MainWindow::open_target_in`] and
//! [`MainWindow::load_layout`] - so an agent's request dedups, places and
//! restores exactly as the user's would.
//!
//! The agent's terminal, not Fernrohr, usually has focus when a request
//! arrives, so "the focused window" is the frontmost main window rather than
//! only the platform's active one. A tool that changes what a window shows
//! then brings Fernrohr forward with that window focused ([`focus_window`],
//! `mcp-connect-and-focus` D4), so the user sees what the agent showed them.

use super::open::ShownPanel;
use super::*;
use crate::config::saved_layouts::SavedLayout;

/// Why a navigation request found nowhere to land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NavigateError {
    /// No main window is showing a workspace.
    NoWindow,
    /// No workspace window holds the requested context.
    ContextNotHeld,
    /// Only agents hold the context, and showing it in a window - where every
    /// agent can then use it - wasn't allowed for this call: the caller asks the
    /// user, then calls again with permission.
    NeedsApproval,
}

/// Opens or focuses the panel for `target` in `context_name`, with
/// `namespaces` as its scope (empty for the context's default, as an in-app
/// open with no scope gets), in the frontmost workspace window holding that
/// context. Every other window is left as it was.
///
/// A context no window holds - one only the calling agent's session holds,
/// which its caller has already checked it may use - is added to the frontmost
/// workspace window as the add-context control does, or a window is opened on
/// it when none shows a workspace; that window then holds it too
/// (`mcp-connections` design decision 4).
///
/// Windows open on a later main-thread turn (gpui-kit 0.13), so this resolves
/// once the panel is shown.
pub(crate) fn open_panel(
    context_name: String,
    target: NavTarget,
    namespaces: Vec<String>,
    may_show_agent_only: bool,
    cx: &mut App,
) -> Task<Result<ShownPanel, NavigateError>> {
    // Checked before anything reopens: in quiet mode (#236) the window that
    // closed last comes back holding the contexts it held, and its hold would
    // otherwise pass the check below for an agent-only context the user never
    // agreed to show (review of App#521). `land` checks again, in the step that
    // shows it.
    if !may_show_agent_only && !held_by_a_window(&context_name, cx) {
        return Task::ready(Err(NavigateError::NeedsApproval));
    }
    // With no window open (quiet mode, #236), the one that closed last comes
    // back first - holding the context the agent asks for, if it held it before.
    let ensured = super::quiet::ensure_main_window(cx);
    cx.spawn(async move |cx| {
        ensured.await;
        let landing = cx.update(|cx| land(&context_name, may_show_agent_only, cx))?;
        let (handle, main) = match landing {
            Landing::Window(handle, main) => (handle, main),
            Landing::Opening(request) => {
                request.await.map_err(|_| NavigateError::NoWindow)?;
                cx.update(|cx| {
                    workspace_windows(cx)
                        .into_iter()
                        .find(|(_, main)| main.read(cx).contexts().contains(&context_name))
                })
                .ok_or(NavigateError::NoWindow)?
            }
        };
        cx.update(|cx| {
            let shown = handle
                .update(cx, |_, window, cx| {
                    main.update(cx, |main, cx| {
                        main.open_target_in(
                            target,
                            None,
                            Some(context_name),
                            namespaces,
                            OpenMode::Foreground,
                            window,
                            cx,
                        )
                    })
                })
                // The window closed between the lookup and the update.
                .map_err(|_| NavigateError::NoWindow)?
                .ok_or(NavigateError::ContextNotHeld)?;
            focus_window(handle, cx);
            Ok(shown)
        })
    })
}

/// Where [`open_panel`] shows its panel.
enum Landing {
    /// A workspace window that holds the context.
    Window(AnyWindowHandle, Entity<MainWindow>),
    /// A window opening on the context, none showing a workspace.
    Opening(Task<Result<AnyWindowHandle>>),
}

/// [`open_panel`]'s main-thread step: the window to show `context_name` in,
/// adding the context to it if it doesn't hold it yet.
fn land(
    context_name: &str,
    may_show_agent_only: bool,
    cx: &mut App,
) -> Result<Landing, NavigateError> {
    // Decided here, in the same main-thread step that adds the context to a
    // window, so no window can close between the check and the act and let an
    // agent-only context into a window unasked (review of App#435). Opening a
    // new window is reached only when no window holds the context, which this
    // check already let through.
    if !may_show_agent_only && !held_by_a_window(context_name, cx) {
        return Err(NavigateError::NeedsApproval);
    }
    let windows = workspace_windows(cx);
    let holding = windows
        .iter()
        .find(|(_, main)| main.read(cx).contexts().iter().any(|c| c == context_name))
        .cloned();
    match (holding, windows.into_iter().next()) {
        (Some((handle, main)), _) => Ok(Landing::Window(handle, main)),
        (None, Some((handle, main))) => {
            let name = context_name.to_string();
            handle
                .update(cx, |_, window, cx| {
                    main.update(cx, |main, cx| main.add_context(name, window, cx))
                })
                .map_err(|_| NavigateError::NoWindow)?;
            Ok(Landing::Window(handle, main))
        }
        (None, None) => Ok(Landing::Opening(open_window(
            cx,
            WindowLayout {
                contexts: vec![context_name.to_string()],
                ..Default::default()
            },
        ))),
    }
}

/// Whether a user window holds `context_name` - so showing it in a window gives
/// other agents nothing they didn't already have.
fn held_by_a_window(context_name: &str, cx: &App) -> bool {
    ClusterRegistry::holders(cx, context_name)
        .iter()
        .any(|holder| holder.is_window())
}

/// Loads `layout` in `mode` into the frontmost workspace window; `None` when
/// no window shows a workspace. Resolves once any window it needed is open.
pub(crate) fn load_layout(
    layout: SavedLayout,
    mode: LoadMode,
    cx: &mut App,
) -> Task<Option<LoadedLayout>> {
    let ensured = super::quiet::ensure_main_window(cx);
    cx.spawn(async move |cx| {
        ensured.await;
        cx.update(|cx| {
            let (handle, main) = workspace_windows(cx).into_iter().next()?;
            let loaded = handle
                .update(cx, |_, window, cx| {
                    main.update(cx, |main, cx| main.load_layout(layout, mode, window, cx))
                })
                .ok()?;
            focus_window(handle, cx);
            Some(loaded)
        })
    })
}

/// `connect_context`'s already-open case (`mcp-connect-and-focus` D1): brings
/// the frontmost workspace window forward if it holds `context_name`, and says
/// whether it did. `false` when it doesn't hold it, or no window shows a
/// workspace.
pub(crate) fn focus_if_held(context_name: &str, cx: &mut App) -> bool {
    let Some((handle, main)) = workspace_windows(cx).into_iter().next() else {
        return false;
    };
    if !main
        .read(cx)
        .contexts()
        .iter()
        .any(|held| held == context_name)
    {
        return false;
    }
    focus_window(handle, cx);
    true
}

/// The Connections window's Open in Window (`connections-window`): adds
/// `context_name` to the frontmost workspace window exactly as the status
/// bar's add-context control does ([`MainWindow::add_context`] - its Pods
/// panel, selected, reusing the open connection), or opens a window on it when
/// none shows a workspace, then brings that window forward. No approval: the
/// user asked for it.
pub(crate) fn open_context_in_window(context_name: String, cx: &mut App) {
    if let Some((handle, main)) = workspace_windows(cx).into_iter().next() {
        let _ = handle.update(cx, |_, window, cx| {
            main.update(cx, |main, cx| main.add_context(context_name, window, cx))
        });
        focus_window(handle, cx);
        return;
    }
    let request = open_window(
        cx,
        WindowLayout {
            contexts: vec![context_name],
            ..Default::default()
        },
    );
    cx.spawn(async move |cx| -> Result<()> {
        let handle = request.await?;
        cx.update(|cx| focus_window(handle, cx));
        Ok(())
    })
    .detach_and_log_err(cx);
}

/// Every workspace window that holds `context_name`, frontmost first, with
/// every context it shows: how the Connections window tells window holders
/// apart (App#543).
pub(crate) fn windows_holding(context_name: &str, cx: &App) -> Vec<(AnyWindowHandle, Vec<String>)> {
    workspace_windows(cx)
        .into_iter()
        .filter(|(_, main)| {
            main.read(cx)
                .contexts()
                .iter()
                .any(|held| held == context_name)
        })
        .map(|(handle, main)| (handle, main.read(cx).contexts()))
        .collect()
}

/// The Connections window's Disconnect (`connections-window`): every window
/// holding `context_name` disconnects it as its capsule's Disconnect does -
/// closing its panels, returning to the picker if it was the last - and then
/// every agent's and lingering hold is released, closing the connection.
pub(crate) fn disconnect_everywhere(context_name: &str, cx: &mut App) {
    for (handle, main) in workspace_windows(cx) {
        if !main
            .read(cx)
            .contexts()
            .iter()
            .any(|held| held == context_name)
        {
            continue;
        }
        let name = context_name.to_string();
        let _ = handle.update(cx, |_, window, cx| {
            main.update(cx, |main, cx| main.disconnect_context(name, window, cx))
        });
    }
    ClusterRegistry::release_all(cx, context_name);
}

/// Brings Fernrohr to the front with `window` focused - what a click on one of
/// its notifications does too (`notify::focus`). A window that has closed is
/// left alone.
pub(crate) fn focus_window(window: AnyWindowHandle, cx: &mut App) {
    cx.activate(true);
    let _ = window.update(cx, |_, window, _| window.activate_window());
}

/// Every main window showing a workspace, frontmost first: the platform's
/// active window, then the on-screen stacking order where the platform
/// reports one, then the rest in the order they opened.
fn workspace_windows(cx: &App) -> Vec<(AnyWindowHandle, Entity<MainWindow>)> {
    let ordered = cx
        .active_window()
        .into_iter()
        .chain(cx.window_stack().unwrap_or_default())
        .chain(cx.windows());
    let mut seen = Vec::new();
    ordered
        .filter(|handle| {
            let first = !seen.contains(&handle.window_id());
            seen.push(handle.window_id());
            first
        })
        .filter_map(|handle| {
            let root = handle.downcast::<Root>()?.read(cx).ok()?;
            let main = root.view().clone().downcast::<MainWindow>().ok()?;
            matches!(main.read(cx).mode, WindowMode::Workspace { .. }).then_some((handle, main))
        })
        .collect()
}
