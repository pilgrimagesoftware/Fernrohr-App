//! A list row's context menu: Open, Open in New Panel and, for a row with
//! owners, Go to Owner… (#535), then the actions the
//! row's kind and object are offered (`resource-specific-actions`), and last
//! Check All Rows, which acts on the whole list. Each of the row's is
//! built for the row the menu opened on and acts on that row, whatever the
//! selection is when it's clicked; it shows its command's key, read from the
//! panel's focus. Right-clicking a row selects it too.

use super::{ListRow, ObjectTableDelegate};
use crate::ui::bulk::commands::CheckAll;
use crate::ui::kind_actions::MenuEntry;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::table::TableState;
use gpui_kit::*;
use std::rc::Rc;

/// A row's kind-action items, built for that row when its menu opens.
pub(super) type KindMenu = Rc<dyn Fn(&ListRow) -> Vec<MenuEntry>>;

impl ObjectTableDelegate {
    /// What a row's menu offers beyond Open, and the focus it dispatches from.
    pub(in crate::k8s::resource::object_list) fn set_kind_menu(
        &mut self,
        focus: FocusHandle,
        items: impl Fn(&ListRow) -> Vec<MenuEntry> + 'static,
    ) {
        self.action_context = Some(focus);
        self.kind_menu = Some(Rc::new(items));
    }

    pub(super) fn row_menu(
        &mut self,
        row_ix: usize,
        menu: PopupMenu,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        let Some(row) = self.live_row(row_ix).cloned() else {
            return menu;
        };
        cx.defer_in(window, move |table, _window, cx| {
            table.set_selected_row(row_ix, cx);
        });
        let mut menu = match self.on_open.clone() {
            Some(on_open) => menu.item(
                PopupMenuItem::new("Open")
                    .on_click(move |_event, window, cx| on_open(row_ix, window, cx)),
            ),
            None => menu,
        };
        if let Some(open) = self.on_open_in_new_panel.clone() {
            let row = row.clone();
            menu = menu.item(
                PopupMenuItem::new("Open in New Panel")
                    .on_click(move |_event, window, cx| open(&row, window, cx)),
            );
        }
        if let Some(go_to) = self.on_go_to_owner.clone()
            && !row.object.controlled_by.is_empty()
        {
            let row = row.clone();
            menu = menu.item(
                // The action only shows its key beside it; the click runs `go_to`.
                PopupMenuItem::new("Go to Owner…")
                    .action(Box::new(super::super::commands::GoToOwner))
                    .on_click(move |_event, window, cx| go_to(&row, window, cx)),
            );
        }
        if let (Some(items), Some(focus)) = (self.kind_menu.clone(), self.action_context.clone()) {
            let items = items(&row);
            if !items.is_empty() {
                menu = menu.separator().action_context(focus);
                for MenuEntry { label, action, run } in items {
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .action(action)
                            .on_click(move |_event, window, cx| run(window, cx)),
                    );
                }
            }
        }
        // Through the panel, as its key does, so the panel redraws its bulk
        // bar too.
        match self.action_context.clone() {
            Some(focus) => menu
                .separator()
                .action_context(focus)
                .menu("Check All Rows", Box::new(CheckAll)),
            None => menu,
        }
    }
}
