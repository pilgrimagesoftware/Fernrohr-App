//! Keeping the panels that follow a namespace set on the set as it stands
//! (`namespace-set-reference` D4): on every change to the saved sets, and once
//! when a workspace's layout is in, the window re-resolves each panel holding a
//! set id. A panel whose set's namespaces changed is re-scoped; one whose set
//! is gone keeps the namespaces it last had, as a static list. A rename changes
//! neither - the panel's namespace picker names the set by id, and redraws on
//! the change itself. Static panels are left alone.

use super::namespace_defaults::{NamespaceDefaults, resolve};
use super::{MainWindow, WindowMode};
use crate::config::namespaces::SetId;
use crate::ui::namespace_sets::store::NamespaceSets;
use crate::ui::nav::{self, OpenedPanel};
use gpui_kit::component::dock::PanelId;
use gpui_kit::*;

/// One open panel the sets moved: where it is, and the scope it now has.
struct Move {
    id: PanelId,
    panel: OpenedPanel,
    namespaces: Vec<String>,
    set: Option<SetId>,
}

impl MainWindow {
    /// Re-resolves every panel and context default following a set.
    pub(super) fn follow_namespace_sets(&mut self, cx: &mut Context<Self>) {
        NamespaceDefaults::follow_sets(cx);
        let WindowMode::Workspace {
            open_panels,
            dock_area,
            ..
        } = &self.mode
        else {
            return;
        };
        // Each panel's own scope, not the window's key for it: a hand pick in
        // a panel detaches it whether or not the window heard about it.
        let dock_area = dock_area.clone();
        let candidates: Vec<(PanelId, OpenedPanel)> = open_panels
            .iter()
            .filter_map(|open| {
                let opened = open
                    .panel
                    .clone()
                    .or_else(|| nav::opened_panel_for(dock_area.read(cx), open.id, cx))?;
                Some((open.id, opened))
            })
            .collect();
        let sets = NamespaceSets::get(cx);
        let changes: Vec<Move> = candidates
            .into_iter()
            .filter_map(|(id, panel)| {
                let (current, followed) = panel.namespace_scope(cx);
                followed?;
                let (namespaces, set) = resolve(followed, &current, sets);
                let changed = namespaces != current || set != followed;
                changed.then_some(Move {
                    id,
                    panel,
                    namespaces,
                    set,
                })
            })
            .collect();
        if changes.is_empty() {
            return;
        }
        for Move {
            id,
            panel,
            namespaces,
            set,
        } in changes
        {
            if panel.set_namespaces(namespaces.clone(), set, cx) {
                self.rescope(id, namespaces, set, cx);
            }
        }
    }
}
