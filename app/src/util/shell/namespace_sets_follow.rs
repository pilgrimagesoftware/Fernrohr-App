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
    panel: Option<OpenedPanel>,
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
        let sets = NamespaceSets::get(cx);
        let changes: Vec<Move> = open_panels
            .iter()
            .filter(|open| open.key.set.is_some())
            .filter_map(|open| {
                let (namespaces, set) = resolve(open.key.set, &open.key.namespaces, sets);
                let changed = namespaces != open.key.namespaces || set != open.key.set;
                changed.then(|| Move {
                    id: open.id,
                    panel: open.panel.clone(),
                    namespaces,
                    set,
                })
            })
            .collect();
        if changes.is_empty() {
            return;
        }
        let dock_area = dock_area.clone();
        for Move {
            id,
            panel,
            namespaces,
            set,
        } in changes
        {
            // A restored panel has no typed handle here; the dock still has it.
            let Some(opened) = panel.or_else(|| nav::opened_panel_for(dock_area.read(cx), id, cx))
            else {
                continue;
            };
            if opened.set_namespaces(namespaces.clone(), set, cx) {
                self.rescope(id, namespaces, set, cx);
            }
        }
    }
}
