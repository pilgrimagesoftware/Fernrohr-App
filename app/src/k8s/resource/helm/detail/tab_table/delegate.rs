//! The table's delegate: column order, widths, sort, the displayed rows, and
//! which of them the panel has selected.

use super::TabColumn;
use crate::ui::list_sort::{Sort, SortableTable};
use crate::ui::table_fit::{FitColumns, HeaderBounds};
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableState};
use gpui_kit::*;

/// The sort the table opens with.
pub(super) fn default_sort<C: TabColumn>() -> Sort {
    let (column, descending) = C::DEFAULT_SORT;
    (column.id().into(), descending)
}

pub(super) struct TabDelegate<C: TabColumn> {
    /// In the tab's own order, which rows equal on the sorted column keep.
    natural: Vec<C::Row>,
    rows: Vec<C::Row>,
    columns: Vec<C>,
    sort: (C, bool),
    widths: Vec<(C, Pixels)>,
    /// The panel's selection, as of the last [`Self::set_rows`].
    selected: Option<C::RowId>,
    /// Selections [`reselect`] made whose `SelectRow` event hasn't arrived:
    /// the table emits the same event for those as for the user's.
    reselected: usize,
    header: HeaderBounds,
    /// Whether the filter hides every row.
    no_match: bool,
}

impl<C: TabColumn> TabDelegate<C> {
    pub(super) fn new(sort: &Sort) -> Self {
        let mut delegate = Self {
            natural: Vec::new(),
            rows: Vec::new(),
            columns: C::DEFAULT_ORDER.to_vec(),
            sort: C::DEFAULT_SORT,
            widths: Vec::new(),
            selected: None,
            reselected: 0,
            header: HeaderBounds::default(),
            no_match: false,
        };
        delegate.sort_by(sort);
        delegate
    }

    /// Replaces the rows (in the tab's own order) and the selection, keeping the sort.
    pub(super) fn set_rows(
        &mut self,
        rows: Vec<C::Row>,
        selected: Option<C::RowId>,
        no_match: bool,
    ) {
        self.natural = rows;
        self.selected = selected;
        self.no_match = no_match;
        self.apply_sort();
    }

    /// What the rows are, in displayed order.
    #[cfg(test)]
    pub(super) fn row_ids(&self) -> Vec<C::RowId> {
        self.rows.iter().map(C::row_id).collect()
    }

    /// What a `SelectRow` event for `row_ix` chose, or `None` if the
    /// event is only [`reselect`] following the panel.
    pub(super) fn chosen(&mut self, row_ix: usize) -> Option<C::RowId> {
        if self.reselected > 0 {
            self.reselected -= 1;
            return None;
        }
        self.rows.get(row_ix).map(C::row_id)
    }

    fn selected_index(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.rows.iter().position(|row| C::row_id(row) == *selected)
    }

    fn width_of(&self, column: C) -> Pixels {
        self.widths
            .iter()
            .find(|(col, _)| *col == column)
            .map_or(px(column.default_width()), |(_, width)| *width)
    }

    fn set_width(&mut self, column: C, width: Pixels) {
        match self.widths.iter_mut().find(|(col, _)| *col == column) {
            Some((_, current)) => *current = width,
            None => self.widths.push((column, width)),
        }
    }

    /// The table's `ColumnWidthsChanged`: every column's width, left to right.
    pub(super) fn set_widths(&mut self, widths: &[Pixels]) {
        for (column, width) in self.columns.clone().into_iter().zip(widths) {
            self.set_width(column, *width);
        }
    }

    fn apply_sort(&mut self) {
        let (column, descending) = self.sort;
        self.rows = self.natural.clone();
        self.rows.sort_by(|a, b| {
            if descending {
                column.compare(b, a)
            } else {
                column.compare(a, b)
            }
        });
    }
}

