//! The Pods panel's hint row: each shortcut's live key (from the keymap, else
//! its default) and what it does. Shell shows while the selected pod has a
//! running container, the condition that binds `s`; Port forward shows while
//! a pod is selected, since it either forwards or says why it can't; Stop
//! forward while the selected pod has one (`port-forward-indicators` 4.1).

use super::*;
use crate::ui::key_hint_row::{KeyHint, KeyHintRow};
use gpui_kit::prelude::FluentBuilder as _;

/// The debug selector of the hint labelled `label`.
pub(super) fn hint_selector(label: &str) -> String {
    format!("pods-hint {label}")
}

/// One hint: `action`'s live key in the panel, then `label`.
fn hint(action: &dyn Action, label: &'static str, window: &Window) -> KeyHint {
    hint_in(PANEL_KEY_CONTEXT, action, label, window)
}

/// As [`hint`], for a command bound in `context`.
fn hint_in(context: &str, action: &dyn Action, label: &'static str, window: &Window) -> KeyHint {
    let selector = hint_selector(label);
    KeyHint::styled(
        crate::ui::key_hint_row::live_key(action, Some(context), window),
        label,
        |body| body.debug_selector(move || selector),
    )
}

/// The row's id, which keeps whether it is collapsed.
pub(super) const HINTS_ID: &str = "pods-hints";

impl PodsPanel {
    /// The row, for a selection that `shellable` says can take a shell.
    /// Filter and Describe stay when a narrow panel collapses it
    /// (`key-hint-rows` D2).
    pub(super) fn render_hints(
        &self,
        shellable: bool,
        owned: bool,
        window: &mut Window,
        cx: &App,
    ) -> KeyHintRow {
        let selected = self.table_selection(cx).is_some();
        let stoppable = !self.selected_forwards(cx).is_empty();
        KeyHintRow::new(HINTS_ID)
            .hint_gap(crate::ui::space::spacing(cx).control_gap)
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .hint(hint(&FocusFilter, "Filter", window).essential())
            .hint(hint(&QuickLook, "Quick look", window))
            .hint(hint(&WarpNamespace, "Namespace", window))
            .hint(hint(&WarpAllToNamespace, "All panels", window))
            .hint(hint(
                &crate::ui::namespace_picker::PickNamespaces,
                "Pick namespaces",
                window,
            ))
            .hint(hint(&DescribePod, "Describe", window).essential())
            .hint(hint(&OpenInBackground, "Background", window))
            .hint(hint(&OpenInNewPanel, "New panel", window))
            .hint(hint(&ShowPodLogs, "Logs", window))
            .hint(hint(
                &ShowPodLogsFlipped,
                crate::ui::logs_panels::flipped_label(cx),
                window,
            ))
            .hint(hint(&ShowPodYaml, "YAML", window))
            .when(self.node.is_none(), |row| {
                row.hint(crate::ui::list_columns::choose_hint(window))
            })
            .hint(crate::ui::bulk::commands::check_hint(window))
            .hint(crate::ui::bulk::commands::check_all_hint(window))
            .when(shellable, |row| {
                row.hint(hint_in(
                    super::SHELL_KEY_CONTEXT,
                    &ShellPod,
                    "Shell",
                    window,
                ))
            })
            .when(selected, |row| {
                row.hint(hint(&PortForwardPod, "Port forward", window))
            })
            // Pods with owners can go to them (#535).
            .when(owned, |row| row.hint(hint(&GoToOwner, "Owner", window)))
            .when(stoppable, |row| {
                row.hint(hint(&StopPortForward, "Stop forward", window))
            })
    }
}

#[cfg(test)]
mod tests;
