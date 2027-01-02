//! The approval dialog from the keyboard, as `keyboard-first.md` asks: real
//! keystrokes through the app's keymap, both tiers.

use super::{Question, open_in, withdraw};
use crate::consts::APPROVAL_ARMING_DELAY;
use crate::mcp::approval::{Answer, ApprovalRequest, Asking, ConnectClient};
use crate::ui::typography::recorder::{RecordingTextSystem, with_recorded_text};
use gpui_kit::component::{Root, WindowExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AppContext as _, Context, FocusHandle, IntoElement, Render, TestAppContext, VisualTestContext,
    Window, div,
};
use tokio::sync::oneshot::{self, error::TryRecvError};

struct Host {
    focus: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::InteractiveElement as _;
        div().track_focus(&self.focus)
    }
}

fn request(irreversible: bool) -> ApprovalRequest {
    ApprovalRequest {
        title: "Delete 2 Pods?".into(),
        confirm: "Delete".into(),
        tool: "delete_pods".into(),
        context: "dev".into(),
        namespace: "team-a".into(),
        kind: "Pod".into(),
        targets: vec!["api-7d9f".into(), "web-55c2".into()],
        parameters: vec![("Replicas".into(), "2 → 3".into())],
        asking: Asking::Action { irreversible },
    }
}

/// A window with the app's keymap bound and `request` asked in it, just
/// opened: its confirm keys haven't armed yet.
fn asked_unarmed(
    cx: &mut TestAppContext,
    request: ApprovalRequest,
) -> (VisualTestContext, oneshot::Receiver<Answer>, Question) {
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::ui::theme::init(crate::config::ui::Theme::Light, cx);
        let mut registry = crate::command::CommandRegistry::new();
        crate::ui::confirm_dialog::register_commands(&mut registry);
        let bindings =
            crate::keymap::bindings(&registry, &crate::keymap::KeymapConfig::default(), cx);
        cx.bind_keys(bindings);
    });
    let window = cx.add_window(|window, cx| {
        let host = cx.new(|cx| Host {
            focus: cx.focus_handle(),
        });
        let focus = host.read(cx).focus.clone();
        window.focus(&focus, cx);
        Root::new(host, window, cx)
    });
    let (reply, answer) = oneshot::channel();
    let question = cx
        .update(|cx| open_in(window.into(), request, reply, cx))
        .expect("the question opens");
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    (vcx, answer, question)
}

/// [`asked_unarmed`], armed: the arming delay has passed, so the keys answer.
fn asked(
    cx: &mut TestAppContext,
    request: ApprovalRequest,
) -> (VisualTestContext, oneshot::Receiver<Answer>, Question) {
    let (vcx, answer, question) = asked_unarmed(cx, request);
    vcx.executor().advance_clock(APPROVAL_ARMING_DELAY);
    (vcx, answer, question)
}

fn dialog_open(vcx: &mut VisualTestContext) -> bool {
    vcx.update(|window, cx| window.has_active_dialog(cx))
}

fn press(vcx: &mut VisualTestContext, keys: &str) {
    vcx.simulate_keystrokes(keys);
    vcx.run_until_parked();
}

/// Lets go of `key`: test keystrokes are presses only.
fn release(vcx: &mut VisualTestContext, key: &'static str) {
    let Ok(keystroke) = gpui_kit::Keystroke::parse(key) else {
        panic!("{key:?} is a key");
    };
    vcx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
    vcx.run_until_parked();
}

/// Presses `key` as auto-repeat does: held.
fn repeat(vcx: &mut VisualTestContext, key: &'static str) {
    let Ok(keystroke) = gpui_kit::Keystroke::parse(key) else {
        panic!("{key:?} is a key");
    };
    vcx.simulate_event(gpui_kit::KeyDownEvent {
        keystroke,
        is_held: true,
        prefer_character_input: false,
    });
    vcx.run_until_parked();
}

/// Presses and lets go of `key`: Space presses a focused button on release.
fn tap(vcx: &mut VisualTestContext, key: &'static str) {
    press(vcx, key);
    release(vcx, key);
}

#[gpui_kit::test]
async fn enter_denies_an_irreversible_action(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked(cx, request(true));
    press(&mut vcx, "enter");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::Deny));
}

