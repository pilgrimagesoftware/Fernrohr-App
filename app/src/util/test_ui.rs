//! The UI setup every test app starts from: `gpui_kit::init` with motion
//! reduced, so new harnesses get it without having to know why.
//!
//! A dialog slides in, and its `with_animation` frames are timed on the wall
//! clock (`Instant::now`), which the test executor's `advance_clock` never
//! moves. On a slow runner a button found in one frame has slid on by the
//! frame a click is hit-tested in, and the click misses: a picker stays open,
//! a Cancel lands on the backdrop. Reduced motion draws every animation at its
//! end, so an element stays where a test found it.

use gpui_kit::App;

/// `gpui_kit::init`, then reduced motion.
pub(crate) fn init(cx: &mut App) {
    gpui_kit::init(cx);
    cx.set_reduce_motion(true);
}

/// Runs `f` with a fresh test app, for a plain `#[test]` calling an API that needs an
/// `&App` but nothing it holds - gpui's keystroke and binding loaders, say.
pub(crate) fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> R {
    gpui_kit::TestAppContext::single().update(f)
}

/// Runs `task` - a window being opened - to its end and returns what it
/// resolves to, for a synchronous test helper. Windows open on a later
/// main-thread turn since gpui-kit 0.13, so a helper that hands back a window
/// has to wait for it; an `async` test can `.await` the task instead.
pub(crate) fn opened<R: 'static>(task: gpui_kit::Task<R>, cx: &mut gpui_kit::TestAppContext) -> R {
    cx.foreground_executor().block_test(task)
}
