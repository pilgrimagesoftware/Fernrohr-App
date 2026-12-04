//! M1 (smell audit): `keymap::load` leaves an unreadable `keymap.toml` alone
//! and keeps an unparsable one as `keymap.toml.bak`.

use super::super::{KeymapConfig, load};
use super::registry;

/// M1 (smell audit): a keymap with a typo used to load as "no overrides" with
/// no trace, and the keybindings editor's next save wrote over every
/// override. Its text now survives in `keymap.toml.bak`, as `config::load`
/// keeps any other config's.
#[test]
fn a_keymap_that_fails_to_parse_is_kept_as_a_backup() {
    let path = crate::util::test_paths::temp_path("keymap-typo");
    let text = "[bindings]\n\"pods.logs\" = \"l\"\n\"oops = \n";
    std::fs::write(&path, text).unwrap();

    let loaded = load(&path, &registry());

    assert_eq!(loaded, KeymapConfig::default(), "defaults stand in");
    let backup = crate::config::backup_path(&path);
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), text);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "untouched");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&backup);
}

/// M1: a keymap path that exists but can't be read is neither replaced with
/// defaults by the load nor by a later save.
#[test]
fn an_unreadable_keymap_is_not_overwritten() {
    let path = crate::util::test_paths::temp_path("keymap-unreadable");
    std::fs::create_dir_all(&path).unwrap();

    let loaded = load(&path, &registry());

    assert_eq!(loaded, KeymapConfig::default());
    assert!(path.is_dir(), "left as it was");
    assert!(
        crate::config::save(&path, &loaded).is_err(),
        "and not saved over"
    );
    let _ = std::fs::remove_dir_all(&path);
}
