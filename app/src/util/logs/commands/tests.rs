//! #495: search's three commands collide with nothing in the full live
//! registry (`crate::util::shell::register_commands`) - the same
//! full-registry check `keymap::tests::k9s_commands` makes.

use crate::command::CommandRegistry;
use crate::keymap::{KeymapConfig, conflicts};

#[test]
fn search_keys_collide_with_nothing() {
    let mut registry = CommandRegistry::new();
    crate::util::shell::register_commands(&mut registry);
    for (id, key) in [
        ("logs.find", super::FIND_KEY),
        ("logs.next_match", super::NEXT_MATCH_KEY),
        ("logs.previous_match", super::PREVIOUS_MATCH_KEY),
    ] {
        let command = registry
            .get(id)
            .unwrap_or_else(|| panic!("{id} is registered"));
        assert_eq!(command.default_binding, key);
        let found = conflicts(&registry, &KeymapConfig::default(), id, key);
        assert!(!found.any_clash(), "{id} ({key}) clashes: {found:?}");
    }
}
