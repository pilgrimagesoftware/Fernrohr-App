//! ssh's stderr during and after `connect` (security review 2026-12-11 S8).
//!
//! ssh runs with `-v`, so a forward counts as ready only once ssh itself
//! reports listening on the local port ("Local forwarding listening on ...
//! port N."), not merely once something answers there. A local process that
//! binds the port while ssh is still authenticating would answer too, and
//! receive the API traffic - bearer tokens included - meant for the cluster.
//!
//! The watcher also keeps ssh's own lines (not its `debug` ones) to classify
//! a failure, and keeps draining once the forward is up: `-v` logs every
//! channel, and a full pipe would block ssh.

use std::collections::VecDeque;
use std::process::ExitStatus;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::ChildStderr;
use tokio::sync::watch;

use super::LOOPBACK;

/// How many of ssh's own lines, the latest, are kept for a failure message.
const KEPT_LINES: usize = 64;

/// How long a failure waits for ssh's last lines once it has exited.
const DRAIN_AFTER_EXIT: Duration = Duration::from_secs(1);

/// The task reading one ssh's stderr. Dropping it stops the task.
pub(super) struct StderrWatch {
    listening: watch::Receiver<bool>,
    kept: Arc<parking_lot::Mutex<VecDeque<String>>>,
    task: tokio::task::JoinHandle<()>,
}

impl StderrWatch {
    /// Starts reading `stderr`, watching for the line that says ssh listens
    /// on `local_port`.
    pub(super) fn spawn(stderr: ChildStderr, local_port: u16) -> Self {
        let (listened, listening) = watch::channel(false);
        let kept = Arc::new(parking_lot::Mutex::new(VecDeque::new()));
        let task = tokio::spawn({
            let kept = Arc::clone(&kept);
            async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if is_listening_line(&line, local_port) {
                        let _ = listened.send(true);
                    } else if !line.starts_with("debug") {
                        let mut kept = kept.lock();
                        if kept.len() == KEPT_LINES {
                            kept.pop_front();
                        }
                        kept.push_back(line);
                    }
                }
            }
        });
        Self {
            listening,
            kept,
            task,
        }
    }

    /// Whether ssh has said it listens on the local port.
    pub(super) fn listening(&self) -> bool {
        *self.listening.borrow()
    }

    /// ssh's own lines, once its stderr closes - it has exited - or after
    /// [`DRAIN_AFTER_EXIT`].
    pub(super) async fn output(&mut self) -> String {
        let _ = tokio::time::timeout(DRAIN_AFTER_EXIT, &mut self.task).await;
        self.kept
            .lock()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl Drop for StderrWatch {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Whether `line` is, exactly, ssh's `-v` report that its local forward
/// listens on loopback `port`: `debug1: Local forwarding listening on
/// 127.0.0.1 port 8080.` Exact, so a bastion's banner merely containing it
/// doesn't count (review of #528, N4).
pub(super) fn is_listening_line(line: &str, port: u16) -> bool {
    line.trim_end() == format!("debug1: Local forwarding listening on {LOOPBACK} port {port}.")
}

/// A failure reason from ssh's exit `status` and its own stderr lines: an
/// auth failure, a bind failure, or ssh exiting before the forward came up.
pub(super) fn classify_exit_failure(status: ExitStatus, stderr_output: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::is_listening_line;

    #[test]
    fn only_the_listening_line_for_this_port_counts() {
        let line = "debug1: Local forwarding listening on 127.0.0.1 port 8080.";
        assert!(is_listening_line(line, 8080));
        assert!(!is_listening_line(line, 808));
        assert!(!is_listening_line(line, 18080));
        assert!(!is_listening_line(
            "debug1: Local connections to LOCALHOST:8080 forwarded to remote address x:443",
            8080
        ));
        assert!(!is_listening_line(
            "banner: debug1: Local forwarding listening on 127.0.0.1 port 8080.",
            8080
        ));
        assert!(!is_listening_line(
            "debug1: Local forwarding listening on 0.0.0.0 port 8080.",
            8080
        ));
    }
}
