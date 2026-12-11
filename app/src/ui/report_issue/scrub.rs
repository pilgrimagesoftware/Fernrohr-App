//! What a report's attached log tail goes through before it is shown or sent
//! (security pass 2, S5). The issue is public, so the tail is scrubbed of
//! credentials ([`crate::util::redact`]) and of the names that would identify
//! the reporter's infrastructure - kubeconfig contexts, clusters and users, API
//! server hosts, and tunnel bastions - each replaced by a placeholder
//! (`context-1`, `host-2`) that stays the same throughout one report. A browser
//! report can't carry text, so the scrubbed tail is also saved to a private
//! file for the reporter to attach instead of the raw log ([`save_copy`]).
//! Owns the scrubbing and that copy; when the log is read and shown is the
//! window's.

use crate::config::tunnels::TunnelConfig;
use crate::util::private_files;
use kube::config::Kubeconfig;
use std::path::PathBuf;

/// The names a log tail is scrubbed of, each with its placeholder, longest
/// first so a name is never replaced inside a longer one.
#[derive(Debug, Default)]
pub(super) struct Names {
    replacements: Vec<(String, String)>,
}

/// One kind of name and the placeholder stem it is numbered under.
#[derive(Clone, Copy)]
enum Kind {
    Context,
    Cluster,
    User,
    Host,
}

impl Kind {
    fn stem(self) -> &'static str {
        match self {
            Self::Context => "context",
            Self::Cluster => "cluster",
            Self::User => "user",
            Self::Host => "host",
        }
    }
}

impl Names {
    /// The names in the user's kubeconfig and tunnels, read now. Blocking file
    /// reads: call off the main thread. Tests read nothing, so a test log is
    /// never scrubbed of a name from the machine running it.
    ///
    /// Fails closed: a kubeconfig that exists but can't be read - half
    /// written, unparsable, a bad `KUBECONFIG` path - is an error, since a
    /// tail scrubbed without its names would go to a public issue with every
    /// context and host in it (security review 2026-12-11 S3).
    pub(super) fn read() -> Result<Self, String> {
        #[cfg(test)]
        return Ok(Self::default());
        #[cfg(not(test))]
        {
            let kubeconfig = kubeconfig_names(Kubeconfig::read(), kubeconfig_present())?;
            let tunnels_path = crate::util::paths::preference_dir().join("tunnels.toml");
            let tunnels = crate::tunnel::store::TunnelStore::new(tunnels_path).list();
            Ok(Self::collect(kubeconfig.as_ref(), &tunnels))
        }
    }

    /// The names in `kubeconfig` and `tunnels`. A name seen twice - a context
    /// and its cluster are often called the same - keeps its first placeholder.
    pub(super) fn collect(
        kubeconfig: Option<&Kubeconfig>,
        tunnels: &[(String, TunnelConfig)],
    ) -> Self {
        let mut found: Vec<(Kind, String)> = Vec::new();
        if let Some(kubeconfig) = kubeconfig {
            found.extend(
                kubeconfig
                    .contexts
                    .iter()
                    .map(|c| (Kind::Context, c.name.clone())),
            );
            for cluster in &kubeconfig.clusters {
                found.push((Kind::Cluster, cluster.name.clone()));
                let server = cluster.cluster.as_ref().and_then(|c| c.server.as_deref());
                found.extend(server.and_then(server_host).map(|host| (Kind::Host, host)));
            }
            found.extend(
                kubeconfig
                    .auth_infos
                    .iter()
                    .map(|a| (Kind::User, a.name.clone())),
            );
        }
        for (_, tunnel) in tunnels {
            found.push((Kind::Host, tunnel.bastion_host.clone()));
            found.push((Kind::User, tunnel.bastion_user.clone()));
            for hop in &tunnel.jump_hosts {
                let (user, host) = jump_parts(hop);
                found.extend(user.map(|user| (Kind::User, user)));
                found.push((Kind::Host, host));
            }
        }
        let mut counts = [0usize; 4];
        let mut replacements: Vec<(String, String)> = Vec::new();
        for (kind, name) in found {
            if name.is_empty() || replacements.iter().any(|(seen, _)| *seen == name) {
                continue;
            }
            let count = &mut counts[kind as usize];
            *count += 1;
            replacements.push((name, format!("{}-{count}", kind.stem())));
        }
        replacements.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        Self { replacements }
    }

