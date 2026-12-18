//! `namespace-set-reference` 3.1-3.4 and 4.1-4.2 through a real window: a list
//! switched to a set - by its digit, context-wide, by creating the set, or by
//! picking it whole in the namespace picker - follows the set's edits and
//! renames, a hand pick detaches it, and deleting the set leaves it a static
//! list. The context default follows the same way.

use super::*;
use crate::config::namespaces::SetId;

fn configmaps() -> DiscoveredKind {
    kind("ConfigMap", "configmaps", true)
}

fn add_to(h: &mut Harness, name: &str, namespace: &str) {
    h.vcx
        .update(|_, cx| NamespaceSets::update(cx, |sets| sets.apply_to(name, namespace, true)))
        .unwrap();
    h.vcx.run_until_parked();
}

fn open(h: &mut Harness, target: NavTarget) {
    let main = h.main.clone();
    h.vcx
        .update(|window, cx| main.update(cx, |main, cx| main.open_target(target, window, cx)));
    h.vcx.run_until_parked();
}

/// The namespaces and set the Pods panel's own scope holds - what its title
/// bar draws and what it saves - beside the window's key for it.
fn pods_panel_scope(h: &mut Harness) -> (Vec<String>, Option<SetId>) {
    let main = h.main.clone();
    h.vcx.update(|_, cx| {
        use crate::ui::panel_title::ScopedPanel as _;
        let WindowMode::Workspace { open_panels, .. } = &main.read(cx).mode else {
            panic!("a workspace window");
        };
        let Some(OpenedPanel::Pods(pods)) = open_panels[0].panel.clone() else {
            panic!("the workspace opens on Pods");
        };
        let scope = pods.read(cx).scope();
        (scope.namespaces.clone(), scope.set)
    })
}

/// 3.1 and "The set is edited after switching": the digit binds the focused
/// list, which takes the set's edits and keeps naming it; a static list over
/// nothing is left alone.
#[gpui_kit::test]
async fn a_switched_list_follows_the_sets_edits(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    let team = id_of(&mut h, "team-workloads");
    press(&mut h.vcx, "cmd-shift-n");
    press(&mut h.vcx, "1");
    assert_eq!(set_of(&mut h, "demo", &NavTarget::pods()), Some(team));
    assert_eq!(
        pods_panel_scope(&mut h).1,
        Some(team),
        "the panel holds it too"
    );

    add_to(&mut h, "team-workloads", "team-c");
    let grown = strings(&["team-a", "team-b", "team-c"]);
    assert_eq!(scope_of(&mut h, "demo", &NavTarget::pods()), grown);
    assert_eq!(pods_panel_scope(&mut h), (grown, Some(team)));
    assert_eq!(
        label_of(&mut h, "demo", &NavTarget::pods()),
        "team-workloads"
    );
    assert!(scope_of(&mut h, "demo", &NavTarget::Kind(services())).is_empty());
}

/// "Rename a set": the indicator reads the new name, the namespaces stay, and
/// editing the renamed set still moves the list.
#[gpui_kit::test]
async fn a_rename_changes_only_the_indicator(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    press(&mut h.vcx, "cmd-shift-n");
    press(&mut h.vcx, "1");
    h.vcx
        .update(|_, cx| NamespaceSets::update(cx, |sets| sets.rename("team-workloads", "platform")))
        .unwrap();
    h.vcx.run_until_parked();
    assert_eq!(label_of(&mut h, "demo", &NavTarget::pods()), "platform");
    assert_eq!(
        scope_of(&mut h, "demo", &NavTarget::pods()),
        ["team-a", "team-b"]
    );
    add_to(&mut h, "platform", "team-c");
    assert_eq!(
        scope_of(&mut h, "demo", &NavTarget::pods()),
        ["team-a", "team-b", "team-c"]
    );
}

/// 2.5, 3.1 and "A later panel follows an edited set": Apply to Context binds
/// the context's lists and its default, so a list opened after the set grew
/// starts on the grown set, following it.
#[gpui_kit::test]
async fn the_context_default_follows_the_set(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    let team = id_of(&mut h, "team-workloads");
    press(&mut h.vcx, "cmd-alt-shift-n");
    press(&mut h.vcx, "1");
    assert_eq!(
        set_of(&mut h, "demo", &NavTarget::Kind(services())),
        Some(team)
    );
    assert_eq!(
        default_with_set(&mut h, "demo"),
        Some((strings(&["team-a", "team-b"]), Some(team)))
    );

    add_to(&mut h, "team-workloads", "team-c");
    let grown = strings(&["team-a", "team-b", "team-c"]);
    assert_eq!(
        scope_of(&mut h, "demo", &NavTarget::Kind(services())),
        grown
    );
    open(&mut h, NavTarget::Kind(configmaps()));
    assert_eq!(
        scope_of(&mut h, "demo", &NavTarget::Kind(configmaps())),
        grown
    );
    assert_eq!(
        set_of(&mut h, "demo", &NavTarget::Kind(configmaps())),
        Some(team)
    );
    assert_eq!(
        default_of(&mut h, "other"),
        None,
        "other contexts untouched"
    );
}

