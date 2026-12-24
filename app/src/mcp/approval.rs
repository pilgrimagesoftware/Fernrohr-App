//! The app-owned confirmation gate (design.md: App-owned confirmation gate):
//! no action tool changes anything until the user allows that exact action
//! in Fernrohr's own window.
//!
//! [`approve`] is the one way through. It asks one question at a time (a
//! second agent request waits for the first to be answered, rather than
//! stacking dialogs), bounds the wait, and turns the answer into `Ok` or a
//! [`ToolError`] - [`ToolError::Denied`], [`ToolError::ApprovalTimedOut`] -
//! that no write ever follows. Who asks is an [`Approver`]: the app's dialog
//! ([`UiApprover`]), or a scripted answer in tests.
//!
//! A request is withdrawn whenever its call is: a timeout, or the agent
//! hanging up, drops the waiting future, and the dialog closes with it.

use super::error::ToolError;
use super::foreground::{Foreground, Posted};
use crate::config::tunnels::TunnelKind;
use crate::consts::MCP_APPROVAL_TIMEOUT;
use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, oneshot};

/// Everything the user sees before allowing an action, or a connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ApprovalRequest {
    /// The dialog's title: "Scale Deployment?"
    pub(crate) title: String,
    /// The confirm button's label: "Scale".
    pub(crate) confirm: String,
    /// The tool asking, as the agent named it: `scale_workload`.
    pub(crate) tool: String,
    pub(crate) context: String,
    pub(crate) namespace: String,
    /// The target kind, qualified by group outside the core one:
    /// `Deployment (apps)`.
    pub(crate) kind: String,
    /// Every object the action touches, by name.
    pub(crate) targets: Vec<String>,
    /// The action's own values, each a label and what it changes:
    /// `("Replicas", "2 → 3")`.
    pub(crate) parameters: Vec<(String, String)>,
    /// What is being asked: an action, or a connection.
    pub(crate) asking: Asking,
}

/// What an [`ApprovalRequest`] asks the user to allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asking {
    /// One of the allowlisted cluster actions. `irreversible` for one that
    /// can't be taken back: the dialog's irreversible tier, where Enter
    /// cancels.
    Action { irreversible: bool },
    /// Connecting a context (`connect_context`), which lets the agent read
    /// it. It changes nothing in the cluster and disconnecting undoes it, so
    /// it is the recoverable tier (`mcp-connect-and-focus` D2). Allowed for
    /// the asking session by default; allowing it until the session's client
    /// exits is offered too when that client is known (App#490).
    Connect { client: ConnectClient },
    /// Showing a context only the asking agent holds in a window
    /// (`open_panel`, `mcp-connections`: the user's decision on review of
    /// App#435). The window then holds it, so every other agent can use it
    /// without asking; closing the window undoes that, so it is recoverable.
    ShowInWindow,
    /// Replacing the front window's arrangement with a saved layout
    /// (`load_layout` with `replace`, security pass 2, S11): its open panels
    /// close. The layout can be loaded again, so it is recoverable.
    ReplaceLayout,
}

/// What the app knows about the client asking to connect, which decides the
/// choices `connect_context`'s question offers and what it warns about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectClient {
    /// The kernel didn't name the client: only "for this session" is offered.
    Unknown,
    /// A named client: "until this client exits" is offered too.
    Known,
    /// A named client that starts a session per request (App#534): "for this
    /// session" ends with this very call, and the question says so.
    PerRequest,
}

impl ConnectClient {
    /// Whether "until this client exits" is offered.
    pub(crate) fn offers_client_scope(self) -> bool {
        match self {
            Self::Unknown => false,
            Self::Known | Self::PerRequest => true,
        }
    }
}

impl ApprovalRequest {
    /// Whether the dialog is the irreversible tier.
    pub(crate) fn irreversible(&self) -> bool {
        match self.asking {
            Asking::Action { irreversible } => irreversible,
            Asking::Connect { .. } | Asking::ShowInWindow | Asking::ReplaceLayout => false,
        }
    }

    /// Whether the question offers allowing it until the client exits.
    pub(crate) fn offers_client_scope(&self) -> bool {
        match self.asking {
            Asking::Connect { client } => client.offers_client_scope(),
            Asking::Action { .. } | Asking::ShowInWindow | Asking::ReplaceLayout => false,
        }
    }

