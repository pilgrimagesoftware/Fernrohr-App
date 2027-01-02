//! The Overview tab: its values drag-select and copy by key, button and
//! palette (#569), and its dates read relative to now with the exact time
//! beside them, kept current while the tab shows (#572).

use super::super::commands::CopyOverview;
use super::super::overview::readable_date;
use super::super::text_tab::copy_id;
use super::*;
use crate::consts::{COPIED_FEEDBACK, RELATIVE_DATE_TICK};
use crate::ui::copy::copied_selector;
use gpui_kit::{ClipboardItem, Modifiers};
use jiff::Timestamp;
use jiff::tz::{TimeZone, offset};
use std::cell::Cell;
use std::rc::Rc;

const UNTOUCHED: &str = "untouched";

const COPIED: &str = "Name: web\n\
    Namespace: shop\n\
    Status: deployed\n\
    Revision: 3\n\
    Chart: web-1.3.0\n\
    App version: 2.0\n\
    First deployed: 2026-11-01T10:00:00Z\n\
    Last deployed: 2026-11-13T09:00:00Z\n\
    Description: Upgrade 3 complete";

fn on_overview(cx: &mut TestAppContext) -> Harness {
    let mut h = open(cx);
    h.wait_for("read revision 3", |panel, _| panel.detail(3).is_some());
    set_clipboard(&mut h);
    draw(&mut h);
    h
}

fn set_clipboard(h: &mut Harness) {
    h.vcx
        .update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(UNTOUCHED.into())));
}

fn clipboard(h: &mut Harness) -> String {
    h.vcx
        .update(|_, cx| cx.read_from_clipboard())
        .and_then(|item| item.text())
        .unwrap_or_default()
}

fn draw(h: &mut Harness) {
    use gpui_kit::test::TestWindowExt as _;
    h.vcx.run_until_parked();
    h.vcx.update(|window, cx| window.render_frame(cx));
}

fn says_copied(h: &mut Harness) -> bool {
    draw(h);
    let selector: &'static str = copied_selector(&copy_id(ReleaseTab::Overview)).leak();
    h.vcx.debug_bounds(selector).is_some()
}

#[gpui_kit::test]
async fn the_values_can_be_selected(cx: &mut TestAppContext) {
    let mut h = on_overview(cx);
    let selected = drag_select(&mut h, "helm-release-overview");
    let found: Vec<_> = ["shop", "web-1.3.0", "2026-11-13T09:00:00Z", "Upgrade 3"]
        .iter()
        .map(|value| selected.find(value))
        .collect();
    assert!(
        found.iter().all(Option::is_some) && found.is_sorted(),
        "the values, in order: {selected:?}"
    );
}

#[gpui_kit::test]
async fn c_copies_every_field(cx: &mut TestAppContext) {
    let mut h = on_overview(cx);
    assert!(!says_copied(&mut h));
    h.vcx.simulate_keystrokes("c");
    assert_eq!(clipboard(&mut h), COPIED);
    assert!(says_copied(&mut h));
    h.vcx.executor().advance_clock(COPIED_FEEDBACK);
    assert!(!says_copied(&mut h), "only briefly");
}

#[gpui_kit::test]
async fn the_button_and_the_palettes_action_copy_too(cx: &mut TestAppContext) {
    let mut h = on_overview(cx);
    let button = h.vcx.debug_bounds("helm-release-copy").expect("drawn");
    h.vcx.simulate_click(button.center(), Modifiers::none());
    assert_eq!(clipboard(&mut h), COPIED);
    assert!(says_copied(&mut h));

    h.vcx.executor().advance_clock(COPIED_FEEDBACK);
    set_clipboard(&mut h);
    assert!(!says_copied(&mut h));
    h.vcx.dispatch_action(CopyOverview);
    assert_eq!(clipboard(&mut h), COPIED);
    assert!(says_copied(&mut h));
}

/// #570: with Copy Overview's key removed, its hint says so.
#[gpui_kit::test]
async fn copys_hint_is_marked_unbound_without_its_key(cx: &mut TestAppContext) {
    use crate::util::test_ui::drew_an_unbound_key;
    let mut h = on_overview(cx);
    draw(&mut h);
    assert!(!h.vcx.update(|window, _| drew_an_unbound_key(window)));

    h.vcx.update(|window, cx| {
        cx.bind_keys([gpui_kit::KeyBinding::new(
            "c",
            gpui_kit::Unbind(gpui_kit::Action::name(&CopyOverview).into()),
            Some(super::super::commands::OVERVIEW_SHOWN_KEY_CONTEXT),
        )]);
        window.refresh();
    });
    draw(&mut h);
    assert!(h.vcx.update(|window, _| drew_an_unbound_key(window)));
    h.vcx.simulate_keystrokes("c");
    assert_eq!(clipboard(&mut h), UNTOUCHED);
}

