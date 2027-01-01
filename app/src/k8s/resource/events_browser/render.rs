//! Drawing the events browser: the header with its namespace scope, the filter
//! bar and search, the table, the selected event's detail strip, the hint row,
//! and the states that stand in for rows.

use super::commands::{
    ClearFilters, FilterByKind, FilterByReason, FilterByType, FocusSearch, OpenInvolvedObject,
    PANEL_KEY_CONTEXT,
};
use super::filters::Facet;
use super::panel::EventsPanel;
use super::row::EventRow;
use super::table::data_table;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::resource::load_phase::LoadPhase;
use crate::ui::key_hint_row::{KeyHint, KeyHintRow};
use crate::ui::list_state::{self, TableArea};
use crate::ui::panel_title::{self, ScopeEvent};
use crate::util::count::counted;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::*;

/// The Events panel element's identifiers, for `keymap::conflicts` (#331).
pub(crate) const KEY_CONTEXT_GROUP: &[&str] = &[
    PANEL_KEY_CONTEXT,
    crate::ui::list_sort::KEY_CONTEXT,
    crate::ui::list_columns::commands::PANEL_KEY_CONTEXT,
];

/// The hint row's id, which keeps whether it is collapsed.
pub(super) const HINTS_ID: &str = "events-hints";

/// What the loading and empty states call this list's rows.
const KIND_LABEL: &str = "events";

impl EventsPanel {
    /// One hint: `action`'s live key and what it does.
    fn hint(action: &dyn Action, label: &'static str, window: &Window) -> KeyHint {
        KeyHint::for_action(action, Some(PANEL_KEY_CONTEXT), label, window)
    }