/// 3.4 and "Deleting a set leaves the context default a static list": the
/// bound lists and the default keep the set's last namespaces, static.
#[gpui_kit::test]
async fn deleting_the_set_leaves_static_lists(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    press(&mut h.vcx, "cmd-alt-shift-n");
    press(&mut h.vcx, "1");
    add_to(&mut h, "team-workloads", "team-c");
    h.vcx
        .update(|_, cx| NamespaceSets::update(cx, |sets| Ok(sets.remove_set("team-workloads"))))
        .unwrap();
    h.vcx.run_until_parked();

    let last = strings(&["team-a", "team-b", "team-c"]);
    assert_eq!(scope_of(&mut h, "demo", &NavTarget::pods()), last);
    assert_eq!(set_of(&mut h, "demo", &NavTarget::pods()), None);
    assert_eq!(pods_panel_scope(&mut h), (last.clone(), None));
    assert_eq!(label_of(&mut h, "demo", &NavTarget::pods()), "3 namespaces");
    assert_eq!(default_with_set(&mut h, "demo"), Some((last.clone(), None)));
    open(&mut h, NavTarget::Kind(configmaps()));
    assert_eq!(
        scope_of(&mut h, "demo", &NavTarget::Kind(configmaps())),
        last
    );
    assert_eq!(set_of(&mut h, "demo", &NavTarget::Kind(configmaps())), None);
}

/// 4.1 and "Add a namespace by hand": including a namespace from the picker
/// detaches that list; the set and the other list switched to it don't move.
#[gpui_kit::test]
async fn a_hand_pick_detaches_only_that_list(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    press(&mut h.vcx, "cmd-alt-shift-n");
    press(&mut h.vcx, "1");
    // Pods has focus: its picker, filtered to `team-c`, which follows "All
    // namespaces" (no group matches the filter).
    press(&mut h.vcx, "n");
    type_text(&mut h, "team-c");
    press(&mut h.vcx, "down");
    press(&mut h.vcx, "enter");
    press(&mut h.vcx, "escape escape");
    assert_eq!(
        scope_of(&mut h, "demo", &NavTarget::pods()),
        ["team-a", "team-b", "team-c"]
    );
    assert_eq!(set_of(&mut h, "demo", &NavTarget::pods()), None, "detached");
    assert_eq!(label_of(&mut h, "demo", &NavTarget::pods()), "3 namespaces");
    assert_eq!(
        saved(&mut h)[0].1,
        ["team-a", "team-b"],
        "the set is unchanged"
    );

    add_to(&mut h, "team-workloads", "payments");
    assert_eq!(
        scope_of(&mut h, "demo", &NavTarget::pods()),
        ["team-a", "team-b", "team-c"],
        "a later edit doesn't move the detached list"
    );
    assert_eq!(
        scope_of(&mut h, "demo", &NavTarget::Kind(services())),
        ["payments", "team-a", "team-b"],
        "the other switched list still follows"
    );
}

/// 4.2 and "A hand-built scope reads as a count": two namespaces picked one by
/// one read as a count, though `team-workloads` holds exactly them.
#[gpui_kit::test]
async fn a_hand_built_scope_matching_a_set_reads_as_a_count(cx: &mut TestAppContext) {
    let mut h = harness(cx);
    press(&mut h.vcx, "n");
    for namespace in ["team-a", "team-b"] {
        type_text(&mut h, namespace);
        press(&mut h.vcx, "down");
        press(&mut h.vcx, "enter");
        // Clear the filter for the next one.
        press(&mut h.vcx, "escape");
    }
    press(&mut h.vcx, "escape");
    assert_eq!(
        scope_of(&mut h, "demo", &NavTarget::pods()),
        ["team-a", "team-b"]
    );
    assert_eq!(set_of(&mut h, "demo", &NavTarget::pods()), None);
    assert_eq!(label_of(&mut h, "demo", &NavTarget::pods()), "2 namespaces");
}

/// 3.2 and "Name the current scope": a set created from the focused list
/// switches that list to it, so an edit to the new set re-scopes the list.
#[gpui_kit::test]
async fn creating_a_set_switches_the_focused_list_to_it(cx: &mut TestAppContext) {
    let mut h = harness_with(cx, Vec::new(), "");
    press(&mut h.vcx, "n");
    for namespace in ["team-a", "team-b"] {
        type_text(&mut h, namespace);
        press(&mut h.vcx, "down");
        press(&mut h.vcx, "enter");
        press(&mut h.vcx, "escape");
    }
    press(&mut h.vcx, "escape");

    press(&mut h.vcx, "cmd-alt-n");
    assert!(dialog_open(&mut h), "the editor opens");
    type_text(&mut h, "team-workloads");
    press(&mut h.vcx, "enter");
    assert!(!dialog_open(&mut h));
    let team = id_of(&mut h, "team-workloads");
    assert_eq!(set_of(&mut h, "demo", &NavTarget::pods()), Some(team));
    assert_eq!(
        label_of(&mut h, "demo", &NavTarget::pods()),
        "team-workloads"
    );

    add_to(&mut h, "team-workloads", "team-c");
    assert_eq!(
        scope_of(&mut h, "demo", &NavTarget::pods()),
        ["team-a", "team-b", "team-c"]
    );
}
