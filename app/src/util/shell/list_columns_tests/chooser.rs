//! The column chooser (D7), by real keystrokes and by clicks, in all four
//! lists; and the whole way round: chosen in one context, seen in another and
//! after a restart.

use super::{
    A, B, LISTS, List, PODS, Shell, choice, choose, list_focus, listing, recorded, start, window,
    without,
};
use crate::config::workspace::WorkspaceConfig;
use crate::ui::confirm_dialog::deliver_first_frame;
use crate::ui::held_keys::test_support::{key_down, key_up};
use crate::ui::list_columns::{BUTTON_ID, BUTTON_LABEL, OWN_COLUMNS, selectors};
use crate::ui::nav::OpenedPanel;
use crate::util::shell::{ColumnChoices, LoadMode, save};
use gpui_kit::component::WindowExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Bounds, ElementId, Modifiers, Pixels, SharedString, TestAppContext};

/// The chooser's buttons, left to right.
const BUTTONS: [&str; 4] = [
    selectors::MOVE_UP,
    selectors::MOVE_DOWN,
    selectors::RESET,
    selectors::DONE,
];

fn set_text_scale(cx: &mut TestAppContext, scale: f32) {
    cx.update(|cx| {
        let size = crate::consts::DEFAULT_FONT_SIZE * scale;
        gpui_kit::component::Theme::global_mut(cx).font_size = gpui_kit::px(size);
    });
}

impl Shell {
    fn chooser_open(&mut self) -> bool {
        self.vcx.update(|window, cx| window.has_active_dialog(cx))
    }

    fn open_by_key(&mut self) {
        self.press("v");
        assert!(self.chooser_open(), "v opens the chooser");
        deliver_first_frame(&mut self.vcx);
    }

    fn click(&mut self, id: impl Into<ElementId>) {
        let id = id.into();
        let at = self.vcx.update(|window, cx| {
            window.render_frame(cx);
            window.find(id).bounds().center()
        });
        self.vcx.simulate_click(at, Modifiers::none());
        self.vcx.run_until_parked();
    }

    fn click_box(&mut self, column: &str) {
        self.click(SharedString::from(selectors::checkbox(column)));
    }

    fn click_row(&mut self, column: &str) {
        // Right of the checkbox and its label.
        self.vcx.update(|window, cx| window.render_frame(cx));
        let row = Box::leak(selectors::row(column).into_boxed_str());
        let row = self.vcx.debug_bounds(row).expect("the row is drawn");
        let at = gpui_kit::point(row.right() - gpui_kit::px(20.), row.center().y);
        self.vcx.simulate_click(at, Modifiers::none());
        self.vcx.run_until_parked();
    }

    /// Where `column`'s row and the list around it are drawn.
    fn row_in_list(&mut self, column: &str) -> (Bounds<Pixels>, Bounds<Pixels>) {
        self.vcx.update(|window, cx| window.render_frame(cx));
        let row = Box::leak(selectors::row(column).into_boxed_str());
        let row = self.vcx.debug_bounds(row).expect("the row is drawn");
        let list = self.vcx.debug_bounds(selectors::LIST);
        (row, list.expect("the list is drawn"))
    }

    fn open_by_click(&mut self) {
        self.click(BUTTON_ID);
        assert!(self.chooser_open(), "the button opens the chooser");
        deliver_first_frame(&mut self.vcx);
    }

    fn list_has_focus(&mut self, list: List, context: &str) -> bool {
        let panel = self.panel(list, context);
        self.vcx.update(|window, cx| {
            let focus = match &panel {
                OpenedPanel::Pods(list) => list_focus(list, cx),
                OpenedPanel::ObjectList(list) => list_focus(list, cx),
                OpenedPanel::Events(list) => list_focus(list, cx),
                OpenedPanel::HelmReleases(list) => list_focus(list, cx),
                _ => panic!("not a list"),
            };
            focus.contains_focused(window, cx)
        })
    }
}

/// `columns` with the last one moved up one and the one before it hidden:
/// what both tests below do.
fn expected(columns: &[String]) -> Vec<String> {
    let mut expected = columns.to_vec();
    let last = expected.len() - 1;
    expected.swap(last, last - 1);
    let hidden = expected.remove(last);
    assert_eq!(hidden, columns[last - 1]);
    expected
}

/// Spec: "Keyboard only".
#[gpui_kit::test]
async fn the_keyboard_hides_and_moves_columns(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let mut shell = listing(cx, list, A);
        let before = shell.columns(list, A);
        shell.open_by_key();
        // One Down more than there are rows: the cursor stops at the last.
        for _ in 0..before.len() {
            shell.press("down");
        }
        shell.press("up space down alt-up");
        shell.press("escape");
        assert!(!shell.chooser_open(), "{list:?}: Escape closes it");
        assert_eq!(shell.columns(list, A), expected(&before), "{list:?}");
        assert!(shell.list_has_focus(list, A), "{list:?}");
        // The list has its keys back.
        shell.press("v");
        assert!(shell.chooser_open(), "{list:?}");
    }
}

