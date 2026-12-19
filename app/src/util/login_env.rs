//! The user's login-shell `PATH`, for the tools Fernrohr runs: command tunnels,
//! exec credential plugins (#178, via `k8s::cluster::exec_path`), `helm` and `gh`.
//!
//! Launched from the Dock, a desktop launcher or as a login item, the app inherits a
//! minimal `PATH` that rarely includes where a vendor CLI like `gcloud` was installed -
//! that lives in the user's shell startup files. So this runs the login shell
//! (`$SHELL -lic`) to print its `PATH` between markers - the markers let stray output
//! from rc files be stripped - with a timeout. The app's own environment is left alone;
//! callers hand the `PATH` to the child they start.
//!
//! Only a successful lookup is cached for the run (#542). A timeout, a shell that
//! can't be started or output without the markers gives the process `PATH` plus the
//! usual install directories for that call, logs a warning, and the next call asks the
//! shell again: right after boot the shell can be slow enough to time out once, and
//! caching that fallback would leave exec plugins unfound until a relaunch.
//! [`warm_up`] starts the lookup at launch, so it's usually done before the first
//! connect.

use parking_lot::Mutex;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const MARKER: &str = "__FERNROHR_LOGIN_PATH__";

/// Directories added to the process `PATH` when the login shell can't be asked.
const FALLBACK_DIRS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];

/// Why the login shell gave no `PATH`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Failure {
    /// It didn't finish within [`crate::consts::LOGIN_SHELL_TIMEOUT`].
    Timeout,
    /// It couldn't be started, or its output couldn't be read.
    Spawn(String),
    /// It finished without printing a non-empty value between the markers.
    NoMarkers,
    /// There is no login shell to ask on this platform.
    Unsupported,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Timeout => f.write_str("timed out"),
            Self::Spawn(error) => write!(f, "couldn't run it: {error}"),
            Self::NoMarkers => f.write_str("its output had no PATH between the markers"),
            Self::Unsupported => f.write_str("unsupported on this platform"),
        }
    }
}

/// The login shell's `PATH`, or the fallback when the shell gives none this time.
/// Blocks for up to [`crate::consts::LOGIN_SHELL_TIMEOUT`] until a lookup has
/// succeeded, so call it off the main thread.
pub(crate) fn login_path() -> String {
    static CACHE: LoginPathCache = LoginPathCache::new();
    let process_path = std::env::var("PATH").unwrap_or_default();
    CACHE.get(run_login_shell, &process_path, dirs::home_dir().as_deref())
}

/// Starts resolving [`login_path`] on a background thread, so the first connect
/// usually finds it done. A failure there is retried by the next caller.
pub(crate) fn warm_up() {
    let spawned = std::thread::Builder::new()
        .name("login-path".into())
        .spawn(|| {
            login_path();
        });
    if let Err(error) = spawned {
        log::warn!("couldn't start the login-shell PATH lookup early: {error}");
    }
}

/// A successful login-shell `PATH`, kept for the run, with lookups run one at a
/// time.
struct LoginPathCache {
    /// Set once, by the first lookup that succeeds.
    found: OnceLock<String>,
    /// Held while a lookup runs, so concurrent callers don't each start a shell.
    /// Held across the blocking shell run on purpose: the callers are blocking
    /// threads (`spawn_blocking`, [`warm_up`]), never the UI or a tokio worker.
    running: Mutex<()>,
    /// Lookups finished so far. A caller that waited on `running` while another
    /// lookup failed takes the fallback instead of starting one more, so a burst
    /// of connects during a slow boot waits for one timeout, not one each.
    attempts: AtomicU64,
}

impl LoginPathCache {
    const fn new() -> Self {
        Self {
            found: OnceLock::new(),
            running: Mutex::new(()),
            attempts: AtomicU64::new(0),
        }
    }

