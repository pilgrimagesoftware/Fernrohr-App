//! #535: the Controlled By column - in a list's column set only once a loaded
//! object has an owner, just before Age; its text the first owner as
//! `Kind/name` and how many more; sorted by the first owner's kind, then name.

use super::super::row::ObjectRow;
use super::{ListColumn, ListRow, cell_text, compare};
use crate::k8s::cluster::discovery::DiscoveredKind;
use crate::k8s::object_ref::ObjectRef;
use kube::core::GroupVersionKind;
use std::cmp::Ordering;

fn replica_sets() -> DiscoveredKind {
    DiscoveredKind {
        gvk: GroupVersionKind::gvk("apps", "v1", "ReplicaSet"),
        plural: "replicasets".into(),
        namespaced: true,
        verbs: Default::default(),
    }
}

fn ids(columns: &[ListColumn]) -> Vec<&str> {
    columns.iter().map(|column| column.id.as_ref()).collect()
}

/// A row named `name` owned by `owners`, each `(kind, name)`.
fn row(name: &str, owners: &[(&str, &str)]) -> ListRow {
    let now = jiff::Timestamp::now();
    ListRow::new(
        ObjectRow {
            uid: format!("uid-{name}"),
            resource_version: String::new(),
            name: name.into(),
            namespace: Some("default".into()),
            created: Some(now),
            cells: Vec::new(),
            conditions: Default::default(),
            facts: Default::default(),
            owners: Vec::new(),
            controlled_by: owners
                .iter()
                .map(|(kind, name)| ObjectRef::namespaced("apps", *kind, "default", *name))
                .collect(),
        },
        now,
    )
}

fn controlled_by() -> ListColumn {
    ListColumn::for_kind(&replica_sets(), Default::default(), None, true)
        .into_iter()
        .find(|column| column.id.as_ref() == "controlled_by")
        .expect("an owned list has the column")
}

#[test]
fn the_column_shows_only_once_an_object_is_owned_just_before_age() {
    let unowned = ListColumn::for_kind(&replica_sets(), Default::default(), None, false);
    assert!(!ids(&unowned).contains(&"controlled_by"));

    let owned = ListColumn::for_kind(&replica_sets(), Default::default(), None, true);
    let ids = ids(&owned);
    let at = ids.iter().position(|id| *id == "controlled_by").unwrap();
    assert_eq!(ids[at + 1], "age", "Controlled By sits just before Age");
    assert_eq!(owned[at].title.as_ref(), "Controlled By");
}

#[test]
fn the_cell_reads_the_first_owner_and_how_many_more() {
    let column = controlled_by();
    assert_eq!(cell_text(&row("bare", &[]), &column), "");
    assert_eq!(
        cell_text(&row("one", &[("Deployment", "web")]), &column),
        "Deployment/web"
    );
    assert_eq!(
        cell_text(
            &row("two", &[("Deployment", "web"), ("Widget", "w")]),
            &column
        ),
        "Deployment/web +1"
    );
}

#[test]
fn the_column_sorts_by_kind_then_name_unowned_first() {
    let column = controlled_by();
    let bare = row("bare", &[]);
    let web = row("a", &[("Deployment", "web")]);
    let api = row("b", &[("Deployment", "api")]);
    let job = row("c", &[("Job", "a")]);
    assert_eq!(compare(&bare, &api, &column), Ordering::Less);
    assert_eq!(compare(&api, &web, &column), Ordering::Less);
    assert_eq!(compare(&web, &job, &column), Ordering::Less);
}