#[gpui_kit::test]
async fn the_shortcut_allows_an_irreversible_action(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked(cx, request(true));
    press(&mut vcx, "secondary-backspace");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::Allow));
}

#[gpui_kit::test]
async fn tab_then_enter_allows_an_irreversible_action(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked(cx, request(true));
    press(&mut vcx, "tab");
    press(&mut vcx, "enter");
    assert_eq!(answer.try_recv(), Ok(Answer::Allow));
}

#[gpui_kit::test]
async fn escape_denies(cx: &mut TestAppContext) {
    for irreversible in [true, false] {
        let (mut vcx, mut answer, _) = asked(cx, request(irreversible));
        press(&mut vcx, "escape");
        assert!(!dialog_open(&mut vcx));
        assert_eq!(
            answer.try_recv(),
            Ok(Answer::Deny),
            "irreversible: {irreversible}"
        );
    }
}

#[gpui_kit::test]
async fn enter_allows_a_recoverable_action(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked(cx, request(false));
    press(&mut vcx, "enter");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::Allow));
}

/// Security pass 2, S1: just opened, a question ignores every confirm key -
/// a key the user was already pressing elsewhere can't answer it - until the
/// arming delay passes. Then Enter allows, as before.
#[gpui_kit::test]
async fn a_new_question_ignores_confirm_keys_until_armed(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked_unarmed(cx, request(false));
    tap(&mut vcx, "enter");
    tap(&mut vcx, "space");
    assert!(dialog_open(&mut vcx), "still asking");
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "unanswered");

    vcx.executor().advance_clock(APPROVAL_ARMING_DELAY);
    press(&mut vcx, "enter");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::Allow));
}

/// S7: a confirm key pressed before the question armed has to be let go
/// before any confirm key answers it, so one held down - auto-repeating
/// from before the dialog appeared - never does.
#[gpui_kit::test]
async fn a_key_held_from_before_arming_never_answers(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked_unarmed(cx, request(false));
    press(&mut vcx, "space");
    vcx.executor().advance_clock(APPROVAL_ARMING_DELAY * 4);
    // Auto-repeat: more presses, no release.
    repeat(&mut vcx, "space");
    tap(&mut vcx, "enter");
    assert!(dialog_open(&mut vcx), "still asking");
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty));

    // Its release presses the focused Allow, which doesn't answer.
    release(&mut vcx, "space");
    assert!(dialog_open(&mut vcx), "the held key's release");
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty));
    tap(&mut vcx, "space");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(
        answer.try_recv(),
        Ok(Answer::Allow),
        "a fresh press answers"
    );
}

/// Review of App#527, N1: only the held key's own release lets go of it.
/// With Enter auto-repeating from before arming, tapping another key doesn't
/// let the next repeat answer.
#[gpui_kit::test]
async fn tapping_another_key_doesnt_release_a_held_one(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked_unarmed(cx, request(false));
    press(&mut vcx, "enter");
    vcx.executor().advance_clock(APPROVAL_ARMING_DELAY * 4);
    for other in ["a", "space"] {
        tap(&mut vcx, other);
        repeat(&mut vcx, "enter");
        assert!(dialog_open(&mut vcx), "still asking after tapping {other}");
        assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "{other}");
    }

    release(&mut vcx, "enter");
    press(&mut vcx, "enter");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(
        answer.try_recv(),
        Ok(Answer::Allow),
        "a fresh Enter answers"
    );
}

/// S7: a question untouched until it armed answers its first confirm key -
/// the key-up rule costs a user who waits nothing.
#[gpui_kit::test]
async fn the_first_key_after_arming_answers(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked(cx, request(false));
    tap(&mut vcx, "space");
    assert_eq!(answer.try_recv(), Ok(Answer::Allow));
}

/// S7: arming counts from when the window is active, not from when the
/// question opened: time spent behind another app doesn't count.
#[gpui_kit::test]
async fn arming_counts_from_the_window_being_active(cx: &mut TestAppContext) {
    let confirm = crate::ui::confirm_dialog::confirm_id(super::ID_PREFIX);
    let (mut vcx, mut answer, _) = asked_unarmed(cx, request(false));
    vcx.deactivate_window();
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    vcx.executor().advance_clock(APPROVAL_ARMING_DELAY * 4);
    click(&mut vcx, &confirm);
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "inactive");

    vcx.update(|window, _| window.activate_window());
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    click(&mut vcx, &confirm);
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty), "just active");

    vcx.executor().advance_clock(APPROVAL_ARMING_DELAY);
    click(&mut vcx, &confirm);
    assert_eq!(answer.try_recv(), Ok(Answer::Allow), "active for the delay");
}