    /// `text` with credentials redacted and every known name replaced by its
    /// placeholder, where it stands as a whole name - not inside a longer word
    /// (`prod` in `production` stays).
    pub(super) fn scrub(&self, text: &str) -> String {
        self.replacements.iter().fold(
            crate::util::redact::redact(text),
            |text, (name, placeholder)| replace_whole(&text, name, placeholder),
        )
    }
}

/// What a kubeconfig read gives the scrub: its names, none when there is no
/// kubeconfig at all (`present` false - nothing to leak), or an error when
/// one exists but couldn't be read.
pub(super) fn kubeconfig_names<E: std::fmt::Display>(
    read: Result<Kubeconfig, E>,
    present: bool,
) -> Result<Option<Kubeconfig>, String> {
    match read {
        Ok(kubeconfig) => Ok(Some(kubeconfig)),
        Err(_) if !present => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Whether the user has a kubeconfig to read: `KUBECONFIG` names one, or
/// the default `~/.kube/config` exists.
#[cfg_attr(test, allow(dead_code))] // `Names::read` reads nothing in tests
fn kubeconfig_present() -> bool {
    std::env::var_os("KUBECONFIG").is_some_and(|paths| !paths.is_empty())
        || dirs::home_dir().is_some_and(|home| home.join(".kube").join("config").exists())
}

/// Saves `scrubbed` to a new private file, named after this process so
/// startup removes it once the process is gone ([`sweep_stale_copies`]).
pub(super) fn save_copy(scrubbed: &str) -> std::io::Result<PathBuf> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = copies_dir();
    private_files::create_private_dir(&dir)?;
    let path = dir.join(format!(
        "{}-{}-fernrohr-log.txt",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::io::Write::write_all(
        &mut private_files::private_file(&path)?,
        scrubbed.as_bytes(),
    )?;
    Ok(path)
}

/// Removes the scrubbed copies of earlier runs. Called at startup.
pub(crate) fn sweep_stale_copies() -> usize {
    private_files::sweep(&copies_dir(), |entry| {
        private_files::writer_pid(entry).is_some_and(private_files::process_alive)
    })
}

/// Where scrubbed copies are saved: the cache dir, or a scratch dir in tests.
fn copies_dir() -> PathBuf {
    #[cfg(test)]
    return crate::util::test_paths::temp_path("report-logs");
    #[cfg(not(test))]
    crate::util::paths::cache_dir().join("report-logs")
}

/// The host of a kubeconfig `server:` URL, without IPv6 brackets.
fn server_host(server: &str) -> Option<String> {
    let url = url::Url::parse(server).ok()?;
    let host = url.host_str()?;
    Some(
        host.trim_start_matches('[')
            .trim_end_matches(']')
            .to_string(),
    )
}

/// A jump host written `user@host:port`, user and port optional, as its user
/// and host.
fn jump_parts(hop: &str) -> (Option<String>, String) {
    let (user, rest) = match hop.split_once('@') {
        Some((user, rest)) => (Some(user.to_string()), rest),
        None => (None, hop),
    };
    let host = rest.rsplit_once(':').map_or(rest, |(host, _)| host);
    (user, host.to_string())
}

/// Whether `c` continues a name, so a match next to it is part of a longer one.
fn continues_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | '_')
}

/// `text` with every whole-name occurrence of `name` replaced by `placeholder`.
///
/// Matched ignoring ASCII case - host names are case-insensitive, and a log
/// can spell a context `Prod` - which keeps every byte offset the same, so a
/// match in the lowercased text is a match at the same place in `text`.
fn replace_whole(text: &str, name: &str, placeholder: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let name_lower = name.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, _) in lower.match_indices(&name_lower) {
        if start < last {
            continue;
        }
        let end = start + name.len();
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        if before.is_some_and(continues_name) || after.is_some_and(continues_name) {
            continue;
        }
        out.push_str(&text[last..start]);
        out.push_str(placeholder);
        last = end;
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests;