    /// The question `open_panel` asks before showing `context`, which only the
    /// asking agent holds, in a window - where other agents can then use it.
    pub(crate) fn show_in_window(context: &str) -> Self {
        Self {
            title: format!("Show {context} in a window? Other agents can then use it."),
            confirm: "Show".into(),
            tool: "open_panel".into(),
            context: context.to_string(),
            namespace: String::new(),
            kind: String::new(),
            targets: Vec::new(),
            parameters: Vec::new(),
            asking: Asking::ShowInWindow,
        }
    }

    /// The question `load_layout` asks before replacing the front window's
    /// arrangement with the saved layout `name`.
    pub(crate) fn replace_layout(name: &str) -> Self {
        Self {
            title: "Replace this window's layout?".into(),
            confirm: "Replace".into(),
            tool: "load_layout".into(),
            context: String::new(),
            namespace: String::new(),
            kind: String::new(),
            targets: Vec::new(),
            parameters: vec![("Layout".into(), name.to_string())],
            asking: Asking::ReplaceLayout,
        }
    }

    /// The question `connect_context` asks before connecting `context`,
    /// naming the tunnel it is bound to and that tunnel's kind, if any.
    /// `client` decides whether allowing it until the client exits is offered.
    pub(crate) fn connect(
        context: &str,
        tunnel: Option<(&str, TunnelKind)>,
        client: ConnectClient,
    ) -> Self {
        let tunnel = match tunnel {
            Some((name, kind)) => format!("{name} ({})", tunnel_kind_name(kind)),
            None => "None (direct connection)".to_string(),
        };
        Self {
            title: format!("Connect {context}?"),
            confirm: "Allow for this session".into(),
            tool: "connect_context".into(),
            context: context.to_string(),
            namespace: String::new(),
            kind: String::new(),
            targets: Vec::new(),
            parameters: vec![("Tunnel".into(), tunnel)],
            asking: Asking::Connect { client },
        }
    }
}

/// A tunnel kind as the dialog names it.
fn tunnel_kind_name(kind: TunnelKind) -> &'static str {
    match kind {
        TunnelKind::Ssh => "SSH tunnel",
        TunnelKind::Command => "command tunnel",
        TunnelKind::Manual => "manual tunnel",
    }
}

/// The user's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    /// Allowed, for the asking session.
    Allow,
    /// Allowed until the asking session's client exits: only offered for a
    /// connection whose client is known ([`Asking::Connect`]).
    AllowForClient,
    Deny,
}

/// Whom an allowed request is allowed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::mcp) enum Scope {
    /// The asking session alone: the default.
    Session,
    /// Every session of the asking client, until it exits (App#490).
    Client,
}

/// Asks the user to approve a request. The returned future must withdraw the
/// question when dropped.
pub(in crate::mcp) trait Approver: Send + Sync {
    fn ask(&self, request: ApprovalRequest) -> BoxFuture<'static, Result<Answer, ToolError>>;
}

/// The gate's settings and state, shared by every call.
#[derive(Clone)]
pub(in crate::mcp) struct ApprovalGate {
    approver: Arc<dyn Approver>,
    timeout: Duration,
    /// Held while a question is open, so questions come one at a time.
    turn: Arc<Mutex<()>>,
}

impl ApprovalGate {
    /// The app's gate: its own dialog, the usual timeout.
    pub(in crate::mcp) fn ui(foreground: Foreground) -> Self {
        Self::new(Arc::new(UiApprover { foreground }), MCP_APPROVAL_TIMEOUT)
    }

    pub(in crate::mcp) fn new(approver: Arc<dyn Approver>, timeout: Duration) -> Self {
        Self {
            approver,
            timeout,
            turn: Arc::new(Mutex::new(())),
        }
    }
}

