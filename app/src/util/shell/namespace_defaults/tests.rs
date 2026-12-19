//! `namespace-set-reference` 2.2: resolving a scope that follows a set.

use super::resolve;
use crate::config::namespaces::{NamespaceSetsConfig, SetId};

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_live_set_gives_its_current_namespaces_and_keeps_its_id() {
    let mut sets = NamespaceSetsConfig::default();
    let id = sets.create("team-workloads", names(&["team-a"])).unwrap();
    sets.apply_to("team-workloads", "team-b", true).unwrap();
    assert_eq!(
        resolve(Some(id), &names(&["team-a"]), &sets),
        (names(&["team-a", "team-b"]), Some(id))
    );
}

#[test]
fn a_missing_set_gives_the_saved_namespaces_with_no_id() {
    let sets = NamespaceSetsConfig::default();
    assert_eq!(
        resolve(Some(SetId::random()), &names(&["team-a"]), &sets),
        (names(&["team-a"]), None)
    );
}

#[test]
fn a_static_scope_stays_static_even_when_a_set_matches_it() {
    let mut sets = NamespaceSetsConfig::default();
    sets.create("team-workloads", names(&["team-a"])).unwrap();
    assert_eq!(
        resolve(None, &names(&["team-a"]), &sets),
        (names(&["team-a"]), None)
    );
}
