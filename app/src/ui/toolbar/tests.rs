//! The title bar's drag while a dialog is open (#489): which presses move the
//! window. The move itself (`Window::start_window_move`) is the platform's, and
//! the test platform doesn't implement it, so the decision is tested here:
//! which presses count, and that a window without a dialog never moves.

use super::{dialog_open, in_title_bar_band};
use gpui_kit::component::Root;
use gpui_kit::component::TITLE_BAR_HEIGHT;
use gpui_kit::{
    AppContext as _, Context, IntoElement, Modifiers, MouseButton, MouseDownEvent, Render,
    TestAppContext, VisualTestContext, Window, div, point, px,
};

/// An empty view to mount, with or without `Root`.
struct Host;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn press(y: f32, button: MouseButton, click_count: usize) -> MouseDownEvent {
    MouseDownEvent {
        button,
        position: point(px(200.), px(y)),
        modifiers: Modifiers::default(),
        click_count,
        first_mouse: false,
    }
}

#[test]
fn a_single_left_press_in_the_title_bar_band_counts() {
    assert!(in_title_bar_band(&press(10., MouseButton::Left, 1)));
}

#[test]
fn presses_below_the_band_or_other_buttons_or_double_clicks_dont() {
    let below = f32::from(TITLE_BAR_HEIGHT) + 1.;
    assert!(!in_title_bar_band(&press(below, MouseButton::Left, 1)));
    assert!(!in_title_bar_band(&press(10., MouseButton::Right, 1)));
    assert!(!in_title_bar_band(&press(10., MouseButton::Left, 2)));
}

/// With no dialog the title bar drags on its own, so the listener stays out
/// of its way; once a dialog opens, it takes over.
#[gpui_kit::test]
async fn a_dialog_is_seen_only_while_one_is_open(cx: &mut TestAppContext) {
    cx.update(crate::util::test_ui::init);
    let window = cx.add_window(|window, cx| Root::new(cx.new(|_| Host), window, cx));
    let vcx = &mut VisualTestContext::from_window(window.into(), cx);
    assert!(!vcx.update(dialog_open));
    use crate::ui::held_keys::OpenGuardedDialog as _;
    vcx.update(|window, cx| {
        window.open_guarded_dialog(cx, |dialog, _, _| dialog.title("Close Window?"))
    });
    vcx.run_until_parked();
    assert!(vcx.update(dialog_open));
}

/// A view mounted without gpui-kit's `Root` has no dialogs, and asking must
/// not panic - every click test's window is one.
#[gpui_kit::test]
async fn a_window_without_a_root_has_no_dialog(cx: &mut TestAppContext) {
    let window = cx.add_window(|_, _| Host);
    let open = window
        .update(cx, |_, window, cx| dialog_open(window, cx))
        .expect("the window is open");
    assert!(!open);
}
