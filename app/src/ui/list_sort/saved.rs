//! One saved form for a list's sort, shared by every panel that saves one
//! (Helm releases, events, Pods and the object lists).
//!
//! gpui-kit's `ColumnSort` is foreign, so it can't carry serde impls; the
//! crate-owned [`SavedSort`] does. It is written as
//! `{ "column": <id>, "descending": <bool> }`, plus `"default": true` for a
//! column left on its default order (which only Helm and events can reach).
//! That is exactly what Pods and the object lists have always written, so
//! their files don't change.
//!
//! Reading also accepts the older Helm and events shape,
//! `{ "column": <id>, "order": "ascending" | "descending" | "default" }`.

use gpui_kit::component::table::ColumnSort;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Value, json};

/// A column's order, as saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SortOrder {
    Ascending,
    Descending,
    /// The column's own default order.
    Default,
}

impl From<ColumnSort> for SortOrder {
    fn from(sort: ColumnSort) -> Self {
        match sort {
            ColumnSort::Ascending => Self::Ascending,
            ColumnSort::Descending => Self::Descending,
            ColumnSort::Default => Self::Default,
        }
    }
}

impl From<SortOrder> for ColumnSort {
    fn from(order: SortOrder) -> Self {
        match order {
            SortOrder::Ascending => Self::Ascending,
            SortOrder::Descending => Self::Descending,
            SortOrder::Default => Self::Default,
        }
    }
}

impl SortOrder {
    /// The legacy `"order"` string, or `None` for a name this build doesn't
    /// know.
    fn from_legacy_name(name: &str) -> Option<Self> {
        match name {
            "ascending" => Some(Self::Ascending),
            "descending" => Some(Self::Descending),
            "default" => Some(Self::Default),
            _ => None,
        }
    }
}

/// A saved sort: a column id and its order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SavedSort {
    pub(crate) column: String,
    pub(crate) order: SortOrder,
}

impl SavedSort {
    pub(crate) fn new(column: impl Into<String>, order: impl Into<SortOrder>) -> Self {
        Self {
            column: column.into(),
            order: order.into(),
        }
    }

    /// The `(column id, descending)` pair the list panels use. A default order
    /// counts as not descending.
    pub(crate) fn into_pair(self) -> (String, bool) {
        let descending = self.order == SortOrder::Descending;
        (self.column, descending)
    }

    /// The saved form of a `(column id, descending)` pair.
    pub(crate) fn from_pair((column, descending): (String, bool)) -> Self {
        let order = if descending {
            SortOrder::Descending
        } else {
            SortOrder::Ascending
        };
        Self { column, order }
    }

    /// Reads a saved sort from either shape. `None` for a value with no
    /// string `column`, or a legacy `order` this build doesn't know.
    pub(crate) fn from_value(value: &Value) -> Option<Self> {
        let column = value["column"].as_str()?.to_string();
        let order = match value.get("order") {
            // The Helm and events shape.
            Some(order) => SortOrder::from_legacy_name(order.as_str()?)?,
            None if value["default"].as_bool().unwrap_or(false) => SortOrder::Default,
            None if value["descending"].as_bool().unwrap_or(false) => SortOrder::Descending,
            None => SortOrder::Ascending,
        };
        Some(Self { column, order })
    }

    /// The JSON this saves as.
    pub(crate) fn to_value(&self) -> Value {
        match self.order {
            SortOrder::Ascending => json!({ "column": self.column, "descending": false }),
            SortOrder::Descending => json!({ "column": self.column, "descending": true }),
            SortOrder::Default => {
                json!({ "column": self.column, "descending": false, "default": true })
            }
        }
    }
}

impl Serialize for SavedSort {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for SavedSort {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        Self::from_value(&value)
            .ok_or_else(|| serde::de::Error::custom("not a saved sort (column and order)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_orders() -> [SortOrder; 3] {
        [
            SortOrder::Ascending,
            SortOrder::Descending,
            SortOrder::Default,
        ]
    }

    #[test]
    fn every_order_round_trips() {
        for order in all_orders() {
            let saved = SavedSort::new("name", order);
            assert_eq!(
                SavedSort::from_value(&saved.to_value()),
                Some(saved.clone())
            );
            let text = serde_json::to_string(&saved).expect("a saved sort serializes");
            assert_eq!(serde_json::from_str::<SavedSort>(&text).ok(), Some(saved));
        }
    }

    #[test]
    fn ascending_and_descending_write_the_pods_shape() {
        assert_eq!(
            SavedSort::new("age", SortOrder::Descending).to_value(),
            json!({ "column": "age", "descending": true })
        );
        assert_eq!(
            SavedSort::new("age", SortOrder::Ascending).to_value(),
            json!({ "column": "age", "descending": false })
        );
    }

    #[test]
    fn the_legacy_order_strings_still_read() {
        for (name, order) in [
            ("ascending", SortOrder::Ascending),
            ("descending", SortOrder::Descending),
            ("default", SortOrder::Default),
        ] {
            let legacy = json!({ "column": "name", "order": name });
            assert_eq!(
                SavedSort::from_value(&legacy),
                Some(SavedSort::new("name", order))
            );
        }
    }

    #[test]
    fn the_struct_shape_reads_with_lenient_descending() {
        let read = |v: Value| SavedSort::from_value(&v).map(SavedSort::into_pair);
        let pair = |c: &str, d: bool| Some((c.to_string(), d));
        assert_eq!(
            read(json!({ "column": "a", "descending": true })),
            pair("a", true)
        );
        assert_eq!(
            read(json!({ "column": "a", "descending": false })),
            pair("a", false)
        );
        // Missing or non-bool `descending` was always ascending.
        assert_eq!(read(json!({ "column": "a" })), pair("a", false));
        assert_eq!(
            read(json!({ "column": "a", "descending": "yes" })),
            pair("a", false)
        );
    }

    #[test]
    fn unreadable_sorts_are_none() {
        assert_eq!(SavedSort::from_value(&Value::Null), None);
        assert_eq!(SavedSort::from_value(&json!({ "descending": true })), None);
        assert_eq!(SavedSort::from_value(&json!({ "column": 3 })), None);
        let unknown = json!({ "column": "name", "order": "sideways" });
        assert_eq!(SavedSort::from_value(&unknown), None);
    }

    #[test]
    fn column_sort_converts_both_ways() {
        for sort in [
            ColumnSort::Ascending,
            ColumnSort::Descending,
            ColumnSort::Default,
        ] {
            assert_eq!(ColumnSort::from(SortOrder::from(sort)), sort);
        }
    }
}
