//! The release detail panel (helm-releases section 4): one release's Overview,
//! History and Notes, live from the release watch over its namespace.
//!
//! [`panel`] holds its state and data flow, [`fetch`] decodes one revision off
//! the UI thread, [`render`] draws it, [`overview`] is its first tab,
//! [`refused`] says why a key did nothing, [`history`] and [`resources`] are
//! the tabs [`tab_table`] draws as tables, [`commands`] are its tab keys, and
//! [`restore`] saves and rebuilds it with the window's layout.

mod actions;
mod commands;
mod fetch;
mod history;
mod overview;
mod panel;
mod refused;
mod render;
mod resources;
pub(crate) mod restore;
mod reveal;
mod tab_table;
mod text_tab;

pub(crate) use commands::{
    KEY_CONTEXT as DETAIL_KEY_CONTEXT, KEY_CONTEXT_GROUPS, register_commands,
};
pub use panel::HelmReleasePanel;
#[cfg(test)]
pub(crate) use panel::ReleaseTab;
#[cfg(test)]
pub(crate) use resources::Presence;
pub use restore::register_restore;

#[cfg(test)]
mod tests;
