//! Which of the kind's columns the table shows: the offered ones, which change
//! as objects report conditions or owners, and the shown ones the column
//! choice picks from them (`ui::list_columns`).

use super::{ListColumn, ObjectTableDelegate};
use crate::ui::list_columns::{ColumnTable, PanelColumns};
use gpui_kit::{SharedString, px};

impl ObjectTableDelegate {
    /// A new table showing `shown` of `offered`, at the widths `saved` has.
    pub(in crate::k8s::resource::object_list) fn opening(
        offered: Vec<ListColumn>,
        shown: &[SharedString],
        saved: &PanelColumns,
    ) -> Self {
        let mut table = Self::new(offered);
        // None is shown yet, so each takes its saved width.
        table.columns.clear();
        table.show_columns(shown, saved);
        table
    }

    /// Takes the columns the kind has now. Those shown already keep their
    /// width; which are shown is [`ColumnTable::show_columns`]'.
    pub(in crate::k8s::resource::object_list) fn set_offered(&mut self, offered: Vec<ListColumn>) {
        for column in &mut self.columns {
            if let Some(now) = offered.iter().find(|now| now.id == column.id) {
                *column = ListColumn {
                    width: column.width,
                    ..now.clone()
                };
            }
        }
        self.offered = offered;
    }

    /// The width `column` is drawn at, or would open at if it isn't shown.
    pub(in crate::k8s::resource::object_list) fn width_of(&self, column: &str) -> Option<f32> {
        self.columns
            .iter()
            .chain(&self.offered)
            .find(|known| known.id == column)
            .map(|known| f32::from(known.width))
    }
}

impl ColumnTable for ObjectTableDelegate {
    fn show_columns(&mut self, columns: &[SharedString], saved: &PanelColumns) {
        self.columns = columns
            .iter()
            .filter_map(|id| {
                if let Some(shown) = self.columns.iter().find(|column| column.id == *id) {
                    return Some(shown.clone());
                }
                let mut column = self.offered.iter().find(|column| column.id == *id)?.clone();
                if let Some(width) = saved.width_of(id) {
                    column.width = px(width);
                }
                Some(column)
            })
            .collect();
        self.apply_sort();
    }
}

#[cfg(test)]
mod tests;
