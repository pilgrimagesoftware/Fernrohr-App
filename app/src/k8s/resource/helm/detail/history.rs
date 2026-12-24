//! The release detail panel's History tab (#568): every revision in a table
//! with a header, resizable and sortable columns, and a filter.
//!
//! [`columns`] is what the table's columns show and how they compare, [`table`]
//! its delegate, and [`view`] keeps it in step with the panel and draws it. The
//! selection itself is the panel's, by revision number: the table only points
//! at it, so a sort, a filter or an update never changes what Rollback, `v` and
//! `m` act on.

mod columns;
mod table;
mod view;

pub(super) use view::HistoryTab;
