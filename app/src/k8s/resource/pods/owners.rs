//! The Pods panel's way to a pod's owners (#535): `g` on the selected row, or
//! its menu's "Go to Owner…", opens the "Go to…" picker over the objects the
//! pod's `ownerReferences` name - its ReplicaSet, Job, StatefulSet - as a
//! detail view's links do. The Controlled By column is the table's; this owns
//! only the route out of a row.

use super::*;
use crate::k8s::cluster::discovery_registry::DiscoveryRegistry;
use crate::ui::link::{self, GoToEntry};

/// The field a pod's owners are listed under in the picker, as its detail
/// panel names them.
const FIELD: &str = "Controlled By";

impl PodsPanel {
    /// Whether any listed pod has an owner: whether the Owner hint shows.
    pub(super) fn listed_owned(&self, cx: &App) -> bool {
        self.pod_table.as_ref().is_some_and(|table| {
            table
                .read(cx)
                .delegate()
                .rows()
                .iter()
                .any(|row| !row.row.controlled_by.is_empty())
        })
    }

    /// `g`: the selected pod's owners, in the picker; nothing for a pod with
    /// none.
    pub(super) fn on_action_go_to_owner(
        &mut self,
        _: &GoToOwner,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(owners) = self.pod_table.as_ref().and_then(|table| {
            let table = table.read(cx);
            let row = table
                .selected_row()
                .and_then(|row_ix| table.delegate().live_row(row_ix))?;
            Some(row.row.controlled_by.clone())
        }) else {
            return;
        };
        let context_name = self.scope.context_name.clone();
        let discovery = DiscoveryRegistry::kinds(cx, &context_name);
        let entries = link::followable(
            owners.into_iter().map(|owner| GoToEntry::new(owner, FIELD)),
            discovery.read(cx).kinds(),
        );
        if entries.is_empty() {
            return;
        }
        link::open_go_to(entries, context_name, self.focus_handle.clone(), window, cx);
    }
}
