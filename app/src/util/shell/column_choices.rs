//! The columns the user last chose for each kind of list (`list-table-columns`
//! D1): what the column chooser and a header drag record, and what every list
//! of the kind that doesn't have its own columns shows, live. App-wide and
//! saved with the workspace (`WorkspaceConfig::column_choices`), in the shape
//! of [`super::sort_defaults`]. Lists observe this global to redraw.

use crate::config::workspace::ColumnChoice;
use gpui_kit::{App, BorrowAppContext as _, Global};
use std::collections::BTreeMap;

/// Kind key (`ui::list_sort::kind_key`) to its chosen columns.
#[derive(Default)]
pub(crate) struct ColumnChoices(BTreeMap<String, ColumnChoice>);

impl Global for ColumnChoices {}

impl ColumnChoices {
    /// Starts the app with the choices saved last time.
    pub(super) fn load(cx: &mut App, choices: BTreeMap<String, ColumnChoice>) {
        cx.set_global(Self(choices));
    }

    /// Every choice, for saving the workspace.
    pub(super) fn snapshot(cx: &App) -> BTreeMap<String, ColumnChoice> {
        cx.try_global::<Self>()
            .map(|choices| choices.0.clone())
            .unwrap_or_default()
    }

    /// The columns chosen for `key`, if the user ever chose any.
    pub(crate) fn get<'a>(cx: &'a App, key: &str) -> Option<&'a ColumnChoice> {
        cx.try_global::<Self>()?.0.get(key)
    }

    /// Records `choice` for `key`, redraws the lists that follow it, and saves
    /// the workspace soon after.
    pub(crate) fn record(cx: &mut App, key: &str, choice: ColumnChoice) {
        cx.default_global::<Self>();
        cx.update_global(|choices: &mut Self, _| choices.0.insert(key.to_string(), choice));
        super::persist::schedule_save(cx);
    }
}

#[cfg(test)]
mod tests;
