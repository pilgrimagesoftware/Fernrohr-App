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
use serde::Deserialize;
use std::collections::BTreeMap;
use std::ops::Range;
use toml::Spanned;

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
/// `text` without the empty defaults and with `format` added. Everything else
/// stays byte for byte, a comment beside or above a dropped entry included.
/// `None` when the file is already in this format or a later one.
pub(super) fn upgrade(config: &mut KeymapConfig, text: &str) -> Option<String> {
    if config.format >= FORMAT {
        return None;
    }
    config.format = FORMAT;
    config
        .bindings
        .retain(|id, keys| !is_empty_default(id, keys));

    let upgraded = edit(text).unwrap_or_default();
    // The edit works on the file's text, so check what it reads back as. The
    // upgrade still holds for this run if it's wrong, and the next one tries
    // again.
    if toml::from_str::<KeymapConfig>(&upgraded).as_ref() != Ok(config) {
        log::warn!(
            "couldn't edit keymap.toml, so it stays in the old format until a key is saved in Settings"
        );
        return None;
    }
    Some(upgraded)
}

fn is_empty_default(id: &str, keys: &str) -> bool {
    keys.trim().is_empty() && shipped_without_key(id)
}

/// Where the parts of a `keymap.toml` that [`edit`] changes are in its text.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Spans {
    format: Option<Spanned<u32>>,
    bindings: Option<Spanned<BTreeMap<Spanned<String>, Spanned<String>>>>,
}

/// `text` with the empty defaults cut out and `format` set. `None` if a
/// position doesn't fit the text: this runs at startup, so it must not panic.
fn edit(text: &str) -> Option<String> {
    let Spans { format, bindings } = toml::from_str(text).ok()?;
    let mut edited = text.to_string();
    // A `format` that's there is replaced at its own width, so that the
    // positions below hold. A missing one goes in last, at the top.
    if let Some(format) = &format {
        let old = format.span();
        let width = old.len();
        replace(&mut edited, old, &format!("{FORMAT:<width$}"))?;
    }
    if let Some(bindings) = bindings {
        let cut = if text.get(bindings.span())?.starts_with('{') {
            inline_entry
        } else {
            entry_line
        };
        let mut entries: Vec<Range<usize>> = bindings
            .get_ref()
            .iter()
            .filter(|(id, keys)| is_empty_default(id.get_ref(), keys.get_ref()))
            .map(|(id, keys)| id.span().start..keys.span().end)
            .collect();
        // From the last one back, so that the positions still to come hold.
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.start));
        for entry in entries {
            let range = cut(&edited, entry)?;
            replace(&mut edited, range, "")?;
        }
    }
    if format.is_none() {
        // The top is the one place a root key is always allowed.
        let top = top(text);
        let newline = match text.find('\n') {
            Some(end) if text[..end].ends_with('\r') => "\r\n",
            _ => "\n",
        };
        let line = format!("format = {FORMAT}{newline}");
        replace(&mut edited, top..top, &line)?;
    }
    Some(edited)
}

/// `String::replace_range`, but `None` where that panics.
fn replace(text: &mut String, range: Range<usize>, with: &str) -> Option<()> {
    text.get(range.clone())?;
    text.replace_range(range, with);
    Some(())
}

/// Where the first line starts: after the BOM, if there is one.
fn top(text: &str) -> usize {
    text.len() - text.trim_start_matches('\u{feff}').len()
}

/// What to cut for an `entry` on a line of its own: the line, or only up to
/// the comment that follows the entry.
fn entry_line(text: &str, entry: Range<usize>) -> Option<Range<usize>> {
    // Not `entry.start`: a dotted `bindings."id"` starts before its id. On the
    // first line, a BOM stays: `format` goes in after it.
    let before = text.get(..entry.start)?;
    let start = before.rfind('\n').map_or(top(text), |at| at + 1);
    let rest = text.get(entry.end..)?;
    let line = rest.split_inclusive('\n').next().unwrap_or_default();
    let comment = line.len() - line.trim_start().len();
    Some(start..entry.end + comment)
}

/// What to cut for an `entry` of an inline table: it and one of the commas
/// around it.
fn inline_entry(text: &str, entry: Range<usize>) -> Option<Range<usize>> {
    let blank = |c| c == ' ' || c == '\t';
    let rest = text.get(entry.end..)?;
    let after = rest.trim_start_matches(blank);
    if let Some(next) = after.strip_prefix(',') {
        return Some(entry.start..text.len() - next.trim_start_matches(blank).len());
    }
    // The last entry: the comma before it goes, if it's on the same line. On
    // an earlier one it may be a comment's, and a trailing comma is allowed.
    let before = text.get(..entry.start)?.trim_end_matches(blank);
    let start = before.strip_suffix(',').map_or(entry.start, str::len);
    Some(start..entry.end)
}

#[cfg(test)]
mod tests;
