use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    AppContext as _, Context, IntoElement, Render, TestAppContext, Window, WindowOptions, div,
};

use super::{forget, handle, open};

/// The kind under test.
struct Probe;

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn setup(cx: &mut TestAppContext) {
    cx.update(crate::util::test_ui::init);
}

/// Requests a `Probe` window, counting how many times `opened` runs.
fn request(opened: &Rc<Cell<u32>>, cx: &mut TestAppContext) {
    let opened = opened.clone();
    cx.update(|cx| {
        open::<Probe, _>(
            "probe",
            WindowOptions::default(),
            |_, cx| cx.new(|_| Blank),
            move |_, _| opened.set(opened.get() + 1),
            cx,
        );
    });
}

#[gpui_kit::test]
async fn a_window_is_open_only_once_its_request_has_run(cx: &mut TestAppContext) {
    setup(cx);
    let opened = Rc::new(Cell::new(0));

    request(&opened, cx);
    assert!(
        cx.update(|cx| handle::<Probe>(cx)).is_none(),
        "still opening"
    );

    cx.run_until_parked();
    assert!(cx.update(|cx| handle::<Probe>(cx)).is_some());
    assert_eq!(opened.get(), 1);
}

#[gpui_kit::test]
async fn a_second_request_while_opening_opens_no_second_window(cx: &mut TestAppContext) {
    setup(cx);
    let opened = Rc::new(Cell::new(0));
    let before = cx.update(|cx| cx.windows().len());

    request(&opened, cx);
    request(&opened, cx);
    cx.run_until_parked();

    assert_eq!(cx.update(|cx| cx.windows().len()), before + 1, "one window");
    assert_eq!(opened.get(), 1);
}

#[gpui_kit::test]
async fn a_forgotten_window_can_be_opened_again(cx: &mut TestAppContext) {
    setup(cx);
    let opened = Rc::new(Cell::new(0));
    request(&opened, cx);
    cx.run_until_parked();

    cx.update(forget::<Probe>);
    assert!(cx.update(|cx| handle::<Probe>(cx)).is_none());

    request(&opened, cx);
    cx.run_until_parked();
    assert_eq!(opened.get(), 2);
}
