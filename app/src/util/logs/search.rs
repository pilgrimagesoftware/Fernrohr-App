//! Searching the panel's lines (#495): the query, every match in reading
//! order, which one is current, and moving between them. GPUI-free apart from
//! the [`EntityId`] naming which [`LogsView`](super::view::LogsView) the matches came from, so it is
//! unit-tested directly, like the view.
//!
//! The panel holds it in an entity the line list reads as it draws, the same
//! way the list reads the view: a frame looks up only its visible rows'
//! matches and copies none of them. Drawing the search row and handling its
//! keys is `search_bar`'s; drawing a match is `render`'s.

use super::line::LogLine;
use gpui_kit::EntityId;
use std::ops::Range;

/// One occurrence of the query: its line, and its byte range in the text
/// that line shows ([`LogLine::shown`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Match {
    pub(super) line: usize,
    pub(super) range: Range<usize>,
}

/// The query, prepared once for matching.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Needle {
    /// Nothing to search for.
    #[default]
    Empty,
    /// An ASCII query, lowercased: compared byte by byte ignoring ASCII case.
    Ascii(Vec<u8>),
    /// Any other query, as lowercased chars.
    Unicode(Vec<char>),
}

impl Needle {
    fn new(query: &str) -> Self {
        if query.is_empty() {
            Self::Empty
        } else if query.is_ascii() {
            Self::Ascii(
                query
                    .bytes()
                    .map(|byte| byte.to_ascii_lowercase())
                    .collect(),
            )
        } else {
            Self::Unicode(query.chars().flat_map(char::to_lowercase).collect())
        }
    }
}

/// Every non-overlapping, case-insensitive occurrence of `needle` in
/// `haystack`, by byte range, left to right.
fn find_all(haystack: &str, needle: &Needle) -> Vec<Range<usize>> {
    match needle {
        Needle::Empty => Vec::new(),
        Needle::Ascii(needle) => find_ascii(haystack.as_bytes(), needle),
        Needle::Unicode(needle) => find_unicode(haystack, needle),
    }
}

/// An ASCII needle's matches. Every range falls on char boundaries: an ASCII
/// byte never occurs inside a multi-byte UTF-8 sequence.
fn find_ascii(haystack: &[u8], needle: &[u8]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = 0;
    while start + needle.len() <= haystack.len() {
        let end = start + needle.len();
        if haystack[start..end].eq_ignore_ascii_case(needle) {
            found.push(start..end);
            start = end;
        } else {
            start += 1;
        }
    }
    found
}

