//! `namespace-sets` 3.3 and "Sets survive a restart": what the store saves is
//! what the next launch loads.

use super::NamespaceSets;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn edits_survive_a_relaunch(cx: &mut TestAppContext) {
    let path = crate::util::test_paths::temp_path("namespace-sets-store");
    cx.update(|cx| {
        NamespaceSets::init(path.clone(), cx);
        assert!(NamespaceSets::get(cx).sets.is_empty(), "first run");
        NamespaceSets::update(cx, |sets| {
            sets.create("team-workloads", vec!["team-a".into()])
        })
        .unwrap();
        NamespaceSets::update(cx, |sets| sets.apply_to("team-workloads", "team-b", true)).unwrap();
        // A refused change saves nothing.
        assert!(NamespaceSets::update(cx, |sets| sets.create("", vec!["x".into()])).is_err());
    });

    // The next launch.
    let relaunch = TestAppContext::single();
    relaunch.update(|cx| {
        NamespaceSets::init(path.clone(), cx);
        let sets = NamespaceSets::get(cx);
        assert_eq!(sets.sets.len(), 1);
        assert_eq!(
            sets.find("team-workloads").unwrap().namespaces,
            ["team-a", "team-b"]
        );
    });
    let _ = std::fs::remove_file(path);
}

/// `namespace-set-reference` 1.2 and App#559: a `namespace-sets.toml` written
/// before ids - or with a numeric id from an unreleased develop build - loads
/// with UUIDs, and they're saved back once, so the next launch reads the same
/// ids.
#[gpui_kit::test]
fn a_pre_change_file_gets_ids_saved_back(cx: &mut TestAppContext) {
    let path = crate::util::test_paths::temp_path("namespace-sets-ids");
    std::fs::write(
        &path,
        "last_id = 2\n\n\
         [[sets]]\nname = \"a\"\nnamespaces = [\"team-a\"]\n\n\
         [[sets]]\nid = 2\nname = \"b\"\nnamespaces = [\"team-b\"]\n",
    )
    .unwrap();
    let ids = cx.update(|cx| {
        NamespaceSets::init(path.clone(), cx);
        let ids: Vec<_> = NamespaceSets::get(cx)
            .sets
            .iter()
            .map(|set| set.id)
            .collect();
        assert!(ids.iter().all(|id| id.is_assigned()), "{ids:?}");
        assert_ne!(ids[0], ids[1]);
        ids
    });
    let written = std::fs::read_to_string(&path).unwrap();
    for id in &ids {
        assert!(written.contains(&format!("id = \"{}\"", id.0)), "{written}");
    }
    assert!(!written.contains("last_id"), "{written}");

    // The next launch reads the same ids and saves nothing new.
    let relaunch = TestAppContext::single();
    relaunch.update(|cx| {
        NamespaceSets::init(path.clone(), cx);
        let again: Vec<_> = NamespaceSets::get(cx)
            .sets
            .iter()
            .map(|set| set.id)
            .collect();
        assert_eq!(again, ids);
    });
    let _ = std::fs::remove_file(path);
}
