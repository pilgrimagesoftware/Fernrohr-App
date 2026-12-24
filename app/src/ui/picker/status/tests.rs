//! #551: a long connection failure scrolls in its own box, by key and by wheel, with
//! Copy, Report…, Connect and the hint row in view in the smallest window.

use super::{COPY_BUTTON, PICKER_STATUS, STATUS_BOX};
use crate::k8s::cluster::connection::{ClusterConnection, ConnectionState};
use crate::ui::picker::{CARD_SELECTOR, ClusterPicker, MIN_WINDOW_SIZE};
use crate::ui::picker_keys::KEY_HINTS;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    App, AppContext as _, Bounds, ElementId, Entity, Modifiers, Pixels, ScrollDelta, ScrollEvent,
    TestAppContext, TouchPhase, VisualTestContext, WindowHandle, point, px,
};

struct Harness {
    vcx: VisualTestContext,
    picker: Entity<ClusterPicker>,
}

fn long_reason() -> String {
    (1..=40)
        .map(|line| format!("reason line {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn failed(cx: &mut App) -> Entity<ClusterConnection> {
    cx.new(|_| ClusterConnection::test_with_state(ConnectionState::Failed(long_reason())))
}

/// A picker in the smallest window, listing more contexts than fit, its search field
/// focused as at launch and the app's own keys bound.
fn picker(cx: &mut TestAppContext) -> Harness {
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::runtime::init(cx);
        let mut registry = crate::command::CommandRegistry::new();
        super::register_commands(&mut registry);
        let bindings =
            crate::keymap::bindings(&registry, &crate::keymap::KeymapConfig::default(), cx);
        cx.bind_keys(bindings);
    });
    let mut built = None;
    let window: WindowHandle<Root> = cx.add_window(|window, cx| {
        let picker = cx.new(|cx| ClusterPicker::new(window, cx));
        built = Some(picker.clone());
        Root::new(picker, window, cx)
    });
    let picker = built.expect("the window built its picker");
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    vcx.simulate_resize(MIN_WINDOW_SIZE);
    vcx.update(|window, cx| {
        picker.update(cx, |picker, cx| {
            picker.contexts = Ok((0..30).map(|n| format!("context-{n}")).collect());
            cx.notify();
        });
        let focus = picker.read(cx).command_focus_handle(cx);
        window.focus(&focus, cx);
    });
    vcx.run_until_parked();
    Harness { vcx, picker }
}

/// [`picker`], with an attempt that failed for a 40-line reason.
fn failed_picker(cx: &mut TestAppContext) -> Harness {
    let mut h = picker(cx);
    let picker = h.picker.clone();
    h.vcx.update(|_, cx| {
        let connection = failed(cx);
        picker.update(cx, |picker, cx| {
            picker.test_attempt("context-0", connection, cx)
        });
    });
    h.vcx.run_until_parked();
    h
}

impl Harness {
    fn bounds(&mut self, selector: &'static str) -> Bounds<Pixels> {
        self.vcx.update(|window, cx| window.render_frame(cx));
        self.vcx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is drawn"))
    }

    /// Whether the message's last line is inside the box.
    fn shows_the_end(&mut self) -> bool {
        self.bounds(PICKER_STATUS).bottom() <= self.bounds(STATUS_BOX).bottom() + px(1.)
    }

    /// Whether the message's first line is inside the box.
    fn shows_the_start(&mut self) -> bool {
        self.bounds(PICKER_STATUS).top() >= self.bounds(STATUS_BOX).top() - px(1.)
    }

    fn control(&mut self, id: &'static str) -> Bounds<Pixels> {
        self.vcx.update(|window, cx| {
            window.render_frame(cx);
            window
                .try_find(ElementId::Name(id.into()))
                .unwrap_or_else(|| panic!("{id} is drawn"))
                .bounds()
        })
    }

    fn says_copied(&mut self) -> bool {
        self.vcx.update(|window, cx| window.render_frame(cx));
        let selector = crate::ui::copy::copied_selector(&COPY_BUTTON.into()).leak();
        self.vcx.debug_bounds(selector).is_some()
    }

    /// The card is wholly inside the window, and so is every control below the message.
    fn assert_controls_in_view(&mut self) {
        let height = self.vcx.update(|window, _| window.viewport_size().height);
        let card = self.bounds(CARD_SELECTOR);
        assert!(
            card.top() >= px(0.) && card.bottom() <= height,
            "the card fits the {height:?} window: {card:?}"
        );
        let mut above = self.bounds(STATUS_BOX).bottom();
        let controls = [
            (COPY_BUTTON, self.control(COPY_BUTTON)),
            ("picker-connect", self.control("picker-connect")),
            (KEY_HINTS, self.bounds(KEY_HINTS)),
        ];
        for (id, bounds) in controls {
            assert!(
                bounds.top() >= above && bounds.bottom() <= card.bottom(),
                "{id} at {bounds:?} is below {above:?} and inside the card {card:?}"
            );
            above = bounds.bottom();
        }
        let report = self.control(crate::ui::panel_title::REPORT_ERROR_BUTTON);
        assert!(report.bottom() <= card.bottom(), "Report… is in view");
    }
}

