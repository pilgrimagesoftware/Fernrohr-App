//! Quiet mode (#236, macOS): closing the last window no longer quits. The app
//! disconnects everything it had connected, as quitting would, and runs on in
//! the menu bar - its MCP server still serving unless the background setting
//! (`ui::background_mcp`) says to stop it. Quit stays the only way out.
//!
//! - [`enter`]: the last window closed. Each window's holds were already
//!   released as it closed, which drops every session no agent holds - its
//!   connection, watches and tunnel. A session an agent holds stays, with its
//!   tunnel, so the agent's reads keep answering (`mcp-connections` design
//!   decision 5). What's left is the app-wide port-forwards, stopped here, any
//!   other `ssh`/command forward still alive, killed here while the ones open
//!   sessions use are spared, and the MCP server, stopped only with the setting off -
//!   which ends the agents' sessions, and so their holds. The workspace is
//!   saved now, not only at quit, so a kill while quiet loses nothing.
//! - [`leave`]: a main window is opening. It starts the MCP server again if it
//!   was stopped, and forgets the closed window's layout: from here the open
//!   windows are what quit saves.
//! - [`reopen`]: the Dock icon, a status menu item or an agent needs a window.
//!   It opens the main window that closed last, as launch restores one, or a
//!   default window when there's none.
//!
//! On Linux and Windows the app still quits with its last window (#336 is
//! their tray), so none of this is installed there; [`QUIET_MODE`] says which.

use super::*;
use crate::config::ui::BackgroundMcp;
use crate::k8s::cluster::port_forwards::PortForwards;
use futures_util::future::{FutureExt as _, Shared};

/// Whether this platform keeps running with no window open (macOS), rather
/// than quitting with the last one.
pub const QUIET_MODE: bool = cfg!(target_os = "macos");

/// How the app quits on this platform: only when asked, with quiet mode;
/// with its last window otherwise.
pub fn quit_mode() -> QuitMode {
    if QUIET_MODE {
        QuitMode::Explicit
    } else {
        QuitMode::LastWindowClosed
    }
}

/// Opens a main window connected to `context` - what a context in the status
/// menu's Contexts submenu does.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = shell, no_json)]
pub struct OpenContextWindow {
    pub context: String,
}

/// What quiet mode does outside the app's own state: start and stop the MCP
/// endpoint, and kill this run's leftover forwards. The real ones in the app;
/// stand-ins in tests, which must neither bind the endpoint nor sweep the
/// user's pidfile directory.
#[derive(Clone, Copy)]
pub struct Hooks {
    pub start_mcp: fn(&mut App),
    pub stop_mcp: fn(&mut App),
    /// Kills this run's leftover forwards, sparing the pids given: the ones
    /// open sessions still use.
    pub kill_forwards: fn(&[u32]),
}

impl Hooks {
    /// The app's own: the MCP endpoint and `util::pidfile`'s quit-time kill.
    pub fn app() -> Self {
        Self {
            start_mcp: crate::mcp::start,
            stop_mcp: crate::mcp::stop,
            kill_forwards: |spare| {
                crate::util::pidfile::kill_live_forwards_except(spare);
            },
        }
    }
}

/// Whether the app is quiet now, and what it does on the way in and out.
struct Quiet {
    active: bool,
    hooks: Hooks,
}

impl Global for Quiet {}

/// Installs quiet mode from `main`, after `util::shell::init`, whose own
/// window-closed observer releases a closing window's holds first: the
/// app-wide handlers, and - where [`QUIET_MODE`] holds - entering quiet mode
/// when the last window closes.
pub fn init(hooks: Hooks, cx: &mut App) {
    register_handlers(hooks, cx);
    if QUIET_MODE {
        install(cx);
    }
}

/// The app-wide handlers, and the hooks quiet mode uses.
pub(super) fn register_handlers(hooks: Hooks, cx: &mut App) {
    cx.set_global(Quiet {
        active: false,
        hooks,
    });
    cx.on_action(|action: &OpenContextWindow, cx: &mut App| {
        open_context_window(&action.context, cx).detach_and_log_err(cx);
    });
}

/// Enters quiet mode whenever the last window closes. Apart from [`init`] so
/// tests can install it on any platform.
pub(super) fn install(cx: &mut App) {
    cx.on_window_closed(|cx, _| {
        // GPUI drops the closed window from `cx.windows()` before observers run.
        if cx.windows().is_empty() {
            enter(cx);
        }
    })
    .detach();
}

/// Whether the app is in quiet mode: running with no window.
pub fn is_quiet(cx: &App) -> bool {
    cx.try_global::<Quiet>().is_some_and(|quiet| quiet.active)
}

/// The hooks [`init`] was given, or none outside quiet mode.
fn hooks(cx: &App) -> Option<Hooks> {
    cx.try_global::<Quiet>().map(|quiet| quiet.hooks)
}

/// The last window closed: disconnect what's left, save the workspace, and
/// stop the MCP server if the setting says to.
pub(super) fn enter(cx: &mut App) {
    if let Some(forwards) = PortForwards::existing(cx) {
        forwards.update(cx, |forwards, cx| {
            forwards.stop_all(cx);
        });
    }
    let Some(hooks) = hooks(cx) else {
        return;
    };
    // A session still open now is an agent's, and its tunnel is in use (#367),
    // so its forward is spared. Every other forward went with its session;
    // this catches one anything else still held, as quitting does.
    let spare = crate::k8s::cluster::session::ClusterRegistry::forward_pids_in_use(cx);
    (hooks.kill_forwards)(&spare);
    if let Some(path) = cx.try_global::<WorkspacePath>().map(|path| path.0.clone()) {
        save(cx, &path);
    }
    if crate::ui::background_mcp::current(cx) == BackgroundMcp::StopWithLastWindow {
        (hooks.stop_mcp)(cx);
    }
    if cx.has_global::<Quiet>() {
        cx.global_mut::<Quiet>().active = true;
    }
    log::info!("last window closed; running in the menu bar");
}

