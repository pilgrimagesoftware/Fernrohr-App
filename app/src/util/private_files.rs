//! Files that hold a credential for one run of something - a helm run's
//! kubeconfig, an ssh tunnel's private key - and the private directories they
//! live in. Created readable by the user alone from the moment they exist, and
//! named `<pid>-...` after the app process that wrote them, so a startup sweep
//! can remove what a crashed run left behind ([`sweep`]). Owns the file system
//! side only; what goes in a file, and when one is removed, is its caller's.

use std::fs::{DirEntry, File};
use std::io;
use std::path::Path;

/// Creates `dir` (and its parents) and makes it 0700 on unix, tightening one
/// that already exists - `mode` applies only to a directory it creates.
#[cfg(unix)]
pub(crate) fn create_private_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
pub(crate) fn create_private_dir(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)
}

/// Creates `path` for writing, 0600 on unix, in one step (`O_CREAT|O_EXCL`):
/// there is no moment when it is readable by others, and a file or symlink
/// already at the path is refused rather than written through.
#[cfg(unix)]
pub(crate) fn private_file(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
pub(crate) fn private_file(path: &Path) -> io::Result<File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

/// The app process that wrote `entry`: the number its name starts with,
/// before the first `-`.
pub(crate) fn writer_pid(entry: &DirEntry) -> Option<u32> {
    entry
        .file_name()
        .to_str()
        .and_then(|name| name.split('-').next()?.parse::<u32>().ok())
}

/// Removes every file in `dir` that `keep` doesn't claim, returning how many.
/// A missing `dir` removes nothing.
pub(crate) fn sweep(dir: &Path, keep: impl Fn(&DirEntry) -> bool) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| !keep(entry))
        .filter(|entry| std::fs::remove_file(entry.path()).is_ok())
        .count()
}

/// Whether process `pid` exists and may be signalled, as `kill -0` reports
/// it: a pid of another user's process reads as not alive.
#[cfg(unix)]
pub(crate) fn process_alive(pid: u32) -> bool {
    pid == std::process::id()
        || i32::try_from(pid)
            .ok()
            .and_then(rustix::process::Pid::from_raw)
            .is_some_and(|pid| rustix::process::test_kill_process(pid).is_ok())
}

#[cfg(not(unix))]
pub(crate) fn process_alive(pid: u32) -> bool {
    pid == std::process::id()
}
