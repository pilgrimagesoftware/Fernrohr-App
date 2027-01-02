//! The Helm Releases list's part in choosing its columns (`ui::list_columns`).

use super::columns::HelmColumn;
use super::panel::HelmReleasesPanel;
use super::table::{DEFAULT_SORT, HelmTableDelegate};
use crate::ui::list_columns::{ColumnHost, ColumnTable, Offered, PanelColumns};
use crate::ui::list_sort::HELM_RELEASES_KEY;
use gpui_kit::{App, FocusHandle, Focusable as _, SharedString};

/// A new panel's columns. Name, the default sort's column, always shows.
pub(super) fn following() -> PanelColumns {
    PanelColumns::new(HELM_RELEASES_KEY, DEFAULT_SORT.0.id())
}

impl ColumnTable for HelmTableDelegate {
    fn show_columns(&mut self, columns: &[SharedString], _: &PanelColumns) {
        self.set_columns(
            columns
                .iter()
                .filter_map(|id| HelmColumn::from_id(id))
                .collect(),
        );
    }
}

impl ColumnHost for HelmReleasesPanel {
    fn columns(&self) -> &PanelColumns {
        &self.columns
    }

    fn columns_mut(&mut self) -> &mut PanelColumns {
        &mut self.columns
    }

    fn offered_columns(&self, _: &App) -> Vec<Offered> {
        HelmColumn::DEFAULT_ORDER
            .iter()
            .map(|column| (column.id().into(), column.title().into()))
            .collect()
    }

    fn rows_label(&self) -> String {
        "Helm Releases".into()
    }

    fn list_focus(&self, cx: &App) -> FocusHandle {
        match &self.table {
            Some(table) => table.read(cx).focus_handle(cx),
            None => self.focus_handle.clone(),
        }
    }
}

#[cfg(test)]
impl crate::ui::list_columns::test_support::DrawnList for HelmReleasesPanel {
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