/// Any other needle's matches: from each char boundary, the haystack's chars
/// lowercased one at a time against the needle's, so a match ends on a char
/// boundary of the original text and a char lowercasing to several only
/// matches whole.
fn find_unicode(haystack: &str, needle: &[char]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while from < haystack.len() {
        match match_at(&haystack[from..], needle) {
            Some(len) => {
                found.push(from..from + len);
                from += len;
            }
            None => {
                // Next char boundary.
                from += haystack[from..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }
    found
}

/// The byte length of the match of `needle` at the start of `rest`, if any.
fn match_at(rest: &str, needle: &[char]) -> Option<usize> {
    let mut wanted = needle.iter();
    let mut remaining = needle.len();
    for (offset, c) in rest.char_indices() {
        for lower in c.to_lowercase() {
            if remaining == 0 || wanted.next() != Some(&lower) {
                return None;
            }
            remaining -= 1;
        }
        if remaining == 0 {
            return Some(offset + c.len_utf8());
        }
    }
    None
}

/// A Logs panel's search: the query, its matches, and the current one.
#[derive(Debug, Default)]
pub(super) struct LogSearch {
    /// The query as typed.
    query: String,
    needle: Needle,
    matches: Vec<Match>,
    /// Index into `matches`.
    current: Option<usize>,
    /// How many of the source's lines have been searched.
    scanned: usize,
    /// The view those lines are from - a different one means the stream
    /// restarted, and its lines are new.
    source: Option<EntityId>,
}

impl LogSearch {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// The query as typed - empty for none.
    pub(super) fn query(&self) -> &str {
        &self.query
    }

    /// Whether there is a query - an empty field searches for nothing.
    pub(super) fn is_active(&self) -> bool {
        self.needle != Needle::Empty
    }

    /// Searches `lines` for `query` from scratch, and makes the first match on
    /// or after line `near` current - wrapping to the first match - so typing
    /// finds what's on screen or below it before what's above.
    pub(super) fn set_query(
        &mut self,
        query: &str,
        source: EntityId,
        lines: &[LogLine],
        near: usize,
    ) {
        self.query = query.to_string();
        self.needle = Needle::new(query);
        self.restart(source);
        self.scan(lines);
        self.current = self.first_from(near);
    }

    /// Brings the matches up to date with `source`'s `lines`: searches only
    /// the lines added since the last call, or all of them when `source` is
    /// a different view than last time (the current match goes with the old
    /// lines). Cheap when nothing changed - what render calls every frame.
    pub(super) fn sync(&mut self, source: EntityId, lines: &[LogLine]) {
        if self.source != Some(source) || lines.len() < self.scanned {
            self.restart(source);
        }
        self.scan(lines);
    }

    fn restart(&mut self, source: EntityId) {
        self.matches.clear();
        self.current = None;
        self.scanned = 0;
        self.source = Some(source);
    }

    fn scan(&mut self, lines: &[LogLine]) {
        if self.needle != Needle::Empty {
            for (ix, line) in lines.iter().enumerate().skip(self.scanned) {
                let found = find_all(&line.shown(), &self.needle);
                (self.matches).extend(found.into_iter().map(|range| Match { line: ix, range }));
            }
        }
        self.scanned = lines.len();
    }

    /// The first match on or after line `near`, wrapping to the first.
    fn first_from(&self, near: usize) -> Option<usize> {
        if self.matches.is_empty() {
            return None;
        }
        let ix = self.matches.partition_point(|found| found.line < near);
        Some(if ix == self.matches.len() { 0 } else { ix })
    }

    /// The last match before line `near`, wrapping to the last.
    fn last_before(&self, near: usize) -> Option<usize> {
        let ix = self.matches.partition_point(|found| found.line < near);
        match ix {
            0 => self.matches.len().checked_sub(1),
            ix => Some(ix - 1),
        }
    }

    /// Moves to the next match, wrapping to the first - or, with none current
    /// (a restart dropped it), to the first on or after line `near`.
    pub(super) fn next(&mut self, near: usize) -> Option<&Match> {
        self.current = match self.current {
            Some(ix) => Some((ix + 1) % self.matches.len()),
            None => self.first_from(near),
        };
        self.current_match()
    }

    /// Moves to the previous match, wrapping to the last - or, with none
    /// current, to the last before line `near`.
    pub(super) fn previous(&mut self, near: usize) -> Option<&Match> {
        self.current = match self.current {
            Some(0) => self.matches.len().checked_sub(1),
            Some(ix) => Some(ix - 1),
            None => self.last_before(near),
        };
        self.current_match()
    }

    pub(super) fn current_match(&self) -> Option<&Match> {
        self.current.and_then(|ix| self.matches.get(ix))
    }

    /// How many matches there are.
    pub(super) fn count(&self) -> usize {
        self.matches.len()
    }

    /// The current match's place, counted from one.
    pub(super) fn position(&self) -> Option<usize> {
        self.current.map(|ix| ix + 1)
    }

    /// Line `line`'s matches, left to right - a binary search, so drawing a
    /// row costs nothing like the number of matches.
    pub(super) fn line_matches(&self, line: usize) -> &[Match] {
        let start = self.matches.partition_point(|found| found.line < line);
        let end = self.matches.partition_point(|found| found.line <= line);
        &self.matches[start..end]
    }
}

/// The count the search row shows: "3 of 12", "12 matches" with none current,
/// "No matches", or nothing without a query.
pub(super) fn count_label(search: &LogSearch) -> Option<String> {
    if !search.is_active() {
        return None;
    }
    Some(match (search.position(), search.count()) {
        (_, 0) => "No matches".to_string(),
        (Some(position), count) => format!("{position} of {count}"),
        (None, 1) => "1 match".to_string(),
        (None, count) => format!("{count} matches"),
    })
}

#[cfg(test)]
mod tests;
