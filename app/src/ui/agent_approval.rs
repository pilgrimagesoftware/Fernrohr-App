//! The dialog an agent's action waits on (`agent-mcp`: Action approval): what
//! the agent asks to do, to which objects, with which values, and Allow or
//! Cancel - the app's own confirmation dialog, in its irreversible tier for an
//! action that can't be taken back, so every key works as it does for the
//! user's own deletes (`keyboard-first.md`).
//!
//! `mcp::approval` asks through [`open`] and takes the question back with
//! [`withdraw`] when the agent's call goes away first. One question is open at
//! a time; the gate there sees to that.

use crate::mcp::approval::{Answer, ApprovalRequest, Asking, ConnectClient};
use crate::ui::confirm_dialog::{self, Confirmation, Detail, Severity};
use crate::ui::confirm_text::ConfirmText;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::oneshot;

mod trace;
pub(crate) use trace::press_log;

/// The dialog's buttons are `agent-approval-cancel`, `-confirm` and, for a
/// connection whose client is known, `-alternate`.
pub(crate) const ID_PREFIX: &str = "agent-approval";

/// The second allow choice for a connection (App#490).
pub(crate) const ALLOW_FOR_CLIENT: &str = "Allow until this client exits";
/// The first allow choice for a connection, as its button reads.
const ALLOW_FOR_SESSION: &str = "Allow for this session";

/// What a connection's question says when its client may start a session per
/// request (App#534): it has started more than one session, which a
/// per-request client does but so does a long-lived client that restarted its
/// MCP server (App#548), so it says "may". For a per-request client, "for this
/// session" would end with this one call, and the agent's next request would
/// find the context disconnected. It names both buttons by their labels, and
/// the client-wide one's key (`alternate_key`, from the live keymap, if it has
/// one), since Enter picks the other one. It states what each choice does without
/// recommending either (security pass 2026-12-18, S2): the client-wide one has
/// no time limit, so it is the user's call, not the dialog's.
fn per_request_warning(alternate_key: Option<&str>) -> String {
    let key = alternate_key.map_or_else(String::new, |key| format!(" ({key})"));
    format!(
        " This client has already started more than one session, so it may start a new one for \
         every request. If it does, {ALLOW_FOR_SESSION} ends the connection as soon as this call \
         returns, and the agent's next request finds it disconnected. \
         {ALLOW_FOR_CLIENT}{key} lets every session it starts use the connection \
         without asking{CLIENT_LIFETIME}"
    )
}

/// How long an allowance until the client exits lasts, ending the sentence
/// that offers it (security pass 2026-12-18, S1): it has no time limit.
const CLIENT_LIFETIME: &str = ", with no time limit: it ends when the client exits or you end it \
     in the Connections window.";

/// An open question: where its dialog is, and which one it is.
#[derive(Debug)]
pub(crate) struct Question {
    window: AnyWindowHandle,
    dialog: DialogId,
    id: u64,
}

impl Question {
    /// Which question it is, for [`settle`] once the call has its answer.
    pub(crate) fn id(&self) -> u64 {
        self.id
    }
}

/// The question whose dialog is open now, if any.
#[derive(Default)]
struct OpenQuestion(Option<u64>);

impl Global for OpenQuestion {}

/// Shows `request` in the frontmost main window, raising it, and answers
/// `reply` with the user's choice. With no main window open -
/// the app running quiet in the menu bar (#236) - one is reopened to ask in,
/// so an agent can bring the app back, and the question is asked once it is
/// open. `None` when even that fails, or when the call asking has gone away
/// (`reply`'s other end is dropped): then nothing is asked.
///
/// Raises a desktop notification for it (`desktop-notifications`) when the
/// user was in another application - sampled first, before anything reopens
/// or raises a window, since that makes Fernrohr the active application.
pub(crate) fn open(
    request: ApprovalRequest,
    reply: oneshot::Sender<Answer>,
    cx: &mut App,
) -> Task<Option<Question>> {
    if reply.is_closed() {
        return Task::ready(None);
    }
    let was_active = crate::notify::app_is_active(cx);
    let ensured = crate::util::shell::ensure_main_window(cx);
    cx.spawn(async move |cx| {
        ensured.await;
        cx.update(|cx| {
            // The call may have gone while the window opened.
            if reply.is_closed() {
                return None;
            }
            let window = asking_window(cx)?;
            let prompt = notification(&request, window);
            let question = open_in(window, request, reply, cx)?;
            crate::notify::raise(
                crate::notify::AttentionKey::AgentRequest(question.id),
                prompt,
                was_active,
                cx,
            );
            Some(question)
        })
    })
}

