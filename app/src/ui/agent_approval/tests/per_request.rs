//! App#534: a connection asked for by a client that starts a session per
//! request. "Allow for this session" would end with that one call, so the
//! question says so and describes "Allow until this client exits" beside it,
//! without recommending either (security pass 2026-12-18, S2) - and the
//! defaults #491 chose stay as they are.

use super::{asked, dialog_open, press};
use crate::mcp::approval::{Answer, ApprovalRequest, ConnectClient};
use crate::ui::agent_approval::ALLOW_FOR_CLIENT;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
async fn a_per_request_client_is_told_this_session_ends_with_the_call(cx: &mut TestAppContext) {
    let request = ApprovalRequest::connect("staging", None, ConnectClient::PerRequest);
    let confirmation = super::super::confirmation(&request, Some("⌘↵"));
    let body = confirmation.body.plain();
    assert!(
        body.contains("ends the connection as soon as this call returns"),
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
        body.contains("If it does, Allow for this session ends the connection"),
        "{body}"
    );
    assert!(
        body.contains(&format!(
            "{ALLOW_FOR_CLIENT} (\u{2318}\u{21b5}) lets every session"
        )),
        "{body}"
    );
    // Neutral (S2): no choice is recommended, and the broader one's open-ended
    // lifetime is stated (S1).
    for nudge in ["keep using it", "choose", "recommend"] {
        assert!(!body.contains(nudge), "{nudge:?} in {body}");
    }
    assert!(
        body.contains(
            "with no time limit: it ends when the client exits or you end it in the \
             Connections window."
        ),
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
    assert_eq!(named, Some(default));
    press(&mut vcx, "secondary-enter");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::AllowForClient));
}

/// A client that has given no sign of starting a session per request gets no
/// warning.
#[gpui_kit::test]
async fn a_known_client_is_not_warned() {
    let request = ApprovalRequest::connect("staging", None, ConnectClient::Known);
    let confirmation = super::super::confirmation(&request, Some("⌘↵"));
    let body = confirmation.body.plain();
    assert!(!body.contains("every request"), "{body}");
    // Security pass 2026-12-18, S1: it still says the broader allowance has no
    // time limit and how it ends.
    assert!(
        body.contains(
            "with no time limit: it ends when the client exits or you end it in the \
             Connections window."
        ),
        "{body}"
    );
}

/// #570: with the client-wide choice's key removed, the question names no key,
/// not the default that no longer works. Enter still allows one session.
#[gpui_kit::test]
async fn the_warning_names_no_key_once_it_is_removed(cx: &mut TestAppContext) {
    let request = ApprovalRequest::connect("staging", None, ConnectClient::PerRequest);
    let (mut vcx, mut answer, _) = asked(cx, request.clone());
    vcx.update(|_, cx| {
        cx.bind_keys([gpui_kit::KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-enter"
            } else {
                "ctrl-enter"
            },
            gpui_kit::Unbind(
                gpui_kit::Action::name(&crate::ui::confirm_dialog::ConfirmAlternate).into(),
            ),
            Some("Dialog"),
        )]);
    });

    let named = vcx.update(|window, _| crate::ui::confirm_dialog::alternate_key_text(window));
    assert_eq!(named, None);
    let confirmation = super::super::confirmation(&request, named.as_deref());
    let body = confirmation.body.plain();
    assert!(
        body.contains(&format!("{ALLOW_FOR_CLIENT} lets every session")),
        "{body}"
    );
    press(&mut vcx, "enter");
    assert_eq!(answer.try_recv(), Ok(Answer::Allow));
}
