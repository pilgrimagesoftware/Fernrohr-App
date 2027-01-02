//! What a test reads of a list's table, and drives on it, whichever of the
//! four panels it is in.

use super::{ColumnHost, ColumnTable};
use gpui_kit::component::table::{TableEvent, TableState};
use gpui_kit::{App, Entity, Window};

/// A list's table as it stands: the column ids it draws, in order, its sort
/// (column, descending) and how many rows it shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drawn {
    pub(crate) columns: Vec<String>,
    pub(crate) sort: Option<(String, bool)>,
    pub(crate) rows: usize,
}

/// A list panel whose table a test can reach.
pub(crate) trait DrawnList: ColumnHost {
    /// Its table, or `None` before it is first drawn.
    fn drawn(&self, cx: &App) -> Option<Drawn>;
    /// Drags the header of the column at `from` to `to`.
    fn drag_header(panel: &Entity<Self>, from: usize, to: usize, window: &mut Window, cx: &mut App);
}

pub(crate) fn read<D: ColumnTable>(table: &Entity<TableState<D>>, cx: &App) -> Drawn {
    let delegate = table.read(cx).delegate();
    let columns = delegate.sort_columns();
    Drawn {
        columns: columns.iter().map(ToString::to_string).collect(),
        sort: delegate
            .current_sort()
            .map(|(column, descending)| (column.to_string(), descending)),
        rows: delegate.rows_count(cx),
    }
}

/// What the table does when a header is dropped: its delegate moves the
/// column, then it says so.
pub(crate) fn drag<D: ColumnTable>(
    table: &Entity<TableState<D>>,
    from: usize,
    to: usize,
    window: &mut Window,
    cx: &mut App,
) {
    table.update(cx, |table, cx| {
        table.delegate_mut().move_column(from, to, window, cx);
        cx.emit(TableEvent::MoveColumn(from, to));
    });
}
