// Named imports, so `gpui_kit`'s `test` doesn't shadow the built-in one.
use super::{Direction, arranged, drag, flattened, shown, step, toggle};
use crate::config::workspace::ColumnChoice;
use gpui_kit::SharedString;

const DEFAULTS: [&str; 5] = ["name", "namespace", "ready", "node", "age"];

fn ids(ids: &[&str]) -> Vec<SharedString> {
    ids.iter().map(|id| SharedString::from(*id)).collect()
}

fn choice(order: &[&str], hidden: &[&str]) -> ColumnChoice {
    ColumnChoice {
        order: order.iter().map(|id| id.to_string()).collect(),
        hidden: hidden.iter().map(|id| id.to_string()).collect(),
    }
}

fn shown_with(choice: &ColumnChoice) -> Vec<SharedString> {
    shown(&ids(&DEFAULTS), choice, "name")
}

#[test]
fn an_empty_choice_shows_the_defaults() {
    assert_eq!(shown_with(&ColumnChoice::default()), ids(&DEFAULTS));
}

#[test]
fn the_order_is_followed_and_hidden_columns_are_left_out() {
    let chosen = choice(&["age", "name", "node", "ready", "namespace"], &["ready"]);
    assert_eq!(
        shown_with(&chosen),
        ids(&["age", "name", "node", "namespace"])
    );
}

/// A column from a later release, or a condition column that arrives late.
#[test]
fn a_column_the_choice_does_not_name_follows_its_default_predecessor() {
    let chosen = choice(&["age", "namespace", "name", "node"], &[]);
    assert_eq!(
        shown_with(&chosen),
        ids(&["age", "namespace", "ready", "name", "node"])
    );
    assert_eq!(
        shown_with(&choice(&["age"], &[])),
        ids(&["name", "namespace", "ready", "node", "age"]),
        "with none before it, first"
    );
    assert_eq!(
        shown_with(&choice(
            &["name", "namespace", "node", "age"],
            &["namespace"]
        )),
        ids(&["name", "ready", "node", "age"]),
        "after a hidden one"
    );
}

#[test]
fn a_column_the_list_lacks_is_skipped() {
    let chosen = choice(&["phase", "age", "name"], &["phase", "gone"]);
    assert_eq!(
        shown_with(&chosen),
        ids(&["age", "name", "namespace", "ready", "node"])
    );
}

#[test]
fn a_hand_hidden_pinned_column_still_shows() {
    let chosen = choice(&[], &["name", "age"]);
    assert_eq!(
        shown_with(&chosen),
        ids(&["name", "namespace", "ready", "node"])
    );
}

#[test]
fn a_hand_repeated_column_shows_once() {
    let chosen = choice(&["age", "age", "name"], &[]);
    assert_eq!(arranged(&ids(&DEFAULTS), &chosen).len(), DEFAULTS.len());
}

#[test]
fn toggling_hides_and_shows_but_never_the_pinned_column() {
    let mut chosen = ColumnChoice::default();
    toggle(&mut chosen, "node", "name");
    toggle(&mut chosen, "name", "name");
    assert_eq!(chosen, choice(&[], &["node"]));
    toggle(&mut chosen, "node", "name");
    assert_eq!(chosen, ColumnChoice::default());
}

#[test]
fn a_step_moves_past_a_hidden_column_and_stops_at_the_ends() {
    let defaults = ids(&DEFAULTS);
    let mut chosen = choice(&[], &["ready"]);
    assert!(step(&mut chosen, &defaults, "node", Direction::Up));
    assert_eq!(
        arranged(&defaults, &chosen),
        ids(&["name", "namespace", "node", "ready", "age"])
    );
    let before = chosen.clone();
    assert!(!step(&mut chosen, &defaults, "name", Direction::Up));
    assert!(!step(&mut chosen, &defaults, "age", Direction::Down));
    assert!(!step(&mut chosen, &defaults, "phase", Direction::Down));
    assert_eq!(chosen, before);
}

/// Spec: "A custom resource differs between clusters".
#[test]
fn an_edit_keeps_what_the_list_lacks() {
    let defaults = ids(&DEFAULTS);
    let mut chosen = choice(
        &[
            "name",
            "phase",
            "reason",
            "namespace",
            "ready",
            "node",
            "age",
        ],
        &["phase"],
    );
    assert!(step(&mut chosen, &defaults, "age", Direction::Up));
    assert_eq!(
        chosen,
        choice(
            &[
                "name",
                "phase",
                "reason",
                "namespace",
                "ready",
                "age",
                "node"
            ],
            &["phase"]
        )
    );
}

#[test]
fn a_drag_lands_beside_its_new_neighbour() {
    let defaults = ids(&DEFAULTS);
    // Shown: name, namespace, node, age. Age dragged to after Name.
    let mut chosen = choice(&[], &["ready"]);
    drag(
        &mut chosen,
        &defaults,
        &ids(&["name", "age", "namespace", "node"]),
        1,
    );
    assert_eq!(
        arranged(&defaults, &chosen),
        ids(&["name", "age", "namespace", "ready", "node"])
    );
    // Node dragged to the front.
    drag(
        &mut chosen,
        &defaults,
        &ids(&["node", "name", "age", "namespace"]),
        0,
    );
    assert_eq!(
        arranged(&defaults, &chosen),
        ids(&["node", "name", "age", "namespace", "ready"])
    );
}

#[test]
fn flattening_lists_every_column_and_whether_it_is_hidden() {
    let chosen = choice(&["name", "phase", "age"], &["phase", "late"]);
    let flat = flattened(&ids(&["name", "age"]), &chosen, "name");
    let flat: Vec<(&str, bool)> = flat
        .iter()
        .map(|(id, hidden)| (id.as_ref(), *hidden))
        .collect();
    assert_eq!(
        flat,
        [
            ("name", false),
            ("phase", true),
            ("age", false),
            ("late", true)
        ]
    );
}
