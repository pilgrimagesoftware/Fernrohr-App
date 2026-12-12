//! Security review 2026-12-11 S6: a pidfile names the app that wrote it and
//! the forward's start time, so a second running instance leaves this one's
//! pidfiles alone, and a process that reused a forward's pid is never
//! signalled.

use super::tests::{scratch_dir, spawn_sleep_in_its_own_group};
use super::*;
use std::os::unix::process::ExitStatusExt as _;

/// SIGKILL's number, 9 on every unix this runs on.
const SIGKILL: i32 = 9;

/// Every live group passes the caller's check here, so only the new guards
/// decide.
fn sweep_killing_any(dir: &Path) -> usize {
    sweep_dir(dir, &[], |_| true)
}

#[test]
fn another_running_instances_pidfile_is_left_alone() {
    let dir = scratch_dir("other-instance");
    let mut writer = spawn_sleep_in_its_own_group();
    let mut forward = spawn_sleep_in_its_own_group();
    let path = dir.join(format!("{}-{}.pid", writer.id(), forward.id()));
    fs::write(
        &path,
        format!("{}\n{}", forward.id(), start_line(forward.id())),
    )
    .unwrap();

    assert_eq!(sweep_killing_any(&dir), 0);
    assert!(path.exists(), "the other instance's file stays");
    assert!(process_group_alive(forward.id()), "and its forward runs");

    // Once that instance is gone, its pidfile is a crash leftover again.
    writer.kill().unwrap();
    writer.wait().unwrap();
    assert_eq!(sweep_killing_any(&dir), 1);
    assert!(!path.exists());
    // Reaped before checking: the forward is this test's own child, and on
    // Linux an unreaped (zombie) group member still answers `kill(-pgid, 0)`.
    // A real orphaned forward is reaped by init.
    let status = forward
        .wait()
        .expect("the forward is waitable after the kill");
    assert_eq!(status.signal(), Some(SIGKILL), "killed by the sweep");
    assert!(!process_group_alive(forward.id()));
}

#[test]
fn a_reused_pid_is_not_signalled() {
    let dir = scratch_dir("reused-pid");
    let mut stranger = spawn_sleep_in_its_own_group();
    let path = dir.join(format!("{}.pid", stranger.id()));
    // Recorded for a process that started at another time.
    fs::write(&path, format!("{}\nstarted=1", stranger.id())).unwrap();

    assert_eq!(sweep_killing_any(&dir), 1);
    assert!(!path.exists(), "the stale file goes");
    assert!(process_group_alive(stranger.id()), "the stranger lives");
    stranger.kill().unwrap();
    let _ = stranger.wait();
}

#[test]
fn a_pidfile_records_its_writer_and_start_time() {
    let dir = scratch_dir("written");
    let mut forward = spawn_sleep_in_its_own_group();
    let file = write_in(&dir, forward.id()).unwrap();
    let name = format!("{}-{}.pid", std::process::id(), forward.id());
    let text = fs::read_to_string(dir.join(&name)).expect("named for its writer");
    assert_eq!(read_pid(&dir.join(&name)), Some(forward.id()));
    assert!(recorded_start(&text).is_some(), "{text}");
    assert!(same_process(&dir.join(&name), forward.id()));
    drop(file);
    forward.kill().unwrap();
    let _ = forward.wait();
}
