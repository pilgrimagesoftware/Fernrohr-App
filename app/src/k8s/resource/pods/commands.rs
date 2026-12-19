//! The Pods panel's shortcuts as registry commands: the actions, the keys they
//! default to, and their registration.
//!
//! Registered rather than bound directly, so each gets a command-palette entry
//! while a Pods panel is on the focus path, a `keymap.toml` override by id, and -
//! through `keymap::bindings`, which binds every registered command - its key.
//! Owns only the command surface; what each action does lives with the panel's
//! handlers in `pods.rs`.

use crate::command::{Command, CommandRegistry};
use gpui_kit::{Action, actions};

actions!(
    pods,
    [
        FocusFilter,
        WarpNamespace,
        WarpAllToNamespace,
        DescribePod,
        ShowPodLogs,
        ShowPodLogsFlipped,
        ShowPodYaml,
        QuickLook,
        CloseQuickLook,
        OpenQuickLookDetails,
        DeletePod,
        KillPod,
        ShellPod,
        PortForwardPod,
        StopPortForward,
        OpenInBackground,
        OpenInNewPanel,
        EditPod,
        GoToOwner
    ]
);

/// The panel's key context. Every command here is gated to it: `d` means
/// "describe the selected pod" while a Pods panel is on the focus path, and
/// nothing anywhere else. A context binding matches at any depth of that path,
/// so these still fire once a table row has taken focus from the panel.
pub const PANEL_KEY_CONTEXT: &str = "PodsPanel";
/// Where every Pods command is bound: the panel minus its text fields (the
/// namespace picker's filter), so a key typed there - `d`, or `ctrl-k` - types
/// rather than acting on the selected pod.
pub(crate) const LIST_KEY_CONTEXT: &str = "PodsPanel && !Input";
/// The quick look's and the shell command's contexts, guarded the same way.
const QUICK_LOOK_LIST_CONTEXT: &str = "PodQuickLook && !Input";
const SHELL_LIST_CONTEXT: &str = "PodShellable && !Input";

/// Added beside [`PANEL_KEY_CONTEXT`] while a quick look is open
/// (`pod-quick-look` D3), so its Escape and Enter mean "close" and "open
/// details" only then, while focus stays on the table.
pub const QUICK_LOOK_KEY_CONTEXT: &str = "PodQuickLook";

/// The default keys, also the hint bar's fallback when the keymap has no
/// binding to show. Named once so the hint bar and the command can't drift.
/// Every list's filter key (`object_list::FILTER_KEY`, `events_browser::SEARCH_KEY`),
/// so `/` means "focus the filter" the same way in every list panel
/// (`list-search` #189).
pub(super) const FILTER_KEY: &str = "/";
pub(super) const NAMESPACE_KEY: &str = "w";
/// Warp All to Namespace (`warp-all-to-namespace`): `w` for this panel alone,
/// shifted for every list in the context.
pub(super) const WARP_ALL_KEY: &str = "shift-w";
pub(super) const DESCRIBE_KEY: &str = "d";
/// Go to the selected pod's owner (#535): the detail views' Go to key.
pub(super) const GO_TO_OWNER_KEY: &str = "g";
/// Open in Background: the platform modifier with Enter (`cmd-enter` on macOS).
pub(super) const OPEN_IN_BACKGROUND_KEY: &str = "secondary-enter";
/// Open in New Panel (`open-panel-new-instance`): Shift with Enter.
pub(super) const OPEN_IN_NEW_PANEL_KEY: &str = "shift-enter";
pub(super) const LOGS_KEY: &str = "l";
/// The selected pod's logs the other way from the Logs panels preference
/// (`logs-panel-instancing`).
pub(super) const LOGS_FLIPPED_KEY: &str = "shift-l";
pub(super) const YAML_KEY: &str = "y";
pub(super) const QUICK_LOOK_KEY: &str = "space";
/// k9s's own keys for delete and kill.
pub(super) const DELETE_KEY: &str = "ctrl-d";
pub(super) const KILL_KEY: &str = "ctrl-k";
/// k9s's shell key.
pub(super) const SHELL_KEY: &str = "s";
/// k9s's port-forward key.
pub(super) const PORT_FORWARD_KEY: &str = "shift-f";
/// Stop Port Forward (`port-forward-indicators` 4.1), here, in a Services list
/// and in the pod detail panel.
pub(crate) const STOP_PORT_FORWARD_KEY: &str = "ctrl-shift-f";
/// k9s's edit key, as every list's (#140).
pub(super) const EDIT_KEY: &str = "e";
pub(super) const CLOSE_QUICK_LOOK_KEY: &str = "escape";
pub(super) const OPEN_QUICK_LOOK_DETAILS_KEY: &str = "enter";

const FILTER_COMMAND_ID: &str = "pods.focus_filter";
const NAMESPACE_COMMAND_ID: &str = "pods.warp_namespace";
const WARP_ALL_COMMAND_ID: &str = "pods.warp_all_namespace";
const DESCRIBE_COMMAND_ID: &str = "pods.describe";
const LOGS_COMMAND_ID: &str = "pods.logs";
const YAML_COMMAND_ID: &str = "pods.yaml";
const FIT_COMMAND_ID: &str = "pods.fit_columns";
const QUICK_LOOK_COMMAND_ID: &str = "pods.quick_look";
const DELETE_COMMAND_ID: &str = "pods.delete";
const KILL_COMMAND_ID: &str = "pods.kill";
const CLOSE_QUICK_LOOK_COMMAND_ID: &str = "pods.close_quick_look";
const OPEN_QUICK_LOOK_DETAILS_COMMAND_ID: &str = "pods.quick_look_open_details";

