//! Text another process chose - an MCP client's reported name, a process's
//! own name - made safe to show as a label (security pass 2, S8 and S9).
//! Owns the cleaning only; where a label is shown is its caller's.

/// `text`, cut to `max_chars`, with every character that isn't shown as
/// itself removed: controls, so it can't break a log line, and format (bidi
/// overrides, zero-width joiners), line and paragraph separator and
/// private-use characters, so one name can't render as another. Trimmed.
pub(crate) fn clean(text: &str, max_chars: usize) -> String {
    text.chars()
        .filter(|&c| shown_as_itself(c))
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Whether `c` draws as a visible glyph or a plain space.
fn shown_as_itself(c: char) -> bool {
    use unicode_general_category::{GeneralCategory, get_general_category};
    !matches!(
        get_general_category(c),
        GeneralCategory::Control
            | GeneralCategory::Format
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator
            | GeneralCategory::PrivateUse
            | GeneralCategory::Surrogate
            | GeneralCategory::Unassigned
    )
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn hidden_and_reordering_characters_go_and_the_rest_stays() {
        assert_eq!(clean("\u{202e}tnatsissa", 64), "tnatsissa");
        assert_eq!(clean("cl\u{200d}aude\u{200b}\u{e000}", 64), "claude");
        assert_eq!(clean("  Клод ✓ ", 64), "Клод ✓");
        assert_eq!(clean("abcdef", 3), "abc");
    }
}
