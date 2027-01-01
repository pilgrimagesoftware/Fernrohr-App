//! Gives a list loaded from a saved layout the layout's columns as its own
//! (`list-table-columns` D4), so the kind's choice leaves it alone. Only
//! loading a layout does this: a relaunch restores each panel as it was.

use crate::ui::list_columns::{ColumnHost, OWN_COLUMNS, SAVED_COLUMNS, adopt};
use crate::ui::nav::OpenedPanel;
use gpui_kit::component::dock::{PanelInfo, PanelState};
use gpui_kit::{App, Entity};
use serde_json::{Value, json};

/// Marks the columns of every list in `state`'s tree as the list's own,
/// whatever the layout was saved with. A list without any follows its kind.
pub(super) fn mark_own_columns(state: &mut PanelState) {
    if let PanelInfo::Panel(saved) = &mut state.info
        && saved[SAVED_COLUMNS]
            .as_array()
            .is_some_and(|columns| !columns.is_empty())
    {
        saved[OWN_COLUMNS] = json!(true);
    }
    state.children.iter_mut().for_each(mark_own_columns);
}

/// Gives `panel`, newly opened for the saved and marked `state`, its columns.
pub(super) fn adopt_columns(panel: &OpenedPanel, state: &PanelState, cx: &mut App) {
    let PanelInfo::Panel(saved) = &state.info else {
        return;
    };
    match panel {
        OpenedPanel::Pods(panel) => take(panel, saved, cx),
        OpenedPanel::ObjectList(panel) => take(panel, saved, cx),
        OpenedPanel::Events(panel) => take(panel, saved, cx),
        OpenedPanel::HelmReleases(panel) => take(panel, saved, cx),
        OpenedPanel::HelmRelease(_)
        | OpenedPanel::Placeholder(_)
        | OpenedPanel::Logs(_)
        | OpenedPanel::PodDetail(_)
        | OpenedPanel::ObjectDetail(_)
        | OpenedPanel::Exec(_) => {}
    }
}

fn take<P: ColumnHost>(panel: &Entity<P>, saved: &Value, cx: &mut App) {
    panel.update(cx, |panel, cx| {
        adopt(panel, saved);
        cx.notify();
    });
}
