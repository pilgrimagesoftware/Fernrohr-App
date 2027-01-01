//! What a list panel and its table provide for the column choice to work on
//! them, and the steps all four share: bringing a table to the shown columns,
//! and recording a header drag.

use super::PanelColumns;
use super::arrange;
use crate::ui::list_sort::SortableTable;
use crate::util::shell::ColumnChoices;
use gpui_kit::component::table::TableState;
use gpui_kit::{App, Context, Entity, FocusHandle, Render, SharedString};
use serde_json::Value;

/// A column a list has now: its id and title.
pub(crate) type Offered = (SharedString, SharedString);

/// A list table's delegate, as far as which columns it shows goes.
pub(crate) trait ColumnTable: SortableTable + 'static {
    /// Shows exactly `columns`, in that order. One shown before keeps its
    /// width; another takes its restored one from `saved`, or its default.
    fn show_columns(&mut self, columns: &[SharedString], saved: &PanelColumns);
}

/// A list panel whose columns can be chosen.
pub(crate) trait ColumnHost: Render + Sized {
    fn columns(&self) -> &PanelColumns;
    fn columns_mut(&mut self) -> &mut PanelColumns;
    /// Every column the list has now, in default order.
    fn offered_columns(&self, cx: &App) -> Vec<Offered>;
    /// What its rows are called: "Pods".
    fn rows_label(&self) -> String;
    /// Where focus returns when the chooser closes.
    fn list_focus(&self, cx: &App) -> FocusHandle;
}

/// The ids of every column `panel` has now, in default order.
pub(crate) fn offered_ids<P: ColumnHost>(panel: &P, cx: &App) -> Vec<SharedString> {
    let offered = panel.offered_columns(cx);
    offered.into_iter().map(|(id, _)| id).collect()
}

/// Redraws `panel` when any kind's choice changes.
pub(crate) fn follow_choices<P: 'static>(cx: &mut Context<P>) {
    cx.observe_global::<ColumnChoices>(|_, cx| cx.notify())
        .detach();
}

/// The ids of the columns `panel` shows now, in order: what its filter
/// matches.
pub(crate) fn shown_ids<P: ColumnHost>(panel: &P, cx: &App) -> Vec<SharedString> {
    let columns = panel.columns();
    arrange::shown(
        &offered_ids(panel, cx),
        &columns.choice(cx),
        columns.pinned(),
    )
}

/// Has a new table start with the columns `panel` shows.
pub(crate) fn starting_columns<P: ColumnHost>(panel: &P, table: &mut impl ColumnTable, cx: &App) {
    table.show_columns(&shown_ids(panel, cx), panel.columns());
}

/// Gives a newly opened `panel` the columns a saved panel's `state` holds. Its
/// table is fitted to its own rows, so the saved widths aren't taken.
pub(crate) fn adopt<P: ColumnHost>(panel: &mut P, state: &Value) {
    let columns = panel.columns_mut();
    *columns = columns.clone().restored_from(state).without_widths();
}

/// Brings `panel`'s `table` to the columns its choice shows now. If that hides
/// the sorted column, the table takes its default sort, and the sort
/// remembered for the kind is left alone (D6).
pub(crate) fn sync<P: ColumnHost, D: ColumnTable>(
    panel: &mut P,
    table: &Entity<TableState<D>>,
    cx: &mut App,
) {
    let shown = shown_ids(panel, cx);
    let choice = panel.columns().choice(cx).into_owned();
    let columns = panel.columns_mut();
    columns.forget_hidden_widths(&choice);
    table.update(cx, |table, cx| {
        let delegate = table.delegate_mut();
        let sorted_by_hidden = delegate
            .current_sort()
            .is_some_and(|(column, _)| arrange::is_hidden(&choice, &column, columns.pinned()));
        let changed = delegate.sort_columns() != shown;
        if changed {
            delegate.show_columns(&shown, columns);
        }
        if sorted_by_hidden {
            let default = delegate.default_sort();
            delegate.sort_by(&default);
        }
        if changed || sorted_by_hidden {
            table.refresh(cx);
        }
    });
}

/// Records a header drag in `panel`'s `table` that left the column now at `to`
/// there.
pub(crate) fn dragged<P: ColumnHost, D: ColumnTable>(
    panel: &mut P,
    table: &Entity<TableState<D>>,
    to: usize,
    cx: &mut App,
) {
    let shown = table.read(cx).delegate().sort_columns();
    let offered = offered_ids(panel, cx);
    panel
        .columns_mut()
        .edit(cx, |choice| arrange::drag(choice, &offered, &shown, to));
}
