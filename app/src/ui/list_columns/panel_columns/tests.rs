//! Whose choice a panel shows after a restore, and what each edit changes.

use super::{OWN_COLUMNS, PanelColumns, SAVED_COLUMNS};
use crate::config::workspace::ColumnChoice;
use crate::util::shell::ColumnChoices;
use gpui_kit::{App, SharedString, TestAppContext};
use serde_json::{Value, json};

const KEY: &str = "/Pod";

fn offered() -> Vec<SharedString> {
    ["name", "ready", "node"].map(SharedString::from).to_vec()
}

fn panel() -> PanelColumns {
    PanelColumns::new(KEY, "name")
}

fn hiding(column: &str) -> ColumnChoice {
    ColumnChoice {
        order: Vec::new(),
        hidden: vec![column.into()],
    }
}

fn hidden(panel: &PanelColumns, cx: &App) -> Vec<String> {
    panel.choice(cx).hidden.clone()
}

fn saved(panel: &PanelColumns, cx: &App) -> Value {
    let mut state = json!({});
    panel.save_into(&mut state, &offered(), |_| None, cx);
    state
}

/// `state` as loading a saved layout hands it to a panel.
fn from_a_layout(mut state: Value) -> PanelColumns {
    state[OWN_COLUMNS] = json!(true);
    panel().restored_from(&state)
}

#[gpui_kit::test]
fn a_following_panel_saves_what_it_shows_and_still_follows_after_a_relaunch(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        ColumnChoices::record(cx, KEY, hiding("node"));
        let state = saved(&panel(), cx);
        assert_eq!(
            state[SAVED_COLUMNS],
            json!([
                { "id": "name", "hidden": false },
                { "id": "ready", "hidden": false },
                { "id": "node", "hidden": true },
            ])
        );
        let relaunched = panel().restored_from(&state);
        ColumnChoices::record(cx, KEY, hiding("ready"));
        assert_eq!(hidden(&relaunched, cx), ["ready"]);
    });
}

#[gpui_kit::test]
fn a_panel_from_a_layout_keeps_its_columns_through_a_relaunch(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ColumnChoices::record(cx, KEY, hiding("node"));
        let loaded = from_a_layout(saved(&panel(), cx));
        ColumnChoices::record(cx, KEY, ColumnChoice::default());
        assert_eq!(hidden(&loaded, cx), ["node"]);
        let relaunched = panel().restored_from(&saved(&loaded, cx));
        assert!(relaunched.is_own());
        assert_eq!(hidden(&relaunched, cx), ["node"]);
    });
}

#[gpui_kit::test]
fn an_edit_in_its_own_columns_leaves_the_kind_and_reset_follows_it_again(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let mut own = from_a_layout(saved(&panel(), cx));
        own.edit(cx, |choice| choice.hidden.push("node".into()));
        assert_eq!(hidden(&own, cx), ["node"]);
        assert_eq!(ColumnChoices::get(cx, KEY), None);

        own.reset(cx);
        assert!(!own.is_own());
        assert_eq!(ColumnChoices::get(cx, KEY), None, "a reset here is local");
        ColumnChoices::record(cx, KEY, hiding("ready"));
        assert_eq!(hidden(&own, cx), ["ready"]);
    });
}

/// A session from a version that saved an order per panel has no mark.
#[gpui_kit::test]
fn an_older_sessions_order_holds_until_the_kind_has_a_choice(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let older = json!({ "columns": [
            { "id": "node", "width": 120. },
            { "id": "name", "width": 300. },
        ]});
        let restored = panel().restored_from(&older);
        assert_eq!(restored.choice(cx).order, ["node", "name"]);
        assert_eq!(restored.width_of("name"), Some(300.));
        // Saved again before any choice: still unmarked.
        let again = panel().restored_from(&saved(&restored, cx));
        assert_eq!(again.choice(cx).order, ["node", "name", "ready"]);

        panel().reset(cx);
        assert!(
            again.choice(cx).order.is_empty(),
            "another list's reset puts the kind's defaults back here too"
        );
        assert_eq!(saved(&again, cx)[OWN_COLUMNS], json!(false));
    });
}

#[gpui_kit::test]
fn an_edit_to_an_older_order_becomes_the_kinds(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let mut restored = panel().restored_from(&json!({ "columns": [{ "id": "node" }] }));
        restored.edit(cx, |choice| choice.hidden.push("ready".into()));
        let kind = ColumnChoices::get(cx, KEY).cloned();
        assert_eq!(
            kind,
            Some(ColumnChoice {
                order: vec!["node".into()],
                hidden: vec!["ready".into()],
            })
        );
    });
}

#[gpui_kit::test]
fn unreadable_columns_are_skipped_and_none_means_follow(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let odd = json!({ "own_columns": true, "columns": [7, { "id": "node", "width": -4. }] });
        let restored = panel().restored_from(&odd);
        assert_eq!(restored.choice(cx).order, ["node"]);
        assert!(!restored.has_saved_widths());
        for state in [json!({}), json!({ "own_columns": true, "columns": [] })] {
            assert!(!panel().restored_from(&state).is_own());
        }
    });
}