    /// The filter buttons, each opening its facet's picker, then a chip per
    /// active value - its close removes it - and Clear when any is active.
    fn filter_bar(&self, cx: &mut Context<Self>) -> Div {
        let space = crate::ui::space::spacing(cx);
        let mut bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space.control_gap);
        for facet in Facet::ALL {
            let count = self.filters.values(facet).len();
            let label = match count {
                0 => format!("{} ▾", facet.title()),
                n => format!("{} ({n}) ▾", facet.title()),
            };
            let selector = facet.button_selector();
            // Straight to the panel, not a dispatched action: a click needn't
            // leave focus on the panel for its handler to be on the path.
            let this = cx.weak_entity();
            bar = bar.child(
                Button::new(SharedString::from(selector.clone()))
                    .label(label)
                    .xsmall()
                    .outline()
                    .debug_selector(move || selector.clone())
                    .on_click(move |_, window, cx| {
                        let _ = this.update(cx, |this, cx| this.open_filter(facet, window, cx));
                    }),
            );
        }
        for facet in Facet::ALL {
            for value in self.filters.values(facet).clone() {
                let id = format!("events-chip-{}-{value}", facet.title().to_lowercase());
                let this = cx.weak_entity();
                let chip_value = value.clone();
                bar = bar.child(
                    Button::new(SharedString::from(id.clone()))
                        .label(format!("{}: {value} ×", facet.title()))
                        .xsmall()
                        .ghost()
                        .debug_selector(move || id.clone())
                        .on_click(move |_, _window, cx| {
                            let _ = this
                                .update(cx, |this, cx| this.remove_filter(facet, &chip_value, cx));
                        }),
                );
            }
        }
        if !self.filters.is_empty() {
            let this = cx.weak_entity();
            bar = bar.child(
                Button::new("events-clear-filters")
                    .label("Clear filters")
                    .xsmall()
                    .ghost()
                    .debug_selector(|| "events-clear-filters".into())
                    .on_click(move |_, _window, cx| {
                        let _ = this.update(cx, |this, cx| this.clear_filters(cx));
                    }),
            );
        }
        bar
    }

    /// The selected event in full: its involved object as a link, and its
    /// whole message, selectable and copyable (`events-browser`: "Reading a
    /// long message").
    fn detail_strip(&self, row: &EventRow, cx: &App) -> AnyElement {
        let space = crate::ui::space::spacing(cx);
        let target = Self::involved_ref(row);
        let kinds = self.discovery.read(cx).kinds();
        let link = crate::ui::link::references(
            "events-involved",
            std::slice::from_ref(&target),
            |target| target.qualified_name(),
            &self.scope.context_name,
            kinds,
            cx,
        );
        let heading = format!(
            "{} · {}",
            row.type_.as_deref().unwrap_or("Event"),
            row.reason
        );
        div()
            .flex()
            .flex_col()
            .gap_1()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(crate::ui::style::surface_raised(cx))
            .debug_selector(|| "events-detail-strip".into())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space.control_gap)
                    .text_sm()
                    .child(heading)
                    .child(link),
            )
            .child(
                div()
                    .debug_selector(|| "events-detail-message".into())
                    .child(
                        gpui_kit::component::text::markdown(panel_title::escape_markdown(
                            &row.message,
                        ))
                        .selectable(true),
                    ),
            )
            .into_any_element()
    }

    fn content(
        &mut self,
        refreshing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let space = crate::ui::space::spacing(cx);
        let status = |text: String| div().size_full().p(space.panel_inset).child(text);
        match &self.connection.read(cx).state {
            ConnectionState::Connecting => {
                return crate::ui::list_search::with_context(
                    status("Connecting...".into()),
                    Some(&self.scope),
                    cx,
                )
                .into_any_element();
            }
            ConnectionState::WaitingForTunnel => {
                return crate::ui::list_search::with_context(
                    status("Waiting for tunnel...".into()),
                    Some(&self.scope),
                    cx,
                )
                .into_any_element();
            }
            // Selectable, with Report… beside it (#177).
            ConnectionState::Failed(reason) => {
                return crate::ui::list_search::with_context(
                    panel_title::error_content(
                        // Not the context's name: the context line above names it, outside
                        // the report, which goes to a public issue (#177).
                        "Couldn't connect to the cluster".to_string(),
                        Some(reason.clone()),
                        cx,
                    ),
                    Some(&self.scope),
                    cx,
                )
                .into_any_element();
            }
            ConnectionState::Connected(_) => {}
        }
        if let Some(refused) = self.events.read(cx).refused() {
            return crate::ui::list_search::with_context(
                panel_title::error_content(
                    "Can't list events".to_string(),
                    Some(refused.to_string()),
                    cx,
                ),
                Some(&self.scope),
                cx,
            )
            .into_any_element();
        }
        let search = self.search_input(window, cx);
        let rows = self.visible_rows(cx);
        let total = self.scoped_rows(cx).len();
        let count = match (
            self.search.query(cx).is_empty() && self.filters.is_empty(),
            rows.len(),
        ) {
            (true, shown) => counted(shown, "event", "events"),
            (false, shown) => format!("{shown} of {}", counted(total, "event", "events")),
        };
        // `list-loading-indicator`: the table only once the first list is in,
        // else what is loading or why it is empty.
        let area = list_state::table_area(
            self.events.read(cx).phase(),
            total,
            rows.len(),
            KIND_LABEL,
            Some(&self.scope.namespaces),
        );
        let loading_shown = self.indicators.loading.ready(
            matches!(area, TableArea::Loading { .. }),
            |this: &mut Self| &mut this.indicators.loading,
            cx,
        );
        let table = self.sync_table(rows, window, cx);
        crate::ui::table_fit::fit_first_rows(&mut self.initial_fit, &table, window, cx);
        table.update(cx, |table, _| {
            table
                .delegate_mut()
                .set_no_match(area == TableArea::NoMatch);
        });
        let strip = self
            .selected_event(cx)
            .map(|row| self.detail_strip(&row, cx));
        // Open object and Search, its filter, stay when a narrow panel
        // collapses the row (`key-hint-rows` D2).
        let hints = KeyHintRow::new(HINTS_ID)
            .hint_gap(space.control_gap)
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .hint(Self::hint(&OpenInvolvedObject, "Open object", window).essential())
            .hint(Self::hint(&FocusSearch, "Search", window).essential())
            .hint(Self::hint(
                &crate::ui::namespace_picker::PickNamespaces,
                "Namespaces",
                window,
            ))
            .hint(Self::hint(&FilterByType, "Type", window))
            .hint(Self::hint(&FilterByKind, "Kind", window))
            .hint(Self::hint(&FilterByReason, "Reason", window))
            .hint(Self::hint(&ClearFilters, "Clear filters", window))
            .hint(crate::ui::list_columns::choose_hint(window));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(space.control_gap)
            .p(space.panel_inset)
            .child(self.filter_bar(cx))
            .child(crate::ui::list_search::search_row(
                div()
                    .on_action(cx.listener(Self::on_action_clear_search))
                    .child(crate::ui::text_field::text_field(&search, cx))
                    .into_any_element(),
                [div()
                    .flex_none()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .debug_selector(|| "events-count".into())
                    .child(count)
                    .into_any_element()]
                .into_iter()
                .chain(refreshing.then(|| list_state::refreshing(cx)))
                .chain([crate::ui::list_columns::choose_button(window, cx)]),
                Some(&self.scope),
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(list_state::table_area_element(
                        data_table(&table, cx).into_any_element(),
                        &area,
                        KIND_LABEL,
                        loading_shown,
                        cx,
                    )),
            )
            .children(strip)
            .child(
                div()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(crate::ui::style::surface_raised(cx))
                    .child(hints),
            )
            .into_any_element()
    }
}

