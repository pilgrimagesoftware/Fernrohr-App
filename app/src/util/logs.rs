//! The Logs dock panel: streaming a pod container's logs and displaying
//! them. Split by concern: [`view`] is the GPUI-free view-model
//! ([`view::LogsView`], its events and follow state), [`stream`] drives a
//! `kube` log stream onto that view-model, [`panel`] is the dock panel's
//! state and lifecycle, [`render`] draws it, and [`title`] is its dock
//! identity (saved-layout dump, title/tab/toolbar/zoom). [`labels`] is the
//! panel following every pod a label selector picks (#150). [`search`] finds
//! text in the lines and [`search_bar`] is its row (#495).

mod ansi;
mod commands;
mod controls;
mod labels;
mod line;
mod line_style;
mod panel;
mod render;
mod search;
mod search_bar;
mod stream;
mod title;
mod view;

use crate::k8s::resource::pods::{PodSelection, SelectedPod};
use crate::ui::nav::NavTarget;
use crate::ui::panel_title::{self, PanelScope, ScopeEvent};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{
    BasePanel, Panel, PanelControl, PanelEvent, PanelInfo, PanelState, panel_handle, register_panel,
};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;

use line::*;
use stream::*;
use view::*;

use commands::PREVIOUS_KEY;
pub use commands::{
    FocusLabelSelector, NextLabelContainer, OpenWorkloadLogs, PANEL_KEY_CONTEXT, PickLogsContext,
    ResetLabelLogs, ShowLabelLogs, SwitchLabelLogsContext, ToggleFollow, TogglePreviousLogs,
    register_commands,
};
pub(crate) use labels::KEY_CONTEXT_GROUP;
#[cfg(test)]
pub(crate) use labels::TypedId;
pub(crate) use labels::labels_from_state;
pub use labels::{LabelLogs, WorkloadRef};
#[cfg(test)]
pub(in crate::util) use labels::{
    RESET_BUTTON, RESET_TOOLTIP, SELECTOR_HELP, SELECTOR_INPUT, WORKLOAD_SELECTOR,
};
pub(crate) use panel::pinned_from_state;
pub use panel::{LogsPanel, register_restore};
