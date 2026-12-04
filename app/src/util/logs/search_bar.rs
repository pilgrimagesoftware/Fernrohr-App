//! The Logs panel's search row (#495): the field, the "3 of 12" count, and the
//! Previous/Next Match buttons, and what typing, Enter, Shift-Enter, Escape
//! and the Find/Next/Previous commands do. What a search finds is
//! [`super::search`]'s; how a match is drawn is `render`'s.

use super::commands::{FindInLogs, NextLogMatch, PreviousLogMatch};
use super::search::count_label;
use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::tooltip::Tooltip;

/// The search field's placeholder.
pub(super) const SEARCH_PLACEHOLDER: &str = "Search logs\u{2026}";
/// The search row, for tests.
pub(super) const SEARCH_ROW: &str = "logs-search-row";
/// The match count, for tests.
pub(super) const SEARCH_COUNT: &str = "logs-search-count";
/// The Previous Match button's id and tooltip.
pub(super) const PREVIOUS_MATCH_BUTTON: &str = "logs-previous-match";
pub(super) const PREVIOUS_MATCH_TOOLTIP: &str = "Previous match";
/// The Next Match button's id and tooltip.
pub(super) const NEXT_MATCH_BUTTON: &str = "logs-next-match";
pub(super) const NEXT_MATCH_TOOLTIP: &str = "Next match";

impl LogsPanel {
    /// The search field, built the first time it's asked for: typing searches,
    /// Enter goes to the next match and Shift-Enter to the previous one.
    pub(super) fn search_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(input) = &self.search_input {
            return input.clone();
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_PLACEHOLDER));
        cx.subscribe(&input, |this, input, event: &InputEvent, cx| match event {
            // The field reports a change for more than its text - Enter, for
            // one - and re-searching then would lose the current match.
            InputEvent::Change => {
                let query = input.read(cx).value().to_string();
                if this.search.read(cx).query() != query {
                    this.search_for(&query, cx);
                }
            }
            InputEvent::PressEnter { shift, .. } => this.go_to_match(!*shift, cx),
            InputEvent::Focus | InputEvent::Blur => {}
        })
        .detach();
        self.search_input = Some(input.clone());
        input
    }

    /// Searches the lines for `query` and moves to its first match on or
    /// below the top of the list - an empty query clears the search.
    pub(super) fn search_for(&mut self, query: &str, cx: &mut Context<Self>) {
        let near = self.top_row();
        let view = self.view.clone();
        let line = self.search.update(cx, |search, cx| {
            search.set_query(query, view.entity_id(), view.read(cx).lines(), near);
            search.current_match().map(|found| found.line)
        });
        if let Some(line) = line {
            self.reveal(line, cx);
        }
        cx.notify();
    }

    /// Next Match (`forward`) or Previous Match: moves to it, wrapping, and
    /// brings it into view.
    pub(super) fn go_to_match(&mut self, forward: bool, cx: &mut Context<Self>) {
        let near = self.top_row();
        let view = self.view.clone();
        let line = self.search.update(cx, |search, cx| {
            search.sync(view.entity_id(), view.read(cx).lines());
            let found = if forward {
                search.next(near)
            } else {
                search.previous(near)
            };
            found.map(|found| found.line)
        });
        if let Some(line) = line {
            self.reveal(line, cx);
        }
        cx.notify();
    }

    /// The row at the top of the list's view, from its scroll offset and
    /// row height as last laid out - 0 before the list has been laid out.
    /// (gpui's own `logical_scroll_top_index` is test-only, and reads child
    /// bounds a uniform list never records.)
    pub(super) fn top_row(&self) -> usize {
        let rows = self.listed_rows.get();
        let state = self.scroll_handle.0.borrow();
        let Some(size) = state.last_item_size else {
            return 0;
        };
        if rows == 0 || size.contents.height <= px(0.) {
            return 0;
        }
        let row_height = size.contents.height / rows as f32;
        let scrolled = -state.base_handle.offset().y;
        // Truncating: a row partly scrolled off is still the top one.
        ((scrolled / row_height).max(0.) as usize).min(rows - 1)
    }

    /// Scrolls `line` to the middle of the list, pausing Follow first - or
    /// the next line to arrive would pull the list back down, and the match
    /// out of view.
    fn reveal(&mut self, line: usize, cx: &mut Context<Self>) {
        if self.view.read(cx).follow_state() == FollowState::Following {
            self.view.update(cx, |view, _| view.scroll_up());
        }
        self.scroll_handle
            .scroll_to_item(line, gpui_kit::ScrollStrategy::Center);
    }

    /// Find: focuses the search field, building it first if need be.
    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.search_field(window, cx);
        input.read(cx).focus_handle(cx).focus(window, cx);
    }

    /// Escape in the field: empties it, clears the search, and hands focus
    /// back to the lines.
    pub(super) fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = &self.search_input {
            input.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.search_for("", cx);
        self.focus_handle.focus(window, cx);
    }

    /// Brings the search up to date with the lines the view holds now - new
    /// lines, or a restarted stream's. Render calls it before drawing them.
    pub(super) fn sync_search(&mut self, cx: &mut Context<Self>) {
        let view = self.view.clone();
        self.search.update(cx, |search, cx| {
            if search.is_active() {
                search.sync(view.entity_id(), view.read(cx).lines());
            }
        });
    }

    /// The row: the field, the count, and the Previous/Next Match buttons.
    pub(super) fn search_row(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let input = self.search_field(window, cx);
        let count = count_label(self.search.read(cx));
        let space = crate::ui::space::spacing(cx);
        div()
            .debug_selector(|| SEARCH_ROW.into())
            .flex()
            .items_center()
            .gap(space.control_gap)
            .px(space.panel_inset)
            .py(space.control_gap)
            .border_b_1()
            .border_color(cx.theme().border)
            // On the row, not the panel: Escape in a label panel's selector
            // field isn't the search's.
            .on_action(
                cx.listener(|this, _: &gpui_kit::component::input::Escape, window, cx| {
                    this.clear_search(window, cx);
                }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(crate::ui::text_field::text_field(&input, cx).xsmall()),
            )
            .children(count.map(|count| {
                div()
                    .debug_selector(|| SEARCH_COUNT.into())
                    .flex_none()
                    .text_color(cx.theme().muted_foreground)
                    .child(count)
            }))
            .child(match_button(false, cx))
            .child(match_button(true, cx))
    }
}

