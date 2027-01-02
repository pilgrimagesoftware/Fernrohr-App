//! The element ids and debug selectors of the column chooser, which its tests
//! find it by.

pub(crate) const LIST: &str = "column-chooser-list";
pub(crate) const SCOPE_NOTE: &str = "column-chooser-scope";
pub(crate) const ALWAYS_SHOWN: &str = "column-chooser-always-shown";
pub(crate) const MOVE_UP: &str = "column-chooser-move-up";
pub(crate) const MOVE_DOWN: &str = "column-chooser-move-down";
pub(crate) const RESET: &str = "column-chooser-reset";
pub(crate) const DONE: &str = "column-chooser-done";

/// `column`'s row.
pub(crate) fn row(column: &str) -> String {
    format!("column-chooser-row {column}")
}

/// The checkbox in `column`'s row.
pub(crate) fn checkbox(column: &str) -> String {
    format!("column-chooser-box {column}")
}
