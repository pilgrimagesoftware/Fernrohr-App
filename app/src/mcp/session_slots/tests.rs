//! Security pass 2, S12: one launcher can't take every session slot.

use super::SessionSlots;
use crate::consts::{MCP_MAX_SESSIONS, MCP_MAX_SESSIONS_PER_CLIENT};
use crate::k8s::cluster::session::ClientProcess;
use std::sync::Arc;

#[test]
fn one_client_is_capped_but_others_still_get_slots() {
    let slots = Arc::new(SessionSlots::default());
    let greedy = Some(ClientProcess::for_test(100, 1));
    let held: Vec<_> = (0..MCP_MAX_SESSIONS_PER_CLIENT)
        .map(|_| slots.try_take(greedy).expect("under the per-client cap"))
        .collect();
    assert!(
        slots.try_take(greedy).is_none(),
        "the greedy client is capped"
    );
    assert!(
        slots
            .try_take(Some(ClientProcess::for_test(200, 1)))
            .is_some(),
        "another client still gets a slot"
    );
    drop(held);
    assert!(
        slots.try_take(greedy).is_some(),
        "a closed session frees its slot"
    );
}

#[test]
fn the_overall_cap_still_holds() {
    let slots = Arc::new(SessionSlots::default());
    let held: Vec<_> = (0..MCP_MAX_SESSIONS)
        .map(|pid| {
            slots
                .try_take(Some(ClientProcess::for_test(pid as u32 + 1, 1)))
                .expect("under the overall cap")
        })
        .collect();
    assert_eq!(held.len(), MCP_MAX_SESSIONS);
    assert!(
        slots
            .try_take(Some(ClientProcess::for_test(999, 1)))
            .is_none(),
        "no slot past the overall cap"
    );
}

#[test]
fn sessions_with_no_known_launcher_share_one_budget() {
    let slots = Arc::new(SessionSlots::default());
    let _held: Vec<_> = (0..MCP_MAX_SESSIONS_PER_CLIENT)
        .map(|_| slots.try_take(None).expect("under the cap"))
        .collect();
    assert!(slots.try_take(None).is_none());
}
