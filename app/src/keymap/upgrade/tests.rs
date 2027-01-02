//! #580: a default key a later release adds reaches a `keymap.toml` that an
//! earlier one wrote, once, and a key the user removed stays removed.

use super::super::{Edit, KeymapConfig, LiveKeymap, apply, load, resolve};
use crate::command::CommandRegistry;
use gpui_kit::TestAppContext;
use std::path::Path;

/// The commands a v0.24.0 file holds `""` for that have a default key now.
const GAINED: [(&str, &str); 3] = [
    ("helm_release.copy_values", "c"),
    ("helm_release.copy_manifest", "c"),
    ("helm.show_uninstalled", "u"),
];

fn temp_path() -> std::path::PathBuf {
    crate::util::test_paths::temp_path("keymap-upgrade")
}

fn registry() -> CommandRegistry {
    let mut registry = CommandRegistry::new();
    crate::util::shell::register_commands(&mut registry);
    registry
}

fn key(id: &str, keymap: &KeymapConfig) -> String {
    let registry = registry();
    let command = registry.get(id).expect("registered");
    resolve(command.id, command.default_binding, keymap)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).expect("the keymap")
}

/// A file as v0.24.0's first run wrote it, then edited by hand: every command
/// has an entry, `""` for the ones that had no default.
const V0_24: &str = r#"# My keys
[bindings]
"helm.show_uninstalled" = ""
"helm_release.copy_manifest" = ""
"helm_release.copy_values" = ""
"helm.focus_search" = "ctrl-f"   # as in my editor

"window.zoom" = ""
"pods.logs" = ""
"someone.elses" = ""
"#;

#[test]
fn an_old_files_empty_defaults_give_way_to_the_new_keys() {
    let path = temp_path();
    std::fs::write(&path, V0_24).unwrap();

    let keymap = load(&path, &registry());

    for (id, expected) in GAINED {
        assert_eq!(key(id, &keymap), expected, "{id}");
    }
    assert_eq!(key("helm.focus_search", &keymap), "ctrl-f", "an override");
    assert_eq!(
        key("pods.logs", &keymap),
        "",
        "it always had a default, so the user removed it"
    );
    assert_eq!(
        read(&path),
        r#"format = 2
# My keys
[bindings]
"helm.focus_search" = "ctrl-f"   # as in my editor

"pods.logs" = ""
"someone.elses" = ""
"#,
        "only the empty defaults are gone"
    );
    let _ = std::fs::remove_file(&path);
}

/// The one-time part: after the upgrade, `""` is the user's.
#[gpui_kit::test]
fn a_key_removed_after_the_upgrade_stays_removed(cx: &mut TestAppContext) {
    let path = temp_path();
    std::fs::write(&path, V0_24).unwrap();
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        let registry = registry();
        let config = load(&path, &registry);
        cx.set_global(LiveKeymap::new(path.clone(), config));
        cx.set_global(registry);
        for (id, _) in GAINED {
            apply(cx, id, Edit::Remove).expect("saved");
        }
    });

    let saved = read(&path);
    for restart in 1..=2 {
        let keymap = load(&path, &registry());
        for (id, _) in GAINED {
            assert_eq!(key(id, &keymap), "", "{id} after restart {restart}");
        }
        assert_eq!(key("helm.focus_search", &keymap), "ctrl-f");
        assert_eq!(read(&path), saved, "not written again");
    }
    let _ = std::fs::remove_file(&path);
}

/// As above for a removal made by hand, in the upgraded file.
#[test]
fn a_hand_written_removal_stays_after_the_upgrade() {
    let path = temp_path();
    std::fs::write(&path, V0_24).unwrap();
    load(&path, &registry());
    let edited = format!("{}\"helm.show_uninstalled\" = \"\"\n", read(&path));
    std::fs::write(&path, &edited).unwrap();

    for _ in 0..2 {
        let keymap = load(&path, &registry());
        assert_eq!(key("helm.show_uninstalled", &keymap), "");
        assert_eq!(read(&path), edited);
    }
    let _ = std::fs::remove_file(&path);
}

/// A new file stores no empty default, so there is nothing to upgrade later.
#[test]
fn a_new_file_has_no_empty_entries() {
    let path = temp_path();
    let registry = registry();

    let first = load(&path, &registry);

    assert!(first.bindings.values().all(|keys| !keys.is_empty()));
    assert!(registry.iter().any(|c| c.default_binding.is_empty()));
    let written = read(&path);
    assert_eq!(load(&path, &registry), first);
    assert_eq!(read(&path), written, "left alone by the next start");
    let _ = std::fs::remove_file(&path);
}

