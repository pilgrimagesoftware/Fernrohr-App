//! A list row's way to its owners (#535): `g` on the selected row, or the row
//! menu's "Go to Owner…", opens the "Go to…" picker over the objects its
//! `ownerReferences` name - the picker a detail view's links use, so following
//! one opens or focuses the owner's panel through the window's one open path.
//! The Controlled By column itself is the list model's; this owns only the
//! route out of a row.

use super::ObjectListPanel;
use crate::k8s::cluster::discovery_registry::DiscoveryRegistry;
use crate::k8s::resource::object_list::commands::GoToOwner;
use crate::k8s::resource::object_list::table::ListRow;
use crate::ui::link::{self, GoToEntry};
use gpui_kit::{App, Context, Window};

/// The field a row's owners are listed under in the picker, as a detail
/// view's Overview names them.
const FIELD: &str = "Controlled By";

impl ObjectListPanel {
    /// `g`: the selected row's owners, in the picker.
    pub(in crate::k8s::resource::object_list) fn on_action_go_to_owner(
        &mut self,
        _: &GoToOwner,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.selected_row(cx).and_then(|row_ix| {
            self.table
                .as_ref()?
                .read(cx)
                .delegate()
                .live_row(row_ix)
                .cloned()
        }) else {
            return;
        };
        self.go_to_owners(&row, window, cx);
    }

    /// Opens the picker over `row`'s followable owners; nothing for a row
    /// with none.
    pub(in crate::k8s::resource::object_list) fn go_to_owners(
        &self,
        row: &ListRow,
        window: &mut Window,
        cx: &mut App,
    ) {
        let entries = self.owner_entries(row, cx);
        if entries.is_empty() {
            return;
        }
        link::open_go_to(
            entries,
            self.scope.context_name.clone(),
            self.focus_handle.clone(),
            window,
            cx,
        );
    }

    /// `row`'s owners the picker can follow - those with a panel to open.
    fn owner_entries(&self, row: &ListRow, cx: &mut App) -> Vec<GoToEntry> {
        let discovery = DiscoveryRegistry::kinds(cx, &self.scope.context_name);
        link::followable(
            row.object
                .controlled_by
                .iter()
                .map(|owner| GoToEntry::new(owner.clone(), FIELD)),
            discovery.read(cx).kinds(),
        )
    }

    /// The filter's text. Test-only: what `g` typed into the filter left.
    #[cfg(test)]
    pub(crate) fn test_filter_query(&self, cx: &App) -> String {
        self.filter.query(cx).to_string()
    }
}
