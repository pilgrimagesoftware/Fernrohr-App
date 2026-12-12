//! Section 3.4 of the tunnel-subsystem change: orphan cleanup for `ssh` forwards.
//!
//! `SshTransport` (`ssh_tunnel.rs`) spawns `ssh` into its own process group so a
//! `-J` jump-host hop - itself a separate `ssh` subprocess - dies alongside the
//! direct child rather than surviving `kill_on_drop`, which only signals the direct
//! pid. This module owns the two pieces that support that: [`kill_process_group`],
//! and a pidfile per live forward, written by [`PidFile::write`] and removed by its
//! own `Drop`, so two independent sweeps can find and kill anything a `Drop` never
//! got to run for:
//!
//! - [`sweep_stale`], run once at startup (`main.rs`, before any tunnel is acquired):
//!   a pidfile surviving to the next launch means the *previous* run crashed or was
//!   killed before it could tear its forward down.
//! - [`kill_live_forwards`], run from this run's own `cx.on_app_quit` hook
//!   (`util::shell::init`): GPUI's quit path tears down windows but never runs the
//!   `Drop` glue on app-scoped globals (`ClusterRegistry`, and so every live
//!   `RegistryHandle`/`SshTunnel`/`SshTransport` it holds), so nothing would
//!   otherwise kill this run's own forwards before the process exits.
//!
//! Both sweeps only ever kill a pidfile's process group after verifying it still
//! looks like one of *our* `ssh -N -L` forwards (command line) and still has the
//! parent we'd expect (gone, for a startup sweep's crash recovery; us, for a live
//! quit-time kill) - a bare "is something still running at this pid" check would
//! risk killing an unrelated process that happened to reuse a recycled pid.
//!
//! `command-tunnels` adds a second directory, `cmd-pids`, for command tunnels: their
//! program is the user's, not `ssh`, so each pidfile also records its program's
//! basename and the sweeps check for that instead (`command`).

use crate::util::{paths, process_facts};
use std::fs;
use std::path::{Path, PathBuf};

fn pid_dir() -> PathBuf {
    paths::cache_dir().join("ssh-pids")
}

/// Sends `SIGKILL` to `pid`'s process group. `ssh` is spawned with
/// `process_group(0)` (unix-only, see `ssh_tunnel.rs`), so its pgid equals its own
/// pid and every jump-host hop it spawns inherits that group.
#[cfg(unix)]
pub(crate) fn kill_process_group(pid: u32) {
    if let Some(pgid) = group_target(pid) {
        let _ = rustix::process::kill_process_group(pgid, rustix::process::Signal::KILL);
    }
}

#[cfg(not(unix))]
pub(crate) fn kill_process_group(_pid: u32) {}

/// Checks whether `pid` (interpreted as a process group id, i.e. `-pid`) still has
/// any member alive, via a zero-signal `kill(-pid, 0)`.
#[cfg(unix)]
pub(crate) fn process_group_alive(pid: u32) -> bool {
    group_target(pid).is_some_and(|pgid| rustix::process::test_kill_process_group(pgid).is_ok())
}

#[cfg(not(unix))]
pub(crate) fn process_group_alive(_pid: u32) -> bool {
    false
}

/// Sends `SIGTERM` to `pid`'s process group - the graceful first half of stopping a
/// command tunnel, whose program may be a wrapper that has to pass the signal on.
#[cfg(unix)]
pub(crate) fn terminate_process_group(pid: u32) {
    if let Some(pgid) = group_target(pid) {
        let _ = rustix::process::kill_process_group(pgid, rustix::process::Signal::TERM);
    }
}

#[cfg(not(unix))]
pub(crate) fn terminate_process_group(_pid: u32) {}