/// On another tab, or with the connection's state drawn in its place, the
/// Overview isn't on screen, so `c` doesn't copy it.
#[gpui_kit::test]
async fn c_copies_nothing_while_the_overview_is_not_shown(cx: &mut TestAppContext) {
    let mut h = on_overview(cx);
    for tab in ["2", "3", "4", "5", "6"] {
        h.vcx.simulate_keystrokes(tab);
        draw(&mut h);
        h.vcx.simulate_keystrokes("c");
        assert_eq!(clipboard(&mut h), UNTOUCHED, "tab {tab}");
    }
    h.vcx.simulate_keystrokes("1");
    let connection = h.read(|panel, _| panel.connection.clone());
    h.vcx.update(|_, cx| {
        connection.update(cx, |connection, cx| {
            connection.state = ConnectionState::Failed("down".into());
            cx.notify();
        })
    });
    draw(&mut h);
    h.vcx.simulate_keystrokes("c");
    assert_eq!(clipboard(&mut h), UNTOUCHED, "disconnected");
}

/// The Overview redraws by itself, again and again, and only while it shows.
#[gpui_kit::test]
async fn the_dates_are_redrawn_while_the_overview_shows(cx: &mut TestAppContext) {
    let mut h = on_overview(cx);
    let redraws = Rc::new(Cell::new(0));
    let (count, panel) = (redraws.clone(), h.panel.clone());
    let _watch = h
        .vcx
        .update(|_, cx| cx.observe(&panel, move |_, _| count.set(count.get() + 1)));
    for _ in 0..3 {
        let before = redraws.get();
        h.vcx.executor().advance_clock(RELATIVE_DATE_TICK);
        draw(&mut h);
        assert!(redraws.get() > before, "redrawn");
    }

    h.vcx.simulate_keystrokes("5");
    draw(&mut h);
    h.vcx.executor().advance_clock(RELATIVE_DATE_TICK);
    draw(&mut h);
    let settled = redraws.get();
    h.vcx.executor().advance_clock(RELATIVE_DATE_TICK * 3);
    draw(&mut h);
    assert_eq!(redraws.get(), settled, "nothing to keep current");
}

/// `raw` as it reads at 2026-11-20T12:00:00Z, five hours behind UTC.
fn read_at_noon(raw: &str) -> String {
    let now: Timestamp = "2026-11-20T12:00:00Z".parse().unwrap();
    readable_date(raw, now, &TimeZone::fixed(offset(-5)))
}

#[test]
fn recent_dates_read_as_how_long_ago() {
    for (raw, expected) in [
        ("2026-11-20T12:00:00Z", "less than a minute ago"),
        ("2026-11-20T11:59:01Z", "less than a minute ago"),
        ("2026-11-20T11:59:00Z", "1 minute ago"),
        ("2026-11-20T11:00:01Z", "59 minutes ago"),
        ("2026-11-20T11:00:00Z", "1 hour ago"),
        ("2026-11-19T12:00:01Z", "23 hours ago"),
        ("2026-11-19T12:00:00Z", "1 day ago"),
        // Helm writes the time zone and fraction of the machine it ran on.
        ("2026-11-17T04:00:00.123456789-08:00", "2 days ago"),
        ("2026-10-21T12:00:01Z", "29 days ago"),
    ] {
        assert_eq!(read_at_noon(raw), format!("{expected} ({raw})"));
    }
}

#[test]
fn old_and_future_dates_read_as_local_dates() {
    for (raw, expected) in [
        ("2026-10-21T12:00:00Z", "Oct 21, 2026"),
        // Still the day before, five hours behind UTC.
        ("2026-03-02T04:59:59Z", "Mar 1, 2026"),
        ("2026-11-20T12:00:00.5Z", "Nov 20, 2026"),
        ("2027-01-05T12:00:00Z", "Jan 5, 2027"),
    ] {
        assert_eq!(read_at_noon(raw), format!("{expected} ({raw})"));
    }
}

#[test]
fn an_unparsable_date_reads_as_written() {
    for raw in ["", "yesterday", "2026-11-20", "2026-13-40T00:00:00Z"] {
        assert_eq!(read_at_noon(raw), raw);
    }
}
