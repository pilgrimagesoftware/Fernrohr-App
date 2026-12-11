//! Section 3.1 of the tunnel-subsystem change: `SshTunnel`, the `ManagedForward`
//! implementation that shells out to the system `ssh` client to hold open
//! `ssh -N -L <local>:<remote_host>:<remote_port> [-J ...] user@bastion`.
//!
//! This module owns spawning and supervising the child; `ForwardSupervisor` (section
//! 2.3) owns the retry state machine via the [`ForwardTransport`] impl below.
//! Readiness-by-probe and distinct auth/bind failure reasons are section 3.2; jump-host
//! chain coverage is section 3.3. Section 3.4 (this module plus [`crate::pidfile`])
//! covers process-group cleanup: `ssh -J` resolves each jump hop through a *separate*
//! `ssh` subprocess (see `SshTunnelConfig::ssh_config_file`'s doc comment), so
//! `kill_on_drop` alone - which only signals the direct child pid - leaves those hop
//! processes running. `ssh` is spawned into its own process group (`process_group(0)`,
//! unix-only) so the whole tree can be torn down with one `killpg`-equivalent signal.

use crate::consts::{
    SSH_READINESS_POLL_INTERVAL, SSH_READINESS_PROBE_TIMEOUT, SSH_READINESS_SETTLE,
};
use crate::ssh_path::require_ssh_on_path;
use crate::util::pidfile;
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use tokio::io::AsyncReadExt;
use tokio::process::{Child, Command};

/// Everything needed to hold open one `ssh -L` forward. `identity_file` and
/// `known_hosts_file` are paths, not secrets themselves - the actual key material stays
/// on disk (or, once section 5.2 lands, is written to a transient file from the
/// keychain) rather than passing through this struct.
#[derive(Clone, Debug)]
pub struct SshTunnelConfig {
    pub bastion_user: String,
    pub bastion_host: String,
    pub bastion_port: u16,
    /// Extra `user@host[:port]` hops for `-J`, nearest-to-target last. Section 3.3.
    pub jump_hosts: Vec<String>,
    pub remote_host: String,
    pub remote_port: u16,
    pub local_port: u16,
    /// Present when a secret (private key) is configured for this tunnel - selects
    /// `BatchMode=yes` so a misconfigured or passphrase-protected key fails fast
    /// instead of `ssh` blocking on an interactive prompt no one can answer.
    pub identity_file: Option<PathBuf>,
    /// Overrides `UserKnownHostsFile`/`StrictHostKeyChecking` for tests against a
    /// throwaway local sshd; production tunnels leave this `None` and get ssh's normal
    /// known-hosts behavior.
    pub known_hosts_file: Option<PathBuf>,
    /// Test-only `-F <path>` config file override for the spawned `ssh`. `-J` hops are
    /// not driven by this struct's own `-o` flags: OpenSSH resolves each `-J` hop by
    /// launching a *separate* `ssh` subprocess (`ProxyCommand=ssh ... -W %h:%p <hop>`)
    /// that, by default, re-resolves `~/.ssh/config` from the real user's home
    /// directory (via the password database, not the `$HOME` env var, so overriding
    /// `$HOME` on the child process has no effect) - confirmed by tracing a real `-J`
    /// connection with `-vvv`. `-F`, unlike `$HOME`, is passed through verbatim to that
    /// nested subprocess, so it is the only override that reaches a `-J` hop. Production
    /// tunnels rely on the user's real `~/.ssh/config` already trusting the jump hosts,
    /// so this stays `None`; the section 3.3 chain test points it at a scratch config
    /// aliasing the jump hop to the throwaway key and known_hosts file.
    pub ssh_config_file: Option<PathBuf>,
}

/// The address every forward listens on and the readiness probe dials.
const LOOPBACK: &str = "127.0.0.1";

impl SshTunnelConfig {
    fn jump_flag(&self) -> Option<String> {
        (!self.jump_hosts.is_empty()).then(|| self.jump_hosts.join(","))
    }

    fn bastion_target(&self) -> String {
        format!("{}@{}", self.bastion_user, self.bastion_host)
    }

    /// The `-L` spec, bound to loopback explicitly: without a bind address ssh
    /// binds as `GatewayPorts` says, and a user's `GatewayPorts yes` would put
    /// the tunnelled API server on every interface. The readiness probe dials
    /// the same address.
    ///
    /// An IPv6 remote host is bracketed, as ssh's `-L` syntax needs.
    fn forward_spec(&self) -> String {
        let remote_host = if self.remote_host.contains(':') {
            format!("[{}]", self.remote_host)
        } else {
            self.remote_host.clone()
        };
        format!(
            "{LOOPBACK}:{}:{remote_host}:{}",
            self.local_port, self.remote_port
        )
    }