/// The process group a signal may be sent to for a pidfile's `pid`, or `None` when
/// the pid is not one a pidfile may name. pgids 0 and 1 are refused outright: group
/// 0 is the caller's own process group and `-1` (what pid 1 would become in a
/// careless `kill`) is every process, and a corrupt pidfile must not be able to name
/// either. Pids beyond `i32::MAX` can't be a pgid and are refused too. `rustix`
/// sends the signal to `-pgid`, so a negative pid is never built by hand.
#[cfg(unix)]
fn group_target(pid: u32) -> Option<rustix::process::Pid> {
    if pid <= 1 {
        return None;
    }
    rustix::process::Pid::from_raw(i32::try_from(pid).ok()?)
}

/// One pidfile for one live `ssh` forward. Written by [`Self::write`] on spawn,
/// removed by `Drop` - so a clean teardown (whether the forward simply stops, or
/// this run's own quit hook kills it via [`kill_live_forwards`]) leaves nothing for
/// the *next* startup's [`sweep_stale`] to find.
pub(crate) struct PidFile {
    path: PathBuf,
    pid: u32,
    /// The owner's slot this file's pid is recorded in, if any.
    slot: Option<PidSlot>,
}

impl PidFile {
    /// Writes `pid` to a fresh pidfile in [`pid_dir`], creating the directory if
    /// needed. Named by this app's pid and `pid`, so two forwards never collide.
    pub(crate) fn write(pid: u32) -> std::io::Result<Self> {
        write_in(&pid_dir(), pid)
    }
}

/// Writes `pid`'s pidfile in `dir`: [`file_name`], holding the pid and then
/// [`start_line`].
fn write_in(dir: &Path, pid: u32) -> std::io::Result<PidFile> {
    fs::create_dir_all(dir)?;
    let path = dir.join(file_name(pid));
    fs::write(&path, format!("{pid}\n{}", start_line(pid)))?;
    Ok(PidFile {
        path,
        pid,
        slot: None,
    })
}

/// A pidfile's name: this app's pid, then the forward's. The writer's pid
/// lets a second running instance leave this one's pidfiles alone
/// ([`sweep_files`]).
fn file_name(pid: u32) -> String {
    format!("{}-{pid}.pid", std::process::id())
}

/// The pid of the app that wrote the pidfile at `path`; `None` for one named
/// by the forward's pid alone, as before writers were recorded.
fn writer_of(path: &Path) -> Option<u32> {
    let stem = path.file_stem()?.to_str()?;
    stem.split_once('-')?.0.parse().ok()
}

/// The line recording when `pid` started, from the kernel
/// (`util::process_facts`), so a sweep can tell the forward from a later
/// process that reused its pid; empty where that can't be read.
fn start_line(pid: u32) -> String {
    process_facts::read(pid).map_or_else(String::new, |facts| format!("started={}", facts.started))
}

/// The start time a pidfile records, if it does.
fn recorded_start(text: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix("started="))
        .and_then(|started| started.parse().ok())
}

/// Whether `pid` is still the process the pidfile at `path` was written for:
/// its start time matches the recorded one. A pidfile without one (written
/// before they were recorded) can't say, and passes as it always did.
fn same_process(path: &Path, pid: u32) -> bool {
    let Some(recorded) = fs::read_to_string(path)
        .ok()
        .as_deref()
        .and_then(recorded_start)
    else {
        return true;
    };
    process_facts::read(pid).is_some_and(|facts| facts.started == recorded)
}

impl PidFile {
    /// Records this file's pid in `slot` for as long as the file lives.
    pub(crate) fn owned_by(mut self, slot: &PidSlot) -> Self {
        slot.set(self.pid);
        self.slot = Some(slot.clone());
        self
    }

    /// Writes a command tunnel's pidfile: `pid`, then its program's basename, which
    /// the sweeps check the running process against (`command`).
    pub(crate) fn write_command(pid: u32, program: &str) -> std::io::Result<Self> {
        command::write(pid, program)
    }
}

impl Drop for PidFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        if let Some(slot) = &self.slot {
            slot.clear(self.pid);
        }
    }
}

