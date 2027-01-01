//! Which columns a list shows, and in what order (`list-table-columns`): one
//! choice per kind, which every list of the kind follows live, except a list
//! that came from a saved layout and has its own.
//!
//! [`arrange`] is the rules, by column id alone. [`panel_columns`] is one
//! panel's side: whose choice it shows, and what it saves. [`host`] joins the
//! two to the four list panels and their tables. [`chooser`] is the dialog that
//! edits a choice, opened by [`commands`] and the panel's [`entry`]. The
//! app-wide choices are `util::shell::ColumnChoices`'.

pub(crate) mod arrange;
mod chooser;
pub(crate) mod commands;
mod entry;
mod host;
mod panel_columns;
pub(crate) mod selectors;
#[cfg(test)]
pub(crate) mod test_support;

#[cfg(test)]
pub(crate) use entry::{BUTTON_ID, BUTTON_LABEL};
pub(crate) use entry::{choose_button, choose_hint, on_choose_columns};
pub(crate) use host::{ColumnHost, ColumnTable, Offered, follow_choices, starting_columns, sync};
pub(crate) use host::{adopt, dragged, offered_ids, shown_ids};
pub(crate) use panel_columns::{OWN_COLUMNS, PanelColumns, SAVED_COLUMNS};
