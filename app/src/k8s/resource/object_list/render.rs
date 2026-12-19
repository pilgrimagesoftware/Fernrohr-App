//! Drawing a list panel: the header, the filter, the table and its hint bar, and
//! the states that stand in for rows - connecting, failed, and a kind the server
//! won't list.

use super::commands::{
    DELETE_KEY, DESCRIBE_KEY, DeleteSelected, DescribeSelected, FILTER_KEY, FocusFilter,
    NAMESPACE_KEY, OPEN_IN_BACKGROUND_KEY, OPEN_IN_NEW_PANEL_KEY, OPEN_KEY, OpenInBackground,
    OpenInNewPanel, OpenSelected, PANEL_KEY_CONTEXT, REFRESH_KEY, RefreshList, ShowSelectedYaml,
    WarpNamespace, YAML_KEY,
};
use super::panel::ObjectListPanel;
use super::store::ListMode;
use super::table::data_table;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::resource::load_phase::LoadPhase;
use crate::ui::key_hint_row::{KeyHint, KeyHintRow};
use crate::ui::list_state::{self, TableArea};
use crate::ui::panel_title;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The hint row's id, which keeps whether it is collapsed.
pub(super) const HINTS_ID: &str = "object-list-hints";

impl ObjectListPanel {
    /// One hint: `action`'s live key (or `fallback` when the keymap has none) and
    /// what it does.
    fn hint(action: &dyn Action, fallback: &str, label: &'static str, window: &Window) -> KeyHint {
        KeyHint::for_action(action, Some(PANEL_KEY_CONTEXT), fallback, label, window)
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
        // Spec: "A kind the user cannot list" - the server's refusal, not an
        // empty table that looks like there's nothing there.
        if let Some(refused) = self.listed_refusal(cx) {
            return crate::ui::list_search::with_context(
                panel_title::error_content(self.refusal_message(), Some(refused), cx),
                Some(&self.scope),
                cx,
            )
            .into_any_element();
        }
        // `unwatchable-kinds`: a kind discovery offers no `list` for has no rows
        // to show, so say so rather than drawing an empty table.
        let polled = match self.listed_mode(cx) {
            ListMode::Unlistable => {
                return crate::ui::list_search::with_context(
                    status("This kind can't be listed".into())
                        .debug_selector(|| "object-list-unlistable".into()),
                    Some(&self.scope),
                    cx,
                )
                .into_any_element();
            }
            ListMode::Polled { .. } => true,
            ListMode::Watched => false,
        };
        // The filter field is built first (`saved-panel-layouts` 1.6): on a
        // restored panel's very first render, its saved filter text has to be
        // in place before `visible_rows` reads it, or that first paint would
        // show every row unfiltered until some later event re-renders.
        let filter = self.filter_input(window, cx);
        let rows = self.visible_rows(cx);
        // `list-loading-indicator`: the table only once the first list is in,
        // else what is loading or why it is empty.
        let kind_label = self.kind.plural_name();
        let area = list_state::table_area(
            self.listed_phase(cx),
            self.scoped_count(cx),
            rows.len(),
            &kind_label,
            self.kind
                .namespaced
                .then_some(self.scope.namespaces.as_slice()),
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
        // Open, Filter and Describe stay when a narrow panel collapses the
        // row (`key-hint-rows` D2).
        let mut hints = KeyHintRow::new(HINTS_ID)
            .hint_gap(space.control_gap)
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .hint(Self::hint(&FocusFilter, FILTER_KEY, "Filter", window).essential())
            .hint(Self::hint(&OpenSelected, OPEN_KEY, "Open", window).essential())
            .hint(Self::hint(
                &OpenInBackground,
                OPEN_IN_BACKGROUND_KEY,
                "Background",
                window,
            ))
            .hint(Self::hint(
                &OpenInNewPanel,
                OPEN_IN_NEW_PANEL_KEY,
                "New panel",
                window,
            ))
            // Only a namespaced kind has a picker to open.
            .when(self.scope.is_namespaced(), |hints| {
                hints.hint(Self::hint(
                    &crate::ui::namespace_picker::PickNamespaces,
                    crate::ui::namespace_picker::PICK_NAMESPACES_KEY,
                    "Namespaces",
                    window,
                ))
            })
            .hint(Self::hint(&DescribeSelected, DESCRIBE_KEY, "Describe", window).essential())
            .hint(Self::hint(&ShowSelectedYaml, YAML_KEY, "YAML", window))
            .hint(crate::ui::bulk::commands::check_hint(window))
            .hint(crate::ui::bulk::commands::check_all_hint(window))
            .hints(self.kind_hints(window, cx));
        // A Service with a forward running can stop it (`port-forward-indicators` 4.1).
        if !self.selected_forwards(cx).is_empty() {
            hints = hints.hint(Self::hint(
                &crate::k8s::resource::pods::StopPortForward,
                crate::k8s::resource::pods::STOP_PORT_FORWARD_KEY,
                "Stop forward",
                window,
            ));
        }
        if self.kind.verbs.patch {
            hints = hints.hint(KeyHint::for_action(
                &super::commands::EditSelected,
                Some(super::commands::EDITABLE_KEY_CONTEXT),
                super::commands::EDIT_KEY,
                "Edit",
                window,
            ));
        }
        // Rows with owners can go to them (#535).
        if self.listed_owned(cx) {
            hints = hints.hint(Self::hint(
                &super::commands::GoToOwner,
                super::commands::GO_TO_OWNER_KEY,
                "Owner",
                window,
            ));
        }
        if polled {
            hints = hints.hint(Self::hint(&RefreshList, REFRESH_KEY, "Refresh", window));
        }
        if self.deletable() {
            hints = hints.hint(KeyHint::for_action(
                &DeleteSelected,
                Some(super::delete::DELETABLE_KEY_CONTEXT),
                DELETE_KEY,
                "Delete",
                window,
            ));
        }
        if self.kind.namespaced {
            hints = hints.hint(Self::hint(
                &WarpNamespace,
                NAMESPACE_KEY,
                "Namespace",
                window,
            ));
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(space.control_gap)
            .p(space.panel_inset)
            .children(Self::notes(&self.kind, polled, cx))
            .child(crate::ui::list_search::search_row(
                div()
                    .on_action(cx.listener(Self::on_action_clear_filter))
                    .child(crate::ui::text_field::text_field(&filter, cx))
                    .into_any_element(),
                refreshing.then(|| list_state::refreshing(cx)),
                Some(&self.scope),
                cx,
            ))
            .children(self.render_refusal(cx))
            .children(crate::ui::bulk::render_bulk(self, cx))
            .child({
                let context = self.table_key_context();
                div()
                    .flex_1()
                    .min_h_0()
                    .when(!context.is_empty(), |this| this.key_context(context))
                    .on_action(cx.listener(Self::on_action_delete_selected))
                    .child(list_state::table_area_element(
                        data_table(&table, cx).into_any_element(),
                        &area,
                        &kind_label,
                        loading_shown,
                        cx,
                    ))
            })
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

/// Every identifier [`ObjectListPanel::table_key_context`] can put on the
/// table's element, for `keymap::conflicts` (#331).
pub(crate) const TABLE_KEY_CONTEXT_GROUP: &[&str] = &[
    super::commands::EDITABLE_KEY_CONTEXT,
    super::delete::DELETABLE_KEY_CONTEXT,
    super::port_forward::SERVICES_KEY_CONTEXT,
    crate::ui::exec_library::commands::RESOURCE_CONTEXT,
];

/// The panel element's own identifiers, for `keymap::conflicts` (#331); the
/// bulk and kind-action contexts it adds join them there.
pub(crate) const PANEL_KEY_CONTEXT_GROUP: &[&str] =
    &[PANEL_KEY_CONTEXT, crate::ui::list_sort::KEY_CONTEXT];

impl ObjectListPanel {
    /// The contexts around the table that offer a command only when it
    /// applies: Edit for a kind that can be patched, Delete for one that can
    /// be deleted, port-forward in a Services list.
    fn table_key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        if self.kind.verbs.patch {
            context.add(super::commands::EDITABLE_KEY_CONTEXT);
        }
        if self.deletable() {
            context.add(super::delete::DELETABLE_KEY_CONTEXT);
        }
        if self.lists_services() {
            context.add(super::port_forward::SERVICES_KEY_CONTEXT);
        }
        self.add_exec_library_context(&mut context);
        context
    }

    /// The notes above a list's table: that a polled kind's rows are a periodic
    /// list, with a control to re-list now, and ComponentStatus's deprecation.
    fn notes(
        kind: &crate::k8s::cluster::discovery::DiscoveredKind,
        polled: bool,
        cx: &App,
    ) -> Option<AnyElement> {
        use gpui_kit::component::Sizable as _;
        use gpui_kit::component::button::{Button, ButtonVariants as _};
        let deprecated = kind.is_core("ComponentStatus");
        if !polled && !deprecated {
            return None;
        }
        let space = crate::ui::space::spacing(cx);
        let seconds = crate::consts::LIST_POLL_INTERVAL.as_secs();
        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .children(polled.then(|| {
                    div()
                        .flex()
                        .items_center()
                        .gap(space.control_gap)
                        .debug_selector(|| "object-list-polled".into())
                        .child(format!("Polled every {seconds}s"))
                        .child(
                            Button::new("object-list-refresh")
                                .label("Refresh")
                                .debug_selector(|| "object-list-refresh".into())
                                .xsmall()
                                .ghost()
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(Box::new(RefreshList), cx)
                                }),
                        )
                }))
                .children(deprecated.then(|| {
                    div()
                        .debug_selector(|| "object-list-deprecated".into())
                        .child(
                            "ComponentStatus is deprecated (Kubernetes v1.19+) and may be \
                             empty on managed control planes.",
                        )
                }))
                .into_any_element(),
        )
    }
}

