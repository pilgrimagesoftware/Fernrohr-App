//! A call that goes away takes its question with it, whenever it goes: before
//! the dialog opens, or before the call has heard that it did. The jobs run
//! here one by one, standing in for a main thread that was busy meanwhile.

use super::*;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, TestAppContext, VisualTestContext};
use tokio::sync::mpsc::Receiver;

type Jobs = Receiver<Box<dyn FnOnce(&mut App) + Send>>;

/// The app with its shell up and no window open, and an approver whose jobs
/// wait in the returned queue.
fn approver(cx: &mut TestAppContext) -> (UiApprover, Jobs) {
    cx.executor().allow_parking();
    let workspace = crate::util::test_paths::temp_path("approval-gate-workspace");
    let keymap = crate::util::test_paths::temp_path("approval-gate-keymap");
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        crate::util::shell::init(cx, workspace, &keymap);
    });
    let (foreground, jobs) = Foreground::channel();
    (UiApprover { foreground }, jobs)
}

fn request() -> ApprovalRequest {
    ApprovalRequest::connect("cluster-a", None, ConnectClient::Unknown)
}

/// Runs every job queued so far, and what each started.
fn run_jobs(jobs: &mut Jobs, cx: &mut TestAppContext) {
    while let Ok(job) = jobs.try_recv() {
        cx.update(job);
        cx.run_until_parked();
    }
}

/// How many windows show a dialog.
fn dialogs(cx: &mut TestAppContext) -> usize {
    let windows = cx.update(|cx| cx.windows());
    windows
        .into_iter()
        .filter(|window| {
            VisualTestContext::from_window(*window, cx)
                .update(|window, cx| window.has_active_dialog(cx))
        })
        .count()
}

/// The client hangs up while the question still waits for the main thread:
/// it is never asked, and no window opens for it.
#[gpui_kit::test]
async fn a_call_gone_before_its_question_opens_asks_nothing(cx: &mut TestAppContext) {
    let (approver, mut jobs) = approver(cx);
    let mut call = approver.ask(request());
    assert!((&mut call).now_or_never().is_none(), "waits for the user");
    drop(call);
    run_jobs(&mut jobs, cx);
    assert_eq!(dialogs(cx), 0, "no dialog for a call that has gone");
    assert!(cx.update(|cx| cx.windows()).is_empty(), "nor a window");
}

/// The client hangs up after the dialog opened but before the call heard so,
/// and so before it held the question to withdraw.
#[gpui_kit::test]
async fn a_call_gone_before_it_hears_of_its_question_withdraws_it(cx: &mut TestAppContext) {
    let (approver, mut jobs) = approver(cx);
    let mut call = approver.ask(request());
    assert!((&mut call).now_or_never().is_none(), "waits for the user");
    run_jobs(&mut jobs, cx);
    assert_eq!(dialogs(cx), 1, "asked");
    drop(call);
    run_jobs(&mut jobs, cx);
    assert_eq!(dialogs(cx), 0, "withdrawn with its call");
}

/// A call that stays keeps its question open, and hears the answer.
#[gpui_kit::test]
async fn a_call_that_waits_hears_the_answer(cx: &mut TestAppContext) {
    let (approver, mut jobs) = approver(cx);
    let mut call = approver.ask(request());
    assert!((&mut call).now_or_never().is_none());
    run_jobs(&mut jobs, cx);
    assert!((&mut call).now_or_never().is_none(), "still unanswered");
    run_jobs(&mut jobs, cx);
    assert_eq!(dialogs(cx), 1, "still asking");

    let window = cx.update(|cx| cx.windows())[0];
    let mut vcx = VisualTestContext::from_window(window, cx);
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    vcx.simulate_keystrokes("escape");
    vcx.run_until_parked();
    assert_eq!((&mut call).now_or_never(), Some(Ok(Answer::Deny)));
    assert_eq!(dialogs(cx), 0);
}

/// One call goes away at a varying point while its question opens, and the
/// next asks at once: the first leaves no dialog behind, and the second is
/// asked and hears its own answer.
#[gpui_kit::test(iterations = 32)]
async fn second_question_right_after_a_cancelled_one(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static ITERATION: AtomicUsize = AtomicUsize::new(0);
    let steps = ITERATION.fetch_add(1, Ordering::Relaxed) % 8;

    let (approver, mut jobs) = approver(cx);
    cx.update(crate::util::shell::ensure_main_window).await;
    cx.run_until_parked();
    let mut first = approver.ask(request());
    assert!((&mut first).now_or_never().is_none());
    // Its job starts, and what that spawned gets `steps` turns.
    while let Ok(job) = jobs.try_recv() {
        cx.update(job);
    }
    for _ in 0..steps {
        cx.executor().tick();
    }
    drop(first);

    let mut second = approver.ask(request());
    assert!((&mut second).now_or_never().is_none());
    while let Ok(job) = jobs.try_recv() {
        cx.update(job);
    }
    cx.run_until_parked();
    assert!((&mut second).now_or_never().is_none(), "unanswered");
    run_jobs(&mut jobs, cx);

    let window = cx.update(|cx| cx.windows())[0];
    let mut vcx = VisualTestContext::from_window(window, cx);
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    assert!(
        vcx.update(|window, cx| window.has_active_dialog(cx)),
        "the second is asked, {steps} steps in"
    );
    vcx.simulate_keystrokes("escape");
    vcx.run_until_parked();
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    assert_eq!((&mut second).now_or_never(), Some(Ok(Answer::Deny)));
    assert_eq!(dialogs(cx), 0, "the first left nothing, {steps} steps in");
}

/// With the main thread too far behind to take the withdrawal, the dialog
/// stays, and the log says why.
#[gpui_kit::test]
async fn a_withdrawal_lost_to_a_full_queue_is_logged(cx: &mut TestAppContext) {
    let lines = crate::util::test_log::captured_logs();
    let (approver, _jobs) = approver(cx);
    let (reply, _answer) = oneshot::channel();
    let question = cx
        .update(|cx| crate::ui::agent_approval::open(request(), reply, cx))
        .await
        .expect("the question opens");
    let warning = format!("approval question {}: not withdrawn", question.id());
    let withdraw = Withdraw {
        foreground: approver.foreground.clone(),
        asked: Arc::new(parking_lot::Mutex::new(Asked::Open(question))),
    };
    while approver.foreground.post(|_| {}) == Posted::Queued {}
    drop(withdraw);
    let warnings = lines
        .lock()
        .iter()
        .filter(|line| line.contains(&warning))
        .count();
    assert_eq!(warnings, 1);
}
