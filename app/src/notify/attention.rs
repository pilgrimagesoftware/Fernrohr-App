//! The pending-attention registry (`desktop-notifications` D1): every item
//! that needs the user, keyed, with whether its notification is up.
//!
//! [`raise`] on a key already pending does nothing - several contexts waiting
//! on one tunnel, or repeated 401s on one context, are one item and one
//! notification. [`resolve`] withdraws it. Identifiers carry a per-launch
//! nonce, so a notification left from an earlier run never matches a new
//! item, and quitting withdraws whatever is still up.
//!
//! It doesn't decide what the notification says or where a click goes; each
//! source does, in its [`Prompt`].

use super::queue::Queue;
use super::{Backend, Note};
use gpui_kit::{AnyWindowHandle, App, Global};
use std::collections::HashMap;
use std::sync::Arc;

/// One item that needs the user. Plain values only: never an MCP session id
/// (App ADR-0003).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum AttentionKey {
    /// A manual tunnel awaiting confirmation, by tunnel id.
    ManualConfirmation(String),
    /// An agent's request, by its question's id.
    AgentRequest(u64),
    /// A context whose sign-in needs the user, by context name.
    Reauth(String),
}

impl AttentionKey {
    fn encode(&self) -> String {
        match self {
            AttentionKey::ManualConfirmation(tunnel) => format!("manual.{tunnel}"),
            AttentionKey::AgentRequest(id) => format!("agent.{id}"),
            AttentionKey::Reauth(context) => format!("reauth.{context}"),
        }
    }

    fn decode(text: &str) -> Option<Self> {
        let (kind, value) = text.split_once('.')?;
        match kind {
            "manual" => Some(AttentionKey::ManualConfirmation(value.to_string())),
            "agent" => value.parse().ok().map(AttentionKey::AgentRequest),
            "reauth" => Some(AttentionKey::Reauth(value.to_string())),
            _ => None,
        }
    }
}

/// Where a click on an item's notification takes the user: its window if it
/// is still open, else a window holding its context (`clicks`).
#[derive(Debug, Clone, Default)]
pub(crate) struct FocusTarget {
    pub(crate) window: Option<AnyWindowHandle>,
    pub(crate) context: Option<String>,
}

/// What a source raises: the notification's text and where a click goes.
#[derive(Debug, Clone)]
pub(crate) struct Prompt {
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) target: FocusTarget,
}

struct Item {
    target: FocusTarget,
    /// Whether its notification was posted, so resolving it withdraws one.
    posted: bool,
}

struct Attention {
    queue: Queue,
    /// Prefixes every identifier this launch posts.
    nonce: String,
    pending: HashMap<AttentionKey, Item>,
    /// What the platform backend must keep alive for clicks to arrive (the
    /// macOS delegate, which the notification center holds only weakly).
    _keep_alive: Option<Box<dyn std::any::Any>>,
}

impl Global for Attention {}

impl Attention {
    /// The registry, started on first use with the platform's backend (or a
    /// test's).
    fn ensure(cx: &mut App) -> &mut Self {
        if !cx.has_global::<Self>() {
            let (backend, keep_alive) = default_backend(cx);
            start(backend, keep_alive, cx);
        }
        cx.global_mut::<Self>()
    }

    fn id(&self, key: &AttentionKey) -> String {
        format!("{}.{}", self.nonce, key.encode())
    }
}

/// Starts the registry on `backend`: the click channel and its main-thread
/// drain, the worker, and the quit hook.
fn start(backend: Arc<dyn Backend>, keep_alive: Option<Box<dyn std::any::Any>>, cx: &mut App) {
    let (clicks, mut clicked) = tokio::sync::mpsc::unbounded_channel::<String>();
    cx.spawn(async move |cx| {
        while let Some(id) = clicked.recv().await {
            cx.update(|cx| super::clicks::clicked(&id, cx));
        }
    })
    .detach();
    cx.on_app_quit(|cx| {
        withdraw_delivered(cx);
        if let Some(attention) = cx.try_global::<Attention>() {
            attention.queue.flush(crate::consts::NOTIFY_QUIT_FLUSH);
        }
        async {}
    })
    .detach();
    cx.set_global(Attention {
        queue: Queue::start(backend, clicks),
        nonce: nonce(),
        pending: HashMap::new(),
        _keep_alive: keep_alive,
    });
}

