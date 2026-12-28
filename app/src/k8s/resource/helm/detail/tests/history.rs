//! #568: History as a table - its order, sort, filter and columns, by keys and
//! by clicks, and the selection staying on its revision through all of them.

use super::{Harness, open, put};
use crate::k8s::resource::helm::detail::panel::ReleaseTab;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Focusable as _, Modifiers, TestAppContext};

/// `web`'s History, every revision read.
fn open_history(cx: &mut TestAppContext) -> Harness {
    let mut h = open(cx);
    h.wait_for("listed", |panel, cx| panel.history(cx).len() == 3);
    h.vcx.simulate_keystrokes("2");
    h.wait_for("read every revision", |panel, _| {
        (1..=3).all(|version| panel.detail(version).is_some())
    });
    draw(&mut h);
    h
}

fn draw(h: &mut Harness) {
    h.vcx.run_until_parked();
    h.vcx.update(|window, cx| window.render_frame(cx));
    h.vcx.run_until_parked();
}

fn press(h: &mut Harness, keys: &str) {
    h.vcx.simulate_keystrokes(keys);
    draw(h);
}

fn displayed(h: &mut Harness) -> Vec<u32> {
    h.read(|panel, cx| panel.displayed_revisions(cx))
}

/// The highlighted revision, which is always the one the panel's actions use.
fn highlighted(h: &mut Harness) -> Option<u32> {
    let (highlighted, shown) =
        h.read(|panel, cx| (panel.highlighted_revision(cx), panel.shown_selection(cx)));
    assert_eq!(highlighted, shown, "the highlight is what actions act on");
    highlighted
}

fn click(h: &mut Harness, selector: &'static str) {
    let at = h.vcx.debug_bounds(selector).expect("drawn").center();
    h.vcx.simulate_click(at, Modifiers::none());
    draw(h);
}

#[gpui_kit::test]
async fn it_opens_newest_first_on_the_deployed_revision(cx: &mut TestAppContext) {
    let mut h = open_history(cx);
    assert_eq!(displayed(&mut h), [3, 2, 1]);
    assert_eq!(highlighted(&mut h), Some(3));
    assert!(
        h.vcx.debug_bounds("table-header-0").is_some(),
        "with a header"
    );
}

/// Down stops at the last revision rather than wrapping to the first.
#[gpui_kit::test]
async fn the_arrows_stop_at_either_end(cx: &mut TestAppContext) {
    let mut h = open_history(cx);
    press(&mut h, "down down down down");
    assert_eq!(highlighted(&mut h), Some(1));
    press(&mut h, "up up up up");
    assert_eq!(highlighted(&mut h), Some(3));
}

/// The selected revision stays selected when a sort moves its row, by the
/// sort keys and by a click on a header's sort icon.
#[gpui_kit::test]
async fn a_sort_keeps_the_selected_revision(cx: &mut TestAppContext) {
    let mut h = open_history(cx);
    press(&mut h, "down down");
    assert_eq!(highlighted(&mut h), Some(1));
    press(&mut h, "o");
    assert_eq!(displayed(&mut h), [1, 2, 3], "oldest first");
    assert_eq!(highlighted(&mut h), Some(1));
    press(&mut h, "o");
    assert_eq!(displayed(&mut h), [3, 2, 1]);
    assert_eq!(highlighted(&mut h), Some(1));

    // The sort icon sits just right of the label.
    let header = h.vcx.debug_bounds("table-header-3").expect("drawn");
    let icon = gpui_kit::point(header.right() + gpui_kit::px(8.), header.center().y);
    h.vcx.simulate_click(icon, Modifiers::none());
    draw(&mut h);
    assert_eq!(displayed(&mut h), [1, 2, 3], "by chart");
    assert_eq!(highlighted(&mut h), Some(1));
    click(&mut h, "helm-history-2-chart");
    assert_eq!(highlighted(&mut h), Some(2), "a click selects its revision");
}

/// `/` types into the search box, the panel's own letter and digit keys
/// included; Escape clears it and gives the table focus.
#[gpui_kit::test]
async fn the_search_takes_the_panels_keys_as_text(cx: &mut TestAppContext) {
    let mut h = open_history(cx);
    press(&mut h, "/");
    press(&mut h, "1 . 2 . 0");
    assert_eq!(h.read(|panel, _| panel.tab), ReleaseTab::History);
    assert_eq!(displayed(&mut h), [2], "chart 1.2.0");
    press(&mut h, "escape");
    assert_eq!(displayed(&mut h), [3, 2, 1]);
    press(&mut h, "down");
    assert_eq!(highlighted(&mut h), Some(2), "the table has focus");
}