impl Render for EventsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let space = crate::ui::space::spacing(cx);
        let refreshing = matches!(self.events.read(cx).phase(), LoadPhase::Refreshing { .. });
        let refreshing = self.indicators.refreshing.ready(
            refreshing,
            |this: &mut Self| &mut this.indicators.refreshing,
            cx,
        );
        let content = self.content(refreshing, window, cx);
        let this = cx.weak_entity();
        let namespaces = self.namespaces.read(cx).names().to_vec();
        let namespace_bar = self.namespace_picker.element(
            &self.scope,
            &namespaces,
            move |namespaces, set, cx| {
                let _ = this.update(cx, |this: &mut Self, cx| {
                    this.scope = this.scope.bound_to(namespaces.clone(), set);
                    cx.emit(ScopeEvent::NamespacesChanged(namespaces));
                    cx.notify();
                });
            },
            window,
            cx,
        );
        // The namespace picker's row, for a namespaced kind; the context and
        // refreshing spinner sit in the search row (#252).
        let header = namespace_bar.map(|bar| {
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(space.control_gap)
                .px(space.panel_inset)
                .py(space.control_gap)
                .bg(crate::ui::style::surface_raised(cx))
                .border_b_1()
                .border_color(cx.theme().border)
                .child(bar)
        });
        let mut key_context = KeyContext::default();
        key_context.add(PANEL_KEY_CONTEXT);
        key_context.add(crate::ui::list_sort::KEY_CONTEXT);
        key_context.add(crate::ui::list_columns::commands::PANEL_KEY_CONTEXT);
        let panel =
            crate::ui::list_sort::on_sort_actions(div(), |this: &Self| this.table.clone(), cx);
        crate::ui::list_columns::on_choose_columns(panel, cx)
            .size_full()
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_action_open_involved))
            .on_action(cx.listener(
                |this, _: &crate::ui::namespace_picker::PickNamespaces, window, cx| {
                    this.namespace_picker.open(window, cx)
                },
            ))
            .on_action(cx.listener(Self::on_action_focus_search))
            .on_action(cx.listener(Self::on_action_filter_type))
            .on_action(cx.listener(Self::on_action_filter_kind))
            .on_action(cx.listener(Self::on_action_filter_reason))
            .on_action(cx.listener(Self::on_action_clear_filters))
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .children(header)
                    .child(div().flex_1().min_h_0().child(content)),
            )
            .focus_trap("events-panel-tab-trap", &self.focus_handle)
    }
}
