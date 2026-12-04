//! #495: searching the Logs panel - matches highlighted in place, a count,
//! Next/Previous Match from the keyboard and the buttons, Enter and
//! Shift-Enter in the field, Escape to clear, and jumping pausing Follow.
//! Keys go through the command registry's real bindings.

use super::super::LogsPanel;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::cluster::session::ClusterRegistry;
use crate::ui::nav::NavTarget;
use crate::ui::panel_title::PanelScope;
use crate::util::logs::FollowState;
use crate::util::logs::render::{LINES, SEARCHED_LINE, STYLED_LINE};
use crate::util::logs::search::count_label;
use crate::util::logs::search_bar::{
    NEXT_MATCH_BUTTON, NEXT_MATCH_TOOLTIP, PREVIOUS_MATCH_BUTTON, SEARCH_COUNT, SEARCH_ROW,
};
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext,
};

/// The lines holding a match: `Timeout`, `TIMEOUT` and `timeout`.
const MATCH_LINES: [usize; 3] = [50, 150, 250];

struct Harness {
    panel: Entity<LogsPanel>,
    vcx: VisualTestContext,
}

/// 300 lines, three of them matching `timeout` in different cases, the panel
/// following at the newest line and focused, with the app's key bindings.
fn open(cx: &mut TestAppContext) -> Harness {
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        ClusterRegistry::insert_test_session(cx, "demo", ConnectionState::Connecting);
        let mut registry = crate::command::CommandRegistry::new();
        crate::util::logs::register_commands(&mut registry);
        let bindings =
            crate::keymap::bindings(&registry, &crate::keymap::KeymapConfig::default(), cx);
        cx.bind_keys(bindings);
    });
    let spelled = ["Timeout", "TIMEOUT", "timeout"];
    let lines: Vec<String> = (0..300)
        .map(|n| match MATCH_LINES.iter().position(|&at| at == n) {
            Some(which) => format!("line {n}: request {} after 30s", spelled[which]),
            None => format!("line {n}"),
        })
        .collect();
    let mut built = None;
    let window = cx.add_window(|window, cx| {
        let panel = cx.new(|cx| {
            let mut panel = LogsPanel::new(PanelScope::new(NavTarget::Logs, "demo".into()), cx);
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            panel.test_show_lines("web-1", "web", &lines, cx);
            panel
        });
        built = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = built.expect("the window built its panel");
    let mut h = Harness {
        panel,
        vcx: VisualTestContext::from_window(window.into(), cx),
    };
    h.draw();
    let panel = h.panel.clone();
    h.vcx.update(|window, cx| {
        panel.update(cx, |panel, cx| panel.test_append_line("line 300", cx));
        window.activate_window();
        gpui_kit::Focusable::focus_handle(panel.read(cx), cx).focus(window, cx);
    });
    h.draw();
    h
}

impl Harness {
    fn draw(&mut self) {
        self.vcx.run_until_parked();
        self.vcx.update(|window, cx| {
            let _ = window.draw(cx);
        });
    }

    fn press(&mut self, keys: &str) {
        self.vcx.simulate_keystrokes(keys);
        self.draw();
    }

    fn count(&mut self) -> Option<String> {
        let panel = self.panel.clone();
        self.vcx
            .update(|_, cx| count_label(panel.read(cx).search.read(cx)))
    }

    fn current_line(&mut self) -> Option<usize> {
        let panel = self.panel.clone();
        self.vcx.update(|_, cx| {
            let search = panel.read(cx).search.read(cx);
            search.current_match().map(|found| found.line)
        })
    }

    fn top(&mut self) -> usize {
        let panel = self.panel.clone();
        self.vcx.update(|_, cx| panel.read(cx).top_row())
    }

    fn follow(&mut self) -> FollowState {
        let panel = self.panel.clone();
        self.vcx
            .update(|_, cx| panel.read(cx).view.read(cx).follow_state())
    }

    fn field_focused(&mut self) -> bool {
        let panel = self.panel.clone();
        self.vcx.update(|window, cx| {
            panel
                .read(cx)
                .search_input
                .as_ref()
                .is_some_and(|input| input.read(cx).focus_handle(cx).is_focused(window))
        })
    }

    /// Find's key, then `query` typed into the field.
    fn search(&mut self, query: &str) {
        self.press("secondary-f");
        assert!(self.field_focused(), "Find focuses the search field");
        self.vcx.simulate_input(query);
        self.draw();
    }

    /// `line` is in the list's view, scrolled near its middle.
    fn assert_in_view(&mut self, line: usize) {
        let top = self.top();
        assert!(
            top <= line && line - top < 40,
            "line {line} is in view, with the list's top at {top}"
        );
    }

    fn click(&mut self, id: &'static str) {
        let at = self.vcx.update(|window, cx| {
            window.render_frame(cx);
            window.find(id).bounds().center()
        });
        self.vcx.simulate_click(at, Modifiers::none());
        self.draw();
    }
}

/// Typing highlights every case of the query in place - no line hidden - and
/// the first match from the top of the list (wrapping from the newest line to
/// the first) becomes current, scrolled into view, with Follow paused.
#[gpui_kit::test]
async fn typing_highlights_every_match_and_jumps_to_one(cx: &mut TestAppContext) {
    let mut h = open(cx);
    assert_eq!(h.follow(), FollowState::Following);
    assert!(
        h.vcx.debug_bounds(SEARCH_ROW).is_some(),
        "the search row is drawn"
    );
    assert!(
        h.vcx.debug_bounds(SEARCH_COUNT).is_none(),
        "no count without a query"
    );

    h.search("timeout");
    assert_eq!(h.count().as_deref(), Some("1 of 3"));
    assert!(
        h.vcx.debug_bounds(SEARCH_COUNT).is_some(),
        "the count is drawn"
    );
    assert_eq!(h.current_line(), Some(MATCH_LINES[0]));
    assert_eq!(h.follow(), FollowState::Paused, "jumping pauses Follow");
    h.assert_in_view(MATCH_LINES[0]);
    assert!(
        h.vcx.debug_bounds(SEARCHED_LINE).is_some(),
        "the matching line is drawn with its highlights"
    );
    let rows = h
        .vcx
        .update(|_, cx| h.panel.read(cx).view.read(cx).row_count());
    assert_eq!(rows, 301, "searching hides no line");
}

/// Next and Previous Match's keys move between matches and wrap, from the
/// lines and from the field alike; Enter and Shift-Enter do the same in the
/// field.
#[gpui_kit::test]
async fn next_and_previous_match_from_the_keyboard(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.search("timeout");

    h.press("enter");
    assert_eq!(
        h.count().as_deref(),
        Some("2 of 3"),
        "Enter goes to the next"
    );
    h.assert_in_view(MATCH_LINES[1]);
    h.press("shift-enter");
    assert_eq!(
        h.count().as_deref(),
        Some("1 of 3"),
        "Shift-Enter goes back"
    );

    // From the lines, too.
    let panel = h.panel.clone();
    h.vcx.update(|window, cx| {
        gpui_kit::Focusable::focus_handle(panel.read(cx), cx).focus(window, cx);
    });
    h.press("secondary-shift-g");
    assert_eq!(
        h.count().as_deref(),
        Some("3 of 3"),
        "Previous wraps to the last"
    );
    h.assert_in_view(MATCH_LINES[2]);
    h.press("secondary-g");
    assert_eq!(
        h.count().as_deref(),
        Some("1 of 3"),
        "Next wraps to the first"
    );
    h.assert_in_view(MATCH_LINES[0]);
}

/// Escape in the field empties it, clears every highlight, and hands focus
/// back to the lines.
#[gpui_kit::test]
async fn escape_clears_the_search(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.search("timeout");
    h.press("escape");
    assert_eq!(h.count(), None, "no search left");
    assert!(
        h.vcx.debug_bounds(SEARCHED_LINE).is_none(),
        "no highlights left"
    );
    assert!(!h.field_focused());
    let panel = h.panel.clone();
    let (value, panel_focused) = h.vcx.update(|window, cx| {
        let panel = panel.read(cx);
        let input = panel.search_input.as_ref().expect("the field was built");
        (
            input.read(cx).value().to_string(),
            panel.focus_handle.contains_focused(window, cx),
        )
    });
    assert_eq!(value, "");
    assert!(panel_focused, "focus is back in the panel");
}

/// The buttons do what the keys do, and the Next button's tooltip names it.
#[gpui_kit::test]
async fn the_match_buttons_move_between_matches(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.search("timeout");

    h.click(NEXT_MATCH_BUTTON);
    assert_eq!(h.count().as_deref(), Some("2 of 3"));
    h.click(PREVIOUS_MATCH_BUTTON);
    h.click(PREVIOUS_MATCH_BUTTON);
    assert_eq!(h.count().as_deref(), Some("3 of 3"), "the button wraps too");

    let at = h
        .vcx
        .update(|window, _| window.find(NEXT_MATCH_BUTTON).bounds().center());
    h.vcx.simulate_mouse_move(at, None, Modifiers::none());
    h.vcx
        .executor()
        .advance_clock(std::time::Duration::from_secs(1));
    h.vcx.run_until_parked();
    let tooltip: &'static str = crate::ui::icon_tooltip::selector(NEXT_MATCH_TOOLTIP).leak();
    assert!(h.vcx.debug_bounds(tooltip).is_some(), "the tooltip shows");
}

/// A line arriving mid-search is searched as it comes, and counted.
#[gpui_kit::test]
async fn new_lines_are_searched_as_they_arrive(cx: &mut TestAppContext) {
    let mut h = open(cx);
    h.search("timeout");
    let panel = h.panel.clone();
    h.vcx.update(|_, cx| {
        panel.update(cx, |panel, cx| {
            panel.test_append_line("line 301: another timeout", cx);
        });
    });
    h.draw();
    assert_eq!(h.count().as_deref(), Some("1 of 4"));
    assert_eq!(h.follow(), FollowState::Paused, "the match stays in view");
    h.assert_in_view(MATCH_LINES[0]);
}

/// With no query, plain lines keep their plain path: no styled copy drawn
/// over them.
#[gpui_kit::test]
async fn no_query_draws_lines_plainly(cx: &mut TestAppContext) {
    let mut h = open(cx);
    assert!(h.vcx.debug_bounds(LINES).is_some());
    assert!(h.vcx.debug_bounds(SEARCHED_LINE).is_none());
    assert!(h.vcx.debug_bounds(STYLED_LINE).is_none());
}
