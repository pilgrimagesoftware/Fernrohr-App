//! #568: Rollback from a sorted and filtered History goes to the highlighted
//! revision, and never to one the filter hides.

use super::{Harness, open};
use crate::k8s::resource::helm::actions::tests::fixture::{expected, wait_until};
use gpui_kit::TestAppContext;

fn open_history(cx: &mut TestAppContext, label: &str) -> Harness {
    let mut h = open(cx, label, "exit 0");
    h.vcx.update(|_, cx| {
        let tab = crate::ui::panel::focus::tab_bindings(cx);
        cx.bind_keys(tab);
    });
    h.press("2");
    let panel = h.panel.clone();
    wait_until(&mut h.vcx, "read every revision", |vcx| {
        vcx.update(|_, cx| (1..=3).all(|version| panel.read(cx).detail(version).is_some()))
    });
    h
}

fn table(h: &mut Harness) -> (Vec<u32>, Option<u32>) {
    let panel = h.panel.clone();
    h.vcx.update(|_, cx| {
        let panel = panel.read(cx);
        (
            panel.displayed_revisions(cx),
            panel.highlighted_revision(cx),
        )
    })
}

/// Sort by chart, filter, move with the arrows, press Rollback's key.
#[gpui_kit::test]
async fn rollback_goes_to_the_highlighted_revision(cx: &mut TestAppContext) {
    let mut h = open_history(cx, "s568-rollback");
    h.press("shift-. shift-. shift-.");
    assert_eq!(table(&mut h), (vec![1, 2, 3], Some(3)), "by chart");
    h.press("/");
    h.press("s u p e r");
    assert_eq!(table(&mut h), (vec![1, 2], None), "the current is hidden");
    h.press("tab");
    h.press("down");
    assert_eq!(table(&mut h).1, Some(1));
    h.press("down");
    assert_eq!(table(&mut h).1, Some(2));
    h.press("up");
    assert_eq!(table(&mut h).1, Some(1));
    h.press("ctrl-r");
    h.wait_for_dialog();
    h.press("enter");
    assert_eq!(h.wait_for_run(), expected("rollback", &["web", "1"]));
}

/// With the selection hidden, Rollback asks nothing and says why, and the
/// palette gives the same reason.
#[gpui_kit::test]
async fn a_hidden_selection_is_never_the_target(cx: &mut TestAppContext) {
    use crate::command::unavailable::reason;
    use crate::k8s::resource::helm::actions::RollbackRelease;
    let mut h = open_history(cx, "s568-hidden");
    h.press("down down");
    assert_eq!(h.rollback_target(), Some(1));
    h.press("/");
    h.press("1 . 2 . 0");
    assert_eq!(table(&mut h), (vec![2], None));
    assert_eq!(h.rollback_target(), None);
    h.press("tab");
    h.press("ctrl-r");
    assert!(!h.dialog_open(), "nothing to confirm");
    let (why, _) = h.refusal().expect("it says why");
    assert!(why.contains("hidden"), "{why}");
    let palette = h
        .vcx
        .update(|window, cx| reason(&RollbackRelease, window, cx));
    assert_eq!(palette, Some(why.into()));
    assert_eq!(h.helm.args(), None);
}
