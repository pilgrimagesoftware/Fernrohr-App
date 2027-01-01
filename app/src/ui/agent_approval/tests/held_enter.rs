//! An Enter held down from before the question never answers it, whenever its
//! auto-repeat starts.

use super::*;
use crate::ui::held_keys::test_support::{key_down, key_up, tap as tap_key};

/// Enter went down in another window, so the question never heard the press,
/// and a slow key-repeat setting starts repeating only once it has armed.
/// Neither the repeats nor the release answer; a fresh Enter does.
#[gpui_kit::test]
async fn a_repeat_that_starts_after_arming_never_answers(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked(cx, request(false));
    repeat(&mut vcx, "enter");
    repeat(&mut vcx, "enter");
    assert!(dialog_open(&mut vcx), "still asking");
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "repeats");

    release(&mut vcx, "enter");
    assert!(dialog_open(&mut vcx), "still asking");
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "release");

    press(&mut vcx, "enter");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::Allow), "a fresh Enter");
}

/// A connection request, whose second choice has its own key.
fn connect() -> ApprovalRequest {
    ApprovalRequest {
        asking: Asking::Connect {
            client: ConnectClient::Known,
        },
        ..request(false)
    }
}

/// Every key that allows: each request, its key, and what a fresh press of it
/// answers.
fn answers() -> [(ApprovalRequest, &'static str, Answer); 4] {
    [
        (request(false), "enter", Answer::Allow),
        (request(false), "space", Answer::Allow),
        (request(true), "secondary-backspace", Answer::Allow),
        (connect(), "secondary-enter", Answer::AllowForClient),
    ]
}

/// Held since before the question: however late the repeats start, neither
/// they nor the release answer, and a fresh press then does.
fn held_never_answers(
    vcx: &mut VisualTestContext,
    answer: &mut oneshot::Receiver<Answer>,
    key: &'static str,
    fresh: Answer,
) {
    for _ in 0..3 {
        key_down(vcx, key, true);
        vcx.executor().advance_clock(APPROVAL_ARMING_DELAY * 2);
    }
    assert!(dialog_open(vcx), "{key} repeated: still asking");
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "{key}");
    key_up(vcx, key);
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "{key} let go");

    tap_key(vcx, key);
    assert!(!dialog_open(vcx), "{key}: a fresh press answers");
    assert_eq!(answer.try_recv(), Ok(fresh), "{key}");
}

#[gpui_kit::test]
async fn no_answer_key_held_from_before_answers(cx: &mut TestAppContext) {
    for (request, key, fresh) in answers() {
        let (mut vcx, mut answer, _) = asked(cx, request);
        held_never_answers(&mut vcx, &mut answer, key, fresh);
    }
}

/// The same for answers the user has moved to other keys, a chord included.
#[gpui_kit::test]
async fn a_rebound_answer_key_held_from_before_never_answers(cx: &mut TestAppContext) {
    use crate::ui::confirm_dialog::{ConfirmAlternate, ConfirmIrreversible};
    use gpui_kit::KeyBinding;
    let (mut vcx, mut answer, _) = asked(cx, request(true));
    vcx.update(|_, cx| {
        cx.bind_keys([
            KeyBinding::new("f6", ConfirmIrreversible, Some("Dialog")),
            KeyBinding::new("ctrl-k f7", ConfirmAlternate, Some("Dialog")),
        ]);
    });
    held_never_answers(&mut vcx, &mut answer, "f6", Answer::Allow);

    let (mut vcx, mut answer, _) = asked(cx, connect());
    vcx.update(|_, cx| {
        cx.bind_keys([KeyBinding::new(
            "ctrl-k f7",
            ConfirmAlternate,
            Some("Dialog"),
        )]);
    });
    press(&mut vcx, "ctrl-k");
    repeat(&mut vcx, "f7");
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "held chord");
    release(&mut vcx, "f7");
    press(&mut vcx, "ctrl-k f7");
    assert_eq!(answer.try_recv(), Ok(Answer::AllowForClient), "fresh chord");
}

/// An answer key that also starts a longer shortcut is replayed by GPUI
/// without saying it was held, so it never answers.
#[gpui_kit::test]
async fn a_held_key_replayed_from_a_chord_never_answers(cx: &mut TestAppContext) {
    use crate::ui::confirm_dialog::{ConfirmAlternate, ConfirmIrreversible};
    use gpui_kit::KeyBinding;
    let (mut vcx, mut answer, _) = asked(cx, request(true));
    vcx.update(|_, cx| {
        cx.bind_keys([
            KeyBinding::new("f6", ConfirmIrreversible, Some("Dialog")),
            KeyBinding::new("f6 f7", ConfirmAlternate, Some("Dialog")),
        ]);
    });
    for _ in 0..3 {
        repeat(&mut vcx, "f6");
    }
    release(&mut vcx, "f6");
    vcx.executor()
        .advance_clock(std::time::Duration::from_secs(5));
    vcx.run_until_parked();
    assert!(dialog_open(&mut vcx), "still asking");
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty));
}

/// X11 doesn't mark a repeat: a held key arrives as plain presses with no
/// release between them. Held since before the delay ended, it never answers.
#[gpui_kit::test]
async fn unmarked_repeats_from_before_arming_never_answer(cx: &mut TestAppContext) {
    for (request, key, fresh) in answers() {
        let (mut vcx, mut answer, _) = asked_unarmed(cx, request);
        for _ in 0..40 {
            key_down(&mut vcx, key, false);
            vcx.executor()
                .advance_clock(std::time::Duration::from_millis(33));
        }
        key_up(&mut vcx, key);
        assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "{key} held");

        tap_key(&mut vcx, key);
        assert_eq!(answer.try_recv(), Ok(fresh), "{key} pressed afresh");
    }
}
