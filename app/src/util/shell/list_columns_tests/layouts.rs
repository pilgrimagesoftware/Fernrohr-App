//! Lists with their own columns, from a saved layout, and what a relaunch
//! brings back (D4, D5).

use super::{
    A, B, DEPLOYMENTS, LISTS, List, PODS, Shell, choice, choose, leaves, recorded, start, window,
    without,
};
use crate::config::saved_layouts::SavedLayout;
use crate::ui::list_columns::{OWN_COLUMNS, SAVED_COLUMNS};
use crate::util::shell::{LoadMode, SavedDockLayouts};
use gpui_kit::TestAppContext;
use gpui_kit::component::dock::{DockAreaState, PanelInfo, PanelState};
use serde_json::{Value, json};

fn dock(shell: &mut Shell) -> DockAreaState {
    let main = shell.main.clone();
    shell.vcx.update(|_, cx| main.read(cx).test_dock_dump(cx))
}

/// `dock` as a layout file holds it.
fn layout(dock: &DockAreaState) -> SavedLayout {
    serde_json::from_value(json!({
        "version": crate::consts::SAVED_LAYOUT_SCHEMA_VERSION,
        "name": "columns", "created_at": "", "updated_at": "", "contexts": [A],
        "dock": dock, "resource_panel_width": null,
        "window_width": 1200.0, "window_height": 800.0,
    }))
    .expect("a layout")
}

pub(super) fn load(shell: &mut Shell, layout: SavedLayout, mode: LoadMode) {
    let main = shell.main.clone();
    shell.vcx.update(|window, cx| {
        main.update(cx, |main, cx| main.load_layout(layout, mode, window, cx));
    });
    shell.vcx.run_until_parked();
}

/// A window on `contexts` restored from `dock`, as a relaunch does.
fn relaunched(cx: &mut TestAppContext, contexts: &[&str], dock: DockAreaState) -> Shell {
    let names: Vec<String> = contexts.iter().map(ToString::to_string).collect();
    let dock: DockAreaState =
        serde_json::from_value(serde_json::to_value(dock).expect("writes")).expect("reads back");
    cx.update(|cx| {
        let mut docks = crate::config::dock_layouts::DockLayouts::default();
        docks.insert(
            crate::util::context_lifecycle::dock_layout_key(&names),
            dock,
        );
        cx.set_global(SavedDockLayouts(docks));
    });
    let shell = window(cx, contexts);
    cx.update(|cx| cx.set_global(SavedDockLayouts(Default::default())));
    shell
}

/// Edits every saved `list` panel in `state`.
fn edit(state: &mut PanelState, list: List, change: &dyn Fn(&mut Value)) {
    if state.panel_name == list.panel_name
        && let PanelInfo::Panel(saved) = &mut state.info
    {
        change(saved);
    }
    for child in &mut state.children {
        edit(child, list, change);
    }
}

/// A layout saved while `list`'s kind hid its column, and the columns the
/// list showed then. The kind is back to showing every column.
pub(super) fn layout_hiding(cx: &mut TestAppContext, list: List) -> (SavedLayout, Vec<String>) {
    choose(cx, list, choice(&[], &[list.column]));
    let mut shell = super::listing(cx, list, A);
    let shown = shell.columns(list, A);
    let saved = layout(&dock(&mut shell));
    choose(cx, list, choice(&[], &[]));
    (saved, shown)
}

/// Spec: a loaded layout's list shows the layout's columns, whatever the kind
/// does before or after, and loading it records nothing.
#[gpui_kit::test]
async fn a_loaded_layouts_lists_have_their_own_columns(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let (saved, shown) = layout_hiding(cx, list);
        for mode in [LoadMode::Replace, LoadMode::Add] {
            // Another list stays open; this one is closed, so Add opens it.
            let mut shell = super::listing(cx, DEPLOYMENTS, A);
            shell.show(PODS, A);
            shell.show(list, A);
            shell.close(list, A);
            load(&mut shell, saved.clone(), mode);
            shell.show(list, A);
            assert_eq!(shell.columns(list, A), shown, "{list:?} {mode:?}");
            assert_eq!(shell.saved(list, A)[OWN_COLUMNS], true, "{list:?} {mode:?}");
            assert_eq!(recorded(cx, list), Some(choice(&[], &[])), "{list:?}");

            choose(cx, list, choice(&[], &[&shown[1]]));
            assert_eq!(shell.columns(list, A), shown, "{list:?} {mode:?}");
            choose(cx, list, choice(&[], &[]));
        }
    }
}

