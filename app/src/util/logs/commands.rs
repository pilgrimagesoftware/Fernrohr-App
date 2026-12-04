//! The Logs panel's commands: toggling between a container's current logs and
//! its previous instance's - k9s's `p` (`k9s-remaining-keybindings` 5) - and
//! following the logs of the pods a label selector picks (#150), turning
//! Follow on and off, and searching the lines (#495).

use super::labels::WorkloadRef;
use crate::command::{Command, CommandRegistry};
use gpui_kit::{Action, actions};

actions!(
    logs,
    [
        TogglePreviousLogs,
        ToggleFollow,
        ShowLabelLogs,
        FocusLabelSelector,
        NextLabelContainer,
        PickLogsContext,
        ResetLabelLogs,
        FindInLogs,
        NextLogMatch,
        PreviousLogMatch
    ]
);

/// Opens (or focuses) a Logs panel following `workload`'s pods in
/// `context_name` - what `l` in a workload's detail panel dispatches. Carries
/// its workload, like `object_list::OpenListedObject`, so the window's one
/// open path is all it needs.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = logs, no_json)]
pub struct OpenWorkloadLogs {
    pub context_name: String,
    pub workload: WorkloadRef,
}

/// Asks the window to switch the typed label Logs panel `panel` to `context`
/// (`selector-logs-context-picker`) - what its context control and picker
/// dispatch. An action rather than an event, so it reaches the window from a
/// panel restored with a layout as well as one the window opened.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = logs, no_json)]
pub struct SwitchLabelLogsContext {
    pub panel: gpui_kit::EntityId,
    pub context: String,
}

/// The panel's key context: its command means something only while it has focus.
pub const PANEL_KEY_CONTEXT: &str = "LogsPanel";
/// Where the panel's own keys are bound: outside a typed panel's selector
/// field, so `p` typed into a selector types.
const PANEL_KEYS_CONTEXT: &str = "LogsPanel && !Input";
/// Added beside [`PANEL_KEY_CONTEXT`] in a Logs panel whose selector is typed
/// into it, so the key that focuses the field means that only there.
pub const TYPED_LABELS_KEY_CONTEXT: &str = "TypedLabelLogs";
/// Added beside [`PANEL_KEY_CONTEXT`] in any Logs panel following a label
/// selector, typed or a workload's, where its container filter's key is bound.
pub const LABEL_LOGS_KEY_CONTEXT: &str = "LabelLogs";
/// The container filter's key: `c` for container.
pub(super) const CONTAINER_FILTER_KEY: &str = "c";
pub(super) const PREVIOUS_KEY: &str = "p";
/// k9s's autoscroll toggle in its log view.
pub(super) const FOLLOW_KEY: &str = "s";
/// The lists' filter key, for the field a selector is typed into.
pub(super) const FOCUS_SELECTOR_KEY: &str = "/";
/// Open Logs by Label… (#248): `l` for logs, as the lists' and detail
/// panels' own Logs keys are, with the modifiers a global command takes.
/// `secondary` is ⌘ on macOS and Ctrl elsewhere.
pub(super) const OPEN_LABEL_LOGS_KEY: &str = "secondary-shift-l";
/// A typed panel's reset (#247): `ctrl-l`, a terminal's clear-screen key.
/// Not a bare letter, so it works from the selector field too.
pub(super) const RESET_LABELS_KEY: &str = "ctrl-l";
/// Find (#495): every app's find key. Not `/`, which a typed label panel
/// already gives its selector field.
pub(super) const FIND_KEY: &str = "secondary-f";
/// Find's next and previous match, as in most apps' find bars.
pub(super) const NEXT_MATCH_KEY: &str = "secondary-g";
pub(super) const PREVIOUS_MATCH_KEY: &str = "secondary-shift-g";
/// A typed panel's context picker: `x`, since `c` is the container filter's
/// and `n` the namespace picker's (`selector-logs-context-picker` D4).
pub(super) const PICK_CONTEXT_KEY: &str = "x";

