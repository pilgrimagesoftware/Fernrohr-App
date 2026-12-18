//! `namespace-sets` 1.1-1.2: the set rules, and the file's first run and a bad
//! parse.

use super::{NamespaceSetConfig, NamespaceSetsConfig, SetError, SetId};

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn team() -> NamespaceSetsConfig {
    let mut sets = NamespaceSetsConfig::default();
    sets.create("team-workloads", names(&["team-b", "team-a"]))
        .unwrap();
    sets
}

#[test]
fn a_created_set_keeps_its_namespaces_sorted() {
    let sets = team();
    assert_eq!(
        sets.find("team-workloads"),
        Some(&NamespaceSetConfig {
            id: SetId(1),
            name: "team-workloads".into(),
            namespaces: names(&["team-a", "team-b"]),
        })
    );
}

#[test]
fn a_duplicate_or_empty_name_is_refused() {
    let mut sets = team();
    assert_eq!(
        sets.create("team-workloads", names(&["payments"])),
        Err(SetError::NameTaken)
    );
    assert_eq!(
        sets.create("  ", names(&["payments"])),
        Err(SetError::EmptyName)
    );
    assert_eq!(sets.sets.len(), 1);
}

#[test]
fn an_empty_set_is_refused_and_the_last_namespace_stays() {
    let mut sets = team();
    assert_eq!(
        sets.create("nothing", Vec::new()),
        Err(SetError::NoNamespaces)
    );
    sets.apply_to("team-workloads", "team-b", false).unwrap();
    assert_eq!(
        sets.apply_to("team-workloads", "team-a", false),
        Err(SetError::NoNamespaces)
    );
    assert_eq!(sets.find("team-workloads").unwrap().namespaces, ["team-a"]);
}

/// A set may hold a namespace the connected cluster doesn't have: nothing
/// here knows the cluster's list, so it's kept like any other.
#[test]
fn a_namespace_absent_from_the_cluster_is_kept() {
    let mut sets = team();
    sets.apply_to("team-workloads", "retired-team", true)
        .unwrap();
    assert_eq!(
        sets.find("team-workloads").unwrap().namespaces,
        ["retired-team", "team-a", "team-b"]
    );
}

#[test]
fn renaming_keeps_the_place_and_refuses_a_taken_name() {
    let mut sets = team();
    sets.create("payments", names(&["payments"])).unwrap();
    assert_eq!(
        sets.rename("payments", "team-workloads"),
        Err(SetError::NameTaken)
    );
    sets.rename("team-workloads", "team").unwrap();
    assert_eq!(sets.sets[0].name, "team", "first still");
    sets.rename("team", "team").unwrap();
}

#[test]
fn removing_a_set() {
    let mut sets = team();
    assert!(sets.remove_set("team-workloads"));
    assert!(!sets.remove_set("team-workloads"));
    assert!(sets.sets.is_empty());
}

/// `namespace-set-reference` 1.1: a rename keeps a set's id, and a new set
/// never takes an id a set still holds.
#[test]
fn a_rename_keeps_the_id_and_a_new_set_never_reuses_one() {
    let mut sets = team();
    let first = sets.find("team-workloads").unwrap().id;
    sets.rename("team-workloads", "platform").unwrap();
    assert_eq!(sets.find("platform").unwrap().id, first);
    assert_eq!(sets.find_by_id(first).unwrap().name, "platform");

    let second = sets.create("payments", names(&["payments"])).unwrap();
    let third = sets.create("billing", names(&["billing"])).unwrap();
    assert!(first < second && second < third);
    // Deleting a set frees nothing a later create would take - the newest
    // one included.
    assert!(sets.remove_set("payments"));
    assert!(sets.remove_set("billing"));
    let fourth = sets.create("audit", names(&["audit"])).unwrap();
    assert!(fourth > third, "{fourth:?} after {third:?}");

    // And past a save and load.
    let reloaded: NamespaceSetsConfig = toml::from_str(&toml::to_string(&sets).unwrap()).unwrap();
    assert!(reloaded.last_id >= fourth);
    assert_eq!(
        sets.find_by_id(second),
        None,
        "a deleted set's id finds nothing"
    );
    assert_eq!(sets.find_by_id(SetId::UNASSIGNED), None);
}

/// `namespace-set-reference` 1.2: a file from before ids loads with unique
/// ids in file order; a hand-copied duplicate id gets a fresh one; and the
/// file written back still parses with the struct older builds have.
#[test]
fn sets_without_ids_get_them_in_file_order_and_stay_readable_by_older_builds() {
    let older = "[[sets]]\nname = \"b\"\nnamespaces = [\"team-b\"]\n\n\
                 [[sets]]\nname = \"a\"\nnamespaces = [\"team-a\"]\n\n\
                 [[sets]]\nid = 1\nname = \"c\"\nnamespaces = [\"team-c\"]\n";
    let mut sets: NamespaceSetsConfig = toml::from_str(older).unwrap();
    assert!(sets.assign_ids(), "ids were missing");
    let ids: Vec<_> = sets.sets.iter().map(|set| set.id).collect();
    // `c` kept the 1 it had; `b` and `a` follow it, in file order.
    assert_eq!(ids, [SetId(2), SetId(3), SetId(1)]);
    assert!(!sets.assign_ids(), "a second pass changes nothing");

    let mut duplicated = sets.clone();
    duplicated.sets[1].id = SetId(2);
    assert!(duplicated.assign_ids());
    // Past every id handed out so far (3), not just those held (2).
    assert_eq!(
        duplicated.sets[1].id,
        SetId(4),
        "the second holder of 2 moves"
    );

    /// A set as builds before `namespace-set-reference` read it.
    #[derive(serde::Deserialize)]
    struct OlderSet {
        name: String,
        namespaces: Vec<String>,
    }
    #[derive(serde::Deserialize)]
    struct OlderSets {
        sets: Vec<OlderSet>,
    }
    let written = toml::to_string(&sets).unwrap();
    let read: OlderSets = toml::from_str(&written).unwrap();
    let read: Vec<_> = read
        .sets
        .iter()
        .map(|set| (set.name.as_str(), set.namespaces.clone()))
        .collect();
    assert_eq!(
        read,
        [
            ("b", names(&["team-b"])),
            ("a", names(&["team-a"])),
            ("c", names(&["team-c"]))
        ]
    );
}

#[test]
fn first_run_writes_an_empty_file_and_sets_round_trip() {
    let path = crate::util::test_paths::temp_path("namespace-sets-config");
    let loaded: NamespaceSetsConfig = crate::config::load(&path);
    assert!(loaded.sets.is_empty());
    assert!(path.exists(), "first run writes the file");

    let sets = team();
    crate::config::save(&path, &sets).unwrap();
    let reloaded: NamespaceSetsConfig = crate::config::load(&path);
    assert_eq!(reloaded, sets);
    let _ = std::fs::remove_file(path);
}

#[test]
fn a_file_that_fails_to_parse_is_left_alone_and_yields_no_sets() {
    let path = crate::util::test_paths::temp_path("namespace-sets-config");
    std::fs::write(&path, "sets = \"not a list\"").unwrap();
    let loaded: NamespaceSetsConfig = crate::config::load(&path);
    assert!(loaded.sets.is_empty());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "sets = \"not a list\""
    );
    let _ = std::fs::remove_file(path);
}
