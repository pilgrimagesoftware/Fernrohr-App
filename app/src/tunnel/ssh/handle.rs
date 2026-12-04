//! Section 6.2 of the tunnel-subsystem change: `SshTunnel`, the [`ManagedForward`]
//! wrapper the connect path acquires from a [`crate::forward::registry::ForwardRegistry`].
//!
//! `SshTransport`/`SshTunnelConfig` (this module's parent) and `ForwardSupervisor`
//! (section 2.3) already implement spawn/supervise and the retry state machine; this
//! type is just the glue that makes an `ssh` forward satisfy `ManagedForward` so the
//! registry can share and refcount it. `acquire()` is a no-op handle rather than real
//! start/stop bookkeeping: the registry already ties the forward's lifetime to the
//! `Arc<SshTunnel>`'s last `Weak` upgrade (see `forward_registry.rs`), and dropping the
//! last one drops this struct, which aborts the supervisor task via its own `Drop`.

use super::{SshTransport, SshTunnelConfig};
use crate::forward::managed::{ForwardHandle, ForwardState, ManagedForward};
use crate::forward::supervisor::{ForwardSupervisor, SupervisorOptions};
use crate::util::private_files;
use std::io::{self, Write as _};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::runtime::Handle;
use tokio::sync::watch;

/// Writes `secret` to a private file in [`key_dir`] - 0600, in a 0700
/// directory under the user's cache dir rather than the shared temp dir - and
/// removes it on `Drop`, so an `ssh -i` identity file exists only as long as
/// the `SshTunnel` that needs it. A crash skips the `Drop`, so startup removes
/// any whose writer no longer runs ([`sweep_stale_keys`]).
pub(crate) struct TransientIdentityFile {
    path: PathBuf,
}

impl TransientIdentityFile {
    /// The file is created already private, in one step
    /// ([`private_files::private_file`]). Each call gets its own name, led by
    /// this process's pid for the sweep - two acquires may overlap.
    pub(crate) fn write(tunnel_id: &str, secret: &str) -> io::Result<Self> {
        Self::write_in(&key_dir(), tunnel_id, secret)
    }

    /// [`Self::write`] into `dir`.
    pub(super) fn write_in(dir: &Path, tunnel_id: &str, secret: &str) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        private_files::create_private_dir(dir)?;
        let path = dir.join(format!(
            "{}-{tunnel_id}-{}.pem",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = private_files::private_file(&path)?;
        // Owned from here: a failed write still removes the file.
        let written = Self { path };
        file.write_all(secret.as_bytes())?;
        Ok(written)
    }

    pub(crate) fn path(&self) -> PathBuf {
        self.path.clone()
    }
}

impl Drop for TransientIdentityFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Where tunnel identity files are written.
fn key_dir() -> PathBuf {
    crate::util::paths::cache_dir().join("tunnel-keys")
}

/// Removes the identity files a crashed run left behind - each is a private
/// key. Called at startup, before any tunnel is acquired. A key is kept only
/// while the app process that wrote it still runs. Returns how many were
/// removed.
pub(crate) fn sweep_stale_keys() -> usize {
    sweep_keys(&key_dir(), private_files::process_alive)
}

/// [`sweep_stale_keys`] over `dir`, `alive` telling whether a key's writer
/// still runs.
pub(super) fn sweep_keys(dir: &Path, alive: impl Fn(u32) -> bool) -> usize {
    private_files::sweep(dir, |entry| {
        private_files::writer_pid(entry).is_some_and(&alive)
    })
}

/// A live `ssh -L` forward: an [`SshTransport`] supervised by a [`ForwardSupervisor`],
/// plus the transient identity file (if the tunnel has a stored secret) kept alive for
/// as long as `ssh` might need to re-read it across a reconnect.
pub struct SshTunnel {
    supervisor: ForwardSupervisor,
    _identity_file: Option<TransientIdentityFile>,
    pid: crate::util::pidfile::PidSlot,
}

impl SshTunnel {
    /// Spawns the supervised forward. `identity_file`, if the tunnel has a stored
    /// secret, must already be written (via [`TransientIdentityFile::write`]) with its
    /// path set on `config.identity_file` - building it is fallible (a temp-dir write),
    /// so callers do it before this infallible spawn rather than inside a
    /// [`crate::forward::registry::ForwardRegistry`] factory closure, which can't fail.
    pub(crate) fn spawn(
        rt: &Handle,
        config: SshTunnelConfig,
        identity_file: Option<TransientIdentityFile>,
        local_addr: SocketAddr,
        options: SupervisorOptions,
    ) -> Self {
        let pid = crate::util::pidfile::PidSlot::default();
        let transport = SshTransport::new(config).with_pid_slot(pid.clone());
        let supervisor = ForwardSupervisor::spawn(rt, local_addr, transport, options);
        Self {
            supervisor,
            _identity_file: identity_file,
            pid,
        }
    }

    /// The running `ssh`'s pid, while there is one.
    pub fn pid(&self) -> Option<u32> {
        self.pid.get()
    }
}

impl SshTunnel {
    /// Where the supervisor leaves its reason if it gives up.
    pub fn failure(&self) -> crate::forward::supervisor::FailureSlot {
        self.supervisor.failure()
    }
}

impl ManagedForward for SshTunnel {
    fn state(&self) -> watch::Receiver<ForwardState> {
        self.supervisor.state()
    }

    fn local_addr(&self) -> SocketAddr {
        self.supervisor.local_addr()
    }

    fn acquire(&self) -> ForwardHandle {
        ForwardHandle::new(|| {})
    }
}

#[cfg(test)]
mod tests {
    use super::{TransientIdentityFile, sweep_keys};
    use crate::util::test_paths::temp_path;

    /// Security pass: the key file is private from the moment it exists, in a
    /// private directory, holds the key, gets its own name per write, and is
    /// gone once dropped.
    #[test]
    fn an_identity_file_is_private_unique_and_removed_on_drop() {
        let dir = temp_path("tunnel-keys-file");
        let first = TransientIdentityFile::write_in(&dir, "t-test", "KEY-ONE").unwrap();
        let second = TransientIdentityFile::write_in(&dir, "t-test", "KEY-TWO").unwrap();
        assert_ne!(first.path(), second.path());
        assert_eq!(std::fs::read_to_string(first.path()).unwrap(), "KEY-ONE");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = |path: &std::path::Path| {
                std::fs::metadata(path).unwrap().permissions().mode() & 0o777
            };
            assert_eq!(mode(&first.path()), 0o600);
            assert_eq!(mode(&dir), 0o700, "in a private directory");
        }
        let path = first.path();
        drop(first);
        assert!(!path.exists());
        assert!(second.path().exists());
    }

    /// Security pass 2, S2: a key whose writer no longer runs - a crashed or
    /// killed run - is removed at startup; one a running app still uses is
    /// kept.
    #[test]
    fn the_sweep_removes_keys_whose_writer_is_gone() {
        let dir = temp_path("tunnel-keys-sweep");
        let live = TransientIdentityFile::write_in(&dir, "t-live", "LIVE").unwrap();
        let orphan = dir.join("4000000-t-gone-0.pem");
        std::fs::write(&orphan, "ORPHAN").unwrap();
        let unnamed = dir.join("stray.pem");
        std::fs::write(&unnamed, "STRAY").unwrap();
        let this_process = std::process::id();

        let removed = sweep_keys(&dir, |pid| pid == this_process);
        assert_eq!(removed, 2, "the orphan and the unattributable file");
        assert!(!orphan.exists());
        assert!(!unnamed.exists());
        assert!(live.path().exists(), "a running writer keeps its key");
    }
}
