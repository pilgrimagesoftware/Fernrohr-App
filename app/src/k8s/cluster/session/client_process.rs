//! Which client launched an agent's MCP adapter (App#490), as the kernel tells
//! it: [`ClientProcess`].

use crate::util::process_facts;

/// The longest a process name is shown; the kernel keeps 15-32 bytes anyway.
const MAX_PROCESS_NAME_CHARS: usize = 32;

/// The process that launched an agent's MCP adapter - the MCP client, or a
/// gateway in front of it - by process id and start time. Read from the kernel
/// ([`Self::launcher_of`] the adapter's socket peer), never reported by the
/// adapter: taking back a lingering hold skips the user's approval, so a
/// client must not be able to claim another's. The start time keeps a later
/// process that reuses the pid from passing as the same client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClientProcess {
    pid: u32,
    started: u64,
}

impl ClientProcess {
    /// The process that launched `adapter` (a pid the kernel named as the
    /// socket's peer), unless there's no real launcher: one that already
    /// exited leaves the adapter to init or launchd (pid 1), or to a
    /// subreaper such as `systemd --user`, which adopts every orphan and so
    /// would make unrelated adapters one "client" (security pass 2, S8).
    pub fn launcher_of(adapter: u32) -> Option<Self> {
        let parent = process_facts::read(adapter)?.parent;
        if parent <= 1 {
            return None;
        }
        let facts = process_facts::read(parent)?;
        if is_init_like(&facts.name) {
            return None;
        }
        Some(Self {
            pid: parent,
            started: facts.started,
        })
    }

    /// How the user is shown this client: its process name and pid, such as
    /// `claude (pid 4242)`. The name is the process's own and only a label,
    /// cleaned as a client's reported name is ([`crate::util::label::clean`]),
    /// so it can't render as another process's.
    /// `None` once the process has exited.
    pub fn label(self) -> Option<String> {
        let facts = process_facts::read(self.pid).filter(|facts| facts.started == self.started)?;
        let name = crate::util::label::clean(&facts.name, MAX_PROCESS_NAME_CHARS);
        Some(format!("{name} (pid {})", self.pid))
    }

    /// `pid` as it runs now, with its start time.
    pub(crate) fn of(pid: u32) -> Option<Self> {
        let started = process_facts::read(pid)?.started;
        Some(Self { pid, started })
    }

    /// Whether this same process still runs: the pid is live and started when
    /// this one did.
    pub(super) fn is_running(self) -> bool {
        Self::of(self.pid) == Some(self)
    }

    /// This test process, as a client.
    #[cfg(test)]
    pub(crate) fn this_process() -> Self {
        Self::of(std::process::id()).expect("this process is visible")
    }

    /// A made-up client, for tests that only count clients apart.
    #[cfg(test)]
    pub(crate) fn for_test(pid: u32, started: u64) -> Self {
        Self { pid, started }
    }

    /// A process with this test process's pid that started at another time -
    /// one that has exited, its pid since reused.
    #[cfg(test)]
    pub(crate) fn exited() -> Self {
        Self {
            pid: std::process::id(),
            started: u64::MAX,
        }
    }
}

/// Whether a process named `name` adopts orphans rather than launching
/// clients: init, launchd, or a service manager acting as a subreaper.
fn is_init_like(name: &str) -> bool {
    matches!(name, "init" | "systemd" | "launchd")
}

#[cfg(test)]
mod tests {
    use super::{ClientProcess, is_init_like};

    /// Security pass 2, S8: the dialog names the client by process name and
    /// pid; once it has exited, it has no label.
    #[test]
    fn a_running_client_is_labelled_by_name_and_pid() {
        let label = ClientProcess::this_process()
            .label()
            .expect("this process runs");
        assert!(
            label.ends_with(&format!("(pid {})", std::process::id())),
            "{label}"
        );
        assert_eq!(ClientProcess::exited().label(), None);
    }

    /// S8: a subreaper or init adopts orphans, so it is no client.
    #[test]
    fn init_and_service_managers_are_no_client() {
        for name in ["init", "systemd", "launchd"] {
            assert!(is_init_like(name), "{name}");
        }
        assert!(!is_init_like("claude"));
        assert!(!is_init_like("systemd-run-wrapper"));
    }
}
