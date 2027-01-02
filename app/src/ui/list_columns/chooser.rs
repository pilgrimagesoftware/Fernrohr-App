//! The column chooser (`list-table-columns` D7): a dialog over a list panel
//! that shows, hides, moves and resets its columns. It keeps nothing but its
//! cursor: what it lists is the panel's choice as it stands, so an edit made
//! anywhere shows in it, and each of its own takes effect at once.

mod render;

use super::arrange::{self, Direction};
use super::commands::{
    CloseColumnChooser, MoveColumnDown, MoveColumnUp, ResetColumns, ToggleColumn,
};
use super::{ColumnHost, offered_ids};
use crate::consts::COLUMN_CHOOSER_WIDTH;
use crate::ui::confirm_dialog::FreshKey;
use crate::ui::held_keys::OpenGuardedDialog as _;
use gpui_kit::base::actions::{SelectDown, SelectUp};
use gpui_kit::component::{Root, WindowExt as _};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, KeyDownEvent, ScrollHandle, SharedString,
    Styled as _, Window, px,
};
use std::rc::Rc;

/// Opens the chooser for `host`'s columns. Closing it, by any route, puts focus
/// back on the list.
pub(super) fn open<H: ColumnHost>(host: Entity<H>, window: &mut Window, cx: &mut App) {
    if !matches!(window.root::<Root>(), Some(Some(_))) {
        return;
    }
    // The dialog returns focus to where it was when it opened, which for a
    // click on the button may be nowhere near the list.
    let list = host.read(cx).list_focus(cx);
    list.focus(window, cx);
    let title = format!("Choose {} Columns", host.read(cx).rows_label());
    let chooser = cx.new(|cx| ColumnChooser::new(host, window, cx));
    let focus = chooser.read(cx).focus_handle.clone();
    window.open_guarded_dialog(cx, move |dialog, _, _| {
        let chooser = chooser.clone();
        dialog
            .title(title.clone())
            .w(px(COLUMN_CHOOSER_WIDTH))
            // The content gives way in a short window, and in it the list,
            // which scrolls: the buttons below stay in the dialog.
            .content(move |content, _, _| content.flex_1().min_h_0().child(chooser.clone()))
    });
    focus.focus(window, cx);
}

/// One column as the chooser lists it.
struct Row {
    id: SharedString,
    title: SharedString,
    shown: bool,
    /// Always shown: its checkbox is disabled.
    pinned: bool,
}

struct ColumnChooser<H> {
    host: Entity<H>,
    /// The column the keys act on, by id, so it stays on a column that moves.
    cursor: Option<SharedString>,
    focus_handle: FocusHandle,
    scroll: ScrollHandle,
    /// Keeps a held key from showing and hiding a column in turn.
    fresh: Rc<FreshKey>,
}

impl<H: ColumnHost> ColumnChooser<H> {
    fn new(host: Entity<H>, window: &Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&host, |_, _, cx| cx.notify()).detach();
        Self {
            host,
            cursor: None,
            focus_handle: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            fresh: FreshKey::new(window, cx),
        }
    }

    /// Every column the list has now, hidden ones too, in the chosen order.
    fn rows(&self, cx: &App) -> Vec<Row> {
        let host = self.host.read(cx);
        let columns = host.columns();
        let choice = columns.choice(cx);
        let offered = host.offered_columns(cx);
        let ids: Vec<SharedString> = offered.iter().map(|(id, _)| id.clone()).collect();
        arrange::arranged(&ids, &choice)
            .into_iter()
            .filter_map(|id| {
                let (_, title) = offered.iter().find(|(offered, _)| *offered == id)?;
                Some(Row {
                    title: title.clone(),
                    shown: !arrange::is_hidden(&choice, &id, columns.pinned()),
                    pinned: id == *columns.pinned(),
                    id,
                })
            })
            .collect()
    }

    /// The cursor's row: the first until it is moved, or if its column went.
    fn cursor_row(&self, rows: &[Row]) -> usize {
        rows.iter()
            .position(|row| Some(&row.id) == self.cursor.as_ref())
            .unwrap_or(0)
    }

    fn cursor_column(&self, cx: &App) -> Option<SharedString> {
        let rows = self.rows(cx);
        rows.get(self.cursor_row(&rows)).map(|row| row.id.clone())
    }

    fn point_at(&mut self, column: SharedString, cx: &mut Context<Self>) {
        self.cursor = Some(column);
        self.reveal_cursor(cx);
        cx.notify();
    }

    fn reveal_cursor(&self, cx: &App) {
        self.scroll.scroll_to_item(self.cursor_row(&self.rows(cx)));
    }

    fn step_cursor(&mut self, direction: Direction, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        let row = self.cursor_row(&rows);
        let to = match direction {
            Direction::Up => row.saturating_sub(1),
            Direction::Down => row + 1,
        };
        if let Some(row) = rows.get(to) {
            self.point_at(row.id.clone(), cx);
        }
    }

    /// Shows or hides `column`, and points at it.
    fn toggle(&mut self, column: SharedString, cx: &mut Context<Self>) {
        self.point_at(column.clone(), cx);
        self.host.update(cx, |host, cx| {
            let pinned = host.columns().pinned().clone();
            if column != pinned {
                host.columns_mut()
                    .edit(cx, |choice| arrange::toggle(choice, &column, &pinned));
                cx.notify();
            }
        });
    }

    /// Moves the cursor's column one place, if there is one that way.
    fn move_column(&mut self, direction: Direction, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        let row = self.cursor_row(&rows);
        if !can_move(row, rows.len(), direction) {
            return;
        }
        let column = rows[row].id.clone();
        self.host.update(cx, |host, cx| {
            let offered = offered_ids(host, cx);
            host.columns_mut().edit(cx, |choice| {
                arrange::step(choice, &offered, &column, direction);
            });
            cx.notify();
        });
        self.point_at(column, cx);
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.host.update(cx, |host, cx| {
            host.columns_mut().reset(cx);
            cx.notify();
        });
        self.reveal_cursor(cx);
        cx.notify();
    }

    fn on_select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step_cursor(Direction::Down, cx);
    }

    fn on_select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step_cursor(Direction::Up, cx);
    }

    fn on_toggle(&mut self, action: &ToggleColumn, _: &mut Window, cx: &mut Context<Self>) {
        if !self.fresh.judge(action, cx) {
            return;
        }
        if let Some(column) = self.cursor_column(cx) {
            self.toggle(column, cx);
        }
    }

    /// A key reached the list: a fresh press sends the toggle it asked for.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.fresh.heard(event, window, cx);
    }

    fn on_move_up(&mut self, _: &MoveColumnUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_column(Direction::Up, cx);
    }

    fn on_move_down(&mut self, _: &MoveColumnDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_column(Direction::Down, cx);
    }

    fn on_reset(&mut self, _: &ResetColumns, _: &mut Window, cx: &mut Context<Self>) {
        self.reset(cx);
    }

    fn on_close(&mut self, _: &CloseColumnChooser, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
    }
}

/// Whether the column at `row` of `rows` has a place to move to.
fn can_move(row: usize, rows: usize, direction: Direction) -> bool {
    match direction {
        Direction::Up => row > 0,
        Direction::Down => row + 1 < rows,
    }
}
