//! `command-tunnels` 2.1: the login `PATH` is read between the markers, whatever an
//! rc file prints around it, and a shell that gives nothing falls back to the process
//! `PATH` plus the usual install directories. #542: only a successful lookup is
//! cached; a failed one is retried on the next call.

use super::*;
use std::cell::Cell;

fn marked(path: &str) -> String {
    format!("{MARKER}{path}{MARKER}")
}

/// One lookup on a fresh cache.
fn resolve(output: Result<String, Failure>, process_path: &str, home: Option<&Path>) -> String {
    LoginPathCache::new().get(|| output, process_path, home)
}

#[test]
fn the_path_between_the_markers_is_used() {
    let output = format!(
        "Welcome back!\n{}\nlast login: today",
        marked("/a/bin:/b/bin")
    );
    assert_eq!(resolve(Ok(output), "/usr/bin", None), "/a/bin:/b/bin");
}

#[test]
fn a_failed_lookup_falls_back_to_the_process_path_plus_install_dirs() {
    let home = Path::new("/home/someone");
    let expected = "/usr/bin:/bin:/opt/homebrew/bin:/usr/local/bin:/home/someone/.local/bin";
    for failure in [
        Failure::Timeout,
        Failure::Spawn("no such file".into()),
        Failure::Unsupported,
    ] {
        assert_eq!(resolve(Err(failure), "/usr/bin:/bin", Some(home)), expected);
    }
}

#[test]
fn output_without_markers_or_an_empty_value_falls_back() {
    assert_eq!(
        resolve(Ok("noise".into()), "/usr/bin", None),
        "/usr/bin:/opt/homebrew/bin:/usr/local/bin"
    );
    assert_eq!(
        resolve(Ok(marked("  ")), "/usr/bin", None),
        "/usr/bin:/opt/homebrew/bin:/usr/local/bin"
    );
}

#[test]
fn the_fallback_skips_directories_already_on_the_path() {
    let path = fallback("/usr/local/bin:/usr/bin", None);
    assert_eq!(path, "/usr/local/bin:/usr/bin:/opt/homebrew/bin");
}

/// The #542 acceptance test: a shell that times out right after boot, then
/// answers, gives the login `PATH` on the second call, not a cached fallback.
#[test]
fn a_timed_out_lookup_is_retried_and_the_next_success_is_used() {
    let cache = LoginPathCache::new();
    let first = cache.get(|| Err(Failure::Timeout), "/usr/bin:/bin", None);
    assert_eq!(first, "/usr/bin:/bin:/opt/homebrew/bin:/usr/local/bin");

    let second = cache.get(|| Ok(marked("/sdk/bin:/usr/bin")), "/usr/bin:/bin", None);
    assert_eq!(second, "/sdk/bin:/usr/bin");
}

#[test]
fn output_without_markers_is_retried_too() {
    let cache = LoginPathCache::new();
    cache.get(|| Ok("noise".into()), "/usr/bin", None);
    assert_eq!(
        cache.get(|| Ok(marked("/sdk/bin")), "/usr/bin", None),
        "/sdk/bin"
    );
}

#[test]
fn a_successful_lookup_is_kept_without_asking_the_shell_again() {
    let cache = LoginPathCache::new();
    cache.get(|| Ok(marked("/sdk/bin")), "/usr/bin", None);

    let asked = Cell::new(false);
    let again = cache.get(
        || {
            asked.set(true);
            Ok(marked("/other/bin"))
        },
        "/usr/bin",
        None,
    );
    assert_eq!(again, "/sdk/bin");
    assert!(
        !asked.get(),
        "the shell ran again after a successful lookup"
    );
}

/// A caller that queued behind a lookup that failed takes the fallback rather
/// than starting a shell of its own, so a burst of connects waits for one
/// timeout, not one each.
#[test]
fn a_caller_that_waited_on_a_failed_lookup_does_not_start_another() {
    let cache = LoginPathCache::new();
    // The caller reads the count, then another lookup fails while it waits.
    let attempts_before = cache.attempts.load(Ordering::Acquire);
    cache.get(|| Err(Failure::Timeout), "/usr/bin", None);

    let asked = Cell::new(false);
    let path = cache.get_after(
        attempts_before,
        || {
            asked.set(true);
            Ok(marked("/sdk/bin"))
        },
        "/usr/bin",
        None,
    );
    assert_eq!(path, "/usr/bin:/opt/homebrew/bin:/usr/local/bin");
    assert!(!asked.get(), "a second shell ran for the same burst");
    // The next call, after the burst, asks again.
    assert_eq!(
        cache.get(|| Ok(marked("/sdk/bin")), "/usr/bin", None),
        "/sdk/bin"
    );
}