/// App#520: a press outside the question - meant for the window behind -
/// neither closes nor denies it.
#[gpui_kit::test]
async fn a_press_outside_the_question_does_nothing(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked(cx, request(false));
    // The bottom-left corner: the backdrop, below the band at the top it
    // leaves to the title bar.
    let corner = vcx.update(|window, cx| {
        window.render_frame(cx);
        gpui_kit::point(
            gpui_kit::px(4.),
            window.viewport_size().height - gpui_kit::px(4.),
        )
    });
    vcx.simulate_click(corner, gpui_kit::Modifiers::none());
    vcx.run_until_parked();
    assert!(dialog_open(&mut vcx), "still asking");
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty));
}

/// S1: the irreversible shortcut and the alternate's key wait to arm too.
#[gpui_kit::test]
async fn a_new_questions_shortcuts_wait_to_arm(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked_unarmed(cx, request(true));
    press(&mut vcx, "secondary-backspace");
    assert!(dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty));

    let mut connect = request(false);
    connect.asking = Asking::Connect {
        client: ConnectClient::Known,
    };
    let (mut vcx, mut answer, _) = asked_unarmed(cx, connect);
    press(&mut vcx, "secondary-enter");
    assert!(dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty));
}

/// S1: Escape and Cancel answer at once. S7: a click on Allow waits to arm
/// like the keys - one aimed at the window behind can land on it.
#[gpui_kit::test]
async fn cancels_answer_a_new_question_at_once_and_allow_waits(cx: &mut TestAppContext) {
    use crate::ui::confirm_dialog::{cancel_id, confirm_id};
    let (mut vcx, mut answer, _) = asked_unarmed(cx, request(false));
    press(&mut vcx, "escape");
    assert_eq!(answer.try_recv(), Ok(Answer::Deny), "Escape");

    let (mut vcx, mut answer, _) = asked_unarmed(cx, request(false));
    click(&mut vcx, &cancel_id(super::ID_PREFIX));
    assert_eq!(answer.try_recv(), Ok(Answer::Deny), "Cancel");

    let (mut vcx, mut answer, _) = asked_unarmed(cx, request(false));
    click(&mut vcx, &confirm_id(super::ID_PREFIX));
    assert!(dialog_open(&mut vcx));
    assert_eq!(
        answer.try_recv(),
        Err(TryRecvError::Empty),
        "Allow, unarmed"
    );
    vcx.executor().advance_clock(APPROVAL_ARMING_DELAY);
    click(&mut vcx, &confirm_id(super::ID_PREFIX));
    assert_eq!(answer.try_recv(), Ok(Answer::Allow), "Allow, armed");
}

#[gpui_kit::test]
async fn a_withdrawn_question_closes_and_answers_nothing(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, question) = asked(cx, request(true));
    // As the gate does: from a job on the main thread, not inside a window.
    cx.update(|cx| withdraw(question, cx));
    vcx.run_until_parked();
    assert!(!dialog_open(&mut vcx));
    crate::ui::confirm_dialog::deliver_first_frame(&mut vcx);
    assert_eq!(answer.try_recv(), Err(TryRecvError::Closed));
}

#[test]
fn the_dialog_shows_every_target_and_parameter() {
    with_recorded_text(|cx, recorded: &RecordingTextSystem| {
        let _asked = asked(cx, request(true));
        for text in [
            "Delete 2 Pods?",
            "delete_pods",
            "dev",
            "team-a",
            "api-7d9f",
            "web-55c2",
            "Replicas",
            "2 → 3",
            "Cancel",
            "Delete",
        ] {
            assert!(recorded.families_of(text).is_some(), "{text:?} is drawn");
        }
    });
}