    /// The cached `PATH`, or `runner`'s if it succeeds now (and is then cached),
    /// or the fallback for this call.
    fn get(
        &self,
        runner: impl FnOnce() -> Result<String, Failure>,
        process_path: &str,
        home: Option<&Path>,
    ) -> String {
        if let Some(path) = self.found.get() {
            return path.clone();
        }
        let attempts_before = self.attempts.load(Ordering::Acquire);
        self.get_after(attempts_before, runner, process_path, home)
    }

    /// [`Self::get`] once `attempts_before` lookups had finished: waits for any
    /// lookup in progress, then runs one unless one finished meanwhile.
    fn get_after(
        &self,
        attempts_before: u64,
        runner: impl FnOnce() -> Result<String, Failure>,
        process_path: &str,
        home: Option<&Path>,
    ) -> String {
        let _running = self.running.lock();
        if let Some(path) = self.found.get() {
            return path.clone();
        }
        if self.attempts.load(Ordering::Acquire) != attempts_before {
            // A lookup failed while this call waited for it; don't start another.
            return fallback(process_path, home);
        }
        let started = Instant::now();
        let looked_up = runner().and_then(|output| parse(&output).ok_or(Failure::NoMarkers));
        self.attempts.fetch_add(1, Ordering::AcqRel);
        match looked_up {
            Ok(path) => self.found.get_or_init(|| path).clone(),
            Err(failure) => {
                if failure != Failure::Unsupported {
                    log_fallback(&failure, started.elapsed());
                }
                fallback(process_path, home)
            }
        }
    }
}

fn log_fallback(failure: &Failure, elapsed: Duration) {
    log::warn!(
        "login shell PATH lookup failed after {} ms ({failure}); using the process PATH \
         plus the usual install directories for now, and asking the shell again next time",
        elapsed.as_millis()
    );
}

/// The value between the first two markers, if there is a non-empty one.
fn parse(output: &str) -> Option<String> {
    let (_, rest) = output.split_once(MARKER)?;
    let (path, _) = rest.split_once(MARKER)?;
    let path = path.trim();
    (!path.is_empty()).then(|| path.to_string())
}

/// `process_path` with the usual install directories and `~/.local/bin` appended,
/// skipping any already on it.
fn fallback(process_path: &str, home: Option<&Path>) -> String {
    let mut dirs: Vec<String> = process_path
        .split(':')
        .filter(|dir| !dir.is_empty())
        .map(str::to_string)
        .collect();
    let local_bin = home.map(|home| home.join(".local/bin").display().to_string());
    for extra in FALLBACK_DIRS
        .iter()
        .map(|dir| dir.to_string())
        .chain(local_bin)
    {
        if !dirs.contains(&extra) {
            dirs.push(extra);
        }
    }
    dirs.join(":")
}

/// Runs `$SHELL -lic` to print its `PATH` between markers, killing it after
/// [`crate::consts::LOGIN_SHELL_TIMEOUT`]. Returns its whole stdout.
#[cfg(unix)]
fn run_login_shell() -> Result<String, Failure> {
    use std::io::Read as _;
    use std::process::{Command, Stdio};

    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
    let script = format!("printf '{MARKER}%s{MARKER}' \"$PATH\"");
    let mut child = Command::new(&shell)
        .args(["-lic", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| Failure::Spawn(format!("{shell}: {error}")))?;
    // Read on a thread, so a chatty rc file filling the pipe can't stall the wait.
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| Failure::Spawn("no stdout pipe".into()))?;
    let reader = std::thread::spawn(move || {
        let mut output = String::new();
        let _ = stdout.read_to_string(&mut output);
        output
    });
    let deadline = Instant::now() + crate::consts::LOGIN_SHELL_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            outcome => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match outcome {
                    Err(error) => Failure::Spawn(error.to_string()),
                    Ok(_) => Failure::Timeout,
                });
            }
        }
    }
    reader
        .join()
        .map_err(|_| Failure::Spawn("the output reader panicked".into()))
}

#[cfg(not(unix))]
fn run_login_shell() -> Result<String, Failure> {
    Err(Failure::Unsupported)
}

#[cfg(test)]
mod tests;
