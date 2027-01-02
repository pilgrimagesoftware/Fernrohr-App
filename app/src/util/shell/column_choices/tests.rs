//! A column choice survives a relaunch, through the workspace file the app
//! saves and loads.
//!
//! Named imports, not `use super::*`: see `util/shell.rs` on the
//! macro-expansion budget.

use super::ColumnChoices;
use crate::config::workspace::{ColumnChoice, WorkspaceConfig};
use crate::util::shell::test_support::temp_workspace_path;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
async fn a_column_choice_survives_a_relaunch(cx: &mut TestAppContext) {
    let path = temp_workspace_path();
    let pods = ColumnChoice {
        order: vec!["name".into(), "node".into(), "status".into()],
        hidden: vec!["ip".into()],
    };
    cx.update(|cx| {
        ColumnChoices::record(cx, "/Pod", pods.clone());
        crate::util::shell::persist::save(cx, &path);
    });

    cx.update(|cx| {
        ColumnChoices::load(cx, Default::default());
        assert_eq!(ColumnChoices::get(cx, "/Pod"), None);
        let loaded: WorkspaceConfig = crate::config::load(&path);
        ColumnChoices::load(cx, loaded.column_choices);
        assert_eq!(ColumnChoices::get(cx, "/Pod"), Some(&pods));
    });
    let _ = std::fs::remove_file(&path);
}
