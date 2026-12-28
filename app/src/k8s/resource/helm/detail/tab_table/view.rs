//! The table on the panel: kept in step with its rows and filter, its actions,
//! and drawing it.

use super::delegate::{TabDelegate, default_sort, reselect};
use super::{PanelTable, TabColumn};
use crate::k8s::resource::helm::detail::commands::FocusTabSearch;
use crate::k8s::resource::helm::detail::panel::HelmReleasePanel;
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

type State<C> = TableState<TabDelegate<C>>;

/// What a tab's table keeps between draws. The selection is the panel's.
pub(in crate::k8s::resource::helm::detail) struct TabTable<C: TabColumn> {
    /// Built the first time the tab is drawn.
    table: Option<Entity<State<C>>>,
    fit: InitialFit,
    search: ListSearch,
}

impl<C: TabColumn> Default for TabTable<C> {
    fn default() -> Self {
        Self {
            table: None,
            fit: InitialFit::default(),
            search: ListSearch::default(),
        }
    }
}

impl<C: TabColumn> TabTable<C> {
    /// Whether focus is on the table or the search box, which leave the
    /// window with the tab.
    fn has_focus(&self, window: &Window, cx: &App) -> bool {
        self.search.is_focused(window, cx)
            || self
                .table
                .as_ref()
                .is_some_and(|table| table.read(cx).focus_handle(cx).is_focused(window))
    }

    /// What the table shows, in order. Test-only.
    #[cfg(test)]
    pub(in crate::k8s::resource::helm::detail) fn displayed(&self, cx: &App) -> Vec<C::RowId> {
        self.table
            .as_ref()
            .map(|table| table.read(cx).delegate().row_ids())
            .unwrap_or_default()
    }

    /// What the table highlights. Test-only.
    #[cfg(test)]
    pub(in crate::k8s::resource::helm::detail) fn highlighted(&self, cx: &App) -> Option<C::RowId> {
        let table = self.table.as_ref()?.read(cx);
        table
            .delegate()
            .row_ids()
            .get(table.selected_row()?)
            .cloned()
    }

    /// Makes every column `width` wide. Test-only.
    #[cfg(test)]
    pub(in crate::k8s::resource::helm::detail) fn set_widths(&self, width: Pixels, cx: &mut App) {
        if let Some(table) = &self.table {
            table.update(cx, |table, cx| {
                let count = table.delegate().columns_count(cx);
                table.delegate_mut().set_widths(&vec![width; count]);
                table.refresh(cx);
            });
        }
    }
}

impl HelmReleasePanel {
    /// `C`'s selection, unless its filter hides it: what its keys may act on.
    /// Read from the release and the filter as they are now, not from the last
    /// draw.
    pub(in crate::k8s::resource::helm::detail) fn shown_row<C: PanelTable>(
        &self,
        cx: &App,
    ) -> Option<C::RowId> {
        let selected = C::selected(self, cx)?;
        let query = Query::new(&C::table(self).search.query(cx));
        C::rows(self, cx)
            .iter()
            .any(|row| C::row_id(row) == selected && C::matches(row, &query))
            .then_some(selected)
    }