/// Registers the panel's shortcuts.
///
/// None is in the menu bar: they act only in a Pods panel, and the menu bar
/// holds global commands only, so it never depends on focus
/// (`menu-organization`). The palette offers them while a Pods panel is on the
/// focus path, and the hint row shows their keys.
pub fn register_commands(registry: &mut CommandRegistry) {
    registry.register(Command {
        id: CLOSE_QUICK_LOOK_COMMAND_ID,
        title: "Pods: Close Quick Look",
        default_binding: CLOSE_QUICK_LOOK_KEY,
        context: Some(QUICK_LOOK_LIST_CONTEXT),
        action: Box::new(CloseQuickLook),
        menu: None,
    });
    registry.register(Command {
        id: OPEN_QUICK_LOOK_DETAILS_COMMAND_ID,
        title: "Pods: Open Quick Look's Pod Details",
        default_binding: OPEN_QUICK_LOOK_DETAILS_KEY,
        context: Some(QUICK_LOOK_LIST_CONTEXT),
        action: Box::new(OpenQuickLookDetails),
        menu: None,
    });
    registry.register(Command {
        id: "pods.shell",
        title: "Pods: Shell into Selected Pod",
        default_binding: SHELL_KEY,
        context: Some(SHELL_LIST_CONTEXT),
        action: Box::new(ShellPod),
        menu: None,
    });
    let mut register = |id, title, default_binding, action: Box<dyn Action>, menu| {
        registry.register(Command {
            id,
            title,
            default_binding,
            context: Some(LIST_KEY_CONTEXT),
            action,
            menu,
        });
    };
    register(
        FILTER_COMMAND_ID,
        "Pods: Focus Filter",
        FILTER_KEY,
        Box::new(FocusFilter),
        None,
    );
    register(
        "pods.edit",
        "Pods: Edit Selected Pod's YAML",
        EDIT_KEY,
        Box::new(EditPod),
        None,
    );
    register(
        QUICK_LOOK_COMMAND_ID,
        "Pods: Quick Look",
        QUICK_LOOK_KEY,
        Box::new(QuickLook),
        None,
    );
    register(
        "pods.port_forward",
        "Pods: Port-Forward Selected Pod",
        PORT_FORWARD_KEY,
        Box::new(PortForwardPod),
        None,
    );
    register(
        "pods.stop_port_forward",
        "Pods: Stop Port-Forward of Selected Pod",
        STOP_PORT_FORWARD_KEY,
        Box::new(StopPortForward),
        None,
    );
    register(
        DELETE_COMMAND_ID,
        "Pods: Delete Selected Pod",
        DELETE_KEY,
        Box::new(DeletePod),
        None,
    );
    register(
        KILL_COMMAND_ID,
        "Pods: Kill Selected Pod (No Grace Period)",
        KILL_KEY,
        Box::new(KillPod),
        None,
    );
    register(
        NAMESPACE_COMMAND_ID,
        "Pods: Filter to Selected Pod's Namespace",
        NAMESPACE_KEY,
        Box::new(WarpNamespace),
        None,
    );
    register(
        WARP_ALL_COMMAND_ID,
        "Pods: Warp All to Selected Pod's Namespace",
        WARP_ALL_KEY,
        Box::new(WarpAllToNamespace),
        None,
    );
    register(
        "pods.go_to_owner",
        "Pods: Go to Selected Pod's Owner…",
        GO_TO_OWNER_KEY,
        Box::new(GoToOwner),
        None,
    );
    register(
        "pods.open_in_background",
        "Pods: Open Selected Pod in Background",
        OPEN_IN_BACKGROUND_KEY,
        Box::new(OpenInBackground),
        None,
    );
    register(
        "pods.open_new_panel",
        "Pods: Open Selected Pod in New Panel",
        OPEN_IN_NEW_PANEL_KEY,
        Box::new(OpenInNewPanel),
        None,
    );
    register(
        DESCRIBE_COMMAND_ID,
        "Pods: Describe Selected Pod",
        DESCRIBE_KEY,
        Box::new(DescribePod),
        None,
    );
    register(
        LOGS_COMMAND_ID,
        "Pods: Show Selected Pod's Logs",
        LOGS_KEY,
        Box::new(ShowPodLogs),
        None,
    );
    register(
        "pods.logs_flipped",
        "Pods: Show Selected Pod's Logs (Other Panel Mode)",
        LOGS_FLIPPED_KEY,
        Box::new(ShowPodLogsFlipped),
        None,
    );
    register(
        YAML_COMMAND_ID,
        "Pods: Show Selected Pod's YAML",
        YAML_KEY,
        Box::new(ShowPodYaml),
        None,
    );
    // The keyboard twin of a double-click on a header divider (`ui::table_fit`).
    register(
        FIT_COMMAND_ID,
        "Pods: Fit Columns to Contents",
        crate::ui::table_fit::FIT_COLUMNS_KEY,
        Box::new(crate::ui::table_fit::FitAllColumns),
        None,
    );
    registry.register(crate::ui::namespace_picker::pick_namespaces_command(
        "pods.pick_namespaces",
        "Pods: Pick Namespaces",
        LIST_KEY_CONTEXT,
    ));
}

#[cfg(test)]
mod tests;
