//! Saving and restoring an events browser with the window's dock layout: its
//! context, namespace selection, sort and search text (`saved-panel-layouts`
//! 1.6). [`dump`] and [`from_state`] own the saved shape.

use super::column_choice::following;
use super::columns::EventColumn;
use super::filters::EventFilters;
use super::panel::EventsPanel;
use crate::k8s::cluster::discovery::DiscoveredKind;
use crate::ui::list_columns::{PanelColumns, offered_ids};
use crate::ui::list_search::ListSearch;
use crate::ui::list_sort::saved::SavedSort;
use crate::ui::nav::NavTarget;
use crate::ui::panel_title::PanelScope;
use gpui_kit::base::dock::PanelView;
use gpui_kit::component::dock::{panel_handle, register_panel};
use gpui_kit::component::table::ColumnSort;
use gpui_kit::*;
use serde_json::{Value, json};
use std::sync::Arc;

/// Registers the dock's restore for saved events browsers.
pub fn register_restore(cx: &mut App) {
    register_panel(cx, "Events", |context, _window, cx| {
        crate::ui::unrestored::restore_with(&context, cx, restore)
    });
}

/// One saved events browser, as [`dump`] wrote it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SavedEvents {
    pub(crate) context_name: String,
    pub(crate) namespaces: Vec<String>,
    pub(super) sort: Option<(EventColumn, ColumnSort)>,
    pub(super) filters: EventFilters,
    /// The search box's text last saved with this panel, if any
    /// (`saved-panel-layouts` 1.6).
    pub(super) filter: Option<String>,
    pub(super) columns: PanelColumns,
}

/// What `panel` saves.
pub(super) fn dump(panel: &EventsPanel, cx: &App) -> Value {
    let sort = panel
        .sort(cx)
        .map(|(column, sort)| SavedSort::new(column.id(), sort).to_value());
    let filter = panel.search.dump(cx);
    let mut state = json!({
        "context_name": panel.scope.context_name,
        "namespaces": panel.scope.namespaces,
        "sort": sort,
        "filters": panel.filters,
        "filter": filter,
    });
    // Widths are this table's alone, and not saved.
    panel
        .columns
        .save_into(&mut state, &offered_ids(panel, cx), |_| None, cx);
    crate::ui::panel_title::with_saved_scope(&panel.scope, state)
}

/// The browser a saved panel was, or `None` for state that doesn't name its
/// cluster. A sort naming a column or order this build doesn't know counts as
/// no sort of its own, so the browser starts with the remembered sort or the
/// default one (`remembered-list-sort`).
pub(crate) fn from_state(state: &Value) -> Option<SavedEvents> {
    let sort = match &state["sort"] {
        Value::Null => None,
        sort => SavedSort::from_value(sort)
            .and_then(|saved| Some((EventColumn::from_id(&saved.column)?, saved.order.into()))),
    };
    Some(SavedEvents {
        context_name: state["context_name"].as_str()?.to_string(),
        namespaces: serde_json::from_value(state["namespaces"].clone()).unwrap_or_default(),
        sort,
        filters: serde_json::from_value(state["filters"].clone()).unwrap_or_default(),
        filter: state["filter"].as_str().map(str::to_string),
        columns: following().restored_from(state),
    })
}

/// Rebuilds the browser `state` describes, with its saved namespaces and sort.
/// `Err` for state that doesn't name its cluster.
pub(crate) fn restore(state: &Value, cx: &mut App) -> Result<Arc<dyn PanelView>, String> {
    let saved = from_state(state).ok_or("its state doesn't name its cluster")?;
    let scope = PanelScope::new(
        NavTarget::Kind(DiscoveredKind::events()),
        saved.context_name.clone(),
    )
    .scoped_to(saved.namespaces.clone())
    .restored_from(state);
    Ok(panel_handle(cx.new(|cx| {
        let mut panel = EventsPanel::new(scope, cx);
        panel.initial_sort = saved.sort;
        panel.columns = saved.columns;
        panel.filters = saved.filters;
        panel.search = ListSearch::restored(saved.filter);
        panel
    })))
}
