//! Double-clicking a table header's column divider fits the column on its
//! left to its widest cell, header included - the Pods and list panels' tables.
//!
//! gpui-kit 0.7's `TableState` has no such gesture: its divider (the resize
//! handle band, `table/state.rs`) only drags, and it occludes the header under
//! it. So the double-click is caught here by a window-level mouse listener, and
//! the dividers are located from each header cell's drawn bounds, which the
//! delegate records through [`HeaderBounds::track`]. The fitted width goes back
//! through the delegate's own `column` width and `TableState::refresh`, the
//! only public way to set a column's width.
//!
//! The keyboard twin is [`FitAllColumns`], which fits every column at once and
//! is registered per panel (Pods, lists) in that panel's key context.
//!
//! This module owns the gesture, the action and the measuring; each delegate
//! owns its widths ([`FitColumns`]).

use crate::ui::typography::DATA_FAMILY;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Size;
use gpui_kit::component::table::{TableDelegate, TableState};
use gpui_kit::*;
use std::cell::RefCell;
use std::rc::Rc;

actions!(table_fit, [FitAllColumns]);

/// [`FitAllColumns`]' default key in the Pods and list panels.
pub const FIT_COLUMNS_KEY: &str = "=";

/// The View menu's one table-columns item: [`FitAllColumns`], answered by
/// whichever table panel has focus and greyed out otherwise. The Pods and
/// list panels register their own, panel-scoped copies for `=` and the
/// palette; those stay out of the menu bar (`menu-organization`), so this one
/// item stands for both.
pub fn register_commands(registry: &mut crate::command::CommandRegistry) {
    registry.register(crate::command::Command {
        id: "table.fit_columns",
        title: "Fit Columns to Contents",
        default_binding: "",
        context: None,
        action: Box::new(FitAllColumns),
        menu: Some(crate::command::MenuSlot::View(
            crate::command::ViewGroup::TableColumns,
        )),
    });
}

/// How far either side of a column boundary a double-click still counts as on
/// the divider - the half-width of gpui-kit's resize handle band
/// (`HANDLE_PADDING`, private to `table/state.rs`).
const DIVIDER_HALF_WIDTH: Pixels = px(4.);

/// Room left after a header's label for the sort icon beside it: the 12px
/// icon plus its 2px padding either side (`TableState::render_sort_icon`).
const SORT_ICON_WIDTH: Pixels = px(16.);

/// Slack added to a fitted width so the widest text isn't clipped by a
/// sub-pixel rounding of its own measure.
const FIT_SLACK: Pixels = px(4.);

/// The narrowest and widest a fitted column may become.
const FIT_MIN: Pixels = px(40.);
const FIT_MAX: Pixels = px(800.);

/// At most this many rows are measured, from the top of the displayed order:
/// enough for any list a person reads, without shaping every row of a huge one
/// on the click.
const FIT_ROWS: usize = 2_000;

/// Each header cell's drawn content bounds, by column index, as last painted.
/// Shared between the delegate (which records them) and the divider listener
/// (which reads them).
#[derive(Clone, Default)]
pub struct HeaderBounds(Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>);