/// `mcp-connect-and-focus` 2.1: connecting a context is the recoverable tier,
/// so Enter allows it and Escape denies it.
#[gpui_kit::test]
async fn enter_allows_a_connection(cx: &mut TestAppContext) {
    let request = ApprovalRequest::connect(
        "staging",
        Some(("qa-bastion", crate::config::tunnels::TunnelKind::Ssh)),
        ConnectClient::Unknown,
    );
    assert_eq!(
        super::details(&request)
            .iter()
            .map(|detail| (detail.label.to_string(), detail.value.to_string()))
            .collect::<Vec<_>>(),
        [
            ("Agent tool".to_string(), "connect_context".to_string()),
            ("Context".to_string(), "staging".to_string()),
            ("Tunnel".to_string(), "qa-bastion (SSH tunnel)".to_string()),
        ],
        "a connection names its context and tunnel, and no namespace or kind"
    );
    let (mut vcx, mut answer, _) = asked(cx, request);
    press(&mut vcx, "enter");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::Allow));
}

#[gpui_kit::test]
async fn escape_denies_a_connection(cx: &mut TestAppContext) {
    let (mut vcx, mut answer, _) = asked(
        cx,
        ApprovalRequest::connect("staging", None, ConnectClient::Unknown),
    );
    press(&mut vcx, "escape");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::Deny));
}

/// The user's decision on review of App#435: showing an agent-only context in
/// a window asks in the recoverable tier, and the question and its body say
/// that every agent can then use it.
#[gpui_kit::test]
async fn showing_in_a_window_says_other_agents_can_then_use_it(cx: &mut TestAppContext) {
    let request = ApprovalRequest::show_in_window("staging");
    assert!(!request.irreversible());
    let confirmation = super::confirmation(&request, Some("⌘↵"));
    let body = confirmation.body.plain();
    assert!(
        body.contains("every agent can use this cluster without asking you"),
        "{body}"
    );
    let (mut vcx, mut answer, _) = asked(cx, request);
    press(&mut vcx, "enter");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::Allow));
}

/// App#490: with the asking client known, a connection offers "Allow until
/// this client exits" beside the default "Allow for this session". Enter
/// takes the default; the second choice has its own key and its own button.
#[gpui_kit::test]
async fn a_known_client_is_offered_both_scopes(cx: &mut TestAppContext) {
    let request = ApprovalRequest::connect("staging", None, ConnectClient::Known);
    assert_eq!(request.confirm, "Allow for this session");
    let confirmation = super::confirmation(&request, Some("⌘↵"));
    let body = confirmation.body.plain();
    assert!(body.contains("Allowed until this client exits"), "{body}");

    let (mut vcx, mut answer, _) = asked(cx, request.clone());
    press(&mut vcx, "enter");
    assert_eq!(answer.try_recv(), Ok(Answer::Allow), "Enter: this session");

    let (mut vcx, mut answer, _) = asked(cx, request.clone());
    press(&mut vcx, "secondary-enter");
    assert!(!dialog_open(&mut vcx));
    assert_eq!(
        answer.try_recv(),
        Ok(Answer::AllowForClient),
        "its key: until the client exits"
    );

    let (mut vcx, mut answer, _) = asked(cx, request);
    click(
        &mut vcx,
        &crate::ui::confirm_dialog::alternate_id(super::ID_PREFIX),
    );
    assert!(!dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Ok(Answer::AllowForClient), "its button");
}

/// With no client named, a connection is allowed for the session only: no
/// second choice, and its key does nothing.
#[gpui_kit::test]
async fn an_unknown_client_is_offered_this_session_only(cx: &mut TestAppContext) {
    let request = ApprovalRequest::connect("staging", None, ConnectClient::Unknown);
    let confirmation = super::confirmation(&request, Some("⌘↵"));
    let body = confirmation.body.plain();
    assert!(!body.contains("until this client exits"), "{body}");
    let (mut vcx, mut answer, _) = asked(cx, request);
    press(&mut vcx, "secondary-enter");
    assert!(dialog_open(&mut vcx));
    assert_eq!(answer.try_recv(), Err(TryRecvError::Empty));
}

/// Clicks the element `id` (a button).
fn click(vcx: &mut VisualTestContext, id: &str) {
    use gpui_kit::test::TestWindowExt as _;
    let id: &'static str = Box::leak(id.to_string().into_boxed_str());
    let at = vcx.update(|window, cx| {
        window.render_frame(cx);
        window.find(id).bounds().center()
    });
    vcx.simulate_click(at, gpui_kit::Modifiers::none());
    vcx.run_until_parked();
}

