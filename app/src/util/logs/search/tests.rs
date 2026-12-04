use super::*;
use crate::util::logs::line::LineSource;

fn lines(texts: &[&str]) -> Vec<LogLine> {
    texts
        .iter()
        .map(|text| LogLine::plain((*text).to_string()))
        .collect()
}

fn view_id(n: u64) -> EntityId {
    EntityId::from(n)
}

fn ranges(search: &LogSearch, line: usize) -> Vec<Range<usize>> {
    (search.line_matches(line).iter())
        .map(|found| found.range.clone())
        .collect()
}

#[test]
fn matching_ignores_case_and_never_overlaps() {
    assert_eq!(
        find_all("Timeout, TIMEOUT", &Needle::new("timeout")),
        vec![0..7, 9..16]
    );
    assert_eq!(find_all("aaaa", &Needle::new("aa")), vec![0..2, 2..4]);
    assert_eq!(
        find_all("anything", &Needle::new("")),
        Vec::<Range<usize>>::new()
    );
    assert_eq!(
        find_all("short", &Needle::new("longer than it")),
        Vec::<Range<usize>>::new()
    );
}

#[test]
fn an_ascii_query_matches_on_char_boundaries_among_multibyte_text() {
    let text = "défaut: Error été error";
    let found = find_all(text, &Needle::new("error"));
    assert_eq!(found.len(), 2);
    for range in found {
        assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
        assert_eq!(text[range].to_lowercase(), "error");
    }
}

#[test]
fn a_unicode_query_matches_case_insensitively_by_original_bytes() {
    let text = "Größe: ÉTÉ and été";
    let found = find_all(text, &Needle::new("été"));
    assert_eq!(
        found.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(),
        ["ÉTÉ", "été"]
    );
    // A char lowercasing to two ('İ' → "i̇") matches only whole.
    assert_eq!(find_all("İx", &Needle::new("i\u{307}x")), vec![0..3]);
    assert!(find_all("İx", &Needle::new("\u{307}x")).is_empty());
}

#[test]
fn a_tagged_line_is_searched_as_it_is_shown() {
    let source = LineSource::new("web-1/app", "web-1");
    let line = LogLine::tagged(source, "ready".to_string());
    let mut search = LogSearch::new();
    search.set_query("web-1", view_id(1), std::slice::from_ref(&line), 0);
    assert_eq!(ranges(&search, 0), vec![0..5]);
    let shown = line.shown();
    let ready = search_range(&shown, "ready");
    search.set_query("READY", view_id(1), std::slice::from_ref(&line), 0);
    assert_eq!(ranges(&search, 0), vec![ready]);
}

fn search_range(text: &str, part: &str) -> Range<usize> {
    let start = text.find(part).expect("part is in the text");
    start..start + part.len()
}

#[test]
fn typing_picks_the_first_match_from_the_top_visible_line_and_wraps() {
    let lines = lines(&["error a", "ok", "error b", "ok", "error c"]);
    let mut search = LogSearch::new();
    search.set_query("error", view_id(1), &lines, 1);
    assert_eq!(search.current_match().map(|found| found.line), Some(2));
    assert_eq!(count_label(&search).as_deref(), Some("2 of 3"));
    search.set_query("error", view_id(1), &lines, 5);
    assert_eq!(
        search.current_match().map(|found| found.line),
        Some(0),
        "wraps"
    );
}

#[test]
fn next_and_previous_wrap_at_either_end() {
    let lines = lines(&["x", "x", "x"]);
    let mut search = LogSearch::new();
    search.set_query("x", view_id(1), &lines, 0);
    assert_eq!(search.position(), Some(1));
    assert_eq!(search.previous(0).map(|found| found.line), Some(2));
    assert_eq!(search.next(0).map(|found| found.line), Some(0));
    assert_eq!(search.next(0).map(|found| found.line), Some(1));
    assert_eq!(count_label(&search).as_deref(), Some("2 of 3"));
}

#[test]
fn new_lines_are_searched_without_moving_the_current_match() {
    let mut lines = lines(&["hit", "miss"]);
    let mut search = LogSearch::new();
    search.set_query("hit", view_id(1), &lines, 0);
    lines.push(LogLine::plain("another hit".to_string()));
    search.sync(view_id(1), &lines);
    assert_eq!(search.count(), 2);
    assert_eq!(search.position(), Some(1));
    assert_eq!(ranges(&search, 2), vec![8..11]);
    assert!(search.line_matches(1).is_empty());
}

#[test]
fn a_new_view_is_searched_from_scratch_with_no_current_match() {
    let old = lines(&["hit", "hit"]);
    let mut search = LogSearch::new();
    search.set_query("hit", view_id(1), &old, 0);
    let new = lines(&["miss", "miss", "hit"]);
    search.sync(view_id(2), &new);
    assert_eq!(search.count(), 1);
    assert_eq!(search.position(), None);
    assert_eq!(count_label(&search).as_deref(), Some("1 match"));
    // With none current, Next starts from the top visible line.
    assert_eq!(search.next(0).map(|found| found.line), Some(2));
    search.sync(view_id(3), &lines(&["miss"]));
    assert_eq!(search.previous(0), None);
    assert_eq!(count_label(&search).as_deref(), Some("No matches"));
}

#[test]
fn an_empty_query_has_no_matches_and_no_count() {
    let lines = lines(&["anything"]);
    let mut search = LogSearch::new();
    search.set_query("", view_id(1), &lines, 0);
    assert!(!search.is_active());
    assert_eq!(search.count(), 0);
    assert_eq!(search.next(0), None);
    assert_eq!(count_label(&search), None);
}
