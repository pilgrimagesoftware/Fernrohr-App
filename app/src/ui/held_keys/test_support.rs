//! The check every dialog with plain buttons passes: a held key presses none
//! of them, and a fresh press does.

use crate::ui::confirm_dialog::deliver_first_frame;
use gpui_kit::component::{Root, WindowExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    App, AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent,
    KeyUpEvent, Keystroke, Render, TestAppContext, VisualTestContext, Window, div,
};

struct Host {
    focus: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus)
    }
}

/// A window over a focused host, for a dialog to open on.
pub(crate) fn host_window(cx: &mut TestAppContext) -> VisualTestContext {
    cx.update(|cx| {
        crate::util::test_ui::init(cx);
        crate::ui::theme::init(crate::config::ui::Theme::Light, cx);
    });
    let window = cx.add_window(|window, cx| {
        let host = cx.new(|cx| Host {
            focus: cx.focus_handle(),
        });
        let focus = host.read(cx).focus.clone();
        window.focus(&focus, cx);
        Root::new(host, window, cx)
    });
    VisualTestContext::from_window(window.into(), cx)
}

fn keystroke(key: &str) -> Keystroke {
    crate::util::keystroke::parse(key).expect("a key")
}

/// `key` goes down: auto-repeating if `is_held`, else freshly pressed.
pub(crate) fn key_down(vcx: &mut VisualTestContext, key: &str, is_held: bool) {
    vcx.simulate_event(KeyDownEvent {
        keystroke: keystroke(key),
        is_held,
        prefer_character_input: false,
    });
    vcx.run_until_parked();
}

pub(crate) fn key_up(vcx: &mut VisualTestContext, key: &str) {
    vcx.simulate_event(KeyUpEvent {
        keystroke: keystroke(key),
    });
    vcx.run_until_parked();
}

/// Presses and lets go of `key`.
pub(crate) fn tap(vcx: &mut VisualTestContext, key: &str) {
    key_down(vcx, key, false);
    key_up(vcx, key);
}

/// Whether the button `id` is drawn.
pub(crate) fn drawn(vcx: &mut VisualTestContext, id: &str) -> bool {
    let id: &'static str = id.to_string().leak();
    vcx.run_until_parked();
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
}

/// Opens a chooser with `open`, whose button `button` is drawn while it asks,
/// and checks Enter and Space held from before: repeating before and after its
/// first frame, only let go, and repeating after a Tab. Then that a fresh tap
/// of each, and a click, press a button.
pub(crate) fn held_keys_press_nothing(
    vcx: &mut VisualTestContext,
    button: &str,
    open: impl Fn(&mut Window, &mut App),
) {
    let reopen = |vcx: &mut VisualTestContext| {
        vcx.update(|window, cx| {
            window.close_all_dialogs(cx);
            open(window, cx);
        });
    };
    for key in ["enter", "space"] {
        reopen(vcx);
        key_down(vcx, key, true);
        deliver_first_frame(vcx);
        key_down(vcx, key, true);
        key_down(vcx, key, true);
        assert!(drawn(vcx, button), "{key} repeated");
        key_up(vcx, key);
        assert!(drawn(vcx, button), "{key} repeated, then let go");

        reopen(vcx);
        deliver_first_frame(vcx);
        key_up(vcx, key);
        assert!(drawn(vcx, button), "{key} only let go");

        key_down(vcx, "tab", false);
        key_down(vcx, key, true);
        key_up(vcx, key);
        assert!(drawn(vcx, button), "{key} repeated after Tab");

        reopen(vcx);
        deliver_first_frame(vcx);
        tap(vcx, key);
        assert!(!drawn(vcx, button), "a fresh {key} presses a button");
    }

    reopen(vcx);
    deliver_first_frame(vcx);
    let id: &'static str = button.to_string().leak();
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
    });
    assert!(!drawn(vcx, button), "a click presses it");
}
