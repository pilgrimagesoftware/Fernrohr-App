//! The activating click acts on nothing - the content, or a dialog over it -
//! and every click after it acts as usual.

use super::guard;
use crate::ui::confirm_dialog::{self, Confirmation, Severity};
use crate::ui::confirm_text::ConfirmText;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Root, WindowExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AppContext as _, Context, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, Render, Styled as _, TestAppContext, VisualTestContext,
    Window, div,
};
use std::cell::Cell;
use std::rc::Rc;

/// A window's content: the guard, then a button counting its clicks.
struct Host {
    clicks: Rc<Cell<usize>>,
}

const BUTTON: &str = "host-button";

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        div().size_full().child(guard()).child(
            Button::new(BUTTON)
                .label("Act")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
        )
    }
}

fn window(cx: &mut TestAppContext) -> (VisualTestContext, Rc<Cell<usize>>) {
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::ui::theme::init(crate::config::ui::Theme::Light, cx);
    });
    let clicks = Rc::new(Cell::new(0));
    let host_clicks = clicks.clone();
    let window = cx.add_window(move |window, cx| {
        let host = cx.new(|_| Host {
            clicks: host_clicks,
        });
        Root::new(host, window, cx)
    });
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    vcx.run_until_parked();
    vcx.update(|window, cx| window.render_frame(cx));
    (vcx, clicks)
}

fn center(vcx: &mut VisualTestContext, id: &str) -> Point<Pixels> {
    let id: &'static str = Box::leak(id.to_string().into_boxed_str());
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.find(id).bounds().center()
    })
}

/// A press and release at `at`; `first_mouse` as the platform marks the click
/// that activates a window.
fn click_at(vcx: &mut VisualTestContext, at: Point<Pixels>, first_mouse: bool) {
    vcx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse,
    });
    vcx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
    vcx.run_until_parked();
}

#[gpui_kit::test]
async fn the_activating_click_reaches_nothing(cx: &mut TestAppContext) {
    let (mut vcx, clicks) = window(cx);
    let at = center(&mut vcx, BUTTON);
    click_at(&mut vcx, at, true);
    assert_eq!(clicks.get(), 0, "the activating click");
    click_at(&mut vcx, at, false);
    assert_eq!(clicks.get(), 1, "the next click");
}

/// App#520: the click that brings the window forward can't press a dialog's
/// button either, though the dialog draws over the content.
#[gpui_kit::test]
async fn the_activating_click_reaches_no_dialog(cx: &mut TestAppContext) {
    let (mut vcx, _) = window(cx);
    let confirmed = Rc::new(Cell::new(0));
    let count = confirmed.clone();
    vcx.update(|window, cx| {
        let confirmation = Confirmation {
            title: "Disconnect?".into(),
            body: ConfirmText::from("Disconnect."),
            confirm: "Disconnect".into(),
            id_prefix: "first-click",
            severity: Severity::Recoverable,
        };
        confirm_dialog::open(
            confirmation,
            move |_, _| count.set(count.get() + 1),
            window,
            cx,
        );
    });
    confirm_dialog::deliver_first_frame(&mut vcx);
    let at = center(&mut vcx, &confirm_dialog::confirm_id("first-click"));
    click_at(&mut vcx, at, true);
    assert_eq!(confirmed.get(), 0, "the activating click");
    assert!(vcx.update(|window, cx| window.has_active_dialog(cx)));
    click_at(&mut vcx, at, false);
    assert_eq!(confirmed.get(), 1, "the next click");
}
