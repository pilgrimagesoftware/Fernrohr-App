use serde::{Deserialize, Serialize};

mod columns;
pub use columns::ColumnChoice;

/// Every window and its panel layout, persisted across restarts.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceConfig {
    pub windows: Vec<WindowLayout>,
    /// Each context's default namespace scope (`warp-all-to-namespace`), set by
    /// Warp All to Namespace: newly opened namespaced lists in that context start
    /// scoped to it. A list, so a set of namespaces can be a default too. Absent
    /// from older files, and for any context never warped.
    pub namespace_defaults: std::collections::BTreeMap<String, Vec<String>>,
    /// The namespace set each context's default follows, for a context a set
    /// was applied to (`namespace-set-reference` D2). Beside
    /// `namespace_defaults`, which still holds the set's namespaces as last
    /// resolved, so an older build - which ignores this - reads a static list,
    /// and a set deleted while the app was closed falls back to that list.
    pub namespace_default_sets:
        std::collections::BTreeMap<String, crate::config::namespaces::SetId>,
    /// The sort the user last chose for each kind of list (`remembered-list-sort`
    /// D1), keyed by group and kind (`apps/Deployment`, `/Pod`) or `events`, its
    /// column by id: a new list of that kind starts with it. Absent from older
    /// files, and for any kind never sorted.
    pub sort_defaults: std::collections::BTreeMap<String, SortState>,
    /// The columns the user chose for each kind of list (`list-table-columns`
    /// D1), keyed as `sort_defaults` is, plus `helm-releases`. An entry with
    /// nothing in it is a kind reset to its defaults. Absent from older files,
    /// and for any kind whose columns were never touched. An entry that can't
    /// be read is dropped alone, so it never costs the rest of the file.
    #[serde(deserialize_with = "columns::readable_choices")]
    pub column_choices: std::collections::BTreeMap<String, ColumnChoice>,
    /// Each context's Resource panel groups as the user last left them (#357):
    /// a panel opened on, or switched to, that context starts with them. Absent
    /// from older files, and for any context whose groups were never touched.
    pub resource_groups: std::collections::BTreeMap<String, ResourceGroups>,
}

/// Which of a context's Resource panel groups are folded (#357). Sections
/// start expanded and Custom Resources subgroups collapsed, so each list holds
/// the departures from that default: the sections collapsed (by
/// `Category::key`) and the API groups expanded.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ResourceGroups {
    pub collapsed_sections: Vec<String>,
    pub expanded_subgroups: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowLayout {
    pub width: f32,
    pub height: f32,
    pub x: Option<f32>,
    pub y: Option<f32>,
    /// Every context this window uses, in the order it added them
    /// (`window-context-bar` design.md decision 3). Empty in a file written by a
    /// version that stored one context per window instead - `util::shell::
    /// restored_contexts` derives the list from `panels`' own `cluster_context`s
    /// for that case, so this field is never the only way to find out.
    pub contexts: Vec<String>,
    pub panels: Vec<PanelDescriptor>,
    /// The Resource panel's width in pixels, as last dragged. `None` in older files,
    /// and for a window that was never connected; restore then uses the default.
    pub resource_panel_width: Option<f32>,
    /// The UUID of the display the window was on when saved (#429), which
    /// restore uses to put the window back on that monitor if it is connected.
    /// `None` in older files and when the platform can't name the display;
    /// restore then falls back to placing the saved frame on a connected display.
    pub display_uuid: Option<String>,
}

impl Default for WindowLayout {
    fn default() -> Self {
        Self {
            width: 1024.0,
            height: 768.0,
            x: None,
            y: None,
            contexts: Vec::new(),
            panels: Vec::new(),
            resource_panel_width: None,
            display_uuid: None,
        }
    }
}