/// Asks `gate`'s approver about `request`; `Ok` only when the user allowed it,
/// with whom for. The timeout covers the user's answer, not the wait for an
/// earlier question.
pub(in crate::mcp) async fn approve(
    gate: &ApprovalGate,
    request: ApprovalRequest,
) -> Result<Scope, ToolError> {
    let _turn = gate.turn.lock().await;
    let offers_client = request.offers_client_scope();
    match tokio::time::timeout(gate.timeout, gate.approver.ask(request)).await {
        Ok(Ok(Answer::Allow)) => Ok(Scope::Session),
        // Only what was offered: an answer the dialog didn't offer is the
        // narrower one.
        Ok(Ok(Answer::AllowForClient)) if offers_client => Ok(Scope::Client),
        Ok(Ok(Answer::AllowForClient)) => Ok(Scope::Session),
        Ok(Ok(Answer::Deny)) => Err(ToolError::Denied),
        Ok(Err(error)) => Err(error),
        Err(_) => Err(ToolError::ApprovalTimedOut),
    }
}

/// The app's approver: `ui::agent_approval`'s dialog, in the frontmost main
/// window.
struct UiApprover {
    foreground: Foreground,
}

impl Approver for UiApprover {
    fn ask(&self, request: ApprovalRequest) -> BoxFuture<'static, Result<Answer, ToolError>> {
        let foreground = self.foreground.clone();
        async move {
            let (reply, answer) = oneshot::channel();
            // Before the question opens: the call can go away while it does.
            let withdraw = Withdraw {
                foreground: foreground.clone(),
                asked: Arc::default(),
            };
            let asked = withdraw.asked.clone();
            let shown = foreground
                .run_task(move |cx| {
                    let opening = crate::ui::agent_approval::open(request, reply, cx);
                    cx.spawn(async move |cx| {
                        let question = opening.await?;
                        let id = question.id();
                        cx.update(|cx| opened(&asked, question, cx));
                        Some(id)
                    })
                })
                .await?;
            let Some(id) = shown else {
                return Err(ToolError::UiUnavailable);
            };
            // A reply dropped unanswered - its dialog closed some other way -
            // is a denial.
            let answer = answer.await.unwrap_or(Answer::Deny);
            withdraw.answered();
            // Answered or dropped, its notification goes (`desktop-notifications`).
            foreground.post(move |cx| crate::ui::agent_approval::settle(id, cx));
            Ok(answer)
        }
        .boxed()
    }
}

/// How far a call's question has got, shared by the call and the main thread,
/// so whichever comes second - the question opening, the call going away -
/// closes the dialog.
#[derive(Default)]
enum Asked {
    /// Not open yet, as far as the call can tell.
    #[default]
    Opening,
    Open(crate::ui::agent_approval::Question),
    /// Answered, or its call went away: nothing is left to withdraw, and a
    /// question that opens now is withdrawn at once.
    Gone,
}

/// `question` is open: keeps it for its call to withdraw, or withdraws it if
/// that call went away while it opened.
fn opened(
    asked: &parking_lot::Mutex<Asked>,
    question: crate::ui::agent_approval::Question,
    cx: &mut gpui_kit::App,
) {
    {
        let mut asked = asked.lock();
        if !matches!(*asked, Asked::Gone) {
            *asked = Asked::Open(question);
            return;
        }
    }
    crate::ui::agent_approval::withdraw(question, cx);
}

/// Closes a question's dialog if its call goes away before it is answered,
/// even while the dialog is still opening.
struct Withdraw {
    foreground: Foreground,
    asked: Arc<parking_lot::Mutex<Asked>>,
}

impl Withdraw {
    /// The question has its answer: there is nothing to withdraw.
    fn answered(&self) {
        *self.asked.lock() = Asked::Gone;
    }
}

impl Drop for Withdraw {
    fn drop(&mut self) {
        let asked = std::mem::replace(&mut *self.asked.lock(), Asked::Gone);
        if let Asked::Open(question) = asked {
            let id = question.id();
            let posted = self
                .foreground
                .post(move |cx| crate::ui::agent_approval::withdraw(question, cx));
            match posted {
                Posted::QueueFull => log::warn!(
                    "approval question {id}: not withdrawn, the main thread's queue is full; its \
                     dialog stays open"
                ),
                // Quitting takes the dialog with it.
                Posted::Queued | Posted::Quitting => {}
            }
        }
    }
}

#[cfg(test)]
pub(in crate::mcp) mod scripted;

#[cfg(test)]
mod tests;
