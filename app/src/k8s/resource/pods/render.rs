//! Drawing the Pods panel: its table, hint bar and states.

use super::*;
use crate::k8s::resource::load_phase::LoadPhase;
use crate::ui::list_keys::{self, Step};
use crate::ui::list_search;
use crate::ui::list_state::{self, TableArea};

/// What the loading and empty states call this list's rows.
const KIND_LABEL: &str = "Pods";
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::base::actions::{SelectDown, SelectUp};
use gpui_kit::prelude::FluentBuilder as _;

/// The Pods panel element's own identifiers, for `keymap::conflicts` (#331);
/// the bulk contexts it adds join them there.
pub(crate) const KEY_CONTEXT_GROUP: &[&str] = &[
    PANEL_KEY_CONTEXT,
    crate::ui::list_sort::KEY_CONTEXT,
    crate::ui::list_columns::commands::PANEL_KEY_CONTEXT,
    QUICK_LOOK_KEY_CONTEXT,
    crate::ui::exec_library::commands::RESOURCE_CONTEXT,
];

/// Up/Down with no pod selected, or with focus on the panel rather than its table
/// (`standard-resource-panels` 5.2, [`list_keys`]).
impl PodsPanel {
    fn capture_select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::Down, window, cx);
    }

    fn capture_select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::Up, window, cx);
    }

    /// Fits every column to its contents (`ui::table_fit`).
    fn on_action_fit_columns(
        &mut self,
        _: &crate::ui::table_fit::FitAllColumns,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(table) = self.pod_table.clone() {
            let size = crate::ui::table_fit::table_size(cx);
            crate::ui::table_fit::fit_all_columns(&table, size, window, cx);
        }
    }

    fn step(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(table) = self.pod_table.clone()
            && list_keys::step(&table, &self.focus_handle, step, window, cx)
        {
            cx.stop_propagation();
        }
    }
}