/// The Next Match (`forward`) or Previous Match icon button, under a tooltip
/// naming it with its live key - findable by `icon_tooltip::selector`.
fn match_button(forward: bool, cx: &Context<LogsPanel>) -> Stateful<Div> {
    let (id, label, icon) = if forward {
        (NEXT_MATCH_BUTTON, NEXT_MATCH_TOOLTIP, IconName::ChevronDown)
    } else {
        (
            PREVIOUS_MATCH_BUTTON,
            PREVIOUS_MATCH_TOOLTIP,
            IconName::ChevronUp,
        )
    };
    let this = cx.weak_entity();
    div()
        .id(SharedString::from(format!("{id}-tip")))
        .tooltip(move |window, cx| {
            Tooltip::element(move |window, _| {
                let key = if forward {
                    Kbd::binding_for_action(&NextLogMatch, Some(PANEL_KEY_CONTEXT), window)
                } else {
                    Kbd::binding_for_action(&PreviousLogMatch, Some(PANEL_KEY_CONTEXT), window)
                };
                div()
                    .debug_selector(move || crate::ui::icon_tooltip::selector(label))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(label)
                    .children(key)
            })
            .build(window, cx)
        })
        .child(
            Button::new(id)
                .icon(icon)
                .xsmall()
                .ghost()
                .on_click(move |_event, _window, cx| {
                    let _ = this.update(cx, |this: &mut LogsPanel, cx| {
                        this.go_to_match(forward, cx);
                    });
                }),
        )
}

/// What the panel root registers for search's commands.
pub(super) fn on_search_actions(root: Div, cx: &mut Context<LogsPanel>) -> Div {
    root.on_action(cx.listener(|this, _: &FindInLogs, window, cx| {
        this.focus_search(window, cx);
    }))
    .on_action(cx.listener(|this, _: &NextLogMatch, _window, cx| {
        this.go_to_match(true, cx);
    }))
    .on_action(cx.listener(|this, _: &PreviousLogMatch, _window, cx| {
        this.go_to_match(false, cx);
    }))
}
