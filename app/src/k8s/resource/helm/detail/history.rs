//! The release detail panel's History tab (#568): every revision, newest
//! first, in a [`tab_table`](super::tab_table). [`columns`] is what its columns
//! show and how they compare.

mod columns;

pub(super) use columns::HistoryColumn;

use super::panel::{HelmReleasePanel, ReleaseTab};
use super::tab_table::{PanelTable, TabTable};
use columns::RevisionRow;
use gpui_kit::*;

impl PanelTable for HistoryColumn {
    const TAB: ReleaseTab = ReleaseTab::History;
    const SEARCH_PLACEHOLDER: &'static str = "Search revision, status, chart, description...";
    const NOUN: (&'static str, &'static str) = ("revision", "revisions");

    fn table(panel: &HelmReleasePanel) -> &TabTable<Self> {
        &panel.history_tab
    }

    fn table_mut(panel: &mut HelmReleasePanel) -> &mut TabTable<Self> {
        &mut panel.history_tab
    }

    fn rows(panel: &HelmReleasePanel, cx: &App) -> Vec<RevisionRow> {
        panel
            .history(cx)
            .iter()
            .map(|revision| RevisionRow::new(revision, panel.fetched(revision.version)))
            .collect()
    }

    fn selected(panel: &HelmReleasePanel, cx: &App) -> Option<u32> {
        panel.selected_revision(cx)
    }

    fn select(panel: &mut HelmReleasePanel, version: u32, cx: &mut Context<HelmReleasePanel>) {
        panel.select(version, cx);
    }
}

impl HelmReleasePanel {
    /// The selected revision, unless History's filter hides it: what Rollback,
    /// `v` and `m` may act on.
    pub(super) fn shown_selection(&self, cx: &App) -> Option<u32> {
        self.shown_row::<HistoryColumn>(cx)
    }

    /// The revisions the table shows, in order. Test-only.
    #[cfg(test)]
    pub(in crate::k8s::resource::helm) fn displayed_revisions(&self, cx: &App) -> Vec<u32> {
        self.history_tab.displayed(cx)
    }

    /// The revision the table highlights. Test-only.
    #[cfg(test)]
    pub(in crate::k8s::resource::helm) fn highlighted_revision(&self, cx: &App) -> Option<u32> {
        self.history_tab.highlighted(cx)
    }

    /// Makes every column `width` wide. Test-only.
    #[cfg(test)]
    pub(super) fn set_history_widths(&mut self, width: Pixels, cx: &mut Context<Self>) {
        self.history_tab.set_widths(width, cx);
        cx.notify();
    }
}