/// Spec: "Mouse only", to the same result.
#[gpui_kit::test]
async fn the_mouse_hides_and_moves_columns(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let mut shell = listing(cx, list, A);
        let before = shell.columns(list, A);
        let last = before.len() - 1;
        shell.open_by_click();
        shell.click_box(&before[last - 1]);
        shell.click_row(&before[last]);
        shell.click(selectors::MOVE_UP);
        shell.click(selectors::DONE);
        assert!(!shell.chooser_open(), "{list:?}: Done closes it");
        assert_eq!(shell.columns(list, A), expected(&before), "{list:?}");
        assert!(shell.list_has_focus(list, A), "{list:?}");
    }
}

/// Spec: a hidden column stays listed and can be shown again, where it was.
#[gpui_kit::test]
async fn a_hidden_column_is_still_listed_and_shows_again(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let mut shell = listing(cx, list, A);
        let before = shell.columns(list, A);
        shell.open_by_key();
        shell.click_box(list.column);
        assert_eq!(
            shell.columns(list, A),
            without(&before, list.column),
            "{list:?}"
        );
        shell.press("space");
        assert_eq!(shell.columns(list, A), before, "{list:?}");
    }
}

/// Spec: "Name stays".
#[gpui_kit::test]
async fn the_default_sorts_column_cannot_be_hidden(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let mut shell = listing(cx, list, A);
        let before = shell.columns(list, A);
        let pinned = list.default_sort.0;
        shell.open_by_key();
        shell.click_row(pinned);
        shell.press("space");
        shell.click_box(pinned);
        assert_eq!(shell.columns(list, A), before, "{list:?}");
        assert_eq!(recorded(cx, list), None, "{list:?}: nothing to record");
        assert!(
            shell.vcx.debug_bounds(selectors::ALWAYS_SHOWN).is_some(),
            "{list:?} says so"
        );
    }
}

/// Moving past either end does nothing, and records nothing.
#[gpui_kit::test]
async fn a_column_at_an_end_stays(cx: &mut TestAppContext) {
    start(cx);
    let mut shell = listing(cx, PODS, A);
    shell.open_by_key();
    shell.press("alt-up");
    shell.click(selectors::MOVE_UP);
    assert_eq!(recorded(cx, PODS), None);
    shell.press("alt-down");
    assert!(recorded(cx, PODS).is_some(), "it can move the other way");
}

/// Spec: "Reset" in a list that follows its kind puts every list of the kind
/// back to its defaults.
#[gpui_kit::test]
async fn reset_restores_the_kinds_defaults(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let mut shell = listing(cx, list, A);
        let mut other = listing(cx, list, B);
        let defaults = shell.columns(list, A);
        for by_key in [true, false] {
            choose(cx, list, choice(&[list.column], &[&defaults[1]]));
            assert_ne!(other.columns(list, B), defaults, "{list:?}");
            if by_key {
                shell.open_by_key();
                shell.press("r escape");
            } else {
                shell.open_by_click();
                shell.click(selectors::RESET);
                shell.click(selectors::DONE);
            }
            assert_eq!(shell.columns(list, A), defaults, "{list:?}");
            assert_eq!(other.columns(list, B), defaults, "{list:?}");
        }
    }
}

/// D5: in a list with its own columns an edit stays there, and Reset makes it
/// follow its kind. The chooser says which.
#[gpui_kit::test]
async fn reset_makes_a_layouts_list_follow_its_kind(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let (saved, shown) = super::layouts::layout_hiding(cx, list);
        let mut shell = listing(cx, list, A);
        let kinds = shell.columns(list, A);
        super::layouts::load(&mut shell, saved, LoadMode::Replace);
        shell.show(list, A);

        shell.open_by_key();
        let last = shown.last().expect("columns");
        shell.click_box(last);
        let edited = if *last == list.default_sort.0 {
            shown.clone()
        } else {
            without(&shown, last)
        };
        assert_eq!(shell.columns(list, A), edited, "{list:?}");
        assert_eq!(recorded(cx, list), Some(choice(&[], &[])), "{list:?}");

        shell.press("r");
        assert_eq!(shell.columns(list, A), kinds, "{list:?}");
        assert_eq!(shell.saved(list, A)[OWN_COLUMNS], false, "{list:?}");
        shell.press("escape");
        choose(cx, list, choice(&[], &[list.column]));
        assert_eq!(
            shell.columns(list, A),
            without(&kinds, list.column),
            "{list:?} follows its kind now"
        );
    }
}