/// Startup sweep: any pidfile found in [`pid_dir`] belongs to a forward whose `Drop`
/// never ran, i.e. the previous run crashed or was killed before it could tear
/// itself down. Kills each such process group - after [`looks_like_orphaned_forward`]
/// confirms it's still ours, not a recycled pid - and removes the file either way.
/// Returns the number of pidfiles found (killed, refused, or already dead).
pub(crate) fn sweep_stale() -> usize {
    sweep_dir(&pid_dir(), &[], looks_like_orphaned_forward)
        + command::sweep_dir(&command::pid_dir(), &[], command::looks_like_orphaned)
}

/// Quit-time teardown: kills every pidfile-recorded forward this *running* process
/// itself spawned, after [`looks_like_live_forward`] confirms it's still a direct
/// child of this process and still looks like one of our `ssh -N -L` forwards. Wired
/// into `util::shell::init`'s `cx.on_app_quit` hook, since GPUI's quit path never
/// runs the `Drop` glue that would otherwise kill these forwards on its own. Returns
/// the number of pidfiles found.
pub(crate) fn kill_live_forwards() -> usize {
    kill_live_forwards_except(&[])
}

/// [`kill_live_forwards`], sparing the forwards whose pids are in `spare` - the
/// ones a live session's connection still uses (quiet mode, #367). A spared
/// pidfile is left in place, neither killed nor removed: its forward is live and
/// its own `Drop` removes it.
pub(crate) fn kill_live_forwards_except(spare: &[u32]) -> usize {
    sweep_dir(&pid_dir(), spare, looks_like_live_forward)
        + command::sweep_dir(&command::pid_dir(), spare, command::looks_like_live)
}

/// The `ssh` sweep loop: [`sweep_files`] over pidfiles that hold only a pid.
fn sweep_dir(dir: &Path, spare: &[u32], should_kill: impl Fn(u32) -> bool) -> usize {
    sweep_files(
        dir,
        spare,
        |path| read_pid(path).map(|pid| (pid, ())),
        |pid, ()| should_kill(pid),
    )
}

/// Shared sweep loop behind [`sweep_stale`], [`kill_live_forwards`] and the command
/// tunnels' twin: every `*.pid` file in `dir` is removed unconditionally (stale
/// either way, once swept) - except one whose pid is in `spare` - but its process
/// group is only killed when `should_kill` - the caller's parent/cmdline check on
/// the `(pid, recorded)` that `read` parsed - agrees, and only while it's still
/// alive. A file `read` can't parse is removed without being counted. Returns the
/// number of pidfiles that named a pid.
fn sweep_files<T>(
    dir: &Path,
    spare: &[u32],
    read: impl Fn(&Path) -> Option<(u32, T)>,
    should_kill: impl Fn(u32, &T) -> bool,
) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };

    let mut swept = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "pid") {
            continue;
        }
        // Another running instance's forward: its own quit or Drop removes it.
        if writer_of(&path).is_some_and(|writer| {
            writer != std::process::id() && crate::util::private_files::process_alive(writer)
        }) {
            continue;
        }
        let recorded = read(&path);
        if recorded
            .as_ref()
            .is_some_and(|(pid, _)| spare.contains(pid))
        {
            continue;
        }
        if let Some((pid, recorded)) = recorded {
            if process_group_alive(pid) && same_process(&path, pid) && should_kill(pid, &recorded) {
                kill_process_group(pid);
            }
            swept += 1;
        }
        let _ = fs::remove_file(&path);
    }
    swept
}

fn read_pid(path: &Path) -> Option<u32> {
    fs::read_to_string(path)
        .ok()?
        .lines()
        .next()?
        .trim()
        .parse()
        .ok()
}

/// True when `pid` is still running as a direct child of pid 1 - i.e. whatever
/// spawned it (a previous run of this app) is gone - and its command line looks like
/// one of our `ssh -N -L` forwards. Guards [`sweep_stale`] against ever killing a
/// process that merely reused a pid one of our pidfiles still names.
#[cfg(unix)]
fn looks_like_orphaned_forward(pid: u32) -> bool {
    process_ppid(pid) == Some(1) && is_our_ssh_forward(pid)
}