/// Nothing the user wrote goes with a dropped entry (#604 review), wherever it
/// sits. Each case is the text under `[bindings]`, before and after.
#[test]
fn text_around_a_dropped_entry_stays() {
    for (place, before, after) in [
        (
            "above the first",
            "# mine\n\n  # and this\n\"app.about\" = \"\"\n\"pods.logs\" = \"l\"\n",
            "# mine\n\n  # and this\n\"pods.logs\" = \"l\"\n",
        ),
        (
            "above a middle one",
            "\"pods.logs\" = \"l\"\n# mine\n\"tab.pin\" = \"\"\n# next\n\"nav.back\" = \"b\"\n",
            "\"pods.logs\" = \"l\"\n# mine\n# next\n\"nav.back\" = \"b\"\n",
        ),
        (
            "above the last, with no newline at the end",
            "\"pods.logs\" = \"l\"\n# mine\n\"window.zoom\" = \"\"",
            "\"pods.logs\" = \"l\"\n# mine\n",
        ),
        (
            "above the last, with a table after it",
            "# mine\n\"window.zoom\" = \"\"\n\n# theirs\n[other]\nkey = 1\n",
            "# mine\n\n# theirs\n[other]\nkey = 1\n",
        ),
        (
            "beside it",
            "\"tab.pin\" = \"\"   # mine\n\"pods.logs\" = \"l\"\n\"window.zoom\" = ''# and \"this\"",
            "# mine\n\"pods.logs\" = \"l\"\n# and \"this\"",
        ),
        (
            "every entry dropped",
            "# a\n\"app.about\" = \"\" # b\n# c\n\"tab.pin\" = \"\"\n# d\n",
            "# a\n# b\n# c\n# d\n",
        ),
        (
            "Windows line endings",
            "# mine\r\n\"tab.pin\" = \"\"\r\n\"pods.logs\" = \"l\" # l\r\n",
            "# mine\r\n\"pods.logs\" = \"l\" # l\r\n",
        ),
    ] {
        let newline = if before.contains('\r') { "\r\n" } else { "\n" };
        for bom in ["", "\u{feff}"] {
            let path = temp_path();
            std::fs::write(&path, format!("{bom}[bindings]{newline}{before}")).unwrap();
            let keymap = load(&path, &registry());
            assert_eq!(
                read(&path),
                format!("{bom}format = 2{newline}[bindings]{newline}{after}"),
                "{place}"
            );
            assert_eq!(load(&path, &registry()), keymap, "{place}: reads the same");
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// A file with no table to edit, and one that spells it inline.
#[test]
fn other_layouts_of_the_file_upgrade_too() {
    for (text, upgraded) in [
        ("", "format = 2\n"),
        (
            "bindings = { \"helm.show_uninstalled\" = \"\", \"pods.logs\" = \"l\" }\n",
            "format = 2\nbindings = { \"pods.logs\" = \"l\" }\n",
        ),
        (
            "bindings = { \"pods.logs\" = \"l\", \"helm.show_uninstalled\" = \"\", \"window.zoom\" = \"\" } # mine\n",
            "format = 2\nbindings = { \"pods.logs\" = \"l\" } # mine\n",
        ),
        (
            "bindings.\"helm.show_uninstalled\" = \"\" # was v\nbindings.\"pods.logs\" = \"l\"\n",
            "format = 2\n# was v\nbindings.\"pods.logs\" = \"l\"\n",
        ),
        // The entry cut from the first line doesn't take the BOM with it.
        (
            "\u{feff}bindings.\"helm.show_uninstalled\" = \"\"",
            "\u{feff}format = 2\n",
        ),
        (
            "format = 1 # old\n[bindings]\n",
            "format = 2 # old\n[bindings]\n",
        ),
    ] {
        let path = temp_path();
        std::fs::write(&path, text).unwrap();
        let keymap = load(&path, &registry());
        assert_eq!(key("helm.show_uninstalled", &keymap), "u", "{text:?}");
        assert_eq!(read(&path), upgraded);
        assert_eq!(load(&path, &registry()), keymap, "and reads back the same");
        let _ = std::fs::remove_file(&path);
    }
}

/// A file that can't be written (a dotfiles link into a read-only store) still
/// gets the new keys for this run.
#[cfg(unix)]
#[test]
fn a_file_that_cant_be_written_still_gives_the_new_keys() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = temp_path();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("keymap.toml");
    std::fs::write(&path, V0_24).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();

    let keymap = load(&path, &registry());

    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(key("helm.show_uninstalled", &keymap), "u");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A position that doesn't fit the text stops the edit, not the app.
#[test]
fn a_position_outside_the_text_is_refused() {
    for entry in [1..2, 2..9, 9..9] {
        assert_eq!(super::entry_line("é", entry.clone()), None);
        assert_eq!(super::inline_entry("é", entry.clone()), None);
        let mut text = "é".to_string();
        assert_eq!(super::replace(&mut text, entry, ""), None);
        assert_eq!(text, "é");
    }
}