/// Space on a focused button presses it, and leaves the cursor's column be.
#[gpui_kit::test]
async fn space_on_a_button_presses_the_button(cx: &mut TestAppContext) {
    start(cx);
    let mut shell = listing(cx, PODS, A);
    let before = shell.columns(PODS, A);
    shell.open_by_key();
    // To Move Down: Move Up is disabled on the first column.
    shell.press("tab space");
    // Buttons act as the key comes up.
    let space = crate::util::keystroke::parse("space").expect("valid");
    shell
        .vcx
        .simulate_event(gpui_kit::KeyUpEvent { keystroke: space });
    shell.vcx.run_until_parked();
    let mut moved = before.clone();
    moved.swap(0, 1);
    assert_eq!(shell.columns(PODS, A), moved);
}

/// The buttons share a line under the whole list, inside the dialog.
#[gpui_kit::test]
async fn the_buttons_fit_below_the_list(cx: &mut TestAppContext) {
    start(cx);
    let mut shell = listing(cx, PODS, A);
    let last = shell.columns(PODS, A).pop().expect("columns");
    shell.open_by_key();
    let buttons = shell.vcx.update(|window, cx| {
        window.render_frame(cx);
        BUTTONS.map(|id| window.find(id).bounds())
    });
    let list = shell
        .vcx
        .debug_bounds(selectors::LIST)
        .expect("the list is drawn");
    let row = Box::leak(selectors::row(&last).into_boxed_str());
    let row = shell.vcx.debug_bounds(row).expect("the last row is drawn");
    for pair in buttons.windows(2) {
        assert_eq!(pair[0].top(), pair[1].top(), "{buttons:?}");
        assert!(pair[0].right() < pair[1].left(), "{buttons:?}");
    }
    assert!(row.bottom() <= list.bottom(), "{row:?} in {list:?}");
    assert!(list.bottom() < buttons[0].top());
    assert!(buttons[3].right() <= list.right() + gpui_kit::px(1.));
}

/// The cursor's row is scrolled into view each way, where the list is taller
/// than the dialog gives it: here, at large text.
#[gpui_kit::test]
async fn the_list_scrolls_to_the_cursor(cx: &mut TestAppContext) {
    start(cx);
    set_text_scale(cx, 1.5);
    let mut shell = listing(cx, PODS, A);
    shell
        .vcx
        .simulate_resize(gpui_kit::size(gpui_kit::px(1400.), gpui_kit::px(1000.)));
    let columns = shell.columns(PODS, A);
    shell.open_by_key();
    let first = shell.row_in_list(&columns[0]).0;
    for column in &columns[1..] {
        shell.press("down");
        let (row, list) = shell.row_in_list(column);
        assert!(
            row.top() >= list.top() && row.bottom() <= list.bottom(),
            "{column}: {row:?} in {list:?}"
        );
    }
    assert_ne!(shell.row_in_list(&columns[0]).0, first, "it had to scroll");
    for column in columns.iter().rev().skip(1) {
        shell.press("up");
        let (row, list) = shell.row_in_list(column);
        assert!(
            row.top() >= list.top() && row.bottom() <= list.bottom(),
            "back to {column}: {row:?} in {list:?}"
        );
    }
}

/// However large the text and small the window, the list gives way: every
/// button stays in the dialog, a row still shows, and a click on Done closes.
#[gpui_kit::test]
async fn the_buttons_stay_in_reach_at_every_size(cx: &mut TestAppContext) {
    start(cx);
    let min = crate::ui::picker::MIN_WINDOW_SIZE;
    for scale in [1.0, 1.25, 1.5] {
        set_text_scale(cx, scale);
        for list in LISTS {
            for height in [f32::from(min.height), 700., 768.] {
                let at = format!("{list:?}, text x{scale}, {height} px high");
                let mut shell = listing(cx, list, A);
                let window = gpui_kit::size(min.width, gpui_kit::px(height));
                shell.vcx.simulate_resize(window);
                let first = shell.columns(list, A).swap_remove(0);
                shell.open_by_key();
                // Past the opening animation.
                let second = std::time::Duration::from_secs(1);
                shell.vcx.executor().advance_clock(second);
                shell.vcx.run_until_parked();
                let (row, around) = shell.row_in_list(&first);
                assert!(row.bottom() <= around.bottom(), "{at}: {row:?}");
                let dialog = shell.vcx.debug_bounds("dialog-0").expect("a dialog");
                let screen = Bounds::new(Default::default(), window);
                for button in BUTTONS {
                    let button = shell.vcx.update(|window, _| window.find(button).bounds());
                    for around in [dialog, screen] {
                        assert!(
                            around.contains(&button.origin)
                                && around.contains(&button.bottom_right()),
                            "{at}: {button:?} in {around:?}"
                        );
                    }
                }
                shell.click(selectors::DONE);
                assert!(!shell.chooser_open(), "{at}: Done closes it");
            }
        }
    }
}

