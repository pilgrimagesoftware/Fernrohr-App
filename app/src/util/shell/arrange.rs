//! `MainWindow`'s arrange commands (`panel-move-keybindings`): split the focused
//! group, move the focused panel into the group beside it, merge the focused
//! group into the one beside it, and close the focused group - each the dock's
//! own edit (`DockArea::move_panel`), so the result is what the same drag would
//! leave, and the saved layout needs nothing new.
//!
//! Which group is beside which is [`crate::ui::panel::arrange`]'s geometry.
//! These act on the centre region's groups, the ones a user splits; with focus
//! outside them, or no group that way, they do nothing.

use super::*;
use crate::ui::confirm_dialog::{self, Confirmation, Severity};
use crate::ui::confirm_text::ConfirmText;
use crate::ui::panel::arrange::{
    self, ClosePanelGroup, Direction, MergeGroupDown, MergeGroupLeft, MergeGroupRight,
    MergeGroupUp, MovePanelDown, MovePanelLeft, MovePanelRight, MovePanelUp, SplitGroupDown,
    SplitGroupLeft, SplitGroupRight, SplitGroupUp,
};
use crate::ui::panel::tabs;
use crate::util::count::counted;
use gpui_kit::component::dock::{InsertTarget, NodeId};

impl MainWindow {
    /// The arrange commands' listeners, for the window's root element.
    pub(super) fn with_arrange_actions(element: Div, cx: &mut Context<Self>) -> Div {
        use Direction::{Down, Left, Right, Up};
        let split = |direction| {
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.split_group(direction, window, cx)
            }
        };
        let moved = |direction| {
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.move_focused_panel(direction, window, cx)
            }
        };
        let merge = |direction| {
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.merge_group(direction, window, cx)
            }
        };
        let (sl, sr, su, sd) = (split(Left), split(Right), split(Up), split(Down));
        let (ml, mr, mu, md) = (moved(Left), moved(Right), moved(Up), moved(Down));
        let (gl, gr, gu, gd) = (merge(Left), merge(Right), merge(Up), merge(Down));
        element
            .on_action(cx.listener(move |t, _: &SplitGroupLeft, w, cx| sl(t, w, cx)))
            .on_action(cx.listener(move |t, _: &SplitGroupRight, w, cx| sr(t, w, cx)))
            .on_action(cx.listener(move |t, _: &SplitGroupUp, w, cx| su(t, w, cx)))
            .on_action(cx.listener(move |t, _: &SplitGroupDown, w, cx| sd(t, w, cx)))
            .on_action(cx.listener(move |t, _: &MovePanelLeft, w, cx| ml(t, w, cx)))
            .on_action(cx.listener(move |t, _: &MovePanelRight, w, cx| mr(t, w, cx)))
            .on_action(cx.listener(move |t, _: &MovePanelUp, w, cx| mu(t, w, cx)))
            .on_action(cx.listener(move |t, _: &MovePanelDown, w, cx| md(t, w, cx)))
            .on_action(cx.listener(move |t, _: &MergeGroupLeft, w, cx| gl(t, w, cx)))
            .on_action(cx.listener(move |t, _: &MergeGroupRight, w, cx| gr(t, w, cx)))
            .on_action(cx.listener(move |t, _: &MergeGroupUp, w, cx| gu(t, w, cx)))
            .on_action(cx.listener(move |t, _: &MergeGroupDown, w, cx| gd(t, w, cx)))
            .on_action(
                cx.listener(|this, _: &ClosePanelGroup, window, cx| this.close_group(window, cx)),
            )
    }

    /// The dock, and the centre-region group focus is in - none from outside one.
    fn focused_center_group(
        &self,
        window: &Window,
        cx: &App,
    ) -> Option<(Entity<DockArea>, NodeId)> {
        let WindowMode::Workspace { dock_area, .. } = &self.mode else {
            return None;
        };
        let area = dock_area.read(cx);
        // The tab menu's Close All Tabs acts on its tab's group (`panel-tab-menu`).
        let node = match self.tab_menu.take_target() {
            Some(target) => tabs::group_of(area, target)?,
            None => crate::ui::panel::focus::focused_group(area, window, cx)?,
        };
        area.layout(DockPlacement::Center)?.find_node(node)?;
        Some((dock_area.clone(), node))
    }

    /// The centre-region group beside `node` in `direction`.
    fn group_beside(area: &DockArea, node: NodeId, direction: Direction) -> Option<NodeId> {
        let tree = area.layout(DockPlacement::Center)?;
        arrange::adjacent(&arrange::group_rects(tree.root()), node, direction)
    }

    /// Splits the focused group: a new group in `direction` holding a second
    /// panel over the focused panel's target, focused.
    fn split_group(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        let Some((dock_area, node)) = self.focused_center_group(window, cx) else {
            return;
        };
        let Some(panel) = tabs::active_panel_of(dock_area.read(cx), node) else {
            return;
        };
        let WindowMode::Workspace {
            open_panels,
            contexts,
            ..
        } = &mut self.mode
        else {
            return;
        };
        let Some(key) = open_panels
            .iter()
            .find(|open| open.id == panel)
            .map(|open| open.key.clone())
        else {
            return;
        };
        // A copy, not a re-selection: built straight from the key, past
        // `open_target_in`'s one-panel-per-key lookup - and so another
        // instance, numbered as Open in New Panel numbers one
        // (`open-panel-new-instance` D1).
        let scope = PanelScope {
            connection_count: contexts.len(),
            ..PanelScope::new(key.target.clone(), key.context_name.clone())
        }
        .bound_to(key.namespaces.clone(), key.set);
        let scope = scope.as_instance(super::open::free_instance(open_panels, &scope));
        let (id, opened) = dock_area.update(cx, |area, cx| {
            let (id, opened) = nav::add_panel(area, &scope, None, window, cx);
            let beside = InsertTarget::Split {
                node,
                placement: direction.placement(),
                size: None,
            };
            area.move_panel(id, beside, window, cx);
            (id, opened)
        });
        open_panels.push(OpenPanel {
            key,
            id,
            panel: Some(opened.clone()),
            group: None,
            _focus_watch: Self::watch_panel_focus(&dock_area, id, window, cx),
        });
        self.watch_scope_changes(opened, window, cx);
        Self::focus_panel(&dock_area, id, window, cx);
        cx.notify();
    }

    /// Moves the focused panel into the group beside its own, in `direction`.
    fn move_focused_panel(
        &mut self,
        direction: Direction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((dock_area, node)) = self.focused_center_group(window, cx) else {
            return;
        };
        let area = dock_area.read(cx);
        let (Some(panel), Some(beside)) = (
            tabs::active_panel_of(area, node),
            Self::group_beside(area, node, direction),
        ) else {
            return;
        };
        dock_area.update(cx, |area, cx| {
            let into = InsertTarget::Tabs {
                node: beside,
                ix: None,
                activate: true,
            };
            area.move_panel(panel, into, window, cx);
        });
        Self::focus_panel(&dock_area, panel, window, cx);
        cx.notify();
    }

    /// Moves every panel of the focused group, in order, into the group beside
    /// it in `direction`; the emptied group goes. The focused panel keeps focus.
    fn merge_group(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        let Some((dock_area, node)) = self.focused_center_group(window, cx) else {
            return;
        };
        let area = dock_area.read(cx);
        let (Some(group), Some(beside)) = (
            tabs::tabs_of(area, node),
            Self::group_beside(area, node, direction),
        ) else {
            return;
        };
        let focused = group.panels.get(group.active_ix).copied();
        dock_area.update(cx, |area, cx| {
            for &panel in &group.panels {
                let into = InsertTarget::Tabs {
                    node: beside,
                    ix: None,
                    activate: Some(panel) == focused,
                };
                area.move_panel(panel, into, window, cx);
            }
        });
        if let Some(panel) = focused {
            Self::focus_panel(&dock_area, panel, window, cx);
        }
        cx.notify();
    }

    /// Closes every unpinned panel of the focused group - the tab menu's Close
    /// All Tabs too (`panel-tab-menu`: pinned tabs are spared) - asking first,
    /// once, when any would lose something by closing (a running shell, an
    /// unsaved edit).
    fn close_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((dock_area, node)) = self.focused_center_group(window, cx) else {
            return;
        };
        let Some(group) = tabs::tabs_of(dock_area.read(cx), node) else {
            return;
        };
        let panels: Vec<PanelId> = group
            .panels
            .iter()
            .copied()
            .filter(|&panel| !super::tab_menu::is_pinned(&dock_area, panel, cx))
            .collect();
        let lead = format!(
            "Closing this group closes {}.",
            counted(panels.len(), "panel", "panels")
        );
        close_confirming(
            dock_area,
            panels,
            ("Close Group?", "Close Group", "close-group"),
            lead,
            window,
            cx,
        );
    }

    fn focus_panel(
        dock_area: &Entity<DockArea>,
        panel: PanelId,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(view) = dock_area.read(cx).panel(panel) {
            window.focus(&view.focus_handle(cx), cx);
        }
    }
}