impl<C: TabColumn> TableDelegate for TabDelegate<C> {
    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        crate::ui::list_state::empty_body(self.no_match, cx)
    }

    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        let col = self.columns[col_ix];
        let column = Column::new(col.id(), col.title())
            .width(self.width_of(col))
            .sortable();
        match self.sort {
            (active, true) if active == col => column.sort(ColumnSort::Descending),
            (active, false) if active == col => column.sort(ColumnSort::Ascending),
            _ => column,
        }
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        use crate::ui::typography::TypeRole as _;
        let row = &self.rows[row_ix];
        let column = self.columns[col_ix];
        let selector = format!("{}-{}", C::row_selector(row), column.id());
        let cell = div()
            .debug_selector(move || selector.clone())
            .data_font()
            .flex()
            .items_center()
            .gap_1()
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis();
        let cell = column.draw(row, cell, cx);
        let full = column.text(row);
        crate::ui::clipped_cell::with_full_value(self, row_ix, col_ix, &full, cell, window, cx)
    }

    fn render_th(
        &mut self,
        col_ix: usize,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let title = self.columns[col_ix].title();
        self.header.track(col_ix, div().size_full().child(title))
    }

    fn cell_text(&self, row_ix: usize, col_ix: usize, _cx: &App) -> String {
        self.columns[col_ix].text(&self.rows[row_ix])
    }

    fn move_column(
        &mut self,
        col_ix: usize,
        to_ix: usize,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) {
        let column = self.columns.remove(col_ix);
        self.columns.insert(to_ix, column);
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        _sort: ColumnSort,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        // The table's own next step (`_sort`) is ignored: `list_sort` decides it.
        crate::ui::list_sort::header_clicked(self, col_ix, window, cx);
    }
}

impl<C: TabColumn> SortableTable for TabDelegate<C> {
    fn sort_columns(&self) -> Vec<SharedString> {
        self.columns
            .iter()
            .map(|column| SharedString::from(column.id()))
            .collect()
    }

    fn current_sort(&self) -> Option<Sort> {
        let (column, descending) = self.sort;
        Some((column.id().into(), descending))
    }

    fn sort_by(&mut self, (column, descending): &Sort) {
        if let Some(column) = C::from_id(column) {
            self.sort = (column, *descending);
            self.apply_sort();
        }
    }

    fn default_sort(&self) -> Sort {
        default_sort::<C>()
    }

    fn remember_as(&self) -> Option<&str> {
        Some(C::SORT_KEY)
    }

    /// Follows the selection to its new row and scrolls to it. Only
    /// after a sort: an update mustn't move what the user is looking at.
    fn after_sort(table: &mut TableState<Self>, cx: &mut Context<TableState<Self>>) {
        reselect(table, cx);
        if let Some(row_ix) = table.selected_row() {
            table.scroll_to_row(row_ix, cx);
        }
    }
}

impl<C: TabColumn> FitColumns for TabDelegate<C> {
    fn header_bounds(&self) -> &HeaderBounds {
        &self.header
    }

    fn set_column_width(&mut self, col_ix: usize, width: Pixels) {
        if let Some(column) = self.columns.get(col_ix).copied() {
            self.set_width(column, width);
        }
    }

    fn cell_adornment(&self, row_ix: usize, col_ix: usize, rem: Pixels, cx: &App) -> Pixels {
        self.rows
            .get(row_ix)
            .zip(self.columns.get(col_ix))
            .map_or(Pixels::ZERO, |(row, column)| column.adornment(row, rem, cx))
    }
}

/// Points the table at the panel's selection, wherever a sort, a
/// filter or an update moved it, and at nothing while the filter hides it.
pub(super) fn reselect<C: TabColumn>(
    table: &mut TableState<TabDelegate<C>>,
    cx: &mut Context<TableState<TabDelegate<C>>>,
) {
    match table.delegate().selected_index() {
        Some(row_ix) if table.selected_row() != Some(row_ix) => {
            table.delegate_mut().reselected += 1;
            table.set_selected_row(row_ix, cx);
        }
        Some(_) => {}
        None if table.selected_row().is_some() => table.clear_selection(cx),
        None => {}
    }
}
