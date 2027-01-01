//! Counts beside their noun: "1 release", "3 releases". Every label that puts
//! a number before a noun takes its words from here, so none reads
//! "1 releases" (#571). A Kubernetes kind's own plural is
//! `bulk::summary::plural_count`'s.

use std::fmt::Display;

/// `one` for a count of 1, else `many`. Both forms are given, so a noun whose
/// plural isn't just an added "s" works too. For "1 of 12 releases", pass the
/// total.
pub(crate) fn noun<'a>(count: impl TryInto<u64>, one: &'a str, many: &'a str) -> &'a str {
    if count.try_into().is_ok_and(|count| count == 1) {
        one
    } else {
        many
    }
}

/// `count`, then its [`noun`]: "0 pods", "1 pod", "2 pods".
pub(crate) fn counted(count: impl TryInto<u64> + Display + Copy, one: &str, many: &str) -> String {
    format!("{count} {}", noun(count, one, many))
}

#[cfg(test)]
mod tests {
    use super::{counted, noun};

    #[test]
    fn only_one_is_singular() {
        assert_eq!(counted(0, "release", "releases"), "0 releases");
        assert_eq!(counted(1, "release", "releases"), "1 release");
        assert_eq!(counted(2, "release", "releases"), "2 releases");
    }

    #[test]
    fn an_irregular_plural_is_used_as_given() {
        assert_eq!(counted(0_usize, "match", "matches"), "0 matches");
        assert_eq!(counted(1_u64, "match", "matches"), "1 match");
        assert_eq!(counted(2_i32, "match", "matches"), "2 matches");
    }

    #[test]
    fn a_negative_count_is_plural() {
        assert_eq!(noun(-1, "replica", "replicas"), "replicas");
    }
}
