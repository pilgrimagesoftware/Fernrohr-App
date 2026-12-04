//! Which client launched an agent's MCP adapter (App#490), as the kernel tells
//! it: [`ClientProcess`].

use crate::util::process_facts;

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
    /// exited leaves the adapter to init or launchd (pid 1).
    pub fn launcher_of(adapter: u32) -> Option<Self> {
        let parent = process_facts::read(adapter)?.parent;
        if parent <= 1 {
            return None;
        }
        Self::of(parent)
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
