//! A question withdrawn - its call went away - closes its own dialog and
//! nothing else, and nothing answers it afterwards.

use super::*;

/// How many dialogs the window draws, once any that closed have left.
fn dialogs_drawn(vcx: &mut VisualTestContext) -> usize {
    crate::ui::confirm_dialog::deliver_first_frame(vcx);
    ["dialog-0", "dialog-1"]
        .into_iter()
        .filter(|selector| vcx.debug_bounds(selector).is_some())
        .count()
}

/// Whether the question's own Cancel button is on screen.
fn question_drawn(vcx: &mut VisualTestContext) -> bool {
    let cancel = crate::ui::confirm_dialog::cancel_id(super::super::ID_PREFIX);
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.try_find(cancel).is_some()
    })
}

/// The user opened another dialog over the question: that one stays.
#[gpui_kit::test]
async fn withdrawing_leaves_a_dialog_opened_over_the_question(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, question) = asked(cx, request(false));
    use crate::ui::held_keys::OpenGuardedDialog as _;
    vcx.update(|window, cx| window.open_guarded_dialog(cx, |dialog, _, _| dialog.title("Go To")));
    assert_eq!(dialogs_drawn(&mut vcx), 2);

    cx.update(|cx| withdraw(question, cx));
    vcx.run_until_parked();
    assert_eq!(dialogs_drawn(&mut vcx), 1);
    assert!(!question_drawn(&mut vcx), "the question closed");
    assert!(dialog_open(&mut vcx), "the user's own dialog didn't");
    assert_eq!(answer.try_recv(), Err(TryRecvError::Closed));
}

/// Keys and clicks that would have allowed it do nothing once it is withdrawn.
#[gpui_kit::test]
async fn a_withdrawn_question_never_allows(cx: &mut TestAppContext) {
    let confirm = crate::ui::confirm_dialog::confirm_id(super::super::ID_PREFIX);
    let (mut vcx, mut answer, question) = asked(cx, request(false));
    let id: &'static str = Box::leak(confirm.to_string().into_boxed_str());
    let allow = vcx.update(|window, cx| {
        window.render_frame(cx);
        window.find(id).bounds().center()
    });
    cx.update(|cx| withdraw(question, cx));
    tap(&mut vcx, "enter");
    tap(&mut vcx, "space");
    vcx.simulate_click(allow, gpui_kit::Modifiers::none());
    vcx.run_until_parked();
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    assert_eq!(answer.try_recv(), Err(TryRecvError::Closed));
}