/// A panel to restore into a window. `Unknown` catches any `kind` this build
/// doesn't recognize (e.g. written by a newer version) so restore can skip it
/// with a log line instead of failing the whole layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum PanelDescriptor {
    Pods {
        cluster_context: String,
        namespace: NamespaceScope,
        filter: String,
        sort: SortState,
    },
    Logs {
        cluster_context: String,
        namespace: String,
        pod: String,
        container: Option<String>,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NamespaceScope {
    All,
    Single(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortState {
    pub column: String,
    pub ascending: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_without_sort_defaults_loads_with_none() {
        let parsed: WorkspaceConfig = toml::from_str("windows = []\n").unwrap();
        assert!(parsed.sort_defaults.is_empty());
    }

    #[test]
    fn resource_groups_round_trip_and_default_when_absent() {
        let parsed: WorkspaceConfig = toml::from_str("windows = []\n").unwrap();
        assert!(parsed.resource_groups.is_empty());

        let config = WorkspaceConfig {
            resource_groups: [(
                "demo".to_string(),
                ResourceGroups {
                    collapsed_sections: vec!["network".into()],
                    expanded_subgroups: vec!["example.io".into()],
                },
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        let text = toml::to_string(&config).unwrap();
        assert_eq!(toml::from_str::<WorkspaceConfig>(&text).unwrap(), config);
    }

    #[test]
    fn sort_defaults_round_trip_by_group_and_kind() {
        let config = WorkspaceConfig {
            sort_defaults: [
                (
                    "apps/Deployment".to_string(),
                    SortState {
                        column: "age".into(),
                        ascending: false,
                    },
                ),
                (
                    "/Pod".to_string(),
                    SortState {
                        column: "restarts".into(),
                        ascending: true,
                    },
                ),
                (
                    "events".to_string(),
                    SortState {
                        column: "reason".into(),
                        ascending: true,
                    },
                ),
            ]
            .into(),
            ..Default::default()
        };
        let text = toml::to_string(&config).unwrap();
        let parsed: WorkspaceConfig = toml::from_str(&text).unwrap();
        assert_eq!(parsed, config);
    }

    #[test]
    fn a_file_without_namespace_defaults_loads_with_none() {
        let parsed: WorkspaceConfig = toml::from_str("windows = []\n").unwrap();
        assert!(parsed.namespace_defaults.is_empty());
    }

    #[test]
    fn namespace_default_sets_round_trip_and_an_older_file_loads_without_them() {
        use crate::config::namespaces::SetId;
        let config = WorkspaceConfig {
            namespace_defaults: [("cluster-a".to_string(), vec!["team-a".to_string()])].into(),
            namespace_default_sets: [("cluster-a".to_string(), SetId::random())].into(),
            ..WorkspaceConfig::default()
        };
        let text = toml::to_string(&config).unwrap();
        let parsed: WorkspaceConfig = toml::from_str(&text).unwrap();
        assert_eq!(parsed, config);

        // A file written before set references: the default is a static list.
        let older = "windows = []\n\n[namespace_defaults]\ncluster-a = [\"team-a\"]\n";
        let parsed: WorkspaceConfig = toml::from_str(older).unwrap();
        assert_eq!(parsed.namespace_defaults["cluster-a"], ["team-a"]);
        assert!(parsed.namespace_default_sets.is_empty());

        // App#559: a numeric set id from an unreleased develop build reads as
        // no id rather than failing the workspace; the default loads static.
        let numeric = "windows = []\n\n[namespace_defaults]\ncluster-a = [\"team-a\"]\n\n\
                       [namespace_default_sets]\ncluster-a = 3\n";
        let parsed: WorkspaceConfig = toml::from_str(numeric).unwrap();
        assert_eq!(parsed.namespace_defaults["cluster-a"], ["team-a"]);
        assert!(!parsed.namespace_default_sets["cluster-a"].is_assigned());
    }

    #[test]
    fn namespace_defaults_round_trip() {
        let config = WorkspaceConfig {
            namespace_defaults: [("cluster-a".to_string(), vec!["team-a".to_string()])].into(),
            sort_defaults: Default::default(),
            column_choices: Default::default(),
            resource_groups: Default::default(),
            ..WorkspaceConfig::default()
        };
        let text = toml::to_string(&config).unwrap();
        let parsed: WorkspaceConfig = toml::from_str(&text).unwrap();
        assert_eq!(parsed, config);
    }

    #[test]
    fn round_trips_through_toml() {
        let config = WorkspaceConfig {
            namespace_defaults: Default::default(),
            namespace_default_sets: Default::default(),
            sort_defaults: Default::default(),
            column_choices: Default::default(),
            resource_groups: Default::default(),
            windows: vec![WindowLayout {
                width: 1200.0,
                height: 900.0,
                x: Some(0.0),
                y: Some(0.0),
                contexts: vec!["kind-dev".into()],
                panels: vec![PanelDescriptor::Pods {
                    cluster_context: "kind-dev".into(),
                    namespace: NamespaceScope::Single("kube-system".into()),
                    filter: "nginx".into(),
                    sort: SortState {
                        column: "age".into(),
                        ascending: false,
                    },
                }],
                resource_panel_width: Some(310.0),
                display_uuid: Some("5E1F2A10-0000-4000-8000-000000000001".into()),
            }],
        };
        let text = toml::to_string(&config).unwrap();
        let parsed: WorkspaceConfig = toml::from_str(&text).unwrap();
        assert_eq!(parsed, config);
    }

    /// #429: a layout saved before windows recorded their display has no
    /// `display_uuid` key; it must still load, reading as none.
    #[test]
    fn a_layout_saved_before_display_uuid_still_loads() {
        let toml_text = r#"
            [[windows]]
            width = 900.0
            height = 700.0
            x = 10.0
            y = 20.0
        "#;
        let parsed: WorkspaceConfig = toml::from_str(toml_text).unwrap();
        assert_eq!(parsed.windows.len(), 1);
        assert_eq!(parsed.windows[0].display_uuid, None);
        assert_eq!(parsed.windows[0].x, Some(10.0));
    }

    /// Tasks.md 2.1: a window using two contexts round-trips both, in order.
    #[test]
    fn round_trips_a_two_context_window() {
        let config = WorkspaceConfig {
            namespace_defaults: Default::default(),
            namespace_default_sets: Default::default(),
            sort_defaults: Default::default(),
            column_choices: Default::default(),
            resource_groups: Default::default(),
            windows: vec![WindowLayout {
                contexts: vec!["kind-dev".into(), "staging".into()],
                panels: vec![
                    PanelDescriptor::Pods {
                        cluster_context: "kind-dev".into(),
                        namespace: NamespaceScope::All,
                        filter: String::new(),
                        sort: SortState {
                            column: "name".into(),
                            ascending: true,
                        },
                    },
                    PanelDescriptor::Pods {
                        cluster_context: "staging".into(),
                        namespace: NamespaceScope::All,
                        filter: String::new(),
                        sort: SortState {
                            column: "name".into(),
                            ascending: true,
                        },
                    },
                ],
                ..WindowLayout::default()
            }],
        };
        let text = toml::to_string(&config).unwrap();
        let parsed: WorkspaceConfig = toml::from_str(&text).unwrap();
        assert_eq!(parsed, config);
        assert_eq!(
            parsed.windows[0].contexts,
            vec!["kind-dev".to_string(), "staging".to_string()]
        );
    }

    /// Tasks.md 2.1: a context with no panels of its own still round-trips - a
    /// window can hold a context (`util::shell`'s `ClusterRegistry::hold`) with
    /// nothing open for it yet, since `contexts` and `panels` name independent
    /// facts about the window.
    #[test]
    fn round_trips_a_window_whose_second_context_has_no_panels() {
        let config = WorkspaceConfig {
            namespace_defaults: Default::default(),
            namespace_default_sets: Default::default(),
            sort_defaults: Default::default(),
            column_choices: Default::default(),
            resource_groups: Default::default(),
            windows: vec![WindowLayout {
                contexts: vec!["kind-dev".into(), "staging".into()],
                panels: vec![PanelDescriptor::Pods {
                    cluster_context: "kind-dev".into(),
                    namespace: NamespaceScope::All,
                    filter: String::new(),
                    sort: SortState {
                        column: "name".into(),
                        ascending: true,
                    },
                }],
                ..WindowLayout::default()
            }],
        };
        let text = toml::to_string(&config).unwrap();
        let parsed: WorkspaceConfig = toml::from_str(&text).unwrap();
        assert_eq!(parsed, config);
        assert_eq!(parsed.windows[0].contexts.len(), 2);
        assert_eq!(parsed.windows[0].panels.len(), 1);
    }

    /// Tasks.md 2.1: a file written before `contexts` existed has no such key at
    /// all - it must still parse, with `contexts` reading as empty rather than
    /// failing the whole file. Deriving a usable list from `panels` for this case
    /// is `util::shell::restored_contexts`'s job, not this type's.
    #[test]
    fn a_legacy_file_with_no_contexts_field_parses_with_an_empty_list() {
        let toml_text = r#"
            [[windows]]
            width = 1024.0
            height = 768.0

            [[windows.panels]]
            kind = "pods"
            cluster_context = "kind-dev"
            namespace = "all"
            filter = ""

            [windows.panels.sort]
            column = "name"
            ascending = true
        "#;
        let parsed: WorkspaceConfig = toml::from_str(toml_text).unwrap();
        assert!(parsed.windows[0].contexts.is_empty());
        assert_eq!(parsed.windows[0].panels.len(), 1);
    }

    #[test]
    fn tolerates_unknown_fields() {
        let parsed: WorkspaceConfig = toml::from_str("future_field = true\n").unwrap();
        assert_eq!(parsed, WorkspaceConfig::default());
    }

    #[test]
    fn unrecognized_panel_kind_parses_as_unknown() {
        let toml_text = r#"
            [[windows]]
            width = 1024.0
            height = 768.0

            [[windows.panels]]
            kind = "exec-shell"
        "#;
        let parsed: WorkspaceConfig = toml::from_str(toml_text).unwrap();
        assert_eq!(parsed.windows[0].panels, vec![PanelDescriptor::Unknown]);
    }
}