    /// Builds the argument list documented in task 3.1: an optional test-only `-F`
    /// config override first, then `-N -L ...`, an optional `-J` chain,
    /// `ExitOnForwardFailure`/`ServerAliveInterval` always, `BatchMode` only when a key
    /// is configured, and the test-only known-hosts override when set.
    fn args(&self) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(config_file) = &self.ssh_config_file {
            args.push("-F".to_string());
            args.push(config_file.display().to_string());
        }
        args.extend([
            "-N".to_string(),
            "-L".to_string(),
            self.forward_spec(),
            "-p".to_string(),
            self.bastion_port.to_string(),
            "-o".to_string(),
            "ExitOnForwardFailure=yes".to_string(),
            "-o".to_string(),
            "ServerAliveInterval=15".to_string(),
        ]);

        if let Some(jump) = self.jump_flag() {
            args.push("-J".to_string());
            args.push(jump);
        }

        if let Some(identity_file) = &self.identity_file {
            args.push("-o".to_string());
            args.push("BatchMode=yes".to_string());
            args.push("-i".to_string());
            args.push(identity_file.display().to_string());
        }

        if let Some(known_hosts) = &self.known_hosts_file {
            args.push("-o".to_string());
            args.push(format!("UserKnownHostsFile={}", known_hosts.display()));
            args.push("-o".to_string());
            args.push("StrictHostKeyChecking=yes".to_string());
        }

        // `--` ends ssh's options: a user or host that starts with `-` stays the
        // destination rather than being read as one (`-oProxyCommand=...`).
        args.push("--".to_string());
        args.push(self.bastion_target());
        args
    }

    /// Task 4.3 of `tunnel-management-ui`: the argv the Tunnels window's Test button
    /// spawns - the same bastion-reaching options [`Self::args`] builds (`-F`, `-p`,
    /// `-J`, identity, known-hosts), minus the `-N -L` forward, plus `-o
    /// BatchMode=yes -o ConnectTimeout=15` so a bad key or an unreachable bastion
    /// fails fast rather than hanging on a prompt, and a trailing remote command
    /// (`true`) so the test actually opens a session rather than just resolving a
    /// `-J` hop. Design.md decision 7: never forwards a port, so this never touches
    /// `ForwardRegistry` - there is nothing here for it to acquire.
    pub(crate) fn test_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(config_file) = &self.ssh_config_file {
            args.push("-F".to_string());
            args.push(config_file.display().to_string());
        }
        args.extend([
            "-p".to_string(),
            self.bastion_port.to_string(),
            "-o".to_string(),
            "BatchMode=yes".to_string(),
            "-o".to_string(),
            "ConnectTimeout=15".to_string(),
        ]);

        if let Some(jump) = self.jump_flag() {
            args.push("-J".to_string());
            args.push(jump);
        }

        if let Some(identity_file) = &self.identity_file {
            args.push("-i".to_string());
            args.push(identity_file.display().to_string());
        }

        if let Some(known_hosts) = &self.known_hosts_file {
            args.push("-o".to_string());
            args.push(format!("UserKnownHostsFile={}", known_hosts.display()));
            args.push("-o".to_string());
            args.push("StrictHostKeyChecking=yes".to_string());
        }

        args.push("--".to_string());
        args.push(self.bastion_target());
        args.push("true".to_string());
        args
    }
}

/// Kills a forward that never became ready: its whole process group, so a
/// `-J` hop dies with it (security review 2026-12-11 S6), then the child.
fn kill_forward(child: &mut tokio::process::Child) {
    if let Some(pid) = child.id() {
        pidfile::kill_process_group(pid);
    }
    let _ = child.start_kill();
}

/// Whether a `-J` entry has a hop (`[user@]host[:port]`) whose user or host
/// starts with `-`, which ssh, or the nested ssh it runs for the hop, could
/// read as an option. An entry is split on `,` first: the entries are joined
/// into one `-J` value that ssh splits the same way, so a hand-edited
/// `ops@hop,-oX` is two hops. The tunnel editor refuses one, and nothing
/// spawns `ssh` with one.
pub(crate) fn is_option_like_jump_host(entry: &str) -> bool {
    entry.split(',').any(|hop| {
        let hop = hop.trim();
        hop.starts_with('-') || parse_hop(hop).1.starts_with('-')
    })
}

