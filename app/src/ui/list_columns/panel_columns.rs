//! One list panel's columns: whether it follows its kind's choice or has its
//! own (`list-table-columns` D4), what an edit in it changes (D5), and the
//! shape it saves.

use super::arrange;
use crate::config::workspace::ColumnChoice;
use crate::util::shell::ColumnChoices;
use gpui_kit::{App, SharedString};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::borrow::Cow;

/// The key a panel's state keeps its columns under.
pub(crate) const SAVED_COLUMNS: &str = "columns";
/// The key that says whether those are the panel's own. Loading a saved layout
/// sets it on every list with columns; a session saved before it existed lacks
/// it.
pub(crate) const OWN_COLUMNS: &str = "own_columns";

/// Whose choice a panel shows.
#[derive(Clone, Debug, PartialEq)]
enum Source {
    /// Its kind's, live.
    Kind,
    /// Its own, from a saved layout.
    Own(ColumnChoice),
    /// The order it was left in by a version that kept one per panel: shown
    /// until its kind has a choice, so an upgrade moves nothing.
    Unmarked(ColumnChoice),
}

/// A list panel's columns.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PanelColumns {
    /// The kind's key in [`ColumnChoices`].
    key: SharedString,
    /// The default sort's column, which is always shown (D3).
    pinned: SharedString,
    source: Source,
    /// Widths restored with the panel, for columns the table hasn't drawn yet.
    widths: Vec<(String, f32)>,
}

/// One column as a panel saves it.
#[derive(Serialize, Deserialize)]
struct SavedColumn {
    id: String,
    /// Absent where widths aren't kept, or the table was never drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    width: Option<f32>,
    #[serde(default)]
    hidden: bool,
}

impl PanelColumns {
    /// A new panel's: it follows its kind.
    pub(crate) fn new(key: impl Into<SharedString>, pinned: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            pinned: pinned.into(),
            source: Source::Kind,
            widths: Vec::new(),
        }
    }

    /// The default columns whatever the kind's choice, for a table inside
    /// another panel, where no chooser is offered.
    pub(crate) fn detached(mut self) -> Self {
        self.source = Source::Own(ColumnChoice::default());
        self
    }

    /// Takes the columns a saved panel's `state` holds, if any. An entry that
    /// can't be read is skipped.
    pub(crate) fn restored_from(mut self, state: &Value) -> Self {
        let saved: Vec<SavedColumn> = state[SAVED_COLUMNS]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|column| SavedColumn::deserialize(column).ok())
            .collect();
        self.widths = saved
            .iter()
            .filter_map(|column| Some((column.id.clone(), column.width?)))
            .filter(|(_, width)| *width > 0.)
            .collect();
        let choice = ColumnChoice {
            hidden: saved
                .iter()
                .filter(|column| column.hidden)
                .map(|column| column.id.clone())
                .collect(),
            order: saved.into_iter().map(|column| column.id).collect(),
        };
        self.source = match state[OWN_COLUMNS].as_bool() {
            _ if choice.order.is_empty() => Source::Kind,
            Some(true) => Source::Own(choice),
            Some(false) => Source::Kind,
            None => Source::Unmarked(choice),
        };
        self
    }

    /// The same columns, each to open at its default width.
    pub(super) fn without_widths(mut self) -> Self {
        self.widths.clear();
        self
    }

    /// Writes the columns into a panel's saved `state`: every one of `offered`
    /// and any the choice names besides, at `width`'s width where there is one.
    pub(crate) fn save_into(
        &self,
        state: &mut Value,
        offered: &[SharedString],
        width: impl Fn(&str) -> Option<f32>,
        cx: &App,
    ) {
        let columns: Vec<SavedColumn> = arrange::flattened(offered, &self.choice(cx), &self.pinned)
            .into_iter()
            .map(|(id, hidden)| SavedColumn {
                width: width(&id).or_else(|| self.width_of(&id)),
                id: id.to_string(),
                hidden,
            })
            .collect();
        state[SAVED_COLUMNS] = json!(columns);
        state[OWN_COLUMNS] = match &self.source {
            Source::Own(_) => json!(true),
            Source::Unmarked(_) if self.kind_choice(cx).is_none() => Value::Null,
            Source::Unmarked(_) | Source::Kind => json!(false),
        };
    }

    fn kind_choice<'a>(&self, cx: &'a App) -> Option<&'a ColumnChoice> {
        ColumnChoices::get(cx, &self.key)
    }

    /// The choice the panel shows now.
    pub(super) fn choice<'a>(&'a self, cx: &'a App) -> Cow<'a, ColumnChoice> {
        let kind = self.kind_choice(cx);
        match &self.source {
            Source::Own(choice) => Cow::Borrowed(choice),
            Source::Unmarked(choice) => Cow::Borrowed(kind.unwrap_or(choice)),
            Source::Kind => kind.map_or_else(|| Cow::Owned(ColumnChoice::default()), Cow::Borrowed),
        }
    }

    /// Whether the panel has its own columns rather than its kind's.
    pub(crate) fn is_own(&self) -> bool {
        matches!(self.source, Source::Own(_))
    }

    pub(super) fn pinned(&self) -> &SharedString {
        &self.pinned
    }

    /// Changes the choice the panel shows: its own if it has one, else its
    /// kind's, in every list that follows it.
    pub(super) fn edit(&mut self, cx: &mut App, change: impl FnOnce(&mut ColumnChoice)) {
        if let Source::Own(choice) = &mut self.source {
            change(choice);
            return;
        }
        let mut choice = self.choice(cx).into_owned();
        change(&mut choice);
        ColumnChoices::record(cx, &self.key, choice);
        self.source = Source::Kind;
    }

    /// Drops the panel's own columns, so it follows its kind again - or, if it
    /// does already, puts the kind back to its defaults. That is recorded, as
    /// an empty choice, so a panel still showing an older version's order
    /// takes the defaults too.
    pub(super) fn reset(&mut self, cx: &mut App) {
        if !self.is_own() {
            ColumnChoices::record(cx, &self.key, ColumnChoice::default());
        }
        self.source = Source::Kind;
    }

    /// Whether the panel came back with widths the user had left it at.
    pub(crate) fn has_saved_widths(&self) -> bool {
        !self.widths.is_empty()
    }

    /// `column`'s restored width.
    pub(crate) fn width_of(&self, column: &str) -> Option<f32> {
        self.widths
            .iter()
            .find(|(id, _)| id == column)
            .map(|(_, width)| *width)
    }

    /// Forgets the restored widths of hidden columns, which open at their
    /// default width when shown again.
    pub(super) fn forget_hidden_widths(&mut self, choice: &ColumnChoice) {
        let pinned = &self.pinned;
        self.widths
            .retain(|(id, _)| !arrange::is_hidden(choice, id, pinned));
    }
}

#[cfg(test)]
mod tests;
