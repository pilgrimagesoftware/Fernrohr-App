//! Constants for tunnels: SSH and command tunnel readiness, timeouts, and the
//! keychain service their secrets are stored under. Re-exported from `consts`.

use std::time::Duration;

/// `SshTransport::connect` readiness probe: how long to keep retrying a local TCP
/// dial to the forwarded port before giving up and reporting a timeout.
pub(crate) const SSH_READINESS_PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// `SshTransport::connect` readiness probe: delay between failed dial attempts.
pub(crate) const SSH_READINESS_POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Security pass 2, S10: how long `ssh` must keep running after the local port
/// first answers before the forward counts as up. `ssh` binds the port only
/// after it authenticates and exits at once if that bind fails
/// (`ExitOnForwardFailure`), so an answer from a process that took the port
/// first is followed by ssh's exit - caught here when auth was quick, and by
/// the next health check when it wasn't.
pub(crate) const SSH_READINESS_SETTLE: Duration = Duration::from_millis(500);

/// A command tunnel's default startup timeout: how long its command has to start
/// listening on the local port. Vendor CLIs that open an IAP session can take a while.
pub(crate) const COMMAND_TUNNEL_STARTUP_TIMEOUT_SECS: u64 = 30;
/// How often a starting command tunnel's local port is dialled to see if it's ready.
pub(crate) const COMMAND_TUNNEL_POLL_INTERVAL: Duration = Duration::from_millis(250);
/// How long a stopping command tunnel's process group has between `SIGTERM` and
/// `SIGKILL`.
pub(crate) const COMMAND_TUNNEL_STOP_GRACE: Duration = Duration::from_secs(3);
/// `manual-confirmation-tunnels` D5: how long a manual tunnel's reachability
/// shortcut waits for the API server to accept a TCP connection before it asks the
/// user instead.
pub(crate) const MANUAL_TUNNEL_PROBE_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a starting command tunnel's command must print nothing more after what
/// looks like a credentials or yes/no prompt, left without a newline as prompts are,
/// before it's taken as waiting for input (#423).
pub(crate) const COMMAND_TUNNEL_PROMPT_QUIET: Duration = Duration::from_secs(1);
/// The same, for prompt-like text that did end its line. Real prompts rarely do, and
/// a tool that prints a question, takes its default since no one can answer, then
/// works quietly a while (generating a key, say) mustn't be stopped for it.
pub(crate) const COMMAND_TUNNEL_PROMPT_LINE_QUIET: Duration = Duration::from_secs(5);
/// How many transient startup failures in a row (the command exiting, its port
/// still held) a command tunnel retries before its first ready, before giving up
/// and reporting the last one. Retries are spaced by the supervisor's backoff.
pub(crate) const COMMAND_TUNNEL_STARTUP_ATTEMPTS: u32 = 3;
/// How many of a command tunnel's most recent output lines a failure reason carries.
pub(crate) const COMMAND_TUNNEL_OUTPUT_LINES: usize = 50;

/// `keyring` service name for tunnel secrets (`account` is the tunnel id). A distinct
/// service from `keychain.rs`'s smoke-test constant so a spike credential never
/// collides with a real tunnel's stored key.
pub(crate) const TUNNEL_KEYCHAIN_SERVICE: &str = "com.pilgrimagesoftware.fernrohr.tunnels";