/// The platform's backend, chosen once (D4, D5). Tests post nothing unless
/// they set a fake with [`set_backend`].
fn default_backend(cx: &mut App) -> (Arc<dyn Backend>, Option<Box<dyn std::any::Any>>) {
    let _ = cx;
    if cfg!(test) {
        return (Arc::new(Silent), None);
    }
    #[cfg(target_os = "macos")]
    if let Some((backend, keep_alive)) = super::macos::backend() {
        return (backend, Some(keep_alive));
    }
    (super::system::backend(), None)
}

/// A per-launch nonce: the process id and the launch time, so two runs never
/// share one.
fn nonce() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    format!("{:x}{:x}", std::process::id(), nanos)
}

/// Raises `key`, posting `prompt` as a notification unless it is already
/// pending, notifications are off, or Fernrohr `was_active` when the item
/// arose (D2). Returns at once.
pub(crate) fn raise(key: AttentionKey, prompt: Prompt, was_active: bool, cx: &mut App) {
    let enabled = crate::ui::desktop_notifications::enabled(cx);
    let attention = Attention::ensure(cx);
    if attention.pending.contains_key(&key) {
        return;
    }
    let post = enabled && !was_active;
    if post {
        let id = attention.id(&key);
        attention.queue.post(
            id,
            Note {
                title: prompt.title,
                body: prompt.body,
            },
        );
    }
    attention.pending.insert(
        key,
        Item {
            target: prompt.target,
            posted: post,
        },
    );
}

/// Resolves `key`: forgets it, withdrawing its notification if one was
/// posted. A no-op for a key not pending.
pub(crate) fn resolve(key: &AttentionKey, cx: &mut App) {
    resolve_where(|pending| pending == key, cx);
}

/// Resolves every pending key `matches` accepts.
pub(crate) fn resolve_where(matches: impl Fn(&AttentionKey) -> bool, cx: &mut App) {
    if !cx.has_global::<Attention>() {
        return;
    }
    let attention = cx.global_mut::<Attention>();
    let resolved: Vec<AttentionKey> = attention
        .pending
        .keys()
        .filter(|key| matches(key))
        .cloned()
        .collect();
    for key in resolved {
        if let Some(item) = attention.pending.remove(&key)
            && item.posted
        {
            let id = attention.id(&key);
            attention.queue.withdraw(id);
        }
    }
}

/// Withdraws every notification still up, keeping the items pending - what
/// turning notifications off and quitting do. Turning them on again posts
/// nothing for these items.
pub(crate) fn withdraw_delivered(cx: &mut App) {
    if !cx.has_global::<Attention>() {
        return;
    }
    let attention = cx.global_mut::<Attention>();
    let Attention {
        queue,
        nonce,
        pending,
        ..
    } = attention;
    for (key, item) in pending.iter_mut().filter(|(_, item)| item.posted) {
        item.posted = false;
        queue.withdraw(format!("{nonce}.{}", key.encode()));
    }
}

/// Where a click on the notification `id` goes: `None` for a stale one - from
/// an earlier launch, or for an item already resolved.
pub(super) fn target_for(id: &str, cx: &App) -> Option<FocusTarget> {
    let attention = cx.try_global::<Attention>()?;
    let key = id
        .strip_prefix(&attention.nonce)
        .and_then(|rest| rest.strip_prefix('.'))
        .and_then(AttentionKey::decode)?;
    attention.pending.get(&key).map(|item| item.target.clone())
}

/// Posts nothing: the backend for tests that don't set one.
struct Silent;

impl Backend for Silent {
    fn post(&self, _: &str, _: &Note, _: &super::Clicks) -> Result<(), String> {
        Ok(())
    }

    fn withdraw(&self, _: &str) {}
}

/// Test-only: starts the registry afresh on `backend`.
#[cfg(test)]
pub(crate) fn set_backend(backend: Arc<dyn Backend>, cx: &mut App) {
    start(backend, None, cx);
}

/// Test-only: waits for the worker to run every post and withdrawal so far.
#[cfg(test)]
pub(crate) fn test_flush(cx: &App) {
    if let Some(attention) = cx.try_global::<Attention>() {
        assert!(
            attention.queue.flush(std::time::Duration::from_secs(5)),
            "the notification worker answered"
        );
    }
}

/// Test-only: the identifier `key` posts under this launch.
#[cfg(test)]
pub(super) fn test_id(key: &AttentionKey, cx: &App) -> String {
    cx.global::<Attention>().id(key)
}