    /// The table, built the first time and given `rows` on every draw after.
    fn sync_table<C: PanelTable>(
        &mut self,
        rows: Vec<C::Row>,
        no_match: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<State<C>> {
        let table = match &C::table(self).table {
            Some(table) => table.clone(),
            None => {
                let table = Self::build_table::<C>(window, cx);
                C::table_mut(self).table = Some(table.clone());
                table
            }
        };
        // Fitted once every row is read: before that most cells are empty.
        let read = rows.iter().all(C::is_read);
        let selected = C::selected(self, cx);
        table.update(cx, |table, cx| {
            table.delegate_mut().set_rows(rows, selected, no_match);
            reselect(table, cx);
            cx.notify();
        });
        if read {
            table_fit::fit_first_rows(&mut C::table_mut(self).fit, &table, window, cx);
        }
        table
    }

    fn build_table<C: PanelTable>(window: &mut Window, cx: &mut Context<Self>) -> Entity<State<C>> {
        let columns: Vec<SharedString> =
            C::DEFAULT_ORDER.iter().map(|col| col.id().into()).collect();
        let sort = list_sort::starting(
            None,
            crate::util::shell::SortDefaults::get(cx, C::SORT_KEY),
            &columns,
            default_sort::<C>(),
        );
        let table = cx.new(|cx| {
            TableState::new(TabDelegate::<C>::new(&sort), window, cx)
                .row_selectable(true)
                .col_selectable(false)
                .sortable(true)
                .col_movable(true)
                .col_resizable(true)
                // Down on the last row stays there: wrapping round to another
                // one would change what the panel's keys act on unnoticed.
                .loop_selection(false)
        });
        cx.subscribe(&table, |this, table, event, cx| match event {
            TableEvent::SelectRow(row_ix) => {
                let chosen = table.update(cx, |table, _| table.delegate_mut().chosen(*row_ix));
                if let Some(id) = chosen {
                    C::select(this, id, cx);
                }
            }
            // Escape in the table clears its highlight, but the panel's keys
            // still have their target: the next draw shows it again.
            TableEvent::ClearSelection => cx.notify(),
            TableEvent::ColumnWidthsChanged(widths) => {
                // Sized by the user: no fit on their behalf (#234).
                C::table_mut(this).fit.settle();
                table.update(cx, |table, _| table.delegate_mut().set_widths(widths));
            }
            _ => {}
        })
        .detach();
        table
    }

    /// The search row and the table under it.
    pub(in crate::k8s::resource::helm::detail) fn table_tab<C: PanelTable>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let search = C::table_mut(self)
            .search
            .input(C::SEARCH_PLACEHOLDER, window, cx);
        let query = Query::new(&C::table(self).search.query(cx));
        let mut rows = C::rows(self, cx);
        let total = rows.len();
        rows.retain(|row| C::matches(row, &query));
        let noun = if total == 1 { C::NOUN.0 } else { C::NOUN.1 };
        let count = if query.is_empty() {
            format!("{total} {noun}")
        } else {
            format!("{} of {total} {noun}", rows.len())
        };
        let no_match = rows.is_empty() && total > 0;
        let table = self.sync_table::<C>(rows, no_match, window, cx);
        let size = table_fit::table_size(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(crate::ui::space::spacing(cx).control_gap)
            .child(list_search::search_row(
                div()
                    .on_action(cx.listener(Self::clear_table_search::<C>))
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
    }

    /// Escape in the search box: clears it and hands focus to the table.
    fn clear_table_search<C: PanelTable>(
        &mut self,
        _: &gpui_kit::component::input::Escape,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = match &C::table(self).table {
            Some(table) => table.read(cx).focus_handle(cx),
            None => self.focus_handle.clone(),
        };
        C::table(self).search.clear(&focus, window, cx);
        cx.notify();
    }

    /// Handles the table's own actions on `el`, only while its tab shows:
    /// search, sort, fit, and Up and Down in a table with nothing selected.
    pub(in crate::k8s::resource::helm::detail) fn handle_table<C: PanelTable>(
        &self,
        el: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.tab != C::TAB {
            return el;
        }
        list_sort::on_sort_actions(el, |this: &Self| C::table(this).table.clone(), cx)
            .on_action(cx.listener(|this, _: &FocusTabSearch, window, cx| {
                if C::is_drawn(this) {
                    C::table_mut(this)
                        .search
                        .focus(C::SEARCH_PLACEHOLDER, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &FitAllColumns, window, cx| {
                if let Some(table) = &C::table(this).table {
                    table_fit::fit_all_columns(table, table_fit::table_size(cx), window, cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &SelectDown, window, cx| {
                this.step_table::<C>(Step::Down, window, cx)
            }))
            .capture_action(cx.listener(|this, _: &SelectUp, window, cx| {
                this.step_table::<C>(Step::Up, window, cx)
            }))
    }

    /// Moves the selection one row in the displayed order, and focuses the
    /// table, unless the table has focus and steps itself (`list_keys`).
    pub(in crate::k8s::resource::helm::detail) fn step_table<C: PanelTable>(
        &mut self,
        step: Step,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !C::is_drawn(self) {
            return;
        }
        if let Some(table) = C::table(self).table.clone()
            && list_keys::step(&table, &self.focus_handle, step, window, cx)
        {
            cx.stop_propagation();
        }
    }

    /// Takes focus back from the table or its search box when this draw leaves
    /// them out (another tab, a lost connection, a message in the table's
    /// place), or the panel's keys would stop working.
    pub(in crate::k8s::resource::helm::detail) fn reclaim_table_focus<C: PanelTable>(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let drawn =
            self.tab == C::TAB && C::is_drawn(self) && self.client(cx).is_some() && !self.gone(cx);
        if !drawn && C::table(self).has_focus(window, cx) {
            self.focus_handle.focus(window, cx);
        }
    }
}
