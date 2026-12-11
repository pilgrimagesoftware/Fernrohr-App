//! Single-instance windows - Settings, Tunnels, Connections, the Exec Library,
//! Report Issue, About - kept as one handle per window kind.
//!
//! Since gpui-kit 0.13, `gpui_kit::open_window` opens the window on a later
//! main-thread turn and hands back a `Task`. Between the request and the
//! window existing, a second trigger (a repeated key, a second menu click)
//! would find no handle and open a duplicate, so a kind is `Opening` for that
//! gap and a second request in it does nothing.
//!
//! What this does not own: how a kind raises its open window (each focuses or
//! fills its own view), and the main windows, which are not single-instance.

use std::marker::PhantomData;

use gpui_kit::component::Root;
use gpui_kit::{App, Entity, Global, Render, Window, WindowHandle, WindowOptions};

/// Where one kind's window is.
#[derive(Clone, Copy, Default)]
enum Slot {
    #[default]
    Closed,
    /// Requested, and not yet open.
    Opening,
    Open(WindowHandle<Root>),
}

/// The slot for windows of kind `K`, a marker type private to the window's
/// module.
struct SlotOf<K>(Slot, PhantomData<K>);

impl<K: 'static> Global for SlotOf<K> {}

fn slot<K: 'static>(cx: &App) -> Slot {
    cx.try_global::<SlotOf<K>>()
        .map_or(Slot::Closed, |slot| slot.0)
}

fn set<K: 'static>(slot: Slot, cx: &mut App) {
    cx.set_global(SlotOf::<K>(slot, PhantomData));
}

/// Kind `K`'s window, if it is open.
pub(crate) fn handle<K: 'static>(cx: &App) -> Option<WindowHandle<Root>> {
    match slot::<K>(cx) {
        Slot::Open(handle) if cx.windows().contains(&handle.into()) => Some(handle),
        Slot::Closed | Slot::Opening | Slot::Open(_) => None,
    }
}

/// Forgets kind `K`'s window: for a window that closes itself, since the
/// should-close hook [`open`] installs runs only when the platform asks.
pub(crate) fn forget<K: 'static>(cx: &mut App) {
    set::<K>(Slot::Closed, cx);
}

/// Opens kind `K`'s window, rooted like every window, and calls `opened` with
/// it once it exists. Does nothing while one is already opening; a caller
/// raises an open one through [`handle`] first. `what` names the window in
/// the log line a refused window leaves.
pub(crate) fn open<K: 'static, V: Render>(
    what: &'static str,
    options: WindowOptions,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    opened: impl FnOnce(WindowHandle<Root>, &mut App) + 'static,
    cx: &mut App,
) {
    if matches!(slot::<K>(cx), Slot::Opening) {
        return;
    }
    set::<K>(Slot::Opening, cx);
    let request = gpui_kit::open_window(options, cx, build);
    cx.spawn(async move |cx| {
        let result = request.await;
        cx.update(|cx| {
            let handle = match result {
                Ok((window, _)) => window.downcast::<Root>(),
                Err(error) => {
                    log::warn!("couldn't open the {what} window: {error}");
                    None
                }
            };
            let Some(handle) = handle else {
                set::<K>(Slot::Closed, cx);
                return;
            };
            // Intentionally ignored: the window was opened on this turn, so
            // only a window that closed itself while building fails here.
            let _ = handle.update(cx, |_, window, cx| {
                window.on_window_should_close(cx, |_, cx| {
                    forget::<K>(cx);
                    true
                });
            });
            set::<K>(Slot::Open(handle), cx);
            opened(handle, cx);
        });
    })
    .detach();
}

#[cfg(test)]
#[path = "single_window_tests.rs"]
mod tests;
