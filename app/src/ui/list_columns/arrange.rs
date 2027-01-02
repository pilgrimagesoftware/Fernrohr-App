//! What a [`ColumnChoice`] does to a list's columns, and how each edit changes
//! it (`list-table-columns` D2), by column id alone: each table maps the ids
//! to its own column type.
//!
//! `defaults` is always the columns the list has now, in their default order.
//! A choice can name others - another cluster's CRD, a condition column that
//! hasn't arrived - which every edit keeps.

use crate::config::workspace::ColumnChoice;
use gpui_kit::SharedString;

/// Which way a column moves in the chooser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Up,
    Down,
}

/// Every one of `defaults`, hidden or not, in the chosen order. A column the
/// order doesn't name goes right after the one that precedes it by default.
pub(crate) fn arranged(defaults: &[SharedString], choice: &ColumnChoice) -> Vec<SharedString> {
    let mut columns: Vec<SharedString> = Vec::with_capacity(defaults.len());
    for id in &choice.order {
        // A hand-edited file may name one twice.
        if let Some(column) = defaults.iter().find(|column| column.as_ref() == id)
            && !columns.contains(column)
        {
            columns.push(column.clone());
        }
    }
    insert_after_predecessors(&mut columns, defaults);
    columns
}

/// The columns a list shows: [`arranged`], less the hidden ones. `pinned` is
/// shown whatever the choice says.
pub(crate) fn shown(
    defaults: &[SharedString],
    choice: &ColumnChoice,
    pinned: &str,
) -> Vec<SharedString> {
    arranged(defaults, choice)
        .into_iter()
        .filter(|column| !is_hidden(choice, column, pinned))
        .collect()
}

/// Whether `choice` hides `column`, which it can't if that's `pinned`.
pub(crate) fn is_hidden(choice: &ColumnChoice, column: &str, pinned: &str) -> bool {
    column != pinned && choice.hidden.iter().any(|hidden| hidden == column)
}

/// Hides `column`, or shows it again. Nothing happens to `pinned`.
pub(crate) fn toggle(choice: &mut ColumnChoice, column: &str, pinned: &str) {
    if column == pinned {
        return;
    }
    let hidden = choice.hidden.len();
    choice.hidden.retain(|hidden| hidden != column);
    if choice.hidden.len() == hidden {
        choice.hidden.push(column.to_string());
    }
}

/// Moves `column` one place among all of a list's columns, hidden ones too, as
/// the chooser lists them. Whether it moved: not past either end.
pub(crate) fn step(
    choice: &mut ColumnChoice,
    defaults: &[SharedString],
    column: &str,
    direction: Direction,
) -> bool {
    let mut columns = arranged(defaults, choice);
    let Some(from) = columns.iter().position(|id| id.as_ref() == column) else {
        return false;
    };
    let to = match direction {
        Direction::Up => from.checked_sub(1),
        Direction::Down => Some(from + 1).filter(|to| *to < columns.len()),
    };
    let Some(to) = to else {
        return false;
    };
    columns.swap(from, to);
    set_order(choice, columns);
    true
}

/// Takes the order a header drag left the shown columns in: `dragged` now
/// follows the column on its left, or comes before the one on its right.
/// Hidden columns keep their places.
pub(crate) fn drag(
    choice: &mut ColumnChoice,
    defaults: &[SharedString],
    shown: &[SharedString],
    dragged: usize,
) {
    let Some(column) = shown.get(dragged) else {
        return;
    };
    let mut columns = arranged(defaults, choice);
    columns.retain(|id| id != column);
    let place = |neighbour: &SharedString| columns.iter().position(|id| id == neighbour);
    let to = match dragged.checked_sub(1) {
        Some(left) => place(&shown[left]).map(|ix| ix + 1),
        None => shown.get(1).and_then(place),
    };
    columns.insert(to.unwrap_or(0), column.clone());
    set_order(choice, columns);
}

/// The choice as one list of ids in order, each with whether it is hidden:
/// `defaults` arranged, and the columns the list doesn't have in their places.
/// What a panel saves, so the whole choice comes back from it.
pub(crate) fn flattened(
    defaults: &[SharedString],
    choice: &ColumnChoice,
    pinned: &str,
) -> Vec<(SharedString, bool)> {
    let mut all = choice.clone();
    set_order(&mut all, arranged(defaults, choice));
    let unplaced = all.hidden.iter().filter(|id| !all.order.contains(id));
    all.order
        .iter()
        .chain(unplaced)
        .map(|id| (SharedString::from(id), is_hidden(&all, id, pinned)))
        .collect()
}

/// Sets the order to `columns`, keeping each column it named before that they
/// lack right after the one it followed.
fn set_order(choice: &mut ColumnChoice, mut columns: Vec<SharedString>) {
    let before: Vec<SharedString> = choice.order.iter().map(SharedString::from).collect();
    insert_after_predecessors(&mut columns, &before);
    choice.order = columns.iter().map(ToString::to_string).collect();
}

/// Adds each of `reference` that `columns` lacks, right after the column that
/// precedes it in `reference`, or first if none does.
fn insert_after_predecessors(columns: &mut Vec<SharedString>, reference: &[SharedString]) {
    for (ix, id) in reference.iter().enumerate() {
        if columns.contains(id) {
            continue;
        }
        // Everything earlier in `reference` is placed by now.
        let after = ix
            .checked_sub(1)
            .and_then(|previous| columns.iter().position(|kept| *kept == reference[previous]));
        columns.insert(after.map_or(0, |position| position + 1), id.clone());
    }
}

#[cfg(test)]
mod tests;
