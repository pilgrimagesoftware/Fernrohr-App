//! The column chooser's commands (`list-table-columns` D7): opening it from a
//! list panel, and what its keys do.

use crate::command::{Command, CommandRegistry, MenuSlot, ViewGroup};
use gpui_kit::{Action, actions};

actions!(
    list_columns,
    [
        ChooseColumns,
        ToggleColumn,
        MoveColumnUp,
        MoveColumnDown,
        ResetColumns,
        CloseColumnChooser
    ]
);

/// The key context every list panel whose columns can be chosen adds.
pub(crate) const PANEL_KEY_CONTEXT: &str = "ColumnedList";
const PANEL_COMMAND_CONTEXT: &str = "ColumnedList && !Input";
/// The chooser's own key context, and the one its list of columns adds. Space
/// is bound only in the second, so a focused button keeps its own Space.
pub(crate) const CHOOSER_KEY_CONTEXT: &str = "ColumnChooser";
pub(crate) const CHOOSER_LIST_KEY_CONTEXT: &str = "ColumnChooserList";

pub(crate) fn register_commands(registry: &mut CommandRegistry) {
    registry.register(Command {
        id: "list.choose_columns",
        title: "List: Choose Columns…",
        default_binding: "v",
        context: Some(PANEL_COMMAND_CONTEXT),
        action: Box::new(ChooseColumns),
        menu: None,
    });
    // A menu item is built once, so the one that serves every list isn't gated
    // to a context. With no such list in focus nothing handles it, and it
    // shows disabled (as `table_fit`'s does).
    registry.register(Command {
        id: "table.choose_columns",
        title: "Choose Columns…",
        default_binding: "",
        context: None,
        action: Box::new(ChooseColumns),
        menu: Some(MenuSlot::View(ViewGroup::TableColumns)),
    });
    for (id, title, default_binding, context, action) in [
        (
            "columns.toggle",
            "Columns: Show or Hide",
            "space",
            CHOOSER_LIST_KEY_CONTEXT,
            Box::new(ToggleColumn) as Box<dyn Action>,
        ),
        (
            "columns.move_up",
            "Columns: Move Up",
            "alt-up",
            CHOOSER_KEY_CONTEXT,
            Box::new(MoveColumnUp),
        ),
        (
            "columns.move_down",
            "Columns: Move Down",
            "alt-down",
            CHOOSER_KEY_CONTEXT,
            Box::new(MoveColumnDown),
        ),
        (
            "columns.reset",
            "Columns: Reset",
            "r",
            CHOOSER_KEY_CONTEXT,
            Box::new(ResetColumns),
        ),
        (
            "columns.close",
            "Columns: Done",
            "escape",
            CHOOSER_KEY_CONTEXT,
            Box::new(CloseColumnChooser),
        ),
    ] {
        registry.register(Command {
            id,
            title,
            default_binding,
            context: Some(context),
            action,
            menu: None,
        });
    }
}
