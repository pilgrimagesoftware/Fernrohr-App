use super::*;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn this_process_reports_its_parent_and_a_steady_start_time() {
    let facts = read(std::process::id()).expect("this process is visible");
    assert_eq!(facts.parent, std::os::unix::process::parent_id());
    assert_eq!(
        read(std::process::id()).map(|again| again.started),
        Some(facts.started)
    );
}

/// A malformed line reads as nothing rather than panicking.
#[test]
fn a_stat_line_with_its_parentheses_reversed_reads_nothing() {
    assert_eq!(parse_stat("4242 x) (y S 77"), None);
}

#[test]
fn a_pid_no_process_has_reads_nothing() {
    assert_eq!(read(i32::MAX as u32), None);
}

/// A command name holding spaces and a `)` doesn't shift the fields.
#[test]
fn stat_fields_are_counted_after_the_command_name() {
    let mut stat = String::from("4242 (odd ) name) S 77");
    for field in 5..=21 {
        stat.push_str(&format!(" {field}"));
    }
    stat.push_str(" 123456 9 9");
    assert_eq!(
        parse_stat(&stat),
        Some(ProcessFacts {
            parent: 77,
            started: 123_456,
            name: "odd ) name".into(),
        })
    );
}
