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
    let set = sets.find("team-workloads").unwrap();
    assert_eq!(
        set,
        &NamespaceSetConfig {
            id: set.id,
            name: "team-workloads".into(),
            namespaces: names(&["team-a", "team-b"]),
        }
    );
}

/// App#559: a new set's id is a random UUID v4, never the nil placeholder.
#[test]
fn a_new_set_gets_a_uuid_v4() {
    let id = team().find("team-workloads").unwrap().id;
    assert!(id.is_assigned());
    assert_eq!(id.0.get_version_num(), 4, "{id:?}");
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

/// `namespace-set-reference` 1.1 and App#559: a rename keeps a set's id, and
/// no set - created after any number of deletes - ever takes an id another set
/// held, past a save and load too.
#[test]
fn a_rename_keeps_the_id_and_a_new_set_never_reuses_one() {
    let mut sets = team();
    let first = sets.find("team-workloads").unwrap().id;
    sets.rename("team-workloads", "platform").unwrap();
    assert_eq!(sets.find("platform").unwrap().id, first);
    assert_eq!(sets.find_by_id(first).unwrap().name, "platform");

    let mut handed_out = std::collections::HashSet::from([first]);
    for round in 0..50 {
        let id = sets.create("churn", names(&["churn"])).unwrap();
        assert!(handed_out.insert(id), "round {round} reused {id:?}");
        assert!(sets.remove_set("churn"));
        assert_eq!(
            sets.find_by_id(id),
            None,
            "a deleted set's id finds nothing"
        );
    }

    let reloaded: NamespaceSetsConfig = toml::from_str(&toml::to_string(&sets).unwrap()).unwrap();
    assert_eq!(reloaded, sets, "ids survive a save and load");
    assert_eq!(reloaded.find_by_id(first).unwrap().name, "platform");
    assert_eq!(sets.find_by_id(SetId::UNASSIGNED), None);
}

/// `namespace-set-reference` 1.2 and App#559: a file from before ids loads
/// with a fresh id for each set; a UUID already there is kept; a numeric id
/// (from an unreleased develop build, `u32::MAX` included) or a malformed one
/// reads as none rather than failing the file; a hand-copied duplicate gets a
/// fresh id; and the file written back still parses with the struct older
/// builds have.
#[test]
fn sets_without_usable_ids_get_them_and_stay_readable_by_older_builds() {
    let kept = "6f1c1d1e-5b0a-4c39-9d43-0b3c0b8f2a11";
    let older = format!(
        "last_id = 4294967295\n\n\
         [[sets]]\nname = \"b\"\nnamespaces = [\"team-b\"]\n\n\
         [[sets]]\nid = 4294967295\nname = \"a\"\nnamespaces = [\"team-a\"]\n\n\
         [[sets]]\nid = \"{kept}\"\nname = \"c\"\nnamespaces = [\"team-c\"]\n\n\
         [[sets]]\nid = \"not-a-uuid\"\nname = \"d\"\nnamespaces = [\"team-d\"]\n"
    );
    let mut sets: NamespaceSetsConfig = toml::from_str(&older).unwrap();
    let read: Vec<_> = sets.sets.iter().map(|set| set.id.is_assigned()).collect();
    assert_eq!(
        read,
        [false, false, true, false],
        "only the UUID reads as an id"
    );
    assert!(sets.assign_ids(), "ids were missing");
    assert_eq!(sets.sets[2].id.0.to_string(), kept, "a UUID is kept");
    let ids: std::collections::HashSet<_> = sets.sets.iter().map(|set| set.id).collect();
    assert_eq!(ids.len(), 4, "every set has its own id");
    assert!(ids.iter().all(|id| id.is_assigned()));
    assert!(!sets.assign_ids(), "a second pass changes nothing");

    let mut duplicated = sets.clone();
    duplicated.sets[1].id = duplicated.sets[0].id;
    assert!(duplicated.assign_ids());
    assert_eq!(
        duplicated.sets[0].id, sets.sets[0].id,
        "the first holder keeps it"
    );
    assert_ne!(
        duplicated.sets[1].id, sets.sets[0].id,
        "the second holder moves"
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
    assert!(!written.contains("last_id"), "{written}");
    assert!(written.contains(&format!("id = \"{kept}\"")), "{written}");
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
            ("c", names(&["team-c"])),
            ("d", names(&["team-d"]))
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
