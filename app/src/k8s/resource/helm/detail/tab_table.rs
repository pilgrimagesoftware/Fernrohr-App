//! The table a release tab lists things in - History's revisions (#568) and
//! Resources' objects (#567): a header, resizable and sortable columns, and a
//! filter.
//!
//! A tab describes its columns with [`TabColumn`] and ties them to the panel
//! with [`PanelTable`]; [`delegate`] and [`view`] do the rest. The selection
//! is the panel's, by what the row shows (a revision, an object), never by row
//! number: the table only points at it, so a sort, a filter or an update never
//! changes what a key acts on.

mod delegate;
mod view;

pub(super) use view::TabTable;

use super::panel::{HelmReleasePanel, ReleaseTab};
use crate::ui::list_search::Query;
use gpui_kit::*;
use std::cmp::Ordering;

/// One column of a tab's table. Implemented by a closed enum, so a new column
/// fails to compile wherever it isn't handled.
pub(super) trait TabColumn: Copy + PartialEq + 'static {
    type Row: Clone + 'static;
    /// What a row is, whatever its position: the selection is one of these.
    type RowId: Clone + PartialEq + 'static;

    const DEFAULT_ORDER: &'static [Self];
    /// The sort the table opens with: a column, and whether it's descending.
    const DEFAULT_SORT: (Self, bool);
    /// What the user's sort is remembered under, one for every release.
    const SORT_KEY: &'static str;

    fn row_id(row: &Self::Row) -> Self::RowId;
    /// What names `row`'s cells to tests, before the column's id.
    fn row_selector(row: &Self::Row) -> String;
    /// Whether everything `row` shows has been read. The columns are fitted
    /// once all rows are.
    fn is_read(_row: &Self::Row) -> bool {
        true
    }

    fn id(self) -> &'static str;
    fn title(self) -> &'static str;
    fn default_width(self) -> f32;
    /// The text `row` shows here: what's filtered on, and fitted to.
    fn text(self, row: &Self::Row) -> String;
    /// How `a` and `b` compare here, ascending.
    fn compare(self, a: &Self::Row, b: &Self::Row) -> Ordering;
    /// `cell` showing `row`'s value.
    fn draw(self, row: &Self::Row, cell: Div, cx: &App) -> Div;
    /// The width of what [`Self::draw`] puts before the text.
    fn adornment(self, _row: &Self::Row, _rem: Pixels, _cx: &App) -> Pixels {
        Pixels::ZERO
    }

    /// The column an id names - a remembered sort may name one this build lacks.
    fn from_id(id: &str) -> Option<Self> {
        Self::DEFAULT_ORDER
            .iter()
            .copied()
            .find(|column| column.id() == id)
    }

    /// Whether any column's text contains `query`.
    fn matches(row: &Self::Row, query: &Query) -> bool {
        query.matches_any(Self::DEFAULT_ORDER.iter().map(|column| column.text(row)))
    }
}

/// A [`TabColumn`] table's place on the panel: its state, rows and selection.
pub(super) trait PanelTable: TabColumn {
    const TAB: ReleaseTab;
    const SEARCH_PLACEHOLDER: &'static str;
    /// What its rows are called, one and many.
    const NOUN: (&'static str, &'static str);

    fn table(panel: &HelmReleasePanel) -> &TabTable<Self>;
    fn table_mut(panel: &mut HelmReleasePanel) -> &mut TabTable<Self>;
    /// Every row, before the filter, in the order equal rows keep.
    fn rows(panel: &HelmReleasePanel, cx: &App) -> Vec<Self::Row>;
    /// The panel's selection, whether or not the filter hides it.
    fn selected(panel: &HelmReleasePanel, cx: &App) -> Option<Self::RowId>;
    fn select(panel: &mut HelmReleasePanel, id: Self::RowId, cx: &mut Context<HelmReleasePanel>);
    /// Whether the tab, while it shows, draws its table rather than a message
    /// in its place.
    fn is_drawn(_panel: &HelmReleasePanel) -> bool {
        true
    }
}