impl ObjectListPanel {
    /// How many rows are in this panel's namespace scope, before its filter.
    fn scoped_count(&self, cx: &App) -> usize {
        let namespaces = &self.scope.namespaces;
        self.listed_rows(cx)
            .filter(|row| {
                namespaces.is_empty()
                    || row
                        .namespace
                        .as_ref()
                        .is_some_and(|namespace| namespaces.contains(namespace))
            })
            .count()
    }
}

impl Render for ObjectListPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let space = crate::ui::space::spacing(cx);
        let refreshing = matches!(self.listed_phase(cx), LoadPhase::Refreshing { .. });
        let refreshing = self.indicators.refreshing.ready(
            refreshing,
            |this: &mut Self| &mut this.indicators.refreshing,
            cx,
        );
        let content = self.content(refreshing, window, cx);
        let this = cx.weak_entity();
        let namespaces = self.namespaces.read(cx).names().to_vec();
        // `None` for a cluster-scoped kind: no namespace to pick.
        let namespace_bar = self.namespace_picker.element(
            &self.scope,
            &namespaces,
            move |namespaces, set, cx| {
                let _ = this.update(cx, |this: &mut Self, cx| {
                    this.set_namespaces(namespaces, cx);
                    // A set picked whole is followed; anything else left it static.
                    this.scope.set = set;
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
        crate::ui::bulk::add_key_contexts(self, &mut key_context, cx);
        crate::ui::kind_actions::add_key_contexts(self, &mut key_context, true, cx);
        let panel =
            crate::ui::list_sort::on_sort_actions(div(), |this: &Self| this.table.clone(), cx);
        let panel = crate::ui::kind_actions::on_kind_actions(panel, cx);
        let panel = Self::on_exec_library_actions(panel, cx);
        let panel = crate::ui::bulk::on_bulk_actions(panel, cx)
            .size_full()
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_action_focus_filter))
            .on_action(cx.listener(Self::on_action_open_selected))
            .on_action(cx.listener(Self::on_action_open_in_background))
            .on_action(cx.listener(Self::on_action_open_in_new_panel))
            .capture_action(cx.listener(Self::capture_select_down))
            .capture_action(cx.listener(Self::capture_select_up))
            .on_action(cx.listener(Self::on_action_describe_selected))
            .on_action(cx.listener(Self::on_action_show_selected_yaml))
            .on_action(cx.listener(Self::on_action_edit_selected))
            .on_action(cx.listener(Self::on_action_go_to_owner))
            .on_action(cx.listener(Self::on_action_warp_namespace))
            .on_action(cx.listener(
                |this, _: &crate::ui::namespace_picker::PickNamespaces, window, cx| {
                    this.namespace_picker.open(window, cx)
                },
            ))
            .on_action(cx.listener(Self::on_action_fit_columns))
            .on_action(cx.listener(Self::on_action_refresh))
            .on_action(cx.listener(Self::on_action_port_forward_service))
            .on_action(cx.listener(Self::on_action_stop_port_forward))
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .children(header)
                    .child(div().flex_1().min_h_0().child(content)),
            )
            // Tab stays in the panel: see `ui::panel::focus`.
            .focus_trap("object-list-panel-tab-trap", &self.focus_handle);
        // Namespace quick-jump's context, for a namespaced kind's list - its own
        // frame around the panel, so it's on the focus path with the panel or
        // its table focused.
        div()
            .size_full()
            .when(self.kind.namespaced, |this| {
                this.key_context(crate::ui::namespace_jump::KEY_CONTEXT)
            })
            .on_action(cx.listener(Self::on_action_jump_namespace))
            .child(panel)
    }
}
