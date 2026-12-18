//! App#534 option C: a hold allowed until the client exits has no idle limit.
//! It stays while the client runs, gets its grace period once the client
//! exits, and the user can end it at any time.
//!
//! The client is a real child process, so exiting is the kernel's answer, not
//! a flag a test sets.

use crate::consts::{MCP_CLIENT_EXIT_POLL, MCP_SESSION_GRACE};
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::session::{
    AgentId, ClientProcess, ClusterRegistry, Holder, LingerId, LingerUntil, LiveAgents,
};
use gpui_kit::TestAppContext;
use std::process::{Child, Command};
use std::time::Duration;

/// Longer than any idle cap the app ever had (15 min, App#490).
const LONG_IDLE: Duration = Duration::from_secs(60 * 60);

/// A client process this test starts and stops; killed on drop so a failed
/// assertion doesn't leave it running.
struct Client(Child);

impl Client {
    fn start() -> Self {
        Self(
            Command::new("sleep")
                .arg("600")
                .spawn()
                .expect("sleep starts"),
        )
    }

    fn process(&self) -> ClientProcess {
        ClientProcess::of(self.0.id()).expect("the child is visible")
    }

    fn exit(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.exit();
    }
}

/// `client`'s session holds "demo" until the client exits, then ends. Returns
/// the hold it leaves behind.
fn kept_hold(cx: &mut TestAppContext, client: ClientProcess) -> LingerId {
    let agent = AgentId::next();
    cx.update(|cx| {
        ClusterRegistry::insert_test_session(cx, "demo", ConnectionState::Connecting);
        LiveAgents::open_for(cx, agent, Some("assistant".into()), Some(client));
        assert!(ClusterRegistry::hold(cx, "demo", agent));
        LiveAgents::hold_for_client(cx, agent, "demo");
        LiveAgents::end(cx, agent, MCP_SESSION_GRACE);
    });
    match cx
        .update(|cx| ClusterRegistry::holders(cx, "demo"))
        .as_slice()
    {
        [Holder::Lingering(hold)] => *hold,
        holders => panic!("one lingering hold, got {holders:?}"),
    }
}

fn until(cx: &mut TestAppContext, hold: LingerId) -> Option<LingerUntil> {
    cx.update(|cx| ClusterRegistry::lingered(cx, "demo", hold))
        .map(|lingered| lingered.until)
}

fn connected(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| ClusterRegistry::existing_connection(cx, "demo").is_some())
}

/// The acceptance case: held long past the old idle cap while the client
/// runs; once it exits, released after the poll and the grace period.
#[gpui_kit::test]
async fn a_kept_hold_lasts_while_its_client_runs_and_goes_after_it_exits(cx: &mut TestAppContext) {
    let mut client = Client::start();
    let hold = kept_hold(cx, client.process());

    cx.executor().advance_clock(LONG_IDLE);
    cx.run_until_parked();
    assert!(connected(cx), "no idle limit while the client runs");
    assert_eq!(until(cx, hold), Some(LingerUntil::ClientExits));

    client.exit();
    cx.executor().advance_clock(MCP_CLIENT_EXIT_POLL);
    cx.run_until_parked();
    assert_eq!(
        until(cx, hold),
        Some(LingerUntil::Grace(MCP_SESSION_GRACE)),
        "the exit noticed, the grace period runs"
    );
    assert!(connected(cx), "still open for the grace period");

    cx.executor()
        .advance_clock(MCP_SESSION_GRACE + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(!connected(cx), "released after the grace period");
}

/// After its client exits, a kept hold can't be taken back: a new process of
/// the same program is another client.
#[gpui_kit::test]
async fn a_restarted_client_cannot_take_back_an_exited_clients_hold(cx: &mut TestAppContext) {
    let mut client = Client::start();
    kept_hold(cx, client.process());
    client.exit();
    cx.executor().advance_clock(MCP_CLIENT_EXIT_POLL);
    cx.run_until_parked();

    let restarted = Client::start();
    let next = AgentId::next();
    cx.update(|cx| LiveAgents::open_for(cx, next, None, Some(restarted.process())));
    assert!(
        cx.update(|cx| ClusterRegistry::holders(cx, "demo"))
            .iter()
            .all(|holder| matches!(holder, Holder::Lingering(_))),
        "nothing taken back"
    );
}

/// The user ends a kept hold between the client's sessions: the connection
/// closes, and the client's next session holds nothing.
#[gpui_kit::test]
async fn ending_a_kept_hold_revokes_it(cx: &mut TestAppContext) {
    let client = Client::start();
    let hold = kept_hold(cx, client.process());

    cx.update(|cx| ClusterRegistry::end_lingering(cx, hold));
    assert!(!connected(cx));

    cx.update(|cx| ClusterRegistry::insert_test_session(cx, "demo", ConnectionState::Connecting));
    let next = AgentId::next();
    cx.update(|cx| LiveAgents::open_for(cx, next, None, Some(client.process())));
    assert!(
        cx.update(|cx| ClusterRegistry::holders(cx, "demo"))
            .is_empty(),
        "the next session must ask again"
    );
}

/// Disconnect revokes a kept hold too (security pass 2, S4).
#[gpui_kit::test]
async fn disconnecting_revokes_a_kept_hold(cx: &mut TestAppContext) {
    let client = Client::start();
    kept_hold(cx, client.process());

    cx.update(|cx| ClusterRegistry::release_all(cx, "demo"));
    assert!(!connected(cx));

    cx.update(|cx| ClusterRegistry::insert_test_session(cx, "demo", ConnectionState::Connecting));
    let next = AgentId::next();
    cx.update(|cx| LiveAgents::open_for(cx, next, None, Some(client.process())));
    assert!(
        cx.update(|cx| ClusterRegistry::holders(cx, "demo"))
            .is_empty()
    );
}

/// Stopping MCP: no session can take a kept hold back any more, so it gets
/// its grace period even though the client still runs.
#[gpui_kit::test]
async fn stopping_mcp_starts_a_kept_holds_grace_period(cx: &mut TestAppContext) {
    let client = Client::start();
    let hold = kept_hold(cx, client.process());

    cx.update(|cx| LiveAgents::end_all(cx, MCP_SESSION_GRACE));
    assert_eq!(until(cx, hold), Some(LingerUntil::Grace(MCP_SESSION_GRACE)));
    cx.executor()
        .advance_clock(MCP_SESSION_GRACE + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(!connected(cx));
}

/// A session of the same client takes the hold back: the watcher has nothing
/// left to watch, and the client exiting later changes nothing it holds now.
#[gpui_kit::test]
async fn a_taken_back_hold_is_the_new_sessions_own(cx: &mut TestAppContext) {
    let client = Client::start();
    kept_hold(cx, client.process());
    let next = AgentId::next();
    cx.update(|cx| LiveAgents::open_for(cx, next, None, Some(client.process())));
    assert_eq!(
        cx.update(|cx| ClusterRegistry::holders(cx, "demo")),
        [Holder::Agent(next)]
    );
    cx.executor().advance_clock(LONG_IDLE);
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| ClusterRegistry::holders(cx, "demo")),
        [Holder::Agent(next)]
    );
}
