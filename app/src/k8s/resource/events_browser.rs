//! The events browser (`events-browser`): a live, filterable, searchable table
//! of a cluster context's retained events, opened from the Event kind and the
//! "Events" command.
//!
//! This module declares and re-exports. [`row`] turns one event into the row the
//! table shows, [`store`] keeps a context's rows current, and [`watch`] feeds it
//! from the shared typed Event watch (design D1). [`panel`] is the dock panel,
//! [`render`] draws it, [`table`] and [`columns`] are its table,
//! [`column_choice`] which of its columns show, and [`restore`] saves and rebuilds it with the window's layout.

mod actions;
mod column_choice;
mod columns;
mod commands;
mod filters;
mod panel;
mod render;
pub(crate) use render::KEY_CONTEXT_GROUP;
pub(crate) mod restore;
mod row;
mod store;
mod table;
mod watch;

pub use commands::register_commands;
pub use panel::EventsPanel;
pub use restore::register_restore;
pub use row::EventRow;
pub use store::EventsTable;
pub use watch::watch_events;

#[cfg(test)]
mod initial_fit_tests;
#[cfg(test)]
mod tests;
