//! The History tab on the panel: its table and filter kept in step with the
//! release, its actions, and drawing it.

use super::columns::RevisionRow;
use super::table::{HistoryDelegate, default_sort, reselect};
use crate::k8s::resource::helm::detail::commands::FocusHistorySearch;
use crate::k8s::resource::helm::detail::panel::{HelmReleasePanel, ReleaseTab};
use crate::k8s::resource::helm::list::Chart;
use crate::ui::list_keys::{self, Step};
use crate::ui::list_search::{self, ListSearch, Query};
use crate::ui::list_sort;
use crate::ui::table_fit::{self, FitAllColumns, InitialFit};
use gpui_kit::base::actions::{SelectDown, SelectUp};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
#[cfg(test)]
use gpui_kit::component::table::TableDelegate as _;
use gpui_kit::component::table::{DataTable, TableEvent, TableState};
use gpui_kit::*;

const SEARCH_PLACEHOLDER: &str = "Search revision, status, chart, description...";

/// What the History tab keeps between draws. The selection is the panel's.
#[derive(Default)]
pub(in crate::k8s::resource::helm::detail) struct HistoryTab {
    /// Built the first time the tab is drawn.
    table: Option<Entity<TableState<HistoryDelegate>>>,
    fit: InitialFit,
    search: ListSearch,
}

impl HistoryTab {
    /// Whether focus is on the table or the search box, which leave the
    /// window with the tab.
    fn has_focus(&self, window: &Window, cx: &App) -> bool {
        self.search.is_focused(window, cx)
            || self
                .table
                .as_ref()
                .is_some_and(|table| table.read(cx).focus_handle(cx).is_focused(window))
    }
}

impl HelmReleasePanel {
    /// The history as History's rows, newest first, before its filter.
    fn revision_rows(&self, cx: &App) -> Vec<RevisionRow> {
        self.history(cx)
            .iter()
            .map(|revision| RevisionRow::new(revision, self.fetched(revision.version)))
            .collect()
    }

    /// The selected revision, unless History's filter hides it: what Rollback,
    /// `v` and `m` may act on. Read from the release and the filter as they are
    /// now, not from the last draw.
    pub(in crate::k8s::resource::helm::detail) fn shown_selection(&self, cx: &App) -> Option<u32> {
        let selected = self.selected_revision(cx)?;
        let query = Query::new(&self.history_tab.search.query(cx));
        self.revision_rows(cx)
            .iter()
            .any(|row| row.version == selected && row.matches(&query))
            .then_some(selected)
    }