/// Closes `panels` - asking first, once, when any would lose something by
/// closing (a running shell, an unsaved edit), with `title`, `confirm` and
/// `id_prefix` naming the dialog and `lead` starting its body. Closes at once
/// when none would. Close Group's, and the tab menu's bulk closes'
/// (`panel-tab-menu`).
pub(super) fn close_confirming(
    dock_area: Entity<DockArea>,
    panels: Vec<PanelId>,
    names: (&str, &str, &'static str),
    lead: String,
    window: &mut Window,
    cx: &mut App,
) {
    let close = {
        let (dock_area, panels) = (dock_area.clone(), panels.clone());
        move |window: &mut Window, cx: &mut App| close_panels(&dock_area, &panels, window, cx)
    };
    confirm_then(&dock_area, &panels, names, lead, close, window, cx);
}

/// Runs `then` - asking first, once, when any of `panels` would lose
/// something by closing, with `title`, `confirm` and `id_prefix` naming the
/// dialog and `lead` starting its body; at once when none would.
pub(super) fn confirm_then(
    dock_area: &Entity<DockArea>,
    panels: &[PanelId],
    (title, confirm, id_prefix): (&str, &str, &'static str),
    lead: String,
    then: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    {
        let warnings: Vec<(ConfirmText, Severity)> = panels
            .iter()
            .filter_map(|&panel| close_warning(dock_area.read(cx), panel, cx))
            .collect();
        // Irreversible if any panel would lose something for good.
        let severity = if warnings
            .iter()
            .any(|(_, severity)| *severity == Severity::Irreversible)
        {
            Severity::Irreversible
        } else {
            Severity::Recoverable
        };
        if warnings.is_empty() {
            then(window, cx);
            return;
        }
        let body = warnings
            .into_iter()
            .fold(ConfirmText::from(lead.as_str()), |body, (warning, _)| {
                body.text(" ").append(warning)
            });
        let confirmation = Confirmation {
            title: title.into(),
            body,
            confirm: confirm.into(),
            id_prefix,
            severity,
        };
        confirm_dialog::open(confirmation, then, window, cx);
    }
}

/// Asks before closing one `panel` - `Cmd-W`, or its tab's close control -
/// when closing it would lose something, as Close Group asks for a group
/// (Fernrohr#129): a running shell recoverably, an unsaved edit
/// irreversibly. Whether it asked: if so, confirming closes the panel and the
/// caller does nothing more; if not, the caller closes it as it always has.
///
/// Confirming closes by panel, not by the dock's focus-following `ClosePanel`:
/// by then focus has been in the dialog.
pub(super) fn ask_before_closing(
    dock_area: &Entity<DockArea>,
    panel: PanelId,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let Some((warning, severity)) = close_warning(dock_area.read(cx), panel, cx) else {
        return false;
    };
    let confirmation = Confirmation {
        title: "Close Panel?".into(),
        body: warning,
        confirm: "Close Panel".into(),
        id_prefix: "close-panel",
        severity,
    };
    let dock_area = dock_area.clone();
    confirm_dialog::open(
        confirmation,
        move |window, cx| close_panels(&dock_area, &[panel], window, cx),
        window,
        cx,
    );
    true
}

/// What closing `panel` would cost, from the panels that can say.
pub(super) fn close_warning(
    area: &DockArea,
    panel: PanelId,
    cx: &App,
) -> Option<(ConfirmText, Severity)> {
    match nav::opened_panel_for(area, panel, cx)? {
        // An ended shell can be started again; a discarded edit is gone.
        OpenedPanel::Exec(panel) => panel
            .read(cx)
            .close_warning()
            .map(|warning| (warning, Severity::Recoverable)),
        OpenedPanel::ObjectDetail(panel) => panel
            .read(cx)
            .close_warning()
            .map(|warning| (warning, Severity::Irreversible)),
        OpenedPanel::Pods(_)
        | OpenedPanel::ObjectList(_)
        | OpenedPanel::Events(_)
        | OpenedPanel::HelmReleases(_)
        | OpenedPanel::HelmRelease(_)
        | OpenedPanel::Placeholder(_)
        | OpenedPanel::Logs(_)
        | OpenedPanel::PodDetail(_) => None,
    }
}

/// Closes each of `panels` through the dock's own close, as its tab's close
/// button does.
pub(super) fn close_panels(
    dock_area: &Entity<DockArea>,
    panels: &[PanelId],
    window: &mut Window,
    cx: &mut App,
) {
    for &panel in panels {
        let Some(opened) = nav::opened_panel_for(dock_area.read(cx), panel, cx) else {
            continue;
        };
        dock_area.update(cx, |area, cx| match opened {
            OpenedPanel::Pods(panel) => area.remove_panel(panel, window, cx),
            OpenedPanel::ObjectList(panel) => area.remove_panel(panel, window, cx),
            OpenedPanel::Events(panel) => area.remove_panel(panel, window, cx),
            OpenedPanel::HelmReleases(panel) => area.remove_panel(panel, window, cx),
            OpenedPanel::HelmRelease(panel) => area.remove_panel(panel, window, cx),
            OpenedPanel::Placeholder(panel) => area.remove_panel(panel, window, cx),
            OpenedPanel::Logs(panel) => area.remove_panel(panel, window, cx),
            OpenedPanel::PodDetail(panel) => area.remove_panel(panel, window, cx),
            OpenedPanel::ObjectDetail(panel) => area.remove_panel(panel, window, cx),
            OpenedPanel::Exec(panel) => area.remove_panel(panel, window, cx),
        });
    }
}

#[cfg(test)]
mod close_agent_tests;
#[cfg(test)]
mod close_panel_tests;
#[cfg(test)]
mod close_window_tests;
#[cfg(test)]
mod tests;
