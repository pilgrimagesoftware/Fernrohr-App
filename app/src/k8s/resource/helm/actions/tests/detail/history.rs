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
    let panel = h.panel.clone();
    let why = h.vcx.update(|_, cx| panel.read(cx).refused_why());
    let why = why.expect("it says why");
    assert!(why.contains("hidden"), "{why}");
    let palette = h
        .vcx
        .update(|window, cx| reason(&RollbackRelease, window, cx));
    assert_eq!(palette, Some(why.into()));
    assert_eq!(h.helm.args(), None);
}

/// The panel's banner saying why a key did nothing.
const REASON: &str = "helm-release-refused";
/// The panel's banner saying why `helm` failed.
const FAILURE: &str = "helm-release-action-refusal";

fn shows(h: &mut Harness, selector: &'static str) -> bool {
    use gpui_kit::test::TestWindowExt as _;
    h.vcx.run_until_parked();
    h.vcx.update(|window, cx| window.render_frame(cx));
    h.vcx.debug_bounds(selector).is_some()
}

/// Revision 2 selected in History, then hidden by a filter that shows only
/// revision 3, with the table focused.
fn hide_the_selection(h: &mut Harness) {
    h.press("down");
    h.press("/");
    h.press("1 . 3 . 0");
    assert_eq!(table(h), (vec![3], None));
    h.press("tab");
}

/// #585: Rollback, `v` and `m` each say why they did nothing, and stop saying
/// it once a revision that shows is selected or the filter is cleared.
#[gpui_kit::test]
async fn a_reason_shows_only_while_it_holds(cx: &mut TestAppContext) {
    use crate::k8s::resource::helm::detail::ReleaseTab;
    let mut h = open_history(cx, "s585-reason");
    for key in ["ctrl-r", "v", "m"] {
        hide_the_selection(&mut h);
        assert!(!shows(&mut h, REASON), "nothing pressed yet");
        h.press(key);
        assert!(!h.dialog_open());
        let panel = h.panel.clone();
        let tab = h.vcx.update(|_, cx| panel.read(cx).tab);
        assert_eq!(tab, ReleaseTab::History, "{key} acted on nothing");
        assert!(shows(&mut h, REASON), "{key} says why");
        h.press("down");
        assert_eq!(table(&mut h).1, Some(3));
        assert!(!shows(&mut h, REASON), "{key}: one that shows is selected");

        h.press("/");
        h.press("escape");
        hide_the_selection(&mut h);
        h.press(key);
        assert!(shows(&mut h, REASON));
        h.press("/");
        h.press("escape");
        assert!(!shows(&mut h, REASON), "{key}: the filter is cleared");
        h.press("up");
    }
}

/// The reason goes with the tab it was given on, and doesn't come back.
#[gpui_kit::test]
async fn leaving_the_tab_drops_the_reason(cx: &mut TestAppContext) {
    let mut h = open_history(cx, "s585-tab");
    hide_the_selection(&mut h);
    h.press("v");
    assert!(shows(&mut h, REASON));
    h.press("1");
    assert!(!shows(&mut h, REASON));
    h.press("2");
    assert!(!shows(&mut h, REASON));
}

/// #585: a rollback that failed keeps `helm`'s message, whatever does nothing
/// after it.
#[gpui_kit::test]
async fn a_reason_never_replaces_a_failed_rollback(cx: &mut TestAppContext) {
    use crate::helm_cli::{HelmStatus, set_status};
    let mut h = super::open(cx, "s585-failed", "echo 'Error: hook failed' >&2\nexit 1");
    h.press("ctrl-r");
    h.wait_for_dialog();
    h.press("enter");
    h.wait_for_run();
    let failed = h.refusal();
    assert_eq!(
        failed.as_ref().map(|(_, detail)| detail.as_str()),
        Some("Error: hook failed")
    );
    h.press("2");
    assert!(shows(&mut h, FAILURE));
    hide_the_selection(&mut h);
    for key in ["ctrl-r", "v", "m"] {
        h.press(key);
        assert_eq!(h.refusal(), failed, "{key}");
        assert!(shows(&mut h, FAILURE) && shows(&mut h, REASON), "{key}");
    }
    h.vcx
        .update(|_, cx| set_status(HelmStatus::Unusable("helm isn't there.".into()), cx));
    for key in ["ctrl-r", "ctrl-d"] {
        h.press(key);
        assert_eq!(h.refusal(), failed, "{key} without helm");
        assert!(shows(&mut h, FAILURE), "{key} without helm");
    }
}

/// What was never attempted isn't said to have failed; what `helm` failed is.
#[test]
fn only_a_real_failure_says_failed() {
    use crate::helm_cli::{HelmStatus, set_status};
    crate::ui::typography::recorder::with_recorded_text(|cx, recorded| {
        let mut h = open_history(cx, "s585-wording");
        hide_the_selection(&mut h);
        for key in ["ctrl-r", "v", "m"] {
            h.press(key);
            shows(&mut h, REASON);
        }
        h.vcx
            .update(|_, cx| set_status(HelmStatus::Unusable("helm isn't there.".into()), cx));
        for key in ["ctrl-r", "ctrl-d"] {
            h.press(key);
            shows(&mut h, REASON);
        }
        let lines: Vec<String> = recorded.lines().into_iter().map(|(line, _)| line).collect();
        for said in [
            "Can't roll back web: The selected revision is hidden",
            "Can't show the revision's values: The selected revision is hidden",
            "Can't show the revision's manifest: The selected revision is hidden",
            "Can't roll back web: helm isn't there.",
            "Can't uninstall web: helm isn't there.",
        ] {
            assert!(lines.iter().any(|line| line.contains(said)), "{said}");
        }
        assert!(!lines.iter().any(|line| line.contains("failed")));
    });
    crate::ui::typography::recorder::with_recorded_text(|cx, recorded| {
        let mut h = super::open(cx, "s585-wording-failed", "exit 1");
        h.press("ctrl-r");
        h.wait_for_dialog();
        h.press("enter");
        h.wait_for_run();
        assert!(shows(&mut h, FAILURE));
        assert!(recorded.families_of("Roll back web failed: ").is_some());
    });
}
