//! Moving a highlighted row up or down a list with the arrow keys.

/// The row `delta` steps from `current` in a list of `len` rows, clamped to the
/// first and last row (no wrapping), or `None` for an empty list. A `current`
/// past the end counts from the last row's side of the clamp, so a stale
/// selection still lands on a real row.
///
/// Wrapping focus between panels is a different movement and lives in
/// `ui::panel::focus::step`.
pub(crate) fn step_index(len: usize, current: usize, delta: isize) -> Option<usize> {
    let last = isize::try_from(len.checked_sub(1)?).unwrap_or(isize::MAX);
    let current = isize::try_from(current).unwrap_or(isize::MAX);
    let next = current.saturating_add(delta).clamp(0, last);
    // `next` is in `0..=last`, so it fits a `usize`.
    Some(next.unsigned_abs())
}

#[cfg(test)]
mod tests {
    use super::step_index;

    #[test]
    fn an_empty_list_has_no_row_to_step_to() {
        assert_eq!(step_index(0, 0, 1), None);
        assert_eq!(step_index(0, 3, -1), None);
    }

    #[test]
    fn steps_move_within_the_list() {
        assert_eq!(step_index(5, 2, 1), Some(3));
        assert_eq!(step_index(5, 2, -1), Some(1));
        assert_eq!(step_index(5, 1, 3), Some(4));
        assert_eq!(step_index(5, 2, 0), Some(2));
    }

    #[test]
    fn the_ends_clamp_instead_of_wrapping() {
        assert_eq!(step_index(5, 4, 1), Some(4));
        assert_eq!(step_index(5, 0, -1), Some(0));
        assert_eq!(step_index(5, 3, 100), Some(4));
        assert_eq!(step_index(5, 3, -100), Some(0));
        assert_eq!(step_index(5, 3, isize::MIN), Some(0));
        assert_eq!(step_index(5, 3, isize::MAX), Some(4));
    }

    #[test]
    fn a_stale_current_past_the_end_lands_on_a_real_row() {
        assert_eq!(step_index(3, 9, 1), Some(2));
        assert_eq!(step_index(3, 9, -1), Some(2));
        assert_eq!(step_index(1, 0, 1), Some(0));
    }
}