/// Add focuses a list that is already open, and leaves its columns alone.
#[gpui_kit::test]
async fn adding_a_layout_leaves_an_open_list_alone(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let (saved, shown) = layout_hiding(cx, list);
        let mut shell = super::listing(cx, list, A);
        let before = shell.columns(list, A);
        load(&mut shell, saved, LoadMode::Add);
        assert_eq!(shell.columns(list, A), before, "{list:?}");
        assert_ne!(before, shown, "{list:?}");
        assert_eq!(shell.saved(list, A)[OWN_COLUMNS], false, "{list:?}");
    }
}

/// Spec: a drag in a list with its own columns stays in that list.
#[gpui_kit::test]
async fn a_drag_in_a_layouts_list_stays_there(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let (saved, mut expected) = layout_hiding(cx, list);
        let mut following = super::listing(cx, list, B);
        let kinds = following.columns(list, B);
        let mut own = super::listing(cx, list, A);
        load(&mut own, saved, LoadMode::Replace);
        own.show(list, A);
        let moved = expected.remove(0);
        expected.insert(1, moved);

        own.drag(list, A, 0, 1);

        assert_eq!(own.columns(list, A), expected, "{list:?}");
        assert_eq!(following.columns(list, B), kinds, "{list:?}");
        assert_eq!(recorded(cx, list), Some(choice(&[], &[])), "{list:?}");
    }
}

/// Spec: a relaunch keeps each list as it was: its own columns, hidden ones
/// included, or following its kind.
#[gpui_kit::test]
async fn a_relaunch_keeps_own_and_following_lists(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let (saved, shown) = layout_hiding(cx, list);
        let mut own = super::listing(cx, list, A);
        load(&mut own, saved, LoadMode::Replace);
        let state = dock(&mut own);
        let mut own = relaunched(cx, &[A], state);
        own.show(list, A);
        assert_eq!(own.columns(list, A), shown, "{list:?} has its own");

        let mut following = super::listing(cx, list, B);
        let all = following.columns(list, B);
        let state = dock(&mut following);
        // Chosen meanwhile, in another window.
        choose(cx, list, choice(&[], &[list.column]));
        let mut following = relaunched(cx, &[B], state);
        following.show(list, B);
        assert_eq!(
            following.columns(list, B),
            without(&all, list.column),
            "{list:?} follows its kind"
        );
    }
}

/// Spec: a layout v0.25.0 saved. Its generic lists held an order and nothing
/// else, which they take; the others held no columns, and follow their kind.
#[gpui_kit::test]
async fn a_layout_from_before_column_choices_loads(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let mut shell = super::listing(cx, list, A);
        let all = shell.columns(list, A);
        let mut reversed = all.clone();
        reversed.reverse();
        let mut old = dock(&mut shell);
        let generic = list.key == DEPLOYMENTS.key;
        edit(&mut old.center, list, &|saved| {
            let saved = saved.as_object_mut().expect("an object");
            saved.remove(OWN_COLUMNS);
            saved.remove(SAVED_COLUMNS);
            if generic {
                let columns = reversed.iter().map(|id| json!({ "id": id, "width": 90.0 }));
                saved.insert(SAVED_COLUMNS.into(), columns.collect());
            }
        });
        choose(cx, list, choice(&[], &[list.column]));
        load(&mut shell, layout(&old), LoadMode::Replace);
        shell.show(list, A);
        let expected = if generic {
            reversed
        } else {
            without(&all, list.column)
        };
        assert_eq!(shell.columns(list, A), expected, "{list:?}");
        assert_eq!(shell.saved(list, A)[OWN_COLUMNS], generic, "{list:?}");
    }
}

/// A list in a layout whose context the window lacks keeps its own columns
/// for when the layout's placeholder is restored.
#[gpui_kit::test]
async fn a_placeholder_keeps_the_lists_own_columns(cx: &mut TestAppContext) {
    start(cx);
    for mode in [LoadMode::Replace, LoadMode::Add] {
        let (saved, _) = layout_hiding(cx, PODS);
        let mut shell = super::listing(cx, PODS, B);
        load(&mut shell, saved, mode);
        let state = dock(&mut shell);
        let kept = leaves(&state.center).into_iter().any(|(_, state)| {
            [&state, &state["original"]["info"]["panel"]]
                .iter()
                .any(|state| state["context_name"] == A && state[OWN_COLUMNS] == true)
        });
        assert!(kept, "{mode:?}: {:?}", state.center);
    }
}