/// The request's notification: what is asked and where, never the agent's
/// self-reported client name, which it chooses itself and which can show on
/// a locked screen. A click focuses the window asking.
fn notification(request: &ApprovalRequest, window: AnyWindowHandle) -> crate::notify::Prompt {
    let body = match request.asking {
        Asking::Connect { .. } => format!("An agent is asking to connect {}.", request.context),
        Asking::Action { .. } => format!(
            "An agent is asking to run {} in {}.",
            request.tool, request.context
        ),
        Asking::ReplaceLayout => "An agent is asking to replace the front window's layout.".into(),
        Asking::ShowInWindow => {
            format!(
                "An agent is asking to show {} in a window.",
                request.context
            )
        }
    };
    crate::notify::Prompt {
        title: "Fernrohr needs your approval".into(),
        body,
        target: crate::notify::FocusTarget {
            window: Some(window),
            context: (!request.context.is_empty()).then(|| request.context.clone()),
        },
    }
}

/// The question `id` has its answer, or is gone: withdraws its notification.
pub(crate) fn settle(id: u64, cx: &mut App) {
    crate::notify::resolve(&crate::notify::AttentionKey::AgentRequest(id), cx);
}

/// [`open`], in `window`.
fn open_in(
    window: AnyWindowHandle,
    request: ApprovalRequest,
    reply: oneshot::Sender<Answer>,
    cx: &mut App,
) -> Option<Question> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let shown = window
        .update(cx, |_, window, cx| trace::opened(id, window, cx))
        .ok()?;
    let reply = Rc::new(RefCell::new(Some(reply)));
    let answer = move |choice: Answer, cx: &mut App| {
        if let Some(reply) = reply.borrow_mut().take() {
            // `send` fails only when the caller hung up (it stopped waiting),
            // and then nobody is left to hear the answer.
            let heard = reply.send(choice).is_ok();
            shown.answered(choice, heard);
        }
        if cx
            .try_global::<OpenQuestion>()
            .is_some_and(|open| open.0 == Some(id))
        {
            cx.set_global(OpenQuestion(None));
        }
    };
    let (allow, allow_for_client, deny) = (answer.clone(), answer.clone(), answer);
    let offers_client = request.offers_client_scope();
    let details = details(&request);
    let dialog = window
        .update(cx, move |_, window, cx| {
            let confirmation = confirmation(
                &request,
                confirm_dialog::alternate_key_text(window).as_deref(),
            );
            window.activate_window();
            // The agent decides when this appears, and it takes focus: armed,
            // so a key the user was already pressing, or a click meant for
            // another window, can't answer it (S1, S7).
            let answers = confirm_dialog::Answers {
                on_confirm: Rc::new(move |_: &mut Window, cx: &mut App| allow(Answer::Allow, cx)),
                alternate: offers_client.then(|| {
                    let allow_for_client: confirm_dialog::Handler =
                        Rc::new(move |_: &mut Window, cx: &mut App| {
                            allow_for_client(Answer::AllowForClient, cx)
                        });
                    (ALLOW_FOR_CLIENT.into(), allow_for_client)
                }),
                on_cancel: Rc::new(move |_: &mut Window, cx: &mut App| deny(Answer::Deny, cx)),
            };
            confirm_dialog::open_armed(confirmation, details, answers, window, cx)
        })
        .ok()?;
    cx.set_global(OpenQuestion(Some(id)));
    Some(Question { window, dialog, id })
}

