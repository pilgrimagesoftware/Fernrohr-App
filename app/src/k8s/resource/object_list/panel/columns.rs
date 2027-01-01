//! A list panel's part in choosing its columns (`ui::list_columns`).

use super::ObjectListPanel;
use crate::k8s::cluster::discovery::DiscoveredKind;
use crate::k8s::resource::object_list::table::NAME;
use crate::ui::list_columns::{ColumnHost, Offered, PanelColumns};
use crate::ui::list_sort::kind_key;
use gpui_kit::{App, FocusHandle};

/// A new `kind` list's columns. Name, the default sort's column, always shows.
pub(in crate::k8s::resource::object_list) fn following(kind: &DiscoveredKind) -> PanelColumns {
    PanelColumns::new(kind_key(kind), NAME)
}

impl ColumnHost for ObjectListPanel {
    fn columns(&self) -> &PanelColumns {
        &self.columns
    }

    fn columns_mut(&mut self) -> &mut PanelColumns {
        &mut self.columns
    }

    fn offered_columns(&self, cx: &App) -> Vec<Offered> {
        self.default_columns(cx)
            .into_iter()
            .map(|column| (column.id, column.title))
            .collect()
    }

    fn rows_label(&self) -> String {
        self.kind.plural_name()
    }

    fn list_focus(&self, cx: &App) -> FocusHandle {
        self.table_focus_handle(cx)
    }
}

#[cfg(test)]
impl crate::ui::list_columns::test_support::DrawnList for ObjectListPanel {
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
