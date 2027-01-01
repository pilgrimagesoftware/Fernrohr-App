//! The columns a user chose for one kind of list (`list-table-columns` D1), as
//! the workspace file holds them. What a choice does to a list's columns is
//! `ui::list_columns`'.

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

/// A kind's chosen columns, by id. Either list may name a column a given list
/// doesn't have, which it ignores and the choice keeps.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnChoice {
    /// The columns' order, hidden ones included; empty until one is moved.
    pub order: Vec<String>,
    /// The columns not shown.
    pub hidden: Vec<String>,
}

/// Every entry that reads as a choice, leaving out any that doesn't.
pub(super) fn readable_choices<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, ColumnChoice>, D::Error> {
    let serde_json::Value::Object(entries) = serde_json::Value::deserialize(deserializer)? else {
        log::warn!("ignoring the saved column choices: they aren't a table");
        return Ok(BTreeMap::new());
    };
    Ok(entries
        .into_iter()
        .filter_map(|(kind, entry)| match serde_json::from_value(entry) {
            Ok(choice) => Some((kind, choice)),
            Err(error) => {
                log::warn!("ignoring the saved columns for {kind}: {error}");
                None
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::ColumnChoice;
    use crate::config::workspace::{SortState, WorkspaceConfig};

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn choices_round_trip_by_kind() {
        let config = WorkspaceConfig {
            column_choices: [
                (
                    "apps/Deployment".to_string(),
                    ColumnChoice {
                        order: ids(&["age", "name"]),
                        hidden: ids(&["available"]),
                    },
                ),
                ("events".to_string(), ColumnChoice::default()),
            ]
            .into(),
            ..Default::default()
        };
        let text = toml::to_string(&config).unwrap();
        assert_eq!(toml::from_str::<WorkspaceConfig>(&text).unwrap(), config);
    }

    #[test]
    fn a_file_without_choices_loads_with_none() {
        let parsed: WorkspaceConfig = toml::from_str("windows = []\n").unwrap();
        assert!(parsed.column_choices.is_empty());
    }

    /// One bad entry, or a field that isn't a table at all, costs neither the
    /// other choices nor the user's other settings.
    #[test]
    fn an_unreadable_choice_loses_nothing_else() {
        let sort = "[sort_defaults.\"/Pod\"]\ncolumn = \"age\"\nascending = true\n";
        let age = SortState {
            column: "age".into(),
            ascending: true,
        };
        let parsed: WorkspaceConfig = toml::from_str(&format!(
            "{sort}[column_choices.\"/Pod\"]\norder = 3\n\
             [column_choices.events]\nhidden = [\"source\"]\nlater = true\n"
        ))
        .unwrap();
        assert_eq!(parsed.sort_defaults["/Pod"], age);
        assert!(!parsed.column_choices.contains_key("/Pod"));
        assert_eq!(parsed.column_choices["events"].hidden, ["source"]);

        let parsed: WorkspaceConfig =
            toml::from_str(&format!("column_choices = 7\n{sort}")).unwrap();
        assert_eq!(parsed.sort_defaults["/Pod"], age);
        assert!(parsed.column_choices.is_empty());
    }
}
