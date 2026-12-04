//! #234: a list opens with its columns fitted to its first rows, exactly as
//! `=` fits them - once, not again as rows change, and never over widths
//! that are the user's (dragged, or restored with the panel).

use super::{
    Harness, column_widths, deployments, focus_table, harness, harness_full, object, press,
};
use crate::k8s::resource::object_list::table::SavedColumn;
use gpui_kit::component::table::TableEvent;
use gpui_kit::{Pixels, TestAppContext, px};
use kube::runtime::watcher;

/// Widens Name past its contents, as a drag would - the table opens fitted
/// (#234), so a fit has nothing to narrow until something widens a column.
pub(super) fn widen_name(h: &mut Harness) {
    use crate::ui::table_fit::FitColumns as _;
    let table = h
        .vcx
        .update(|_, cx| h.panel.read(cx).table.clone().expect("the table is drawn"));
    h.vcx.update(|_, cx| {
        table.update(cx, |table, cx| {
            table.delegate_mut().set_column_width(0, gpui_kit::px(400.));
            table.refresh(cx);
        })
    });
    h.vcx.run_until_parked();
}

/// Delivers `name` as a watch `Apply` and lets the panel redraw.
fn deliver(h: &mut Harness, name: &str) {
    let objects = h.vcx.update(|_, cx| h.panel.read(cx).objects.clone());
    h.vcx.update(|_, cx| {
        objects.update(cx, |table, cx| {
            table.apply(watcher::Event::Apply(object(name, Some("staging"))));
            cx.notify();
        })
    });
    h.vcx.run_until_parked();
}

/// What `=` makes of the table as it stands: widens Name, presses `=`, and
/// reads the widths back.
fn fitted_by_equals(h: &mut Harness) -> Vec<Pixels> {
    widen_name(h);
    focus_table(h);
    press(&mut h.vcx, "=");
    column_widths(h)
}

#[gpui_kit::test]
async fn a_list_opens_fitted_as_if_equals_was_pressed(cx: &mut TestAppContext) {
    let mut h = harness(cx, deployments(), vec![object("web", Some("staging"))]);
    let opened = column_widths(&mut h);
    assert_eq!(fitted_by_equals(&mut h), opened, "the same widths as `=`");
}

#[gpui_kit::test]
async fn the_fit_waits_for_the_first_rows(cx: &mut TestAppContext) {
    let mut h = harness(cx, deployments(), Vec::new());
    let empty = column_widths(&mut h);
    deliver(&mut h, "web");
    let first_rows = column_widths(&mut h);
    assert!(
        first_rows[0] < empty[0],
        "Name fits the short name once it arrives: {empty:?} -> {first_rows:?}"
    );
    assert_eq!(fitted_by_equals(&mut h), first_rows);
}

#[gpui_kit::test]
async fn later_rows_leave_the_widths_alone(cx: &mut TestAppContext) {
    let mut h = harness(cx, deployments(), vec![object("web", Some("staging"))]);
    let opened = column_widths(&mut h);
    deliver(&mut h, "a-much-longer-deployment-name-than-the-first");
    assert_eq!(column_widths(&mut h), opened, "fitted once, not per update");
}

#[gpui_kit::test]
async fn widths_the_user_set_before_the_rows_are_kept(cx: &mut TestAppContext) {
    let mut h = harness(cx, deployments(), Vec::new());
    let table = h
        .vcx
        .update(|_, cx| h.panel.read(cx).table.clone().expect("the table is drawn"));
    // What a drag on a divider ends with.
    let mut dragged = column_widths(&mut h);
    dragged[0] = px(333.);
    h.vcx.update(|_, cx| {
        table.update(cx, |_, cx| {
            cx.emit(TableEvent::ColumnWidthsChanged(dragged.clone()))
        })
    });
    h.vcx.run_until_parked();
    deliver(&mut h, "web");
    assert_eq!(column_widths(&mut h)[0], px(333.), "the user's width stays");
}

#[gpui_kit::test]
async fn a_restored_layout_keeps_its_widths(cx: &mut TestAppContext) {
    let mut h = harness_full(
        cx,
        deployments(),
        "kind-dev",
        vec![object("web", Some("staging"))],
        None,
        &[],
        |panel| {
            panel.initial_layout = vec![SavedColumn {
                id: "name".into(),
                width: 321.,
            }];
        },
    );
    assert_eq!(column_widths(&mut h)[0], px(321.), "the saved width stays");
}
