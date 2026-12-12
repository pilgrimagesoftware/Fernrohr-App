//! Security pass 2, S7: closing the last window on a context an agent also
//! holds. The agent's hold outlives the window, as the user decided, so the
//! close asks - Close Window keeps the agent connected; Close and End Agent's
//! Hold ends its hold, and the context disconnects.

use super::tests::{Harness, harness};
use crate::k8s::cluster::session::{AgentId, ClusterRegistry, Holder, LiveAgents};
use gpui_kit::TestAppContext;

impl Harness {
    /// Holds the window's context, `demo`, for this window alone and for a
    /// live agent too; returns the agent.
    fn share_with_an_agent(&mut self) -> AgentId {
        let agent = AgentId::next();
        self.vcx.update(|window, cx| {
            let window_id = window.window_handle().window_id();
            if ClusterRegistry::window_holder_count(cx, "demo") == 0 {
                ClusterRegistry::hold(cx, "demo", window_id);
            }
            LiveAgents::open(cx, agent, Some("assistant".into()));
            assert!(
                ClusterRegistry::hold(cx, "demo", agent),
                "the agent holds demo"
            );
        });
        self.vcx.run_until_parked();
        agent
    }

    /// Asks to close through the close button's hook, as the app installs it.
    fn press_close(&mut self) {
        self.vcx.update(|window, cx| {
            window.on_window_should_close(cx, crate::util::shell::tabs::close_requested)
        });
        assert!(!self.vcx.simulate_close(), "the agent's hold makes it ask");
        self.vcx.run_until_parked();
        assert!(self.dialog_open(), "and asks");
        self.first_frame();
    }
}

fn agent_holds(cx: &mut TestAppContext, agent: AgentId) -> bool {
    cx.update(|cx| ClusterRegistry::holders(cx, "demo").contains(&Holder::Agent(agent)))
}

/// Close Window (Enter) closes and leaves the agent connected.
#[gpui_kit::test]
async fn closing_keeps_the_agent_connected_by_default(cx: &mut TestAppContext) {
    let mut h = harness(cx, None);
    let agent = h.share_with_an_agent();

    h.press_close();
    h.press("enter");
    assert!(h.vcx.windows().is_empty(), "the window closed");
    assert!(
        agent_holds(&mut h.vcx.cx, agent),
        "the agent still holds demo"
    );
    assert!(
        h.vcx
            .cx
            .update(|cx| ClusterRegistry::existing_connection(cx, "demo").is_some()),
        "demo stays connected"
    );
}

/// Close and End Agent's Hold (its key) closes, ends the agent's hold, and
/// demo disconnects.
#[gpui_kit::test]
async fn closing_can_end_the_agents_hold(cx: &mut TestAppContext) {
    let mut h = harness(cx, None);
    let agent = h.share_with_an_agent();

    h.press_close();
    h.press("secondary-enter");
    assert!(h.vcx.windows().is_empty(), "the window closed");
    assert!(!agent_holds(&mut h.vcx.cx, agent), "the agent's hold ended");
    assert!(
        h.vcx
            .cx
            .update(|cx| ClusterRegistry::existing_connection(cx, "demo").is_none()),
        "demo disconnected"
    );
}

/// Escape keeps the window, and the agent's hold.
#[gpui_kit::test]
async fn escape_keeps_both(cx: &mut TestAppContext) {
    let mut h = harness(cx, None);
    let agent = h.share_with_an_agent();

    h.press_close();
    h.press("escape");
    assert_eq!(h.vcx.windows().len(), 1, "the window stays");
    assert!(agent_holds(&mut h.vcx.cx, agent));
}

/// What the question says about a context an agent keeps: with the second
/// button, that it can end the hold; without (an unsaved edit makes the
/// question irreversible), where to end it instead.
#[test]
fn the_question_names_what_an_agent_keeps() {
    use crate::util::shell::close_agents::agent_kept_sentence;
    assert_eq!(agent_kept_sentence(&[], true), None);
    let one = agent_kept_sentence(&["prod".into()], true).expect("a sentence");
    assert_eq!(
        one.plain(),
        "An agent keeps \u{201c}prod\u{201d} connected after this window closes. \
         Close and End Agent's Hold disconnects it too."
    );
    let without = agent_kept_sentence(&["prod".into(), "dev".into()], false).expect("a sentence");
    assert!(
        without.plain().starts_with("Agents keep "),
        "{}",
        without.plain()
    );
    assert!(
        without.plain().contains("Connections window"),
        "{}",
        without.plain()
    );
}

/// Security review 2026-12-11 S4: a hold left lingering by an ended session
/// - "Allow until this client exits" - keeps demo connected too, so the close
/// still asks, and ending the agent's hold releases it.
#[gpui_kit::test]
async fn a_lingering_hold_still_asks_and_can_be_ended(cx: &mut TestAppContext) {
    let mut h = harness(cx, None);
    let agent = h.share_with_an_agent();
    let lingering = h.vcx.update(|_, cx| {
        ClusterRegistry::linger_agent(cx, agent, std::time::Duration::from_secs(900))
    });
    assert_eq!(lingering.len(), 1, "the ended session's hold lingers");

    h.press_close();
    h.press("secondary-enter");
    assert!(h.vcx.windows().is_empty(), "the window closed");
    let holders = h.vcx.cx.update(|cx| ClusterRegistry::holders(cx, "demo"));
    assert!(holders.is_empty(), "nothing holds demo: {holders:?}");
}