/// One `-J` hop, `[user@]host[:port]`, as its user and host, the way ssh
/// reads it: the user is everything before the last `@` (a user may hold
/// one), and the port goes only from a bracketed or single-colon host, so a
/// bare IPv6 address stays whole. Split a `-J` entry on `,` first.
pub(crate) fn parse_hop(hop: &str) -> (Option<&str>, &str) {
    let hop = hop.trim();
    let (user, rest) = match hop.rsplit_once('@') {
        Some((user, rest)) => (Some(user), rest),
        None => (None, hop),
    };
    let host = if let Some(bracketed) = rest.strip_prefix('[') {
        bracketed
            .split_once(']')
            .map_or(bracketed, |(host, _)| host)
    } else if rest.matches(':').count() == 1 {
        rest.split_once(':').map_or(rest, |(host, _)| host)
    } else {
        rest
    };
    (user, host)
}

impl SshTunnelConfig {
    /// Refuses a config whose `-J` chain has an option-like hop - for a tunnel
    /// saved before the editor checked, or edited by hand.
    fn check_jump_hosts(&self) -> Result<(), String> {
        match self
            .jump_hosts
            .iter()
            .find(|hop| is_option_like_jump_host(hop))
        {
            Some(hop) => Err(format!(
                "jump host {hop:?} starts with '-', which ssh would read as an option"
            )),
            None => Ok(()),
        }
    }
}

/// Task 4.3: runs the Tunnels window's connectivity test - spawns `ssh` with
/// [`SshTunnelConfig::test_args`] and awaits its exit, classifying a failure the same
/// way a real tunnel's `connect` does. Never spawns through `ForwardRegistry` and
/// never supervises or retries: one `ssh` process, one outcome.
pub async fn test_connection(config: &SshTunnelConfig) -> Result<(), String> {
    config.check_jump_hosts()?;
    let ssh_path = require_ssh_on_path()?;

    let output = Command::new(ssh_path)
        .args(config.test_args())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|err| format!("failed to spawn ssh: {err}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(classify_exit_failure(
            output.status,
            &String::from_utf8_lossy(&output.stderr),
        ))
    }
}

/// The [`crate::forward::supervisor::ForwardTransport`] `SshTunnel` plugs into
/// `ForwardSupervisor`: `connect` spawns the child, `health_check` confirms it's still
/// running. A distinct exit reason per failure mode is section 3.2.
pub struct SshTransport {
    config: SshTunnelConfig,
    child: Option<Child>,
    /// Set once `connect` spawns a child; recorded so `Drop` can `killpg` the whole
    /// process group (not just the direct child) and remove the pidfile that lets a
    /// future app startup sweep this forward if the process crashes first. Section 3.4.
    pidfile: Option<pidfile::PidFile>,
    /// Where `pidfile`'s pid is recorded for the tunnel that owns this transport.
    pid_slot: pidfile::PidSlot,
}

impl SshTransport {
    pub fn new(config: SshTunnelConfig) -> Self {
        Self {
            config,
            child: None,
            pidfile: None,
            pid_slot: pidfile::PidSlot::default(),
        }
    }

    /// Records the pid of each `ssh` this transport spawns in `slot`, while it runs.
    pub fn with_pid_slot(mut self, slot: pidfile::PidSlot) -> Self {
        self.pid_slot = slot;
        self
    }

    /// The spawned child's pid, once `connect` has run. Test-only: lets
    /// `sshd_integration`'s section 3.4 test confirm the whole process group (direct
    /// child plus any `-J` hop, which inherits the same group) is gone after `Drop`.
    #[cfg(test)]
    pub(crate) fn child_pid(&self) -> Option<u32> {
        self.child.as_ref().and_then(|child| child.id())
    }
}

impl Drop for SshTransport {
    /// `kill_on_drop(true)` on the `Command` below only signals the direct `ssh` pid;
    /// a `-J` jump-host hop runs as a separate `ssh` subprocess in the same process
    /// group (see `process_group(0)` in `connect`) that would otherwise survive. Kill
    /// the whole group here and drop the pidfile so a startup sweep never sees it.
    fn drop(&mut self) {
        if let Some(child) = self.child.as_ref()
            && let Some(pid) = child.id()
        {
            pidfile::kill_process_group(pid);
        }
    }
}

/// Whether something accepts a connection on `local_port` on loopback.
async fn port_answers(local_port: u16) -> bool {
    tokio::net::TcpStream::connect((LOOPBACK, local_port))
        .await
        .is_ok()
}