/// A filter that hides the selection leaves nothing highlighted and nothing
/// to act on; clearing it brings the selection back.
#[gpui_kit::test]
async fn a_hidden_selection_is_acted_on_by_nothing(cx: &mut TestAppContext) {
    let mut h = open_history(cx);
    press(&mut h, "down");
    press(&mut h, "/");
    press(&mut h, "1 . 1 . 0");
    assert_eq!(displayed(&mut h), [1]);
    assert_eq!(highlighted(&mut h), None);
    assert!(h.read(|panel, cx| panel.rollback_target(cx).is_err()));

    press(&mut h, "tab");
    press(&mut h, "v");
    assert_eq!(
        h.read(|panel, _| panel.tab),
        ReleaseTab::History,
        "v opens no hidden revision"
    );
    press(&mut h, "/");
    press(&mut h, "escape");
    assert_eq!(highlighted(&mut h), Some(2), "it was only hidden");
}

/// An upgrade adds a row above: a revision the user chose stays selected, and
/// an untouched History follows the deployed one, even after a sort.
#[gpui_kit::test]
async fn an_upgrade_keeps_a_chosen_revision_selected(cx: &mut TestAppContext) {
    let mut h = open_history(cx);
    press(&mut h, "down");
    put(&h.cluster, 4, "deployed");
    put(&h.cluster, 3, "superseded");
    h.wait_for("followed the upgrade", |panel, _| panel.detail(4).is_some());
    draw(&mut h);
    assert_eq!(displayed(&mut h), [4, 3, 2, 1]);
    assert_eq!(highlighted(&mut h), Some(2));
}

#[gpui_kit::test]
async fn an_untouched_history_follows_the_deployed_revision(cx: &mut TestAppContext) {
    let mut h = open_history(cx);
    press(&mut h, "o");
    assert_eq!(highlighted(&mut h), Some(3));
    put(&h.cluster, 4, "deployed");
    put(&h.cluster, 3, "superseded");
    h.wait_for("followed the upgrade", |panel, cx| {
        panel.detail(4).is_some() && panel.selected_revision(cx) == Some(4)
    });
    draw(&mut h);
    assert_eq!(displayed(&mut h), [1, 2, 3, 4]);
    assert_eq!(highlighted(&mut h), Some(4));
}

/// Leaving History takes its focused table off the screen: the panel's keys
/// must still work.
#[gpui_kit::test]
async fn the_panels_keys_work_after_leaving_history(cx: &mut TestAppContext) {
    let mut h = open_history(cx);
    press(&mut h, "down");
    press(&mut h, "v");
    assert_eq!(h.read(|panel, _| panel.tab), ReleaseTab::Values);
    let panel = h.panel.clone();
    assert!(
        h.vcx
            .update(|window, cx| panel.read(cx).focus_handle(cx).is_focused(window))
    );
    press(&mut h, "5");
    assert_eq!(h.read(|panel, _| panel.tab), ReleaseTab::Notes);
}

/// `=` fits the columns, and only while History shows.
#[gpui_kit::test]
async fn the_fit_key_fits_the_columns(cx: &mut TestAppContext) {
    use crate::ui::table_fit::FitAllColumns;
    let mut h = open_history(cx);
    let header = |h: &mut Harness| h.vcx.debug_bounds("table-header-5").expect("drawn");
    let fitted = header(&mut h).size.width;
    h.panel.clone().update(&mut h.vcx, |panel, cx| {
        panel.set_history_widths(gpui_kit::px(60.), cx)
    });
    draw(&mut h);
    assert!(header(&mut h).size.width < fitted, "narrowed");
    press(&mut h, "=");
    assert_eq!(header(&mut h).size.width, fitted);

    let offered = |h: &mut Harness| {
        h.vcx
            .update(|window, cx| window.is_action_available(&FitAllColumns, cx))
    };
    assert!(offered(&mut h));
    press(&mut h, "1");
    assert!(!offered(&mut h), "nothing to fit on Overview");
}

/// Opened with a click on its tab, the arrows still move between revisions.
#[gpui_kit::test]
async fn the_arrows_work_after_clicking_the_tab(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.wait_for("listed", |panel, cx| panel.history(cx).len() == 3);
    draw(&mut h);
    click(&mut h, "helm-release-tab-history");
    assert_eq!(h.read(|panel, _| panel.tab), ReleaseTab::History);
    press(&mut h, "down");
    assert_eq!(highlighted(&mut h), Some(2));
}

/// In a history longer than the panel, a sort that sends the selected
/// revision to the other end scrolls it into view.
#[gpui_kit::test]
async fn a_sort_scrolls_to_the_selected_revision(cx: &mut TestAppContext) {
    let mut h = open_history(cx);
    for version in 4..=80 {
        put(&h.cluster, version, "superseded");
    }
    h.wait_for("listed them", |panel, cx| panel.history(cx).len() == 80);
    press(&mut h, "down");
    press(&mut h, "home");
    assert_eq!(highlighted(&mut h), Some(80));
    let shown = |h: &mut Harness, cell| h.vcx.debug_bounds(cell).is_some();
    assert!(shown(&mut h, "helm-history-80-revision"));
    assert!(!shown(&mut h, "helm-history-1-revision"), "it overflows");
    press(&mut h, "o");
    assert_eq!(highlighted(&mut h), Some(80), "now the last row");
    assert!(shown(&mut h, "helm-history-80-revision"), "in view");
}
