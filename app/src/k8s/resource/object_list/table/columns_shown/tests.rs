//! Widths and cells as the shown columns change.

use super::{ListColumn, ObjectTableDelegate};
use crate::k8s::cluster::discovery::DiscoveredKind;
use crate::k8s::resource::object_list::columns::ConditionsSeen;
use crate::ui::list_columns::{ColumnTable as _, PanelColumns};
use gpui_kit::{SharedString, px};
use kube::core::GroupVersionKind;
use serde_json::json;

fn offered(conditions: bool, ready: bool) -> Vec<ListColumn> {
    let kind = DiscoveredKind {
        gvk: GroupVersionKind::gvk("kustomize.toolkit.fluxcd.io", "v1", "Kustomization"),
        plural: "kustomizations".into(),
        namespaced: true,
        verbs: Default::default(),
    };
    let seen = ConditionsSeen {
        conditions,
        ready,
        transition: false,
    };
    ListColumn::for_kind(&kind, seen, None, false)
}

fn saved(message: f32) -> PanelColumns {
    PanelColumns::new("k", "name")
        .restored_from(&json!({ "columns": [{ "id": "message", "width": message }] }))
}

fn show(delegate: &mut ObjectTableDelegate, ids: &[&str]) {
    let ids: Vec<SharedString> = ids.iter().map(|id| SharedString::from(*id)).collect();
    delegate.show_columns(&ids, &saved(420.));
}

fn drawn(delegate: &ObjectTableDelegate) -> Vec<(&str, f32)> {
    let columns = delegate.columns().iter();
    columns
        .map(|column| (column.id.as_ref(), f32::from(column.width)))
        .collect()
}

#[test]
fn a_late_condition_column_opens_at_its_restored_width() {
    let mut delegate = ObjectTableDelegate::new(offered(false, false));
    delegate.set_widths(&[px(300.), px(140.), px(60.)]);
    delegate.set_offered(offered(true, false));
    show(&mut delegate, &["age", "name", "namespace", "message"]);
    assert_eq!(
        drawn(&delegate),
        [
            ("age", 60.),
            ("name", 300.),
            ("namespace", 140.),
            ("message", 420.)
        ]
    );
}

#[test]
fn a_column_shown_again_opens_at_its_default_width() {
    let mut delegate = ObjectTableDelegate::new(offered(false, false));
    delegate.set_widths(&[px(300.), px(140.), px(66.)]);
    show(&mut delegate, &["name", "age"]);
    show(&mut delegate, &["name", "namespace", "age"]);
    assert_eq!(
        drawn(&delegate),
        [("name", 300.), ("namespace", 150.), ("age", 66.)]
    );
}

/// Which cell a column reads can change under it, as when Ready joins Message.
#[test]
fn shown_columns_take_their_cell_from_the_latest_offer() {
    let mut delegate = ObjectTableDelegate::new(offered(true, false));
    let latest = offered(true, true);
    delegate.set_offered(latest.clone());
    for column in delegate.columns() {
        assert!(latest.contains(column), "{column:?}");
    }
}
