//! #234: the events browser opens with its columns fitted to its first
//! events, as `=` fits a list's - not at the delegate's default widths. The
//! once-only and user-widths rules are `ui::table_fit::InitialFit`'s, covered
//! by the object list's tests.

use super::table::{DEFAULT_SORT, EventsTableDelegate};
use super::tests::{fixture, harness};
use crate::ui::table_fit::{FitColumns as _, InitialFit};

#[gpui_kit::test]
async fn the_events_table_opens_fitted(cx: &mut gpui_kit::TestAppContext) {
    let mut h = harness(cx, fixture());
    let panel = h.panel.clone();
    let (fit, widths, defaults) = h.vcx.update(|_, cx| {
        let panel = panel.read(cx);
        let table = panel.table.clone().expect("the table is drawn");
        (
            panel.initial_fit,
            table.read(cx).delegate().column_widths(cx),
            EventsTableDelegate::new(Some(DEFAULT_SORT)).column_widths(cx),
        )
    });
    assert_eq!(fit, InitialFit::Settled, "fitted on the first rows");
    assert_ne!(widths, defaults, "not the default widths");
}
