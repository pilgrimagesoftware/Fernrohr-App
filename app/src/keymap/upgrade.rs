//! Bringing a `keymap.toml` from v0.25.0 or earlier up to date, once (#580).
//!
//! Those releases' first run wrote an entry for every command, `""` included
//! for a command with no default key. `""` is also how a removed key is
//! stored, so a default added to such a command later never reached the file.
//!
//! The file's `format` tells the two apart. Without one, it was last written
//! by v0.25.0 or earlier, and a `""` for a command in [`SHIPPED_WITHOUT_KEY`]
//! is that release's "no default": [`upgrade`] drops it. A `""` for any other
//! command was the user's, and stays. With a `format`, no empty default was
//! ever written, so every `""` is the user's.

use super::KeymapConfig;

/// The `format` a file is given once every `""` in it means a removed key.
pub(super) const FORMAT: u32 = 2;

/// A file with no `format`: written by v0.25.0 or earlier, or by hand.
pub(super) const LEGACY_FORMAT: u32 = 1;

/// Every command that some release up to v0.25.0 registered without a default
/// key, so whose `""` may be that release's rather than the user's.
///
/// History, not a list to keep up: a later release never writes an empty
/// default, so a command added or given a key since doesn't belong here.
const SHIPPED_WITHOUT_KEY: &[&str] = &[
    "app.about",
    "app.show_all",
    "bulk.annotate",
    "bulk.clear_checked",
    "bulk.copy_names",
    "bulk.copy_yaml",
    "bulk.cordon",
    "bulk.delete",
    "bulk.drain",
    "bulk.label",
    "bulk.restart_rollout",
    "bulk.rollback_rollout",
    "bulk.scale",
    "bulk.uncordon",
    "bulk.view_logs",
    "context.add",
    "context.disconnect",
    "context.disconnect_all",
    "context.disconnect_others",
    "context.reconnect_failed",
    "exec_library.open",
    "exec_library.run_from",
    "exec_library.save_from",
    "helm.show_uninstalled",
    "helm_release.copy_manifest",
    "helm_release.copy_values",
    "help.documentation",
    "logs.follow_labels",
    "mcp.copy_setup_command",
    "namespace_sets.remove_set",
    "nav.show_events",
    "nav.show_helm_releases",
    "nav.show_logs_flipped",
    "notifications.toggle",
    "panel.toggle_zoom",
    "pod_detail.events_window_15m",
    "pod_detail.events_window_1h",
    "pod_detail.events_window_24h",
    "pod_detail.events_window_6h",
    "pod_detail.events_window_all",
    "resource.save_side",
    "settings.decrease_shortcut_timeout",
    "settings.increase_shortcut_timeout",
    "settings.logs_per_pod",
    "settings.logs_reuse_panel",
    "settings.mcp_keep_in_background",
    "settings.mcp_stop_with_last_window",
    "settings.open_agent_access",
    "settings.reset_shortcut_timeout",
    "settings.show_agent_access",
    "settings.show_appearance",
    "settings.show_layouts",
    "settings.show_notifications",
    "settings.show_panels",
    "settings.show_shortcuts",
    "settings.show_tools",
    "tab.close",
    "tab.close_others",
    "tab.close_right",
    "tab.move_to_new_window",
    "tab.pin",
    "tab.unpin",
    "table.fit_columns",
    "theme.dark",
    "theme.light",
    "theme.system",
    "window.zoom",
];

/// As [`SHIPPED_WITHOUT_KEY`], for the keys only macOS has.
#[cfg(not(target_os = "macos"))]
const SHIPPED_WITHOUT_KEY_HERE: &[&str] = &["app.hide", "app.hide_others", "window.minimize"];
#[cfg(target_os = "macos")]
const SHIPPED_WITHOUT_KEY_HERE: &[&str] = &[];

fn shipped_without_key(id: &str) -> bool {
    SHIPPED_WITHOUT_KEY.contains(&id) || SHIPPED_WITHOUT_KEY_HERE.contains(&id)
}

/// Upgrades `config`, read from `text`, and returns the file's new text:
/// `text` with the empty defaults gone and `format` added, and every other
/// entry, comment and blank line as the user left it. `None` when the file is
/// already in this format or a later one.
pub(super) fn upgrade(config: &mut KeymapConfig, text: &str) -> Option<String> {
    if config.format >= FORMAT {
        return None;
    }
    let empty_defaults: Vec<String> = config
        .bindings
        .iter()
        .filter(|(id, keys)| keys.trim().is_empty() && shipped_without_key(id))
        .map(|(id, _)| id.clone())
        .collect();
    config.format = FORMAT;
    for id in &empty_defaults {
        config.bindings.remove(id);
    }

    let mut document = match text.parse::<toml_edit::DocumentMut>() {
        Ok(document) => document,
        Err(error) => {
            // `config` was read from this text, so this isn't expected. The
            // upgrade still holds for this run, and the next one tries again.
            log::warn!("couldn't edit keymap.toml, so it stays in the old format: {error}");
            return None;
        }
    };
    if let Some(bindings) = document
        .get_mut("bindings")
        .and_then(|bindings| bindings.as_table_like_mut())
    {
        for id in &empty_defaults {
            bindings.remove(id);
        }
    }
    document["format"] = toml_edit::value(i64::from(FORMAT));
    Some(document.to_string())
}

#[cfg(test)]
mod tests;