    /// The table, built the first time and given `rows` on every draw after.
    fn sync_history_table(
        &mut self,
        rows: Vec<RevisionRow>,
        no_match: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TableState<HistoryDelegate>> {
        let table = match &self.history_tab.table {
            Some(table) => table.clone(),
            None => {
                let table = Self::build_history_table(window, cx);
                self.history_tab.table = Some(table.clone());
                table
            }
        };
        // Fitted once every revision is read: before that most cells are empty.
        let read = rows.iter().all(|row| row.chart != Chart::Loading);
        let selected = self.selected_revision(cx);
        table.update(cx, |table, cx| {
            table.delegate_mut().set_rows(rows, selected, no_match);
            reselect(table, cx);
            cx.notify();
        });
        if read {
            table_fit::fit_first_rows(&mut self.history_tab.fit, &table, window, cx);
        }
        table
    }

    fn build_history_table(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TableState<HistoryDelegate>> {
        let columns = super::columns::HistoryColumn::DEFAULT_ORDER.map(|col| col.id().into());
        let sort = list_sort::starting(
            None,
            crate::util::shell::SortDefaults::get(cx, list_sort::HELM_HISTORY_KEY),
            &columns,
            default_sort(),
        );
        let table = cx.new(|cx| {
            TableState::new(HistoryDelegate::new(&sort), window, cx)
                .row_selectable(true)
                .col_selectable(false)
                .sortable(true)
                .col_movable(true)
                .col_resizable(true)
                // Down on the last revision stays there: wrapping round to
                // another one would change Rollback's target unnoticed.
                .loop_selection(false)
        });
        cx.subscribe(&table, |this, table, event, cx| match event {
            TableEvent::SelectRow(row_ix) => {
                let chosen = table.update(cx, |table, _| table.delegate_mut().chosen(*row_ix));
                if let Some(version) = chosen {
                    this.select(version, cx);
                }
            }
            TableEvent::ColumnWidthsChanged(widths) => {
                // Sized by the user: no fit on their behalf (#234).
                this.history_tab.fit.settle();
                table.update(cx, |table, _| table.delegate_mut().set_widths(widths));
            }
            _ => {}
        })
        .detach();
        table
    }

    pub(in crate::k8s::resource::helm::detail) fn history_tab(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let search = self
            .history_tab
            .search
            .input(SEARCH_PLACEHOLDER, window, cx);
        let query = Query::new(&self.history_tab.search.query(cx));
        let mut rows = self.revision_rows(cx);
        let total = rows.len();
        rows.retain(|row| row.matches(&query));
        let count = if query.is_empty() {
            format!("{total} revisions")
        } else {
            format!("{} of {total} revisions", rows.len())
        };
        let no_match = rows.is_empty() && total > 0;
        let table = self.sync_history_table(rows, no_match, window, cx);
        let size = table_fit::table_size(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(crate::ui::space::spacing(cx).control_gap)
            .child(list_search::search_row(
                div()
                    .on_action(cx.listener(Self::clear_history_search))
                    .child(crate::ui::text_field::text_field(&search, cx))
                    .into_any_element(),
                [div()
                    .flex_none()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(count)
                    .into_any_element()],
                None,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        DataTable::new(&table)
                            .stripe(true)
                            .bordered(true)
                            .scrollbar_visible(true, true)
                            .with_size(size),
                    )
                    .child(table_fit::divider_double_click(&table, size)),
            )
            .into_any_element()
    }

    /// Escape in the search box: clears it and hands focus to the table.
    fn clear_history_search(
        &mut self,
        _: &gpui_kit::component::input::Escape,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = match &self.history_tab.table {
            Some(table) => table.read(cx).focus_handle(cx),
            None => self.focus_handle.clone(),
        };
        self.history_tab.search.clear(&focus, window, cx);
        cx.notify();
    }

    /// Handles History's own actions on `el`, only while it shows: search,
    /// sort, fit, and Up and Down in a table with nothing selected.
    pub(in crate::k8s::resource::helm::detail) fn handle_history(
        &self,
        el: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.tab != ReleaseTab::History {
            return el;
        }
        list_sort::on_sort_actions(el, |this: &Self| this.history_tab.table.clone(), cx)
            .on_action(cx.listener(|this, _: &FocusHistorySearch, window, cx| {
                this.history_tab
                    .search
                    .focus(SEARCH_PLACEHOLDER, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FitAllColumns, window, cx| {
                if let Some(table) = &this.history_tab.table {
                    table_fit::fit_all_columns(table, table_fit::table_size(cx), window, cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &SelectDown, window, cx| {
                this.step_history(Step::Down, window, cx)
            }))
            .capture_action(
                cx.listener(|this, _: &SelectUp, window, cx| {
                    this.step_history(Step::Up, window, cx)
                }),
            )
    }

    /// Moves the selection one row in the displayed order, and focuses the
    /// table, unless the table has focus and steps itself (`list_keys`).
    pub(in crate::k8s::resource::helm::detail) fn step_history(
        &mut self,
        step: Step,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(table) = self.history_tab.table.clone()
            && list_keys::step(&table, &self.focus_handle, step, window, cx)
        {
            cx.stop_propagation();
        }
    }

    /// Takes focus back from History's table or search box when this draw
    /// leaves them out (another tab, a lost connection), or the panel's keys
    /// would stop working.
    pub(in crate::k8s::resource::helm::detail) fn reclaim_history_focus(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let drawn = self.tab == ReleaseTab::History && self.client(cx).is_some() && !self.gone(cx);
        if !drawn && self.history_tab.has_focus(window, cx) {
            self.focus_handle.focus(window, cx);
        }
    }

    /// The revisions the table shows, in order. Test-only.
    #[cfg(test)]
    pub(in crate::k8s::resource::helm) fn displayed_revisions(&self, cx: &App) -> Vec<u32> {
        self.history_tab
            .table
            .as_ref()
            .map(|table| table.read(cx).delegate().versions())
            .unwrap_or_default()
    }

    /// Makes every column `width` wide. Test-only.
    #[cfg(test)]
    pub(in crate::k8s::resource::helm) fn set_history_widths(
        &mut self,
        width: Pixels,
        cx: &mut Context<Self>,
    ) {
        if let Some(table) = &self.history_tab.table {
            table.update(cx, |table, cx| {
                let count = table.delegate().columns_count(cx);
                table.delegate_mut().set_widths(&vec![width; count]);
                table.refresh(cx);
            });
        }
        cx.notify();
    }

    /// The revision the table highlights. Test-only.
    #[cfg(test)]
    pub(in crate::k8s::resource::helm) fn highlighted_revision(&self, cx: &App) -> Option<u32> {
        let table = self.history_tab.table.as_ref()?.read(cx);
        table
            .delegate()
            .versions()
            .get(table.selected_row()?)
            .copied()
    }
}
