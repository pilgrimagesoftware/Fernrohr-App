//! The release detail panel's tab keys as registry commands, scoped to the
//! panel's key context (helm-releases D5).

use crate::command::{Command, CommandRegistry};
use gpui_kit::{Action, actions};

actions!(
    helm_release,
    [
        ShowOverview,
        ShowHistory,
        ShowValues,
        ShowManifest,
        ShowNotes,
        ShowResources,
        ToggleReveal,
        ViewValues,
        ViewManifest,
        CopyOverview,
        CopyValues,
        CopyManifest,
        OpenResource,
        FocusTabSearch
    ]
);

/// The panel's key context.
pub(crate) const PANEL_KEY_CONTEXT: &str = "HelmReleasePanel";
/// [`PANEL_KEY_CONTEXT`] outside a tab's search box, which needs these keys typed.
pub(crate) const KEY_CONTEXT: &str = "HelmReleasePanel && !Input";
/// On the panel's element only while the Overview tab shows a release, only
/// while the Values tab's text is revealed, and only while the Manifest tab's
/// is. Never two at once, so each tab's Copy can have the same key.
pub(super) const OVERVIEW_SHOWN_KEY_CONTEXT: &str = "HelmOverviewShown";
pub(super) const VALUES_REVEALED_KEY_CONTEXT: &str = "HelmValuesRevealed";
pub(super) const MANIFEST_REVEALED_KEY_CONTEXT: &str = "HelmManifestRevealed";

/// Every set of identifiers the panel's element can carry at once - with
/// something to copy, or with a tab's sortable table showing - for
/// `keymap::conflicts` (#331).
pub(crate) const KEY_CONTEXT_GROUPS: &[&[&str]] = &[
    &[PANEL_KEY_CONTEXT, OVERVIEW_SHOWN_KEY_CONTEXT],
    &[PANEL_KEY_CONTEXT, VALUES_REVEALED_KEY_CONTEXT],
    &[PANEL_KEY_CONTEXT, MANIFEST_REVEALED_KEY_CONTEXT],
    &[PANEL_KEY_CONTEXT, crate::ui::list_sort::KEY_CONTEXT],
];

/// The tabs' default keys.
pub(super) const OVERVIEW_KEY: &str = "1";
pub(super) const HISTORY_KEY: &str = "2";
pub(super) const VALUES_KEY: &str = "3";
pub(super) const MANIFEST_KEY: &str = "4";
pub(super) const NOTES_KEY: &str = "5";
/// Reveal or hide the Values or Manifest tab's text.
pub(super) const REVEAL_KEY: &str = "r";
/// Copy the Overview's fields, or the revealed Values or Manifest text, as Copy Resource Name's key
/// does in the other detail panels.
pub(super) const COPY_KEY: &str = crate::ui::copy::COPY_NAME_KEY;
/// From History: the selected revision's values, or its manifest.
pub(super) const VIEW_VALUES_KEY: &str = "v";
pub(super) const VIEW_MANIFEST_KEY: &str = "m";
pub(super) const RESOURCES_KEY: &str = "6";
/// Focuses the History or Resources tab's search box, whichever shows.
pub(super) const SEARCH_KEY: &str = "/";
/// Opens the Resources tab's selected object (section 6).
pub(super) const OPEN_RESOURCE_KEY: &str = "enter";

pub(crate) fn register_commands(registry: &mut CommandRegistry) {
    let mut register_in = |context, id, title, default_binding, action: Box<dyn Action>| {
        registry.register(Command {
            id,
            title,
            default_binding,
            context: Some(context),
            action,
            menu: None,
        });
    };
    register_in(
        OVERVIEW_SHOWN_KEY_CONTEXT,
        "helm_release.copy_overview",
        "Helm Release: Copy Overview",
        COPY_KEY,
        Box::new(CopyOverview),
    );
    // Explicit, and only while revealed (helm-releases D6).
    register_in(
        VALUES_REVEALED_KEY_CONTEXT,
        "helm_release.copy_values",
        "Helm Release: Copy Values",
        COPY_KEY,
        Box::new(CopyValues),
    );
    register_in(
        MANIFEST_REVEALED_KEY_CONTEXT,
        "helm_release.copy_manifest",
        "Helm Release: Copy Manifest",
        COPY_KEY,
        Box::new(CopyManifest),
    );
    let mut register = |id, title, default_binding, action| {
        register_in(KEY_CONTEXT, id, title, default_binding, action);
    };
    register(
        "helm_release.overview",
        "Helm Release: Overview",
        OVERVIEW_KEY,
        Box::new(ShowOverview),
    );
    register(
        "helm_release.history",
        "Helm Release: History",
        HISTORY_KEY,
        Box::new(ShowHistory),
    );
    register(
        "helm_release.values",
        "Helm Release: Values",
        VALUES_KEY,
        Box::new(ShowValues),
    );
    register(
        "helm_release.manifest",
        "Helm Release: Manifest",
        MANIFEST_KEY,
        Box::new(ShowManifest),
    );
    register(
        "helm_release.notes",
        "Helm Release: Notes",
        NOTES_KEY,
        Box::new(ShowNotes),
    );
    register(
        "helm_release.reveal",
        "Helm Release: Reveal or Hide",
        REVEAL_KEY,
        Box::new(ToggleReveal),
    );
    register(
        "helm_release.view_values",
        "Helm Release: View Revision's Values",
        VIEW_VALUES_KEY,
        Box::new(ViewValues),
    );
    register(
        "helm_release.view_manifest",
        "Helm Release: View Revision's Manifest",
        VIEW_MANIFEST_KEY,
        Box::new(ViewManifest),
    );
    register(
        "helm_release.resources",
        "Helm Release: Resources",
        RESOURCES_KEY,
        Box::new(ShowResources),
    );
    register(
        "helm_release.open_resource",
        "Helm Release: Open Selected Resource",
        OPEN_RESOURCE_KEY,
        Box::new(OpenResource),
    );
    register(
        "helm_release.search",
        "Helm Release: Search",
        SEARCH_KEY,
        Box::new(FocusTabSearch),
    );
    register(
        "helm_release.fit_columns",
        "Helm Release: Fit Columns to Contents",
        crate::ui::table_fit::FIT_COLUMNS_KEY,
        Box::new(crate::ui::table_fit::FitAllColumns),
    );
}
