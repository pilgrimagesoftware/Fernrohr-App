//! The events browser's part in choosing its columns (`ui::list_columns`).

use super::columns::EventColumn;
use super::panel::EventsPanel;
use super::table::{DEFAULT_SORT, EventsTableDelegate};
use crate::ui::list_columns::{ColumnHost, ColumnTable, Offered, PanelColumns};
use crate::ui::list_sort::EVENTS_KEY;
use gpui_kit::{App, FocusHandle, Focusable as _, SharedString};

/// A new panel's columns. Last Seen, the default sort's column, always shows.
pub(super) fn following() -> PanelColumns {
    PanelColumns::new(EVENTS_KEY, DEFAULT_SORT.0.id())
}

impl ColumnTable for EventsTableDelegate {
    fn show_columns(&mut self, columns: &[SharedString], _: &PanelColumns) {
        self.set_columns(
            columns
                .iter()
                .filter_map(|id| EventColumn::from_id(id))
                .collect(),
        );
    }
}

impl ColumnHost for EventsPanel {
    fn columns(&self) -> &PanelColumns {
        &self.columns
    }

    fn columns_mut(&mut self) -> &mut PanelColumns {
        &mut self.columns
    }

    fn offered_columns(&self, _: &App) -> Vec<Offered> {
        EventColumn::DEFAULT_ORDER
            .iter()
            .map(|column| (column.id().into(), column.title().into()))
            .collect()
    }

    fn rows_label(&self) -> String {
        "Events".into()
    }

    fn list_focus(&self, cx: &App) -> FocusHandle {
        match &self.table {
            Some(table) => table.read(cx).focus_handle(cx),
            None => self.focus_handle.clone(),
        }
    }
}

#[cfg(test)]
impl crate::ui::list_columns::test_support::DrawnList for EventsPanel {
    fn drawn(&self, cx: &App) -> Option<crate::ui::list_columns::test_support::Drawn> {
        let table = self.table.as_ref()?;
        Some(crate::ui::list_columns::test_support::read(table, cx))
    }

    fn drag_header(
        panel: &gpui_kit::Entity<Self>,
        from: usize,
        to: usize,
        window: &mut gpui_kit::Window,
        cx: &mut App,
    ) {
        let table = panel.read(cx).table.clone().expect("the table is drawn");
        crate::ui::list_columns::test_support::drag(&table, from, to, window, cx);
    }
}
