//! Where a click on a notification goes (`desktop-notifications` D3),
//! decided on the main thread when the click arrives, not when the
//! notification was posted: a window may have closed since.
//!
//! A pending item's window comes first, then an open window holding its
//! context, then the active or first main window. With none open, Fernrohr
//! only comes to the front: a click never reopens a window, which would bring
//! the last one back with its contexts. A stale notification - its item
//! resolved, or from an earlier launch - only brings Fernrohr to the front.

use super::FocusTarget;
use gpui_kit::{AnyWindowHandle, App};

/// Handles a click on the notification `id`.
pub(super) fn clicked(id: &str, cx: &mut App) {
    match super::attention::target_for(id, cx) {
        Some(target) => focus(&target, cx),
        None => cx.activate(true),
    }
}

/// Brings Fernrohr to the front with `target`'s window, or the best open
/// stand-in, focused.
pub(super) fn focus(target: &FocusTarget, cx: &mut App) {
    match window_for(target, cx) {
        Some(window) => crate::util::shell::focus_window(window, cx),
        None => cx.activate(true),
    }
}

/// The open window a click on `target` focuses, if any.
fn window_for(target: &FocusTarget, cx: &App) -> Option<AnyWindowHandle> {
    let open = cx.windows();
    let is_open =
        |window: &AnyWindowHandle| open.iter().any(|w| w.window_id() == window.window_id());
    if let Some(window) = target.window.filter(is_open) {
        return Some(window);
    }
    if let Some(context) = &target.context
        && let Some((window, _)) = crate::util::shell::windows_holding(context, cx)
            .into_iter()
            .next()
    {
        return Some(window);
    }
    let is_main = |window: &AnyWindowHandle| crate::util::shell::is_main_window(*window, cx);
    cx.active_window()
        .filter(is_main)
        .or_else(|| open.iter().copied().find(is_main))
}
