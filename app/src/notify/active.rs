//! "Is Fernrohr the active application?" (`desktop-notifications` D2): the
//! one question that decides whether an item posts. Each source samples it
//! before it brings any window forward, so a request that activates a window
//! to ask in still notifies when the user was elsewhere.

use gpui_kit::App;

/// Whether Fernrohr is the active application now.
///
/// On macOS that's `NSApplication.isActive`, read on the main thread; off it,
/// or elsewhere, it's whether one of Fernrohr's windows is active, which is
/// what the platform reports when the app has focus.
pub(crate) fn app_is_active(cx: &App) -> bool {
    #[cfg(test)]
    match cx.try_global::<TestActive>() {
        Some(TestActive::Fixed(active)) => return *active,
        Some(TestActive::FollowWindows) => return cx.active_window().is_some(),
        None => {}
    }
    #[cfg(target_os = "macos")]
    if let Some(active) = super::macos::app_is_active() {
        return active;
    }
    cx.active_window().is_some()
}

/// Test-only: what [`app_is_active`] answers, in place of the platform.
#[cfg(test)]
enum TestActive {
    Fixed(bool),
    /// Whether a window is active - so activating one, as asking in it does,
    /// makes the app active.
    FollowWindows,
}

#[cfg(test)]
impl gpui_kit::Global for TestActive {}

/// Test-only: makes [`app_is_active`] answer `active`.
#[cfg(test)]
pub(crate) fn set_test_active(active: bool, cx: &mut App) {
    cx.set_global(TestActive::Fixed(active));
}

/// Test-only: makes [`app_is_active`] follow window activation.
#[cfg(test)]
pub(crate) fn set_test_active_follows_windows(cx: &mut App) {
    cx.set_global(TestActive::FollowWindows);
}
