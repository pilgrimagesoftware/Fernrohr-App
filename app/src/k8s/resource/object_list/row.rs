//! One listed object, reduced to what a list row shows. Built once per watch
//! event, when the store stores it, never per frame - the one place a kind's
//! per-kind cells (`standard-resource-panels` section 2) are computed too.

use super::columns::{Cell, ConditionsSeen, RowColumns};
use jiff::Timestamp;
use kube::api::DynamicObject;

/// The base columns of any kind's list - Name, Namespace (namespaced kinds only)
/// and Age - plus the uid the store keys rows by.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectRow {
    pub uid: String,
    /// The object's `resourceVersion`, which changes on every write - how a
    /// detail panel tells that its object changed without the row holding
    /// the whole object (`live-detail-panels`).
    pub resource_version: String,
    pub name: String,
    /// `None` for a cluster-scoped object.
    pub namespace: Option<String>,
    /// When the object was created; Age is measured from it at render time.
    pub created: Option<Timestamp>,
    /// The kind's own columns' cells, in their columns' order. Empty for a
    /// kind with base columns only.
    pub cells: Vec<Cell>,
    /// What the object reports in `status.conditions` - whether a list of a
    /// kind outside the per-kind table shows its Ready and Message columns.
    pub conditions: ConditionsSeen,
    /// What the kind's own actions read of the object (`resource-specific-actions`).
    pub(crate) facts: crate::k8s::resource::kind_actions::ObjectFacts,
    /// The uids its `ownerReferences` name - how a detail panel finds the
    /// objects its own object controls (#209) without the whole object.
    pub owners: Vec<String>,
    /// The same owners as references, in their listed order - the Controlled
    /// By column's text and where `g` goes from the row (#535).
    pub controlled_by: Vec<crate::k8s::object_ref::ObjectRef>,
}

impl ObjectRow {
    /// `object`'s row, with `columns`' cells if its kind has its own.
    pub fn new(object: &DynamicObject, columns: Option<&RowColumns>) -> Self {
        let meta = &object.metadata;
        Self {
            uid: meta.uid.clone().unwrap_or_default(),
            resource_version: meta.resource_version.clone().unwrap_or_default(),
            name: meta.name.clone().unwrap_or_default(),
            namespace: meta.namespace.clone(),
            created: meta.creation_timestamp.as_ref().map(|time| time.0),
            cells: columns
                .map(|columns| columns.cells_for(object))
                .unwrap_or_default(),
            conditions: ConditionsSeen::of(object),
            facts: crate::k8s::resource::kind_actions::ObjectFacts::of(object),
            owners: meta
                .owner_references
                .iter()
                .flatten()
                .map(|owner| owner.uid.clone())
                .collect(),
            controlled_by: crate::k8s::object_ref::ObjectRef::owners_of(meta),
        }
    }

    /// Seconds since creation at `now`, as the Pods table's Age measures it.
    pub fn age_secs(&self, now: Timestamp) -> i64 {
        self.created
            .map(|created| now.duration_since(created).as_secs_f64() as i64)
            .unwrap_or_default()
    }
}