#[gpui_kit::test]
async fn a_long_failure_leaves_every_control_in_view(cx: &mut TestAppContext) {
    let mut h = failed_picker(cx);
    h.assert_controls_in_view();
    assert!(h.shows_the_start(), "the message starts at its first line");
    assert!(!h.shows_the_end(), "40 lines don't fit the box");
}

/// The largest text size leaves the least room.
#[gpui_kit::test]
async fn the_largest_text_size_leaves_every_control_in_view(cx: &mut TestAppContext) {
    let mut h = failed_picker(cx);
    h.vcx.update(|_, cx| {
        crate::ui::space::TextScale::new(1.5)
            .expect("a valid scale")
            .set(cx);
        crate::ui::text_size::apply_font_sizes(cx);
        cx.refresh_windows();
    });
    h.vcx.run_until_parked();
    h.assert_controls_in_view();
}

#[gpui_kit::test]
async fn the_keyboard_scrolls_to_the_last_line_and_back(cx: &mut TestAppContext) {
    let mut h = failed_picker(cx);
    h.vcx.simulate_keystrokes(&["alt-down"; 30].join(" "));
    h.vcx.run_until_parked();
    assert!(h.shows_the_end(), "the last line is reached");
    h.assert_controls_in_view();

    // Past the end it stays put, so one press back moves at once.
    h.vcx.simulate_keystrokes("alt-up");
    h.vcx.run_until_parked();
    assert!(!h.shows_the_end());

    h.vcx.simulate_keystrokes(&["alt-up"; 30].join(" "));
    h.vcx.run_until_parked();
    assert!(h.shows_the_start(), "and back to the first");
}

#[gpui_kit::test]
async fn the_wheel_scrolls_to_the_last_line(cx: &mut TestAppContext) {
    let mut h = failed_picker(cx);
    let position = h.bounds(STATUS_BOX).center();
    for _ in 0..20 {
        h.vcx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(-100.))),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
            source: Default::default(),
        });
        h.vcx.run_until_parked();
    }
    assert!(h.shows_the_end());
    h.assert_controls_in_view();
}

/// Copy takes the whole message, however little of it shows, and says it copied.
fn assert_copied(h: &mut Harness) {
    let text = h
        .vcx
        .update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(
        text,
        Some(format!("Could not connect to context-0: {}", long_reason()))
    );
    assert!(h.says_copied(), "the button says Copied");
}

#[gpui_kit::test]
async fn the_copy_key_takes_the_whole_message(cx: &mut TestAppContext) {
    let mut h = failed_picker(cx);
    assert!(!h.says_copied());
    let keys = crate::util::keystroke::parse(super::COPY_KEY)
        .expect("valid")
        .unparse(crate::util::keystroke::HOST_OS);
    h.vcx.simulate_keystrokes(&keys);
    h.vcx.run_until_parked();
    assert_copied(&mut h);
}

#[gpui_kit::test]
async fn the_copy_button_takes_the_whole_message(cx: &mut TestAppContext) {
    let mut h = failed_picker(cx);
    let at = h.control(COPY_BUTTON).center();
    h.vcx.simulate_click(at, Modifiers::none());
    h.vcx.run_until_parked();
    assert_copied(&mut h);
}

#[gpui_kit::test]
async fn a_retry_starts_its_message_at_the_top(cx: &mut TestAppContext) {
    let mut h = failed_picker(cx);
    h.vcx.simulate_keystrokes("alt-down alt-down");
    h.vcx.run_until_parked();
    assert!(!h.shows_the_start());

    let picker = h.picker.clone();
    h.vcx.update(|_, cx| {
        picker.update(cx, |picker, cx| {
            picker.connection_factory = Some(|cx, _| failed(cx));
            picker.select("context-1".to_string(), cx);
        });
    });
    h.vcx.run_until_parked();
    assert!(h.shows_the_start());
}

#[gpui_kit::test]
async fn the_palette_says_why_there_is_nothing_to_scroll_or_copy(cx: &mut TestAppContext) {
    let reasons = |h: &mut Harness| {
        h.vcx.update(|window, cx| {
            window.render_frame(cx);
            [
                crate::command::unavailable::reason(&super::ScrollConnectionErrorUp, window, cx),
                crate::command::unavailable::reason(&super::ScrollConnectionErrorDown, window, cx),
                crate::command::unavailable::reason(&super::CopyConnectionError, window, cx),
            ]
        })
    };
    let mut h = picker(cx);
    assert!(reasons(&mut h).iter().all(Option::is_some));

    let picker = h.picker.clone();
    h.vcx.update(|_, cx| {
        let connection = failed(cx);
        picker.update(cx, |picker, cx| {
            picker.test_attempt("context-0", connection, cx)
        });
    });
    h.vcx.run_until_parked();
    assert!(reasons(&mut h).iter().all(Option::is_none));
}
