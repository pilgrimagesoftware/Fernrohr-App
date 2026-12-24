//! What the log says of a question, in a real main window: enough to tell why
//! its buttons did nothing, and nothing of what was asked.

use super::*;
use crate::util::test_log::captured_logs;
use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, point, px};

/// `request` asked in a main window, as an agent's call asks it.
async fn asked_in_the_app(
    cx: &mut TestAppContext,
) -> (VisualTestContext, oneshot::Receiver<Answer>, Question) {
    let workspace = crate::util::test_paths::temp_path("approval-trace-workspace");
    let keymap = crate::util::test_paths::temp_path("approval-trace-keymap");
    let (reply, answer) = oneshot::channel();
    let ensured = cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        crate::util::shell::init(cx, workspace, &keymap);
        crate::util::shell::ensure_main_window(cx)
    });
    ensured.await;
    let question = cx
        .update(|cx| open_in(super::super::asking_window(cx)?, request(false), reply, cx))
        .expect("the question opens");
    let mut vcx = VisualTestContext::from_window(question.window, cx);
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    (vcx, answer, question)
}

/// What the log says of question `id` so far, without the common prefix.
fn logged(id: u64) -> Vec<String> {
    let prefix = format!("approval question {id}: ");
    captured_logs()
        .lock()
        .iter()
        .filter_map(|line| Some(line.split_once(&prefix)?.1.to_string()))
        .collect()
}

/// A press away from every button, and from the title bar, which would start
/// dragging the window.
fn press_mouse(vcx: &mut VisualTestContext, first_mouse: bool) {
    vcx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: point(px(2.), px(300.)),
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse,
    });
}

/// Every step of an answered question, the activating press included, which
/// nothing else in the window hears.
#[gpui_kit::test]
async fn an_answered_question_is_logged_step_by_step(cx: &mut TestAppContext) {
    captured_logs();
    let (mut vcx, mut answer, question) = asked_in_the_app(cx).await;
    let active = vcx.update(|window, _| window.is_window_active());
    press_mouse(&mut vcx, true);
    press_mouse(&mut vcx, false);
    press(&mut vcx, "escape");
    assert_eq!(answer.try_recv(), Ok(Answer::Deny));
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    press_mouse(&mut vcx, false);

    let lines = logged(question.id);
    assert!(lines[0].starts_with("opened, window active: "), "{lines:?}");
    assert_eq!(
        lines[1..],
        [
            format!("mouse press, first mouse: true, window active: {active}, closing: false"),
            format!("mouse press, first mouse: false, window active: {active}, closing: false"),
            "answered Deny, heard by its call: true".to_string(),
            "dialog removed".to_string(),
        ],
        "and nothing once the dialog has gone"
    );
}

/// A withdrawn question that is still drawn says so when pressed: the state
/// in which its buttons do nothing.
#[gpui_kit::test]
async fn a_press_on_a_withdrawn_question_is_logged_as_closing(cx: &mut TestAppContext) {
    captured_logs();
    let (mut vcx, _answer, question) = asked_in_the_app(cx).await;
    let id = question.id;
    // With motion on, a dialog plays an exit before it goes.
    cx.update(|cx| cx.set_reduce_motion(false));
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    cx.update(|cx| withdraw(question, cx));
    press_mouse(&mut vcx, false);
    cx.update(|cx| cx.set_reduce_motion(true));
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);

    let lines = logged(id);
    assert_eq!(lines[1], "withdrawn", "{lines:?}");
    assert!(
        lines[2].starts_with("mouse press") && lines[2].ends_with("closing: true"),
        "{lines:?}"
    );
    assert_eq!(lines[3..], ["dialog removed"]);
}
