//! The Pods panel's part in choosing its columns (`ui::list_columns`).

use super::*;
use crate::k8s::resource::pods_table::PodColumn;
use crate::ui::list_columns::{ColumnHost, Offered, PanelColumns, shown_ids};
use crate::ui::list_sort::kind_key;

/// A new Pods list's columns. Name, the default sort's column, always shows.
pub(super) fn following() -> PanelColumns {
    PanelColumns::new(kind_key(&DiscoveredKind::pods()), PodColumn::Name.id())
}

impl PodsPanel {
    /// The columns shown now, which the filter matches.
    pub(in crate::k8s::resource::pods) fn shown_columns(&self, cx: &App) -> Vec<PodColumn> {
        shown_ids(self, cx)
            .iter()
            .filter_map(|id| PodColumn::from_id(id))
            .collect()
    }
}

impl ColumnHost for PodsPanel {
    fn columns(&self) -> &PanelColumns {
        &self.columns
    }

    fn columns_mut(&mut self) -> &mut PanelColumns {
        &mut self.columns
    }

    fn offered_columns(&self, _: &App) -> Vec<Offered> {
        PodColumn::DEFAULT_ORDER
            .iter()
            .map(|column| (column.id().into(), column.title().into()))
            .collect()
    }

    fn rows_label(&self) -> String {
        "Pods".into()
    }

    fn list_focus(&self, cx: &App) -> FocusHandle {
        self.table_focus_handle(cx)
    }
}

#[cfg(test)]
impl crate::ui::list_columns::test_support::DrawnList for PodsPanel {
    fn drawn(&self, cx: &App) -> Option<crate::ui::list_columns::test_support::Drawn> {
        let table = self.pod_table.as_ref()?;
        Some(crate::ui::list_columns::test_support::read(table, cx))
    }

    fn drag_header(
        panel: &gpui_kit::Entity<Self>,
        from: usize,
        to: usize,
        window: &mut gpui_kit::Window,
        cx: &mut App,
    ) {
        let table = panel
            .read(cx)
            .pod_table
            .clone()
            .expect("the table is drawn");
        crate::ui::list_columns::test_support::drag(&table, from, to, window, cx);
    }
}
