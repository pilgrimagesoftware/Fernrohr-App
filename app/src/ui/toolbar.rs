//! The window's top bar (`toolbar-layout-with-gpui-kit` 3.1): a gpui-kit
//! `TitleBar` - which drags the window, zooms it on double-click and leaves room
//! for the macOS traffic lights - holding a `Toolbar` with the app icon and name.
//! Cluster contexts aren't here: they're the status bar's capsules. The window
//! opens with [`titlebar_options`] so the title bar draws itself.
//!
//! The window owns its title bar drag (`app_owns_titlebar_drag`), so AppKit
//! never moves it: only `TitleBar`'s own press-and-move does. An open dialog's
//! backdrop covers the bar and takes that press, so [`dialog_drag`] moves the
//! window from the bar's band while a dialog is up (#489).

use crate::consts::APP_NAME;
use crate::ui::raster::Asset;
use gpui_kit::component::toolbar::Toolbar;
use gpui_kit::component::{ActiveTheme as _, Root, TITLE_BAR_HEIGHT, TitleBar, WindowExt as _};
use gpui_kit::*;

/// The app icon: the picker's logo pre-shrunk to 64x62 (lossless), since the
/// 1241px original costs a second to decode in a debug build for a 16px draw.
/// Reproduce with `dwebp app/assets/fernrohr-logo.webp -o logo.png && cwebp
/// -lossless -exact -z 9 -resize 64 0 logo.png -o app/assets/fernrohr-icon-64.webp`.
const ICON: Asset = Asset {
    name: "toolbar-icon",
    bytes: include_bytes!("../../assets/fernrohr-icon-64.webp"),
    format: image::ImageFormat::WebP,
};
const ICON_ASPECT: f32 = 64. / 62.;

/// The icon's height in the bar, at the default text size.
const ICON_HEIGHT: f32 = 16.;

/// Titlebar options for a window that draws [`window_toolbar`]: transparent, so
/// the toolbar is the bar, with the traffic lights where `TitleBar` expects them.
/// `title` still names the window in the Window menu and the accessibility tree.
pub fn titlebar_options(title: SharedString) -> TitlebarOptions {
    TitlebarOptions {
        title: Some(title),
        ..TitleBar::title_bar_options()
    }
}

/// The top bar: the app icon and name.
pub fn window_toolbar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let icon = crate::ui::raster::resampled(
        ICON,
        ICON_HEIGHT * ICON_ASPECT,
        ICON_HEIGHT,
        "window-toolbar-icon",
        window,
        cx,
    );
    let name = div()
        .debug_selector(|| "window-toolbar-name".into())
        .text_sm()
        .text_color(cx.theme().foreground)
        .child(APP_NAME);
    TitleBar::new()
        .child(
            Toolbar::new("window-toolbar")
                .items_center()
                .gap_2()
                .content(icon)
                .content(name),
        )
        .child(dialog_drag())
}

/// Moves the window when the title bar's band is pressed while a dialog is
/// open. The dialog's backdrop occludes `TitleBar`, whose own drag never hears
/// the press, and on macOS the window can't otherwise be moved - nor reached,
/// if it opened half off screen with the dialog in the hidden half (#489).
///
/// A window-level listener in the capture phase, as the backdrop's own handlers
/// run in the bubble phase and occlusion only gates hitbox listeners. The
/// backdrop doesn't dismiss on presses in this band (`dismiss_below_y`), so the
/// press only moves the window. Without a dialog, `TitleBar` handles the drag
/// itself, so this stays out of its way.
fn dialog_drag() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, _, window, _| {
            window.on_mouse_event(|event: &MouseDownEvent, phase, window, cx| {
                if phase.capture() && in_title_bar_band(event) && dialog_open(window, cx) {
                    window.start_window_move();
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// Whether `event` is a press that moves the window when a dialog covers the
/// title bar: a single left press within the bar's band. A double-click is
/// left alone, as the backdrop covers the zoom target too.
fn in_title_bar_band(event: &MouseDownEvent) -> bool {
    event.button == MouseButton::Left
        && event.click_count == 1
        && event.position.y < TITLE_BAR_HEIGHT
}

/// Whether `window` shows a dialog. Only a window whose root is gpui-kit's
/// `Root` can - `has_active_dialog` reads that root and panics without one,
/// which a view mounted bare (as tests do) doesn't have.
fn dialog_open(window: &mut Window, cx: &mut App) -> bool {
    matches!(window.root::<Root>(), Some(Some(_))) && window.has_active_dialog(cx)
}

#[cfg(test)]
mod tests;
