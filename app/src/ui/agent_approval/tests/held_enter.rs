//! An Enter held down from before the question never answers it, whenever its
//! auto-repeat starts.

use super::*;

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
