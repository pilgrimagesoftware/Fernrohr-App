//! #234: the Pods table opens with its columns fitted to its first pods, as
//! `=` fits them - the shared mechanism is `ui::table_fit::InitialFit`, whose
//! once-only and user-widths rules the object list's tests cover.

use super::search_tests::{harness, press};
use crate::ui::table_fit::FitColumns as _;
use gpui_kit::{Focusable as _, px};

#[gpui_kit::test]
async fn the_pods_table_opens_fitted_as_if_equals_was_pressed(cx: &mut gpui_kit::TestAppContext) {
    let mut h = harness(cx, &[], |_| {});
    let panel = h.panel.clone();
    let table = h.vcx.update(|_, cx| {
        panel
            .read(cx)
            .pod_table
            .clone()
            .expect("the table is drawn")
    });
    let widths = |h: &mut super::search_tests::Harness| {
        h.vcx
            .update(|_, cx| table.read(cx).delegate().column_widths(cx))
    };
    let opened = widths(&mut h);

    h.vcx.update(|window, cx| {
        table.update(cx, |table, cx| {
            table.delegate_mut().set_column_width(0, px(400.));
            table.refresh(cx);
        });
        table.read(cx).focus_handle(cx).focus(window, cx);
    });
    h.vcx.run_until_parked();
    press(&mut h.vcx, "=");
    assert_eq!(widths(&mut h), opened, "the same widths as `=`");
}
