//! App#612: a click allows a request only if its press, too, came once the
//! question had armed. A frame is drawn while the button is down, as in the app.

use super::*;
use crate::ui::confirm_dialog::{alternate_id, cancel_id, confirm_id, deliver_first_frame};
use gpui_kit::{Modifiers, MouseButton, Pixels, Point, point, px};

/// Every button that allows something, with the question it is asked in.
fn allowing() -> [(ApprovalRequest, String, Answer); 4] {
    let connect = || ApprovalRequest::connect("staging", None, ConnectClient::Known);
    let confirm = confirm_id(super::super::ID_PREFIX).to_string();
    let alternate = alternate_id(super::super::ID_PREFIX).to_string();
    [
        (request(false), confirm.clone(), Answer::Allow),
        (request(true), confirm.clone(), Answer::Allow),
        (connect(), confirm, Answer::Allow),
        (connect(), alternate, Answer::AllowForClient),
    ]
}

/// The middle of the button `id`.
fn middle(vcx: &mut VisualTestContext, id: &str) -> Point<Pixels> {
    let id: &'static str = Box::leak(id.to_string().into_boxed_str());
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.find(id).bounds().center()
    })
}

fn down(vcx: &mut VisualTestContext, at: Point<Pixels>) {
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    deliver_first_frame(vcx);
}

fn up(vcx: &mut VisualTestContext, at: Point<Pixels>) {
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
}

fn wait_to_arm(vcx: &mut VisualTestContext) {
    vcx.executor().advance_clock(APPROVAL_ARMING_DELAY * 2);
    vcx.run_until_parked();
}

#[track_caller]
fn assert_still_asking(
    vcx: &mut VisualTestContext,
    answer: &mut oneshot::Receiver<Answer>,
    case: &str,
) {
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "{case}");
    assert!(dialog_open(vcx), "{case}");
}

/// Pressed too early, a click never answers; the next proper one does.
#[gpui_kit::test]
async fn a_press_before_arming_never_allows(cx: &mut TestAppContext) {
    for (request, button, allows) in allowing() {
        let case = format!("{} / {button}", request.title);
        let (mut vcx, mut answer, _) = asked_unarmed(cx, request);
        let at = middle(&mut vcx, &button);
        down(&mut vcx, at);
        wait_to_arm(&mut vcx);
        up(&mut vcx, at);
        assert_still_asking(&mut vcx, &mut answer, &case);

        down(&mut vcx, at);
        up(&mut vcx, at);
        assert_eq!(answer.try_recv(), Ok(allows), "{case}: pressed again");
        assert!(!dialog_open(&mut vcx), "{case}");
    }
}

/// Moving off the button and back while it is down doesn't make the early
/// press a new one.
#[gpui_kit::test]
async fn an_early_press_moved_off_and_back_never_allows(cx: &mut TestAppContext) {
    for (request, button, _) in allowing() {
        let case = format!("{} / {button}", request.title);
        let (mut vcx, mut answer, _) = asked_unarmed(cx, request);
        let at = middle(&mut vcx, &button);
        down(&mut vcx, at);
        vcx.simulate_mouse_move(point(px(4.), px(4.)), MouseButton::Left, Modifiers::none());
        wait_to_arm(&mut vcx);
        vcx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
        up(&mut vcx, at);
        assert_still_asking(&mut vcx, &mut answer, &case);
    }
}

/// Another button pressed once armed doesn't stand in for the early left
/// press still down.
#[gpui_kit::test]
async fn a_later_right_press_doesnt_excuse_an_early_left_one(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked_unarmed(cx, request(false));
    let at = middle(&mut vcx, &confirm_id(super::super::ID_PREFIX));
    down(&mut vcx, at);
    wait_to_arm(&mut vcx);
    vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    up(&mut vcx, at);
    assert_still_asking(&mut vcx, &mut answer, "right press");
}

/// The window stops being active while the button is down: the question arms
/// afresh, and the press from before that doesn't count, however late it is
/// let go.
#[gpui_kit::test]
async fn a_press_from_before_the_window_lost_focus_never_allows(cx: &mut TestAppContext) {
    for (request, button, allows) in allowing() {
        let case = format!("{} / {button}", request.title);
        let (mut vcx, mut answer, _) = asked(cx, request);
        let at = middle(&mut vcx, &button);
        down(&mut vcx, at);
        vcx.deactivate_window();
        deliver_first_frame(&mut vcx);
        vcx.update(|window, _| window.activate_window());
        deliver_first_frame(&mut vcx);
        wait_to_arm(&mut vcx);
        up(&mut vcx, at);
        assert_still_asking(&mut vcx, &mut answer, &case);

        down(&mut vcx, at);
        up(&mut vcx, at);
        assert_eq!(answer.try_recv(), Ok(allows), "{case}: pressed again");
    }
}

/// Opens another question in the same window, as the next call does.
fn ask_next(
    cx: &mut TestAppContext,
    vcx: &mut VisualTestContext,
    request: ApprovalRequest,
) -> oneshot::Receiver<Answer> {
    let (reply, answer) = oneshot::channel();
    let window = vcx.update(|window, _| window.window_handle());
    cx.update(|cx| open_in(window, request, reply, cx))
        .expect("the question opens");
    answer
}

/// A press on one question's Allow, let go on the next one's in its place -
/// the first was withdrawn meanwhile - doesn't allow the second.
#[gpui_kit::test]
async fn a_press_on_a_withdrawn_question_never_allows_the_next(cx: &mut TestAppContext) {
    let (mut vcx, _first, question) = asked(cx, request(false));
    let at = middle(&mut vcx, &confirm_id(super::super::ID_PREFIX));
    down(&mut vcx, at);
    cx.update(|cx| withdraw(question, cx));
    let mut answer = ask_next(cx, &mut vcx, request(false));
    deliver_first_frame(&mut vcx);
    wait_to_arm(&mut vcx);
    up(&mut vcx, at);
    assert_still_asking(&mut vcx, &mut answer, "the next question");
}

/// Pressed before there was any question, let go on its Allow once armed.
#[gpui_kit::test]
async fn a_press_from_before_the_question_never_allows(cx: &mut TestAppContext) {
    let (mut vcx, _first, question) = asked(cx, request(false));
    let at = middle(&mut vcx, &confirm_id(super::super::ID_PREFIX));
    cx.update(|cx| withdraw(question, cx));
    deliver_first_frame(&mut vcx);
    assert!(!dialog_open(&mut vcx));
    down(&mut vcx, at);
    let mut answer = ask_next(cx, &mut vcx, request(false));
    deliver_first_frame(&mut vcx);
    wait_to_arm(&mut vcx);
    up(&mut vcx, at);
    assert_still_asking(&mut vcx, &mut answer, "pressed on the window behind");
}

/// Cancel doesn't wait: a click begun before arming still turns it down.
#[gpui_kit::test]
async fn an_early_press_on_cancel_still_denies(cx: &mut TestAppContext) {
    for (request, _, _) in allowing() {
        let (mut vcx, mut answer, _) = asked_unarmed(cx, request);
        let at = middle(&mut vcx, &cancel_id(super::super::ID_PREFIX));
        down(&mut vcx, at);
        up(&mut vcx, at);
        assert_eq!(answer.try_recv(), Ok(Answer::Deny));
    }
}
