//! App#534: a connection asked for by a client that starts a session per
//! request. "Allow for this session" would end with that one call, so the
//! question says so and points to "Allow until this client exits" - and the
//! defaults #491 chose stay as they are.

use super::{asked, dialog_open, press};
use crate::mcp::approval::{Answer, ApprovalRequest, ConnectClient};
use crate::ui::agent_approval::ALLOW_FOR_CLIENT;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
async fn a_per_request_client_is_told_this_session_ends_with_the_call(cx: &mut TestAppContext) {
    let request = ApprovalRequest::connect("staging", None, ConnectClient::PerRequest);
    let confirmation = super::super::confirmation(&request, "⌘↵");
    let body = confirmation.body.plain();
    assert!(
        body.contains("connection ends as soon as this call returns"),
        "{body}"
    );
    // Hedged (App#548): a long-lived client that restarted looks the same.
    assert!(
        body.contains("it may start a new one for every request. If it does"),
        "{body}"
    );
    // Both choices by their buttons' labels, and the client-wide one's key,
    // since Enter picks the other (UX pass U3).
    assert!(
        body.contains("and you choose Allow for this session, the connection ends"),
        "{body}"
    );
    assert!(
        body.contains(&format!("choose {ALLOW_FOR_CLIENT} (\u{2318}\u{21b5}):")),
        "{body}"
    );
    assert!(
        !body.contains("its next session asks again"),
        "the per-request text replaces the usual one: {body}"
    );

    // Enter still allows for this session only; the client-wide choice keeps
    // its own key.
    assert_eq!(request.confirm, "Allow for this session");
    let (mut vcx, mut answer, _) = asked(cx, request.clone());
    press(&mut vcx, "enter");
    assert_eq!(answer.try_recv(), Ok(Answer::Allow));

    let (mut vcx, mut answer, _) = asked(cx, request);
    // The key the warning names is the one the open dialog binds.
    let named = vcx.update(|window, _| crate::ui::confirm_dialog::alternate_key_text(window));
    let default = gpui_kit::component::kbd::Kbd::format(
        &crate::util::keystroke::parse("secondary-enter").expect("parses"),
    );
    assert_eq!(named, default);
    press(&mut vcx, "secondary-enter");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::AllowForClient));
}

/// A client that has given no sign of starting a session per request gets no
/// warning.
#[gpui_kit::test]
async fn a_known_client_is_not_warned() {
    let request = ApprovalRequest::connect("staging", None, ConnectClient::Known);
    let confirmation = super::super::confirmation(&request, "⌘↵");
    let body = confirmation.body.plain();
    assert!(!body.contains("every request"), "{body}");
}
