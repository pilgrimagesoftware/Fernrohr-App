//! The rows and columns a list panel shows now: its kind's objects narrowed
//! to its namespaces and filter, and its default columns - which, for a kind
//! outside the per-kind table, follow the conditions its objects report
//! (`resource-status-message`). Drawing them is `render`'s.

use super::ObjectListPanel;
use crate::k8s::resource::object_list::table::{ListColumn, ListRow, visible_texts};
use crate::ui::{list_columns, list_search};
use gpui_kit::App;

impl ObjectListPanel {
    /// The kind's columns in their default order, given what its loaded
    /// objects have reported - a kind outside the per-kind table gains its
    /// Ready and Message columns once they report conditions.
    pub(in crate::k8s::resource::object_list) fn default_columns(
        &self,
        cx: &App,
    ) -> Vec<ListColumn> {
        ListColumn::for_kind(
            &self.kind,
            self.listed_conditions(cx),
            self.listed_printer_columns(cx),
            self.listed_owned(cx),
        )
    }

    /// The rows to show now: the kind's objects in this panel's namespaces
    /// whose shown columns' text contains the filter text, case-insensitively
    /// (`list-search` #189). A hidden column isn't searched, so the user can
    /// always see why a row matched.
    pub(in crate::k8s::resource::object_list) fn visible_rows(&self, cx: &App) -> Vec<ListRow> {
        let now = jiff::Timestamp::now();
        let namespaces = &self.scope.namespaces;
        let query = list_search::Query::new(&self.filter.query(cx));
        let shown = list_columns::shown_ids(self, cx);
        let mut columns = self.default_columns(cx);
        columns.retain(|column| shown.contains(&column.id));
        self.listed_rows(cx)
            .filter(|row| {
                namespaces.is_empty()
                    || row
                        .namespace
                        .as_ref()
                        .is_some_and(|namespace| namespaces.contains(namespace))
            })
            .map(|row| {
                let mut listed = ListRow::new(row.clone(), now);
                listed.forwards = self.forwards_of(row, cx);
                listed
            })
            .filter(|row| query.matches_any(visible_texts(row, &columns)))
            .collect()
    }
}