/// The three buttons stay inside the dialog: one drawn past its edge can't
/// be pressed - the press lands on the backdrop, which ignores it (App#520) -
/// as App#491's Linux CI found when wider text pushed "Allow until this
/// client exits" off the default-width dialog.
#[gpui_kit::test]
async fn every_button_lies_inside_the_dialog(cx: &mut TestAppContext) {
    use crate::ui::confirm_dialog::{alternate_id, cancel_id, confirm_id};
    use gpui_kit::test::TestWindowExt as _;
    let (mut vcx, _answer, _) = asked(
        cx,
        ApprovalRequest::connect("staging", None, ConnectClient::Known),
    );
    vcx.update(|window, cx| window.render_frame(cx));
    // gpui-component's selector for the first dialog layer's popup.
    let dialog = vcx.debug_bounds("dialog-0").expect("the dialog is drawn");
    vcx.update(|window, _| {
        for id in [
            cancel_id(super::ID_PREFIX),
            alternate_id(super::ID_PREFIX),
            confirm_id(super::ID_PREFIX),
        ] {
            let id: &'static str = Box::leak(id.to_string().into_boxed_str());
            let bounds = window.find(id).bounds();
            assert!(
                bounds.left() >= dialog.left() && bounds.right() <= dialog.right(),
                "{id} at {bounds:?} is outside the dialog at {dialog:?}"
            );
        }
    });
}

/// The app with its shell up and no window open, as in quiet mode, with "is
/// Fernrohr active" following window activation and a recording backend.
fn quiet_app(cx: &mut TestAppContext) -> std::sync::Arc<crate::notify::testing::Recorder> {
    cx.executor().allow_parking();
    let workspace = crate::util::test_paths::temp_path("approval-workspace");
    let keymap = crate::util::test_paths::temp_path("approval-keymap");
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        crate::util::shell::init(cx, workspace, &keymap);
    });
    let recorder = cx.update(crate::notify::testing::record);
    cx.update(crate::notify::set_test_active_follows_windows);
    recorder
}

fn posted(cx: &mut TestAppContext, recorder: &crate::notify::testing::Recorder) -> Vec<String> {
    cx.update(|cx| crate::notify::test_flush(cx));
    cx.run_until_parked();
    recorder
        .posted()
        .into_iter()
        .map(|note| note.body)
        .collect()
}

/// `desktop-notifications` B1: Fernrohr in the background when an agent
/// asks, the request notifies - even though reopening a window to ask in
/// makes Fernrohr active before the notification is raised.
#[gpui_kit::test]
async fn a_request_while_in_the_background_notifies(cx: &mut TestAppContext) {
    let recorder = quiet_app(cx);
    assert!(!cx.update(|cx| crate::notify::app_is_active(cx)));

    let (reply, _answer) = oneshot::channel();
    let question = cx.update(|cx| {
        super::open(
            ApprovalRequest::connect("cluster-a", None, ConnectClient::Unknown),
            reply,
            cx,
        )
    });
    cx.run_until_parked();
    let question = question.await.expect("a window reopened to ask in");
    assert!(
        cx.update(|cx| crate::notify::app_is_active(cx)),
        "asking made Fernrohr active, so a later sample would have posted nothing"
    );

    assert_eq!(
        posted(cx, &recorder),
        ["An agent is asking to connect cluster-a."],
        "the context and request, never the client's name"
    );
    cx.update(|cx| withdraw(question, cx));
    posted(cx, &recorder);
    assert_eq!(recorder.withdrawn(), recorder.posted_ids());
}

/// With Fernrohr in front, the dialog is the only signal.
#[gpui_kit::test]
async fn a_request_while_in_front_posts_nothing(cx: &mut TestAppContext) {
    let recorder = quiet_app(cx);
    let (reply, _answer) = oneshot::channel();
    let first = cx.update(|cx| super::open(request(false), reply, cx));
    cx.run_until_parked();
    let first = first.await.expect("asked");
    cx.update(|cx| super::settle(first.id(), cx));
    let posted_before = posted(cx, &recorder).len();

    let (reply, _answer) = oneshot::channel();
    let second = cx.update(|cx| super::open(request(false), reply, cx));
    cx.run_until_parked();
    second.await.expect("asked in the open window");
    assert_eq!(posted(cx, &recorder).len(), posted_before, "nothing new");
}

mod early_click;
mod held_enter;
mod per_request;
mod trace;
mod withdrawal;
