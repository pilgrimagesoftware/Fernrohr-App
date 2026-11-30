//! Two facts about another process, read from the kernel: its parent, and
//! when it started. The MCP server uses them to tell which client launched an
//! adapter (App#490): the adapter's socket peer is the adapter, its parent is
//! the client, and the start time tells that client from a later process that
//! reuses its pid.
//!
//! macOS reads `proc_pidinfo(PROC_PIDTBSDINFO)`; Linux reads `/proc/<pid>/stat`.
//! Elsewhere there are no facts, so no client is ever recognised.

/// What [`read`] knows about a process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProcessFacts {
    /// The parent's process id.
    pub(crate) parent: u32,
    /// When it started, in a unit fixed per platform (microseconds since the
    /// epoch on macOS, clock ticks since boot on Linux). Only compared.
    pub(crate) started: u64,
}

/// `pid`'s parent and start time, or `None` if no such process is visible.
#[cfg(target_os = "macos")]
pub(crate) fn read(pid: u32) -> Option<ProcessFacts> {
    let pid = i32::try_from(pid).ok()?;
    let size = i32::try_from(std::mem::size_of::<libc::proc_bsdinfo>()).ok()?;
    let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    // SAFETY: `info` is a writable buffer of `size` bytes, exactly one
    // `proc_bsdinfo`, which is what PROC_PIDTBSDINFO fills; the call writes at
    // most `size` bytes into it and returns how many it wrote.
    let written = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if written != size {
        return None;
    }
    // SAFETY: `proc_bsdinfo` is plain integers and byte arrays, so the zeroed
    // buffer was already a valid value, and the call filled all of it.
    let info = unsafe { info.assume_init() };
    Some(ProcessFacts {
        parent: info.pbi_ppid,
        started: info
            .pbi_start_tvsec
            .saturating_mul(1_000_000)
            .saturating_add(info.pbi_start_tvusec),
    })
}

/// `pid`'s parent and start time, or `None` if no such process is visible.
#[cfg(target_os = "linux")]
pub(crate) fn read(pid: u32) -> Option<ProcessFacts> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    parse_stat(&stat)
}

/// `/proc/<pid>/stat`'s parent (field 4) and start time (field 22). The
/// command name (field 2) is in parentheses and may hold spaces or `)`, so the
/// fields are counted from after its last `)`.
#[cfg(any(target_os = "linux", test))]
fn parse_stat(stat: &str) -> Option<ProcessFacts> {
    let after_name = &stat[stat.rfind(')')? + 1..];
    let fields: Vec<&str> = after_name.split_whitespace().collect();
    // `fields[0]` is field 3, the state.
    Some(ProcessFacts {
        parent: fields.get(1)?.parse().ok()?,
        started: fields.get(19)?.parse().ok()?,
    })
}

/// No process facts on this platform.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub(crate) fn read(_pid: u32) -> Option<ProcessFacts> {
    None
}

#[cfg(test)]
mod tests;