/// Closes `question`'s dialog if it is still the one open, unanswered, and
/// withdraws its notification either way.
pub(crate) fn withdraw(question: Question, cx: &mut App) {
    settle(question.id, cx);
    if !cx
        .try_global::<OpenQuestion>()
        .is_some_and(|open| open.0 == Some(question.id))
    {
        return;
    }
    cx.set_global(OpenQuestion(None));
    trace::withdrawn(question.id, cx);
    // By its own id: the user may have opened another dialog over it, which
    // stays. The update fails only when the window has closed, dialog and all.
    let _ = question.window.update(cx, |_, window, cx| {
        window.close_dialog_by_id(question.dialog, cx);
    });
}

/// The window to ask in: the active one if it is a main window, else the
/// first main window open.
fn asking_window(cx: &App) -> Option<AnyWindowHandle> {
    let is_main = |handle: &AnyWindowHandle| crate::util::shell::is_main_window(*handle, cx);
    cx.active_window()
        .filter(is_main)
        .or_else(|| cx.windows().into_iter().find(is_main))
}

/// The question for `request`. `alternate_key` is how the client-wide allow
/// choice's key reads, for a question that names it.
fn confirmation(request: &ApprovalRequest, alternate_key: Option<&str>) -> Confirmation {
    let body = match request.asking {
        Asking::Action { .. } => ConfirmText::from("An agent connected to Fernrohr asks to ")
            .text(&request.confirm.to_lowercase())
            .text(" in ")
            .name(&request.context)
            .text(". Nothing changes unless you allow it."),
        Asking::Connect { client } => {
            let text = ConfirmText::from("An agent connected to Fernrohr asks to connect ")
                .name(&request.context)
                .text(
                    ". Once connected, the agent can read this cluster. Nothing connects unless \
                     you allow it.",
                );
            match client {
                ConnectClient::Unknown => {
                    text.text(" Allowed for this session, its next session asks again.")
                }
                ConnectClient::Known => text
                    .text(
                        " Allowed for this session, its next session asks again. Allowed until \
                         this client exits, every session it starts can use it without asking",
                    )
                    .text(CLIENT_LIFETIME),
                ConnectClient::PerRequest => text.text(&per_request_warning(alternate_key)),
            }
        }
        Asking::ReplaceLayout => ConfirmText::from(
            "An agent connected to Fernrohr asks to replace the front window's layout with a \
             saved one. The panels open in it now close. Nothing changes unless you allow it.",
        ),
        Asking::ShowInWindow => ConfirmText::from("An agent connected to Fernrohr asks to show ")
            .name(&request.context)
            .text(
                " in a window. Once a window shows it, every agent can use this cluster \
                     without asking you. Nothing changes unless you allow it.",
            ),
    };
    Confirmation {
        title: request.title.clone().into(),
        body,
        confirm: request.confirm.clone().into(),
        id_prefix: ID_PREFIX,
        severity: if request.irreversible() {
            Severity::Irreversible
        } else {
            Severity::Recoverable
        },
    }
}

/// The rows under the question: where, what, which objects - one row each -
/// and the action's own values.
pub(crate) fn details(request: &ApprovalRequest) -> Vec<Detail> {
    let row = |label: &str, value: &str| Detail {
        label: label.to_string().into(),
        value: value.to_string().into(),
    };
    let mut rows = vec![row("Agent tool", &request.tool)];
    // A layout spans windows, not one context.
    if !request.context.is_empty() {
        rows.push(row("Context", &request.context));
    }
    // A connection has no namespace or kind, only its tunnel (a parameter).
    if let Asking::Action { .. } = request.asking {
        rows.push(row("Namespace", &request.namespace));
        rows.push(row("Kind", &request.kind));
    }
    for (index, target) in request.targets.iter().enumerate() {
        let label = match (index, request.targets.len()) {
            (0, 1) => "Name",
            (0, _) => "Names",
            _ => "",
        };
        rows.push(row(label, target));
    }
    rows.extend(
        request
            .parameters
            .iter()
            .map(|(label, value)| row(label, value)),
    );
    rows
}

#[cfg(test)]
mod tests;