impl crate::forward::supervisor::ForwardTransport for SshTransport {
    /// Declares the forward ready only once the local port actually accepts a
    /// connection, polling at [`SSH_READINESS_POLL_INTERVAL`] up to
    /// [`SSH_READINESS_PROBE_TIMEOUT`]. If `ssh` exits before that (auth rejected,
    /// remote bind refused, ...) the failure reason is classified from its stderr so
    /// callers can tell an auth failure from a bind failure - see
    /// `classify_exit_failure`.
    async fn connect(&mut self) -> Result<(), String> {
        self.config.check_jump_hosts()?;
        let local_port = self.config.local_port;
        // The allocator released the port before ssh binds it. Anything
        // already answering there isn't ours, and the readiness probe below
        // would take it for the forward.
        if port_answers(local_port).await {
            return Err(format!(
                "local port {local_port} is already in use by another process"
            ));
        }
        let ssh_path = require_ssh_on_path()?;

        let mut command = Command::new(ssh_path);
        command
            .args(self.config.args())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        // Put ssh in its own process group (pgid = its own pid) so a -J jump-host hop,
        // which runs as a separate ssh subprocess inheriting this group, can be torn
        // down in one signal rather than surviving the direct child's death. Unix only;
        // there is no Windows job-object equivalent wired up here yet.
        #[cfg(unix)]
        command.process_group(0);

        let mut child = command
            .spawn()
            .map_err(|err| format!("failed to spawn ssh: {err}"))?;
        let mut stderr = child.stderr.take().expect("stderr was piped above");

        if let Some(pid) = child.id() {
            self.pidfile = pidfile::PidFile::write(pid)
                .ok()
                .map(|file| file.owned_by(&self.pid_slot));
        }

        let deadline = tokio::time::Instant::now() + SSH_READINESS_PROBE_TIMEOUT;
        let exit_status = loop {
            // Whether ssh is still running comes first, and again after the
            // port answers: an ssh that exited (`ExitOnForwardFailure`) never
            // made the forward, so whatever answered is someone else's.
            match child.try_wait() {
                Ok(None) => {}
                Ok(Some(status)) => break Some(status),
                Err(err) => {
                    kill_forward(&mut child);
                    self.pidfile = None;
                    return Err(format!("failed to check ssh child status: {err}"));
                }
            }
            if port_answers(local_port).await {
                // ssh must outlive the answer by a moment: one that failed to
                // bind (someone else holds the port) exits right after auth.
                // A squatter answering during a slower auth isn't caught here;
                // ssh's exit then fails the next health check (S10).
                tokio::time::sleep(SSH_READINESS_SETTLE).await;
                match child.try_wait() {
                    Ok(None) => break None,
                    Ok(Some(status)) => break Some(status),
                    Err(err) => {
                        kill_forward(&mut child);
                        self.pidfile = None;
                        return Err(format!("failed to check ssh child status: {err}"));
                    }
                }
            }

            if tokio::time::Instant::now() >= deadline {
                kill_forward(&mut child);
                let _ = child.wait().await;
                self.pidfile = None;
                return Err("timed out waiting for the local forward to become ready".to_string());
            }

            tokio::time::sleep(SSH_READINESS_POLL_INTERVAL).await;
        };

        let Some(status) = exit_status else {
            self.child = Some(child);
            return Ok(());
        };

        self.pidfile = None;
        let mut stderr_output = String::new();
        let _ = stderr.read_to_string(&mut stderr_output).await;
        Err(classify_exit_failure(status, &stderr_output))
    }

    async fn health_check(&mut self) -> Result<(), String> {
        let Some(child) = self.child.as_mut() else {
            return Err("ssh child was never spawned".to_string());
        };

        match child.try_wait() {
            Ok(None) => Ok(()),
            Ok(Some(status)) => {
                self.child = None;
                self.pidfile = None;
                Err(format!("ssh exited: {status}"))
            }
            Err(err) => Err(format!("failed to check ssh child status: {err}")),
        }
    }
}

/// `ssh`'s own wording for each failure mode is stable enough to match on: publickey/
/// password rejection always says "Permission denied", and both `ExitOnForwardFailure`
/// bind failures ("cannot listen to port", "Address already in use") and remote refusal
/// ("forwarding request failed") name forwarding explicitly.
fn classify_exit_failure(status: ExitStatus, stderr_output: &str) -> String {
    let lower = stderr_output.to_lowercase();

    if lower.contains("permission denied") || lower.contains("authentication failed") {
        return format!("ssh authentication failed: {}", stderr_output.trim());
    }

    if lower.contains("cannot listen")
        || lower.contains("address already in use")
        || lower.contains("forwarding request failed")
        || lower.contains("bind:")
    {
        return format!("ssh forward failed to bind: {}", stderr_output.trim());
    }

    if stderr_output.trim().is_empty() {
        format!("ssh exited before the forward came up: {status}")
    } else {
        format!(
            "ssh exited before the forward came up: {status}: {}",
            stderr_output.trim()
        )
    }
}

mod handle;
pub use handle::SshTunnel;
pub(crate) use handle::{TransientIdentityFile, sweep_stale_keys};

#[cfg(test)]
mod tests;

#[cfg(all(test, unix))]
mod sshd_integration;
