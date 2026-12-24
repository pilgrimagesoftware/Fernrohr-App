//! The History table's delegate: column order, widths, sort, the displayed
//! rows, and which revision the panel has selected.

use super::columns::{HistoryColumn, RevisionRow};
use crate::k8s::resource::helm::list::{Chart, status_icon, status_tone};
use crate::ui::list_sort::{Sort, SortableTable};
use crate::ui::table_fit::{FitColumns, HeaderBounds};
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableState};
use gpui_kit::*;

/// The sort History opens with: newest first.
pub(super) fn default_sort() -> Sort {
    (HistoryColumn::Revision.id().into(), true)
}

pub(super) struct HistoryDelegate {
    /// Newest first, so revisions equal on the sorted column stay that way.
    natural: Vec<RevisionRow>,
    rows: Vec<RevisionRow>,
    columns: Vec<HistoryColumn>,
    sort: (HistoryColumn, bool),
    widths: Vec<(HistoryColumn, Pixels)>,
    /// The panel's selected revision, as of the last [`Self::set_rows`].
    selected: Option<u32>,
    /// Selections [`reselect`] made whose `SelectRow` event hasn't arrived:
    /// the table emits the same event for those as for the user's.
    reselected: usize,
    header: HeaderBounds,
    /// Whether the filter hides every revision.
    no_match: bool,
}

impl HistoryDelegate {
    pub(super) fn new(sort: &Sort) -> Self {
        let mut delegate = Self {
            natural: Vec::new(),
            rows: Vec::new(),
            columns: HistoryColumn::DEFAULT_ORDER.to_vec(),
            sort: (HistoryColumn::Revision, true),
            widths: Vec::new(),
            selected: None,
            reselected: 0,
            header: HeaderBounds::default(),
            no_match: false,
        };
        delegate.sort_by(sort);
        delegate
    }

    /// Replaces the rows (newest first) and the selection, keeping the sort.
    pub(super) fn set_rows(
        &mut self,
        rows: Vec<RevisionRow>,
        selected: Option<u32>,
        no_match: bool,
    ) {
        self.natural = rows;
        self.selected = selected;
        self.no_match = no_match;
        self.apply_sort();
    }

    /// The revisions in displayed order.
    #[cfg(test)]
    pub(super) fn versions(&self) -> Vec<u32> {
        self.rows.iter().map(|row| row.version).collect()
    }

    /// The revision a `SelectRow` event for `row_ix` chose, or `None` if the
    /// event is only [`reselect`] following the panel.
    pub(super) fn chosen(&mut self, row_ix: usize) -> Option<u32> {
        if self.reselected > 0 {
            self.reselected -= 1;
            return None;
        }
        self.rows.get(row_ix).map(|row| row.version)
    }

    fn selected_index(&self) -> Option<usize> {
        let selected = self.selected?;
        self.rows.iter().position(|row| row.version == selected)
    }

    fn width_of(&self, column: HistoryColumn) -> Pixels {
        self.widths
            .iter()
            .find(|(col, _)| *col == column)
            .map_or(px(column.default_width()), |(_, width)| *width)
    }

    fn set_width(&mut self, column: HistoryColumn, width: Pixels) {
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

impl TableDelegate for HistoryDelegate {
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

    /// Drawn as the Helm Releases list draws its cells: a status in its tone,
    /// with an icon for a failed or in-progress one, and an unreadable chart in
    /// the bad tone.
    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        use crate::ui::style::{self, Tone};
        use crate::ui::typography::TypeRole as _;
        use gpui_kit::component::{Icon, Sizable as _};
        let row = &self.rows[row_ix];
        let column = self.columns[col_ix];
        let version = row.version;
        let cell = div()
            .debug_selector(move || format!("helm-history-{version}-{}", column.id()))
            .data_font()
            .flex()
            .items_center()
            .gap_1()
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis();
        let text = column.text(row);
        let full = text.clone();
        let cell = match column {
            HistoryColumn::Status => cell
                .text_color(style::status(status_tone(&row.status), cx))
                .children(status_icon(&row.status).map(|icon| Icon::new(icon).xsmall()))
                .child(text),
            HistoryColumn::Chart if row.chart == Chart::Unreadable => {
                cell.text_color(style::status(Tone::Bad, cx)).child(text)
            }
            _ => cell.child(text),
        };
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

impl SortableTable for HistoryDelegate {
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
        if let Some(column) = HistoryColumn::from_id(column) {
            self.sort = (column, *descending);
            self.apply_sort();
        }
    }

    fn default_sort(&self) -> Sort {
        default_sort()
    }

    fn remember_as(&self) -> Option<&str> {
        Some(crate::ui::list_sort::HELM_HISTORY_KEY)
    }

    /// Follows the selected revision to its new row and scrolls to it. Only
    /// after a sort: an update mustn't move what the user is looking at.
    fn after_sort(table: &mut TableState<Self>, cx: &mut Context<TableState<Self>>) {
        reselect(table, cx);
        if let Some(row_ix) = table.selected_row() {
            table.scroll_to_row(row_ix, cx);
        }
    }
}

impl FitColumns for HistoryDelegate {
    fn header_bounds(&self) -> &HeaderBounds {
        &self.header
    }

    fn set_column_width(&mut self, col_ix: usize, width: Pixels) {
        if let Some(column) = self.columns.get(col_ix).copied() {
            self.set_width(column, width);
        }
    }

    /// The Status cell's icon, drawn before its text.
    fn cell_adornment(&self, row_ix: usize, col_ix: usize, rem: Pixels, _cx: &App) -> Pixels {
        let has_icon = self
            .rows
            .get(row_ix)
            .zip(self.columns.get(col_ix))
            .is_some_and(|(row, column)| {
                *column == HistoryColumn::Status && status_icon(&row.status).is_some()
            });
        if has_icon {
            crate::ui::table_fit::status_icon_adornment(rem)
        } else {
            Pixels::ZERO
        }
    }
}

/// Points the table at the panel's selected revision, wherever a sort, a
/// filter or an update moved it, and at nothing while the filter hides it.
pub(super) fn reselect(
    table: &mut TableState<HistoryDelegate>,
    cx: &mut Context<TableState<HistoryDelegate>>,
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