/// A mouse click on a button hands focus back to the list, wherever Tab had
/// taken it, so the list's keys work. A button pressed by key keeps focus.
#[gpui_kit::test]
async fn a_clicked_button_returns_focus_to_the_list(cx: &mut TestAppContext) {
    start(cx);
    for button in [selectors::MOVE_UP, selectors::MOVE_DOWN, selectors::RESET] {
        let mut shell = listing(cx, PODS, A);
        let columns = shell.columns(PODS, A);
        shell.open_by_key();
        shell.press("down down tab");
        shell.click(button);
        let now = shell.columns(PODS, A);
        let cursor = now.iter().position(|column| *column == columns[2]);
        let next = &now[cursor.expect("still shown") + 1];
        shell.press("down space");
        assert_eq!(shell.columns(PODS, A), without(&now, next), "{button}");
        shell.press("r escape");
    }

    let mut shell = listing(cx, PODS, A);
    shell.open_by_key();
    shell.press("down down tab");
    key_down(&mut shell.vcx, "space", false);
    key_up(&mut shell.vcx, "space");
    let focused = shell.vcx.update(|window, cx| {
        window.render_frame(cx);
        window.find(selectors::MOVE_UP).focused()
    });
    assert_eq!(focused, Some(true), "Space on Move Up leaves focus there");
}

/// Holding Space flips the column once, however long it repeats; a new press
/// flips it back. Held arrows go on moving.
#[gpui_kit::test]
async fn a_held_space_flips_a_column_once(cx: &mut TestAppContext) {
    start(cx);
    let mut shell = listing(cx, PODS, A);
    let before = shell.columns(PODS, A);
    shell.open_by_key();
    key_down(&mut shell.vcx, "down", false);
    key_down(&mut shell.vcx, "down", true);
    key_up(&mut shell.vcx, "down");
    let hidden = without(&before, &before[2]);

    key_down(&mut shell.vcx, "space", false);
    for repeat in 0..3 {
        assert_eq!(shell.columns(PODS, A), hidden, "repeat {repeat}");
        key_down(&mut shell.vcx, "space", true);
    }
    key_up(&mut shell.vcx, "space");
    assert_eq!(shell.columns(PODS, A), hidden);

    key_down(&mut shell.vcx, "space", false);
    key_up(&mut shell.vcx, "space");
    assert_eq!(shell.columns(PODS, A), before, "a new press shows it again");
}

/// The button's tooltip names it and its key.
#[gpui_kit::test]
async fn the_button_has_a_tooltip_with_its_key(cx: &mut TestAppContext) {
    start(cx);
    for list in LISTS {
        let mut shell = listing(cx, list, A);
        let at = shell.vcx.update(|window, cx| {
            window.render_frame(cx);
            window.find(BUTTON_ID).bounds().center()
        });
        shell.vcx.simulate_mouse_move(at, None, Modifiers::none());
        shell
            .vcx
            .executor()
            .advance_clock(std::time::Duration::from_secs(1));
        shell.vcx.run_until_parked();
        let tooltip = crate::ui::icon_tooltip::selector(&format!("{BUTTON_LABEL} (V)"));
        let drawn = shell.vcx.debug_bounds(Box::leak(tooltip.into_boxed_str()));
        assert!(drawn.is_some(), "{list:?}");
    }
}

/// 3.2: hidden and moved by keyboard, then the same columns in another
/// context, and after a restart, from the workspace file.
#[gpui_kit::test]
async fn a_choice_outlives_the_window_and_the_app(cx: &mut TestAppContext) {
    let (workspace, _) = start(cx);
    for list in LISTS {
        let mut shell = listing(cx, list, A);
        let before = shell.columns(list, A);
        shell.open_by_key();
        for _ in 0..before.len() {
            shell.press("down");
        }
        shell.press("up space down alt-up escape");
        let chosen = shell.columns(list, A);
        assert_eq!(chosen, expected(&before), "{list:?}");
        assert_eq!(listing(cx, list, B).columns(list, B), chosen, "{list:?}");

        cx.update(|cx| {
            save(cx, &workspace);
            // A new process starts with nothing but the file.
            let loaded: WorkspaceConfig = crate::config::load(&workspace);
            cx.set_global(ColumnChoices::default());
            for (key, choice) in loaded.column_choices {
                ColumnChoices::record(cx, &key, choice);
            }
        });
        let mut restarted = window(cx, &[B]);
        restarted.show(list, B);
        assert_eq!(restarted.columns(list, B), chosen, "{list:?}");
    }
    let _ = std::fs::remove_file(&workspace);
}
