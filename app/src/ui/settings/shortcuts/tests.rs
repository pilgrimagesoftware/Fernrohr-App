//! Tests for how a keystroke reads as a recording.

use super::super::recorder::{Recorded, recorded};
use gpui_kit::Keystroke;

fn key(keys: &str) -> Keystroke {
    crate::util::keystroke::parse(keys).expect("a valid keystroke")
}

#[test]
fn escape_alone_cancels_and_anything_else_is_recorded() {
    assert_eq!(recorded(&key("escape")), Recorded::Cancelled);
    // Compared as GPUI spells keys back: `cmd` reads `super` off macOS.
    assert_eq!(
        recorded(&key("cmd-escape")),
        Recorded::Keys(key("cmd-escape").unparse(crate::util::keystroke::HOST_OS)),
        "a modified Escape is a key like any other"
    );
    assert_eq!(
        recorded(&key("cmd-shift-k")),
        Recorded::Keys(key("cmd-shift-k").unparse(crate::util::keystroke::HOST_OS))
    );
    assert_eq!(recorded(&key("d")), Recorded::Keys("d".into()));
}

#[test]
fn the_conflict_prompts_literal_keys_parse() {
    for literal in [super::render::APPLY_KEY, super::render::CANCEL_KEY] {
        let _ = crate::ui::key_hint_row::literal_key(literal);
    }
}