impl HeaderBounds {
    /// `content`, as column `col_ix`'s header, recording its bounds each frame.
    pub fn track(&self, col_ix: usize, content: impl IntoElement) -> AnyElement {
        let cells = self.0.clone();
        div()
            .size_full()
            .relative()
            .debug_selector(move || format!("table-header-{col_ix}"))
            .child(content)
            .child(
                canvas(
                    move |bounds, _, _| {
                        let mut cells = cells.borrow_mut();
                        if cells.len() <= col_ix {
                            cells.resize(col_ix + 1, None);
                        }
                        cells[col_ix] = Some(bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .into_any_element()
    }

    /// The column whose right-hand divider `position` is on, if any. Column
    /// `ix`'s cell starts `padding.left` before its header content and is
    /// `widths[ix]` wide, so its divider is at `content.left - padding.left +
    /// width`; the header row spans the content plus the vertical padding.
    fn divider_at(
        &self,
        position: Point<Pixels>,
        widths: &[Pixels],
        padding: Edges<Pixels>,
    ) -> Option<usize> {
        self.0
            .borrow()
            .iter()
            .zip(widths)
            .enumerate()
            .find_map(|(ix, (content, width))| {
                let content = (*content)?;
                let divider = content.left() - padding.left + *width;
                let in_row = position.y >= content.top() - padding.top
                    && position.y <= content.bottom() + padding.bottom;
                let on_divider = (position.x - divider).abs() <= DIVIDER_HALF_WIDTH;
                (in_row && on_divider).then_some(ix)
            })
    }
}

/// A table delegate whose columns can be fitted: it records its header
/// bounds and owns its column widths.
pub trait FitColumns: TableDelegate {
    fn header_bounds(&self) -> &HeaderBounds;

    /// Every column's current width, left to right.
    fn column_widths(&self, cx: &App) -> Vec<Pixels> {
        (0..self.columns_count(cx))
            .map(|ix| self.column(ix, cx).width)
            .collect()
    }

    /// Records `width` for column `col_ix`; [`fit_column`] then refreshes the
    /// table so it takes effect.
    fn set_column_width(&mut self, col_ix: usize, width: Pixels);

    /// What row `row_ix`'s cell in column `col_ix` draws besides its text -
    /// a bulk checkbox, a status dot - so a fitted column leaves room for it
    /// (#344). `rem` is the window's rem size. None by default.
    fn cell_adornment(&self, row_ix: usize, col_ix: usize, rem: Pixels, cx: &App) -> Pixels {
        let _ = (row_ix, col_ix, rem, cx);
        Pixels::ZERO
    }
}

/// What the bulk checkbox `ui::bulk::with_checkbox` puts before a first
/// column's content: its 1rem box and the 0.5rem gap after it.
pub fn checkbox_adornment(rem: Pixels) -> Pixels {
    rem * 1.5
}

/// What a status dot puts before its cell's text: the 7px dot and the
/// 0.25rem gap after it (the Ready cells of the Pods and list tables).
pub fn status_dot_adornment(rem: Pixels) -> Pixels {
    px(7.) + rem * 0.25
}

/// What a status icon puts before its cell's text: the 0.75rem extra-small
/// icon and the 0.25rem gap after it (the Helm list's Status cell).
pub fn status_icon_adornment(rem: Pixels) -> Pixels {
    rem * 0.75 + rem * 0.25
}

/// Fits column `col_ix` of `table` to its widest cell: the header label (in
/// the UI font, with room for the sort icon) or any measured row's text (in
/// the data font the cells draw in) and whatever it draws beside the text,
/// plus the cell's padding. Both fonts at the theme's size, as the table
/// inherits them - the window's text style outside a draw is only the
/// default, which missed a scaled Text Size and the UI family (#344).
pub fn fit_column<D: FitColumns>(
    table: &mut TableState<D>,
    col_ix: usize,
    size: Size,
    window: &mut Window,
    cx: &mut Context<TableState<D>>,
) {
    fit_columns(table, &[col_ix], size, window, cx);
}

/// [`FitAllColumns`]: fits every column of `table`, as [`fit_column`] fits one.
pub fn fit_all_columns<D: FitColumns>(
    table: &Entity<TableState<D>>,
    size: Size,
    window: &mut Window,
    cx: &mut App,
) {
    table.update(cx, |table, cx| {
        let columns: Vec<usize> = (0..table.delegate().columns_count(cx)).collect();
        fit_columns(table, &columns, size, window, cx);
    });
}

/// Fits each of `columns`, from one read of the table's text.
fn fit_columns<D: FitColumns>(
    table: &mut TableState<D>,
    columns: &[usize],
    size: Size,
    window: &mut Window,
    cx: &mut Context<TableState<D>>,
) {
    let (headers, rows) = table.dump_range(0..FIT_ROWS, cx);
    let theme = cx.theme();
    let font_size = theme.font_size;
    let color = theme.foreground;
    let ui_font = font(theme.font_family.clone());
    let data_font = font(DATA_FAMILY);
    let rem = window.rem_size();
    let measure = |text: &str, font: &Font| -> Pixels {
        if text.is_empty() {
            return px(0.);
        }
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(text.to_string().into(), font_size, &[run], None)
            .width
    };
    let padding = size.table_cell_padding();
    for &col_ix in columns {
        let Some(header) = headers.get(col_ix) else {
            continue;
        };
        let header_width = measure(header, &ui_font) + SORT_ICON_WIDTH;
        let delegate = table.delegate();
        let widest = rows
            .iter()
            .enumerate()
            .filter_map(|(row_ix, row)| Some((row_ix, row.get(col_ix)?)))
            .map(|(row_ix, text)| {
                measure(text, &data_font) + delegate.cell_adornment(row_ix, col_ix, rem, cx)
            })
            .fold(header_width, Pixels::max);
        let width = (widest + padding.left + padding.right + FIT_SLACK).clamp(FIT_MIN, FIT_MAX);
        table.delegate_mut().set_column_width(col_ix, width);
    }
    table.refresh(cx);
    cx.notify();
}

/// Whether a table panel still fits its columns when its first rows arrive
/// (#234): a table opens as if `=` had been pressed, fitted to what it first
/// shows - once, never on later updates, which would undo the user's own
/// sizing as rows change. Settled by that fit, or before it by widths that
/// are already the user's: a column dragged or fitted from its divider
/// (`TableEvent::ColumnWidthsChanged`, which the table emits only for those
/// gestures, never for a refresh), or a layout restored with the panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InitialFit {
    /// Waiting for the table's first rows.
    #[default]
    Pending,
    /// Fitted, or sized by the user: left alone from now on.
    Settled,
}

impl InitialFit {
    /// The widths are the user's: never fit them on their behalf.
    pub fn settle(&mut self) {
        *self = Self::Settled;
    }

    /// Whether to fit now, with the table showing `rows` rows - settling if
    /// so. An empty table (still loading, or every row filtered out) waits.
    pub fn take(&mut self, rows: usize) -> bool {
        let fit = *self == Self::Pending && rows > 0;
        if fit {
            self.settle();
        }
        fit
    }
}

/// Fits every column of `table` (as [`FitAllColumns`] does) if `fit` says
/// its first rows just arrived. A panel calls it each render right after
/// putting its rows in the table, so the first frame with rows is already
/// fitted.
pub fn fit_first_rows<D: FitColumns>(
    fit: &mut InitialFit,
    table: &Entity<TableState<D>>,
    window: &mut Window,
    cx: &mut App,
) {
    let rows = table.read(cx).delegate().rows_count(cx);
    if fit.take(rows) {
        fit_all_columns(table, table_size(cx), window, cx);
    }
}

/// The size the Pods and list tables are drawn at: `ui::space`'s row height,
/// which also sets their cell padding.
pub fn table_size(cx: &App) -> Size {
    Size::Size(crate::ui::space::spacing(cx).row_height)
}

/// An empty element that, while drawn, listens window-wide for a double-click
/// on one of `table`'s header dividers and fits the column on its left.
/// Draw it beside the table; `size` is the table's own size, which sets its
/// cell padding.
pub fn divider_double_click<D: FitColumns>(
    table: &Entity<TableState<D>>,
    size: Size,
) -> impl IntoElement {
    let table = table.clone();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if !phase.bubble() || event.button != MouseButton::Left || event.click_count != 2 {
                    return;
                }
                let state = table.read(cx);
                let widths = state.delegate().column_widths(cx);
                let Some(col_ix) = state.delegate().header_bounds().divider_at(
                    event.position,
                    &widths,
                    size.table_cell_padding(),
                ) else {
                    return;
                };
                cx.stop_propagation();
                table.update(cx, |table, cx| fit_column(table, col_ix, size, window, cx));
            });
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests;