impl Render for PodsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::k8s::cluster::connection::ConnectionState;

        let space = crate::ui::space::spacing(cx);
        // Embedded in a Node's detail panel (#186), this table is already
        // under that panel's own "Context: <name>" header, and shows every
        // namespace by construction - its own context label and namespace
        // picker would only repeat the first and offer a filter the feature
        // doesn't call for, so it draws no header of its own.
        let refreshing =
            self.node.is_none() && matches!(self.listed_phase(cx), LoadPhase::Refreshing { .. });
        let refreshing = self.indicators.refreshing.ready(
            refreshing,
            |this: &mut Self| &mut this.indicators.refreshing,
            cx,
        );
        // A pane in place of the list still names its context (#252) - not
        // embedded, where the Node's own header already does.
        let context = self.node.is_none().then_some(&self.scope);
        let content = match &self.connection.read(cx).state {
            ConnectionState::Connecting => list_search::with_context(
                div()
                    .size_full()
                    .p(space.panel_inset)
                    .child("Connecting..."),
                context,
                cx,
            ),
            ConnectionState::WaitingForTunnel => list_search::with_context(
                div()
                    .size_full()
                    .p(space.panel_inset)
                    .child("Waiting for tunnel..."),
                context,
                cx,
            ),
            // Selectable, with Report… beside it (#177).
            ConnectionState::Failed(reason) => list_search::with_context(
                div().size_full().child(panel_title::error_content(
                    // Not the context's name: the context line above names it, outside
                    // the report, which goes to a public issue (#177).
                    "Couldn't connect to the cluster".to_string(),
                    Some(reason.clone()),
                    cx,
                )),
                context,
                cx,
            ),
            // The server's refusal, not a table that loads forever or, on a node, a false
            // "no pods are scheduled" (#446); as the other list panels show it.
            ConnectionState::Connected(_) if self.listed_refusal(cx).is_some() => {
                let refused = self.listed_refusal(cx);
                list_search::with_context(
                    div().size_full().child(panel_title::error_content(
                        self.refusal_message(),
                        refused,
                        cx,
                    )),
                    context,
                    cx,
                )
            }
            // `connection-status-bar`: a paused watch used to print its own "Paused
            // (...)" line here. That moved to the window's status bar
            // (`ui/status_bar.rs`), which shows it once per window rather than once per
            // affected panel - this branch no longer reads pause state at all, so a
            // paused panel just keeps rendering its last rows undisturbed.
            ConnectionState::Connected(_) => {
                // Built (and a restored filter's text loaded) before the rows
                // below are read, so the first paint is already narrowed
                // rather than showing every row until some later redraw
                // (`list-search` #189).
                let filter_input = self.filter.input(filter::FILTER_PLACEHOLDER, window, cx);
                let query = list_search::Query::new(&self.filter.query(cx));
                let columns = self.shown_columns(cx);
                let now = Timestamp::now();
                let namespaces = &self.scope.namespaces;
                let forwards = crate::k8s::cluster::port_forwards::PortForwards::entity(cx);
                let forwards = forwards.read(cx);
                // Whether this node has any pods at all, before the text filter -
                // kept separate from `items` below so an active search narrowing
                // a non-empty node to nothing still shows the (empty) table
                // rather than "no pods on this node" (#186).
                let scoped = self
                    .listed_pods(cx)
                    .filter(|pod| {
                        matches_namespaces(pod, namespaces)
                            && matches_node(pod, self.node.as_deref())
                    })
                    .count();
                let any_on_node = scoped > 0;
                if self.node.is_some() && !any_on_node {
                    div()
                        .size_full()
                        .p(space.panel_inset)
                        .debug_selector(|| "node-pods-empty".to_string())
                        .child("No pods are scheduled on this node.")
                } else {
                    let items: Vec<PodTableRow> = self
                        .listed_pods(cx)
                        .filter(|pod| {
                            matches_namespaces(pod, namespaces)
                                && matches_node(pod, self.node.as_deref())
                        })
                        .map(|pod| {
                            let selection = PodSelection::of(pod, &self.scope.context_name);
                            let forwards = forwards.for_object(
                                &crate::k8s::cluster::port_forwards::ForwardObject::pod(
                                    &selection.context_name,
                                    &selection.namespace,
                                    &selection.name,
                                ),
                            );
                            let mut row = pod_row(pod, now);
                            row.forwards = forwards.len();
                            PodTableRow {
                                uid: pod.metadata.uid.clone().unwrap_or_default(),
                                row,
                                selection,
                                forwards,
                            }
                        })
                        // Every shown column, not name alone.
                        .filter(|item| {
                            query.matches_any(pods_table::visible_texts(&item.row, &columns))
                        })
                        .collect();
                    // `list-loading-indicator`: the table only once the first
                    // list is in, else what is loading or why it is empty. A
                    // node's embedded table keeps its own empty text above.
                    // A node's search that hides every pod still says so
                    // under the header (#312).
                    let area = if self.node.is_some() {
                        if items.is_empty() {
                            TableArea::NoMatch
                        } else {
                            TableArea::Table
                        }
                    } else {
                        list_state::table_area(
                            self.listed_phase(cx),
                            scoped,
                            items.len(),
                            KIND_LABEL,
                            Some(&self.scope.namespaces),
                        )
                    };
                    let loading_shown = self.indicators.loading.ready(
                        matches!(area, TableArea::Loading { .. }),
                        |this: &mut Self| &mut this.indicators.loading,
                        cx,
                    );
                    let table = self.sync_table(items, window, cx);
                    crate::ui::table_fit::fit_first_rows(&mut self.initial_fit, &table, window, cx);
                    table.update(cx, |table, _| {
                        table
                            .delegate_mut()
                            .set_no_match(area == TableArea::NoMatch);
                    });
                    // The shell command's context, only while the selected pod has a
                    // running container (`shell`).
                    let shellable = self.shell_candidates(cx).is_some();
                    // A quick look whose pod has no row - deleted while open - can't
                    // hang below it, so it sits at the top of the table instead.
                    let unanchored = self.quick_look.clone().filter(|popover| {
                        let target = &popover.read(cx).target;
                        table.read(cx).delegate().index_of(target).is_none()
                    });
                    let owned = self.listed_owned(cx);
                    let columns_button = self
                        .node
                        .is_none()
                        .then(|| crate::ui::list_columns::choose_button(window, cx));
                    let shortcuts = self.render_hints(shellable, owned, window, cx);
                    // The same gap between every row, the search row and the
                    // table included, as the other list panels (#252).
                    div()
                        .size_full()
                        .flex()
                        .flex_col()
                        .gap(space.control_gap)
                        .p(space.panel_inset)
                        .children(self.render_action_failure(cx))
                        .children(crate::ui::bulk::render_bulk(self, cx))
                        .child(list_search::search_row(
                            div()
                                .on_action(cx.listener(Self::on_action_clear_filter))
                                .child(crate::ui::text_field::text_field(&filter_input, cx))
                                .into_any_element(),
                            refreshing
                                .then(|| list_state::refreshing(cx))
                                .into_iter()
                                .chain(columns_button),
                            self.node.is_none().then_some(&self.scope),
                            cx,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .when(shellable, |this| this.key_context(SHELL_KEY_CONTEXT))
                                .children(unanchored.map(|popover| {
                                    deferred(
                                        anchored()
                                            .snap_to_window_with_margin(px(8.))
                                            .child(popover),
                                    )
                                    .with_priority(1)
                                }))
                                .child(list_state::table_area_element(
                                    pods_table::data_table(&table, cx).into_any_element(),
                                    &area,
                                    KIND_LABEL,
                                    loading_shown,
                                    cx,
                                )),
                        )
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(crate::ui::style::surface_raised(cx))
                                .child(shortcuts),
                        )
                }
            }
        };

        let namespace_bar = if self.node.is_none() {
            let this = cx.weak_entity();
            let namespaces = self.namespaces.read(cx).names().to_vec();
            self.namespace_picker.element(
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
            )
        } else {
            None
        };
        // The namespace picker's row; the context and refreshing spinner sit
        // in the search row (#252).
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

        // While a quick look is open its own keys (Escape, Enter) apply too.
        let mut key_context = KeyContext::default();
        key_context.add(PANEL_KEY_CONTEXT);
        key_context.add(crate::ui::list_sort::KEY_CONTEXT);
        // A node's table has the default columns, and no chooser.
        if self.node.is_none() {
            key_context.add(crate::ui::list_columns::commands::PANEL_KEY_CONTEXT);
        }
        crate::ui::bulk::add_key_contexts(self, &mut key_context, cx);
        if self.quick_look.is_some() {
            key_context.add(QUICK_LOOK_KEY_CONTEXT);
        }
        let panel =
            crate::ui::list_sort::on_sort_actions(div(), |this: &Self| this.pod_table.clone(), cx);
        let panel = if self.node.is_none() {
            crate::ui::list_columns::on_choose_columns(panel, cx)
        } else {
            panel
        };
        let panel = Self::on_exec_library_actions(panel, &mut key_context, cx);
        let panel = crate::ui::bulk::on_bulk_actions(panel, cx)
            .size_full()
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .capture_action(cx.listener(Self::capture_cancel))
            .capture_action(cx.listener(Self::capture_select_down))
            .capture_action(cx.listener(Self::capture_select_up))
            .on_action(cx.listener(Self::on_action_focus_filter))
            .on_action(cx.listener(Self::on_action_warp_namespace))
            .on_action(cx.listener(Self::on_action_warp_all_to_namespace))
            .on_action(cx.listener(
                |this, _: &crate::ui::namespace_picker::PickNamespaces, window, cx| {
                    this.namespace_picker.open(window, cx)
                },
            ))
            .on_action(cx.listener(Self::on_action_describe_pod))
            .on_action(cx.listener(Self::on_action_go_to_owner))
            .on_action(cx.listener(Self::on_action_open_in_background))
            .on_action(cx.listener(Self::on_action_open_in_new_panel))
            .on_action(cx.listener(Self::on_action_show_pod_logs))
            .on_action(cx.listener(Self::on_action_show_pod_logs_flipped))
            .on_action(cx.listener(Self::on_action_show_pod_yaml))
            .on_action(cx.listener(Self::on_action_fit_columns))
            .on_action(cx.listener(Self::on_action_quick_look))
            .on_action(cx.listener(Self::on_action_delete_pod))
            .on_action(cx.listener(Self::on_action_kill_pod))
            .on_action(cx.listener(Self::on_action_shell_pod))
            .on_action(cx.listener(Self::on_action_port_forward_pod))
            .on_action(cx.listener(Self::on_action_stop_port_forward))
            .on_action(cx.listener(Self::on_action_edit_pod))
            .on_action(cx.listener(Self::on_action_close_quick_look))
            .on_action(cx.listener(Self::on_action_open_quick_look_details))
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .children(header)
                    .child(div().flex_1().min_h_0().child(content)),
            );
        // Tab stays in the panel (`ui::panel::focus`) - except embedded in a
        // Node's detail panel (#186), where it is one region among several
        // rather than the whole focus scope, and must let Tab carry on to the
        // rest of that panel instead of cycling back into this table.
        let panel = if self.node.is_some() {
            panel.into_any_element()
        } else {
            panel
                .focus_trap("pods-panel-tab-trap", &self.focus_handle)
                .into_any_element()
        };
        // Namespace quick-jump's context, as its own frame around the panel so
        // it's on the focus path with the panel or its table focused.
        div()
            .size_full()
            .key_context(crate::ui::namespace_jump::KEY_CONTEXT)
            .on_action(cx.listener(Self::on_action_jump_namespace))
            .child(panel)
    }
}