pub fn register_commands(registry: &mut CommandRegistry) {
    registry.register(Command {
        id: "logs.toggle_previous",
        title: "Logs: Toggle Previous Container Logs",
        default_binding: PREVIOUS_KEY,
        context: Some(PANEL_KEYS_CONTEXT),
        action: Box::new(TogglePreviousLogs),
        menu: None,
    });
    registry.register(Command {
        id: "logs.toggle_follow",
        title: "Logs: Toggle Follow",
        default_binding: FOLLOW_KEY,
        context: Some(PANEL_KEYS_CONTEXT),
        action: Box::new(ToggleFollow),
        menu: None,
    });
    // Global, so it's in the menu bar as well as the palette
    // (`selector-logs`). It opens a panel in the current window, so it sits
    // in the View menu beside Open in New Panel (#245), not under Window.
    registry.register(Command {
        id: "logs.follow_labels",
        title: "Open Logs by Label\u{2026}",
        default_binding: OPEN_LABEL_LOGS_KEY,
        context: None,
        action: Box::new(ShowLabelLogs),
        menu: Some(crate::command::MenuSlot::View(
            crate::command::ViewGroup::PanelLayout,
        )),
    });
    registry.register(Command {
        id: "logs.next_container",
        title: "Logs: Next Container Filter",
        default_binding: CONTAINER_FILTER_KEY,
        context: Some("LabelLogs && !Input"),
        action: Box::new(NextLabelContainer),
        menu: None,
    });
    // A typed label panel's namespace scope; a workload's is its workload's.
    registry.register(crate::ui::namespace_picker::pick_namespaces_command(
        "logs.pick_namespaces",
        "Logs: Pick Namespaces",
        "TypedLabelLogs && !Input",
    ));
    // A typed label panel's context; offered only while its window holds
    // more than one (`selector-logs-context-picker`).
    registry.register(Command {
        id: "logs.pick_context",
        title: "Logs: Pick Context\u{2026}",
        default_binding: PICK_CONTEXT_KEY,
        context: Some("TypedLabelLogs && !Input"),
        action: Box::new(PickLogsContext),
        menu: None,
    });
    // Starting over (#247): from the field as well as the lines, so not
    // `!Input`.
    registry.register(Command {
        id: "logs.reset_labels",
        title: "Logs: Clear Selector and Logs",
        default_binding: RESET_LABELS_KEY,
        context: Some(TYPED_LABELS_KEY_CONTEXT),
        action: Box::new(ResetLabelLogs),
        menu: None,
    });
    registry.register(Command {
        id: "logs.focus_selector",
        title: "Logs: Edit Label Selector",
        default_binding: FOCUS_SELECTOR_KEY,
        context: Some("TypedLabelLogs && !Input"),
        action: Box::new(FocusLabelSelector),
        menu: None,
    });
    // Search (#495): in the panel's context, not `!Input`, so they work
    // from the search field as well as the lines.
    registry.register(Command {
        id: "logs.find",
        title: "Logs: Find",
        default_binding: FIND_KEY,
        context: Some(PANEL_KEY_CONTEXT),
        action: Box::new(FindInLogs),
        menu: None,
    });
    registry.register(Command {
        id: "logs.next_match",
        title: "Logs: Next Match",
        default_binding: NEXT_MATCH_KEY,
        context: Some(PANEL_KEY_CONTEXT),
        action: Box::new(NextLogMatch),
        menu: None,
    });
    registry.register(Command {
        id: "logs.previous_match",
        title: "Logs: Previous Match",
        default_binding: PREVIOUS_MATCH_KEY,
        context: Some(PANEL_KEY_CONTEXT),
        action: Box::new(PreviousLogMatch),
        menu: None,
    });
}

#[cfg(test)]
mod tests;
