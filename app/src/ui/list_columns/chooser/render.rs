//! Drawing the chooser: whose columns these are, the columns, and the buttons
//! for what the keys do.

use super::{ColumnChooser, Row, can_move};
use crate::consts::COLUMN_CHOOSER_LIST_HEIGHT;
use crate::ui::key_hint_row::{KeyHint, live_key};
use crate::ui::list_columns::ColumnHost;
use crate::ui::list_columns::arrange::Direction;
use crate::ui::list_columns::commands::{
    CHOOSER_KEY_CONTEXT, CHOOSER_LIST_KEY_CONTEXT, CloseColumnChooser, MoveColumnDown,
    MoveColumnUp, ResetColumns, ToggleColumn,
};
use crate::ui::list_columns::selectors;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Action, AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};

impl<H: ColumnHost> ColumnChooser<H> {
    /// What an edit here changes (D5).
    fn scope_note(&self, cx: &Context<Self>) -> String {
        let host = self.host.read(cx);
        let rows = host.rows_label();
        if host.columns().is_own() {
            format!(
                "This list has its own columns, from a saved layout. Changes stay in this list. \
                 Reset makes it follow the columns of your other {rows} lists."
            )
        } else {
            format!("Changes apply to every {rows} list, except those with their own columns.")
        }
    }

    fn render_row(&self, row: &Row, at_cursor: bool, cx: &mut Context<Self>) -> AnyElement {
        let clicked = row.id.clone();
        let toggled = row.id.clone();
        let selector = selectors::row(&row.id);
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector)
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded_md()
            .when(at_cursor, |this| this.bg(cx.theme().list_active))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus_handle.focus(window, cx);
                this.point_at(clicked.clone(), cx);
            }))
            .child(
                Checkbox::new(SharedString::from(selectors::checkbox(&row.id)))
                    .checked(row.shown)
                    .disabled(row.pinned)
                    // The list is one tab stop; the cursor picks the column.
                    .tab_stop(false)
                    .label(row.title.clone())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus_handle.focus(window, cx);
                        this.toggle(toggled.clone(), cx);
                    })),
            )
            .when(row.pinned, |this| {
                this.child(
                    div()
                        .debug_selector(|| selectors::ALWAYS_SHOWN.into())
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Always shown"),
                )
            })
            .into_any_element()
    }

    /// After a mouse click on a button, focuses the list, so its keys work. A
    /// button pressed by key keeps focus, to be pressed again.
    fn refocus_after(&self, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !event.is_keyboard() {
            self.focus_handle.focus(window, cx);
        }
    }

    fn button(id: &'static str, label: &'static str, key: &dyn Action, window: &Window) -> Button {
        Button::new(id)
            .label(label)
            .child(live_key(key, Some(CHOOSER_KEY_CONTEXT), window))
    }

    fn render_buttons(
        &self,
        cursor: usize,
        rows: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let step = |id, label, key: &dyn Action, direction| {
            Self::button(id, label, key, window)
                .disabled(!can_move(cursor, rows, direction))
                .on_click(cx.listener(move |this, event, window, cx| {
                    this.move_column(direction, cx);
                    this.refocus_after(event, window, cx);
                }))
        };
        let up = step(selectors::MOVE_UP, "Move Up", &MoveColumnUp, Direction::Up);
        let down = step(
            selectors::MOVE_DOWN,
            "Move Down",
            &MoveColumnDown,
            Direction::Down,
        );
        // A list with its own columns goes back to its kind's, not to defaults.
        let reset = if self.host.read(cx).columns().is_own() {
            "Reset"
        } else {
            "Reset to Defaults"
        };
        let reset = Self::button(selectors::RESET, reset, &ResetColumns, window).on_click(
            cx.listener(|this, event, window, cx| {
                this.reset(cx);
                this.refocus_after(event, window, cx);
            }),
        );
        let done = Self::button(selectors::DONE, "Done", &CloseColumnChooser, window)
            .on_click(|_, window, cx| window.close_dialog(cx));
        let group = || div().flex().gap_2();
        div()
            .flex()
            .flex_wrap()
            .justify_between()
            .gap_2()
            .child(group().child(up).child(down))
            .child(group().child(reset).child(done))
    }
}

impl<H: ColumnHost> Render for ColumnChooser<H> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows(cx);
        let cursor = self.cursor_row(&rows);
        let muted = cx.theme().muted_foreground;
        let list: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(ix, row)| self.render_row(row, ix == cursor, cx))
            .collect();
        div()
            .key_context(CHOOSER_KEY_CONTEXT)
            .on_action(cx.listener(Self::on_move_up))
            .on_action(cx.listener(Self::on_move_down))
            .on_action(cx.listener(Self::on_reset))
            .on_action(cx.listener(Self::on_close))
            .flex()
            .flex_col()
            .min_h_0()
            .gap_3()
            .child(
                div()
                    .debug_selector(|| selectors::SCOPE_NOTE.into())
                    .text_sm()
                    .text_color(muted)
                    .child(self.scope_note(cx)),
            )
            .child(
                div()
                    .id(selectors::LIST)
                    .debug_selector(|| selectors::LIST.into())
                    .key_context(CHOOSER_LIST_KEY_CONTEXT)
                    .track_focus(&self.focus_handle)
                    .on_action(cx.listener(Self::on_select_down))
                    .on_action(cx.listener(Self::on_select_up))
                    .on_action(cx.listener(Self::on_toggle))
                    .on_key_down(cx.listener(Self::on_key_down))
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .max_h(px(COLUMN_CHOOSER_LIST_HEIGHT))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(list)
                    // After the rows: it is a child too, and the scroll handle
                    // finds a row by its place among them.
                    .vertical_scrollbar(&self.scroll),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .text_sm()
                    .text_color(muted)
                    .child(KeyHint::body(
                        vec![
                            crate::ui::key_hint_row::literal_key("up"),
                            crate::ui::key_hint_row::literal_key("down"),
                        ],
                        "Pick a column".into(),
                    ))
                    .child(KeyHint::body(
                        vec![live_key(
                            &ToggleColumn,
                            Some(CHOOSER_LIST_KEY_CONTEXT),
                            window,
                        )],
                        "Show or hide it".into(),
                    )),
            )
            .child(self.render_buttons(cursor, rows.len(), window, cx))
    }
}