#[cfg(not(unix))]
fn looks_like_orphaned_forward(_pid: u32) -> bool {
    false
}

/// True when `pid` is still running as a direct child of *this* process and its
/// command line looks like one of our `ssh -N -L` forwards. Guards
/// [`kill_live_forwards`] the same way [`looks_like_orphaned_forward`] guards
/// [`sweep_stale`], just against this run's own parentage rather than pid 1's.
#[cfg(unix)]
fn looks_like_live_forward(pid: u32) -> bool {
    process_ppid(pid) == Some(std::process::id()) && is_our_ssh_forward(pid)
}

#[cfg(not(unix))]
fn looks_like_live_forward(_pid: u32) -> bool {
    false
}

#[cfg(unix)]
fn is_our_ssh_forward(pid: u32) -> bool {
    process_command(pid).is_some_and(|command| is_ssh_forward_command(&command))
}

/// The command-line half of [`is_our_ssh_forward`], split out as a pure function so
/// it's testable without spawning anything. The program name must be `ssh` exactly
/// (a path component match, not a substring one - `sshd` or `my-ssh-wrapper` don't
/// count), and its options must include both `-N` and `-L`, mirroring the flags
/// `SshTunnelConfig::args` always passes for a forward (as opposed to, say, the
/// Tunnels window's `-N`-less connectivity test).
///
/// Options are read as ssh reads them, so letters inside a value (`-o
/// NoHostAuthenticationForLocalhost=yes`, a host named `x-Node-Lab`) don't count:
/// a flag cluster like `-fN` sets each flag, and a flag that takes a value
/// (`-L`, `-o`, `-J`, ...) consumes the rest of its token or the next one.
/// Reading stops at `--`. This gate guards a process-group kill after pid reuse.
fn is_ssh_forward_command(command: &str) -> bool {
    let mut tokens = command.split_whitespace();
    let Some(program) = tokens.next() else {
        return false;
    };
    let is_ssh = Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        == Some("ssh");
    if !is_ssh {
        return false;
    }
    let (mut no_command, mut local_forward) = (false, false);
    while let Some(token) = tokens.next() {
        if token == "--" {
            break;
        }
        let Some(flags) = token.strip_prefix('-') else {
            continue;
        };
        for (at, flag) in flags.char_indices() {
            no_command |= flag == 'N';
            local_forward |= flag == 'L';
            if SSH_FLAGS_WITH_VALUE.contains(flag) {
                // The value is the rest of this token, or the next one.
                if at + flag.len_utf8() == flags.len() {
                    tokens.next();
                }
                break;
            }
        }
    }
    no_command && local_forward
}

/// ssh's single-letter options that take a value (ssh(1) synopsis).
const SSH_FLAGS_WITH_VALUE: &str = "BbcDEeFIiJLlmOoPpQRSWw";

/// `pid`'s parent pid from the kernel (`util::process_facts`) - `None` if `pid` no
/// longer exists or the platform has no process facts (neither macOS nor Linux).
#[cfg(unix)]
fn process_ppid(pid: u32) -> Option<u32> {
    process_facts::read(pid).map(|facts| facts.parent)
}

/// `ps -o args=`'s stdout for `pid`, i.e. its full command line - `-ww` disables
/// `ps`'s terminal-width truncation, since a real `ssh -J` invocation's argv is
/// easily wider than 80 columns. `None` if `pid` no longer exists, `ps` couldn't be
/// run, or it printed nothing.
#[cfg(unix)]
fn process_command(pid: u32) -> Option<String> {
    let output = std::process::Command::new("ps")
        .args(["-ww", "-o", "args=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    let command = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!command.is_empty()).then_some(command)
}

mod command;
mod slot;
pub(crate) use slot::PidSlot;

#[cfg(all(test, unix))]
mod instance_tests;
#[cfg(all(test, unix))]
mod tests;