/// A main window is about to open: the app leaves quiet mode, starting the MCP
/// server again if it was stopped, and the window that closed last is no
/// longer what quit restores. A no-op unless quiet.
pub(super) fn leave(cx: &mut App) {
    if !is_quiet(cx) {
        return;
    }
    cx.global_mut::<Quiet>().active = false;
    if cx.has_global::<ClosedWindowLayouts>() {
        cx.global_mut::<ClosedWindowLayouts>().0.clear();
    }
    if let Some(hooks) = hooks(cx) {
        (hooks.start_mcp)(cx);
    }
}

/// Opens the main window that closed last - launch's restore of it - or a
/// default window when none has, and brings the app forward with it focused.
/// For the Dock icon and the status menu: the user's own actions. An agent
/// that needs a window gets [`ensure_main_window`]'s, which restores no
/// contexts.
#[must_use = "dropping the task cancels the window"]
pub fn reopen(cx: &mut App) -> Task<Result<AnyWindowHandle>> {
    let layout = take_last_closed(cx).unwrap_or_default();
    let request = open_window(cx, layout);
    forward_once_open(request, cx)
}

/// Opens a main window connected to `context`, and brings it forward. It
/// takes the size and position of the main window that closed last, if one
/// did, so a window opened from the status menu comes back where the user
/// left the previous one rather than at the default size (#350).
#[must_use = "dropping the task cancels the window"]
pub fn open_context_window(context: &str, cx: &mut App) -> Task<Result<AnyWindowHandle>> {
    let layout = context_window_layout(context, take_last_closed(cx));
    let request = open_window(cx, layout);
    forward_once_open(request, cx)
}

/// Brings the window `request` opens forward once it is open.
fn forward_once_open(
    request: Task<Result<AnyWindowHandle>>,
    cx: &mut App,
) -> Task<Result<AnyWindowHandle>> {
    cx.spawn(async move |cx| {
        let handle = request.await?;
        cx.update(|cx| bring_forward(handle, cx));
        Ok(handle)
    })
}

/// The layout for a window on `context` alone: `last_closed`'s geometry and
/// Resource panel width when there is one, otherwise the default. Its contexts
/// and panels are not carried over - the window is for `context`.
pub(super) fn context_window_layout(
    context: &str,
    last_closed: Option<WindowLayout>,
) -> WindowLayout {
    WindowLayout {
        contexts: vec![context.to_string()],
        ..geometry_layout(last_closed)
    }
}

/// `last_closed`'s size, position and Resource panel width with no contexts
/// or panels, or the default window.
pub(super) fn geometry_layout(last_closed: Option<WindowLayout>) -> WindowLayout {
    WindowLayout {
        contexts: Vec::new(),
        panels: Vec::new(),
        ..last_closed.unwrap_or_default()
    }
}

/// Removes and returns the layout of the main window that closed last, if one
/// did. Only the last main window to close is recorded
/// (`record_closing_layout`), and a main window opening forgets it (`leave`),
/// so there is at most one.
fn take_last_closed(cx: &mut App) -> Option<WindowLayout> {
    if !cx.has_global::<ClosedWindowLayouts>() {
        return None;
    }
    let closed = &mut cx.global_mut::<ClosedWindowLayouts>().0;
    let last = closed.keys().next().copied();
    last.and_then(|id| closed.remove(&id))
}

/// A main window if one is open, otherwise a new one - for an agent's
/// request that needs a window to show itself in (`mcp-connect-and-focus`).
/// Resolves to whether one is open. Requests made while one is reopening share
/// it rather than each opening a window.
///
/// The new window takes the last-closed window's place and size, but none
/// of its contexts: the user closed that window to end their access, and
/// restoring its contexts would reconnect them and give every agent a
/// window's hold on them without asking (security review 2026-12-11 S1).
/// Whatever the agent wants shown still goes through approval.
pub fn ensure_main_window(cx: &mut App) -> Task<bool> {
    let any_main = cx
        .windows()
        .into_iter()
        .any(|handle| is_main_window(handle, cx));
    if any_main {
        return Task::ready(true);
    }
    let pending = match cx.try_global::<Reopening>().and_then(|r| r.0.clone()) {
        Some(pending) => pending,
        None => {
            let layout = geometry_layout(take_last_closed(cx));
            let request = open_window(cx, layout);
            let request = forward_once_open(request, cx);
            let pending = cx
                .spawn(async move |cx| {
                    let opened = request
                        .await
                        .inspect_err(|error| log::warn!("couldn't reopen a main window: {error}"))
                        .is_ok();
                    cx.update(|cx| cx.set_global(Reopening(None)));
                    opened
                })
                .shared();
            cx.set_global(Reopening(Some(pending.clone())));
            pending
        }
    };
    cx.spawn(async move |_| pending.await)
}

/// The main window [`ensure_main_window`] is opening, if it is.
struct Reopening(Option<Shared<Task<bool>>>);

impl Global for Reopening {}

fn bring_forward(handle: AnyWindowHandle, cx: &mut App) {
    cx.activate(true);
    let _ = handle.update(cx, |_, window, _| window.activate_window());
}

#[cfg(test)]
mod tests;
