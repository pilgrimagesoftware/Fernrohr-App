//! The Values and Manifest tabs' text: drawn in the code font (#565), and
//! copied by `c`, the button and the palette's action, each showing "Copied"
//! (#566).

use super::super::commands::{CopyManifest, CopyValues};
use super::super::text_tab::copy_id;
use super::*;
use crate::consts::COPIED_FEEDBACK;
use crate::ui::copy::copied_selector;
use crate::ui::typography::recorder::with_recorded_text;
use gpui_kit::component::{ActiveTheme as _, Theme};
use gpui_kit::{ClipboardItem, Modifiers};

const UNTOUCHED: &str = "untouched";

/// The panel on the tab `key` opens, its text still hidden, and the clipboard
/// holding [`UNTOUCHED`].
fn on_tab(cx: &mut TestAppContext, key: &str) -> Harness {
    let mut h = open(cx);
    h.wait_for("listed", |panel, cx| panel.history(cx).len() == 3);
    h.vcx.simulate_keystrokes(key);
    h.vcx.run_until_parked();
    h.vcx
        .update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(UNTOUCHED.into())));
    h
}

fn reveal(h: &mut Harness) {
    h.vcx.simulate_keystrokes("r");
    h.wait_for("revealed the text", |panel, cx| {
        panel.revealed_text(panel.tab, cx).is_some()
    });
    draw(h);
}

fn draw(h: &mut Harness) {
    use gpui_kit::test::TestWindowExt as _;
    h.vcx.run_until_parked();
    h.vcx.update(|window, cx| window.render_frame(cx));
}

fn clipboard(h: &mut Harness) -> String {
    h.vcx
        .update(|_, cx| cx.read_from_clipboard())
        .and_then(|item| item.text())
        .unwrap_or_default()
}

fn says_copied(h: &mut Harness, tab: ReleaseTab) -> bool {
    draw(h);
    let selector: &'static str = copied_selector(&copy_id(tab)).leak();
    h.vcx.debug_bounds(selector).is_some()
}

#[test]
fn values_manifest_and_notes_are_drawn_in_the_code_font() {
    for (key, revealed, line) in [
        ("3", true, "replicaCount: 3"),
        ("4", true, "kind: ConfigMap"),
        ("5", false, "Then run: kubectl get pods"),
    ] {
        with_recorded_text(|cx, recorded| {
            let mut h = on_tab(cx, key);
            h.vcx.update(|_, cx| {
                cx.global_mut::<Theme>().mono_font_family = "Monaco".into();
            });
            if revealed {
                reveal(&mut h);
            } else {
                h.wait_for("read the notes", |panel, cx| panel.notes(cx).is_some());
            }
            h.panel.update(&mut h.vcx, |_, cx| cx.notify());
            draw(&mut h);
            let code = h.vcx.update(|_, cx| cx.theme().mono_font_family.clone());
            assert_eq!(recorded.family_of(line), code, "tab {key}");
        });
    }
}

/// `c` copies the text of the tab on screen, says so, and stops saying so.
#[gpui_kit::test]
async fn c_copies_the_shown_tabs_text(cx: &mut TestAppContext) {
    let mut h = on_tab(cx, "3");
    reveal(&mut h);
    assert!(!says_copied(&mut h, ReleaseTab::Values));
    h.vcx.simulate_keystrokes("c");
    assert!(clipboard(&mut h).contains("replicaCount: 3"));
    assert!(says_copied(&mut h, ReleaseTab::Values));
    h.vcx.executor().advance_clock(COPIED_FEEDBACK);
    assert!(!says_copied(&mut h, ReleaseTab::Values), "only briefly");

    h.vcx.simulate_keystrokes("4");
    reveal(&mut h);
    h.vcx.simulate_keystrokes("c");
    let manifest = clipboard(&mut h);
    assert!(manifest.contains("kind: ConfigMap"), "{manifest}");
    assert!(!manifest.contains("hunter2"), "still redacted");
    assert!(says_copied(&mut h, ReleaseTab::Manifest));
}

#[gpui_kit::test]
async fn c_copies_nothing_while_hidden(cx: &mut TestAppContext) {
    for (key, tab) in [("3", ReleaseTab::Values), ("4", ReleaseTab::Manifest)] {
        let mut h = on_tab(cx, key);
        h.vcx.simulate_keystrokes("c");
        assert_eq!(clipboard(&mut h), UNTOUCHED, "{tab:?} never revealed");
        reveal(&mut h);
        h.vcx.simulate_keystrokes("r");
        draw(&mut h);
        h.vcx.simulate_keystrokes("c");
        assert_eq!(clipboard(&mut h), UNTOUCHED, "{tab:?} hidden again");
        assert!(!says_copied(&mut h, tab));
    }
}

/// The button, and the action the palette runs, show the same feedback.
#[gpui_kit::test]
async fn the_button_and_the_palettes_action_say_copied(cx: &mut TestAppContext) {
    let mut h = on_tab(cx, "3");
    reveal(&mut h);
    let button = h.vcx.debug_bounds("helm-release-copy").expect("drawn");
    h.vcx.simulate_click(button.center(), Modifiers::none());
    assert!(clipboard(&mut h).contains("replicaCount: 3"));
    assert!(says_copied(&mut h, ReleaseTab::Values));

    h.vcx.dispatch_action(CopyManifest);
    assert!(
        clipboard(&mut h).contains("replicaCount: 3"),
        "the other tab's Copy does nothing"
    );

    h.vcx.executor().advance_clock(COPIED_FEEDBACK);
    assert!(!says_copied(&mut h, ReleaseTab::Values));
    h.vcx.dispatch_action(CopyValues);
    assert!(says_copied(&mut h, ReleaseTab::Values));
}

/// The connection's state replaces the tab, so the revealed text goes with it:
/// `c` copies nothing meanwhile, and the tab is hidden again once reconnected.
#[gpui_kit::test]
async fn a_lost_connection_drops_the_revealed_text(cx: &mut TestAppContext) {
    let mut h = on_tab(cx, "3");
    reveal(&mut h);
    let connection = h.read(|panel, _| panel.connection.clone());
    let client = h
        .read(|panel, cx| panel.client(cx))
        .expect("the panel is connected");
    for down in [
        ConnectionState::Failed("down".into()),
        ConnectionState::Connecting,
        ConnectionState::WaitingForTunnel,
    ] {
        let set = |h: &mut Harness, state| {
            h.vcx.update(|_, cx| {
                connection.update(cx, |connection, cx| {
                    connection.state = state;
                    cx.notify();
                })
            });
            draw(h);
        };
        set(&mut h, down);
        assert!(h.read(|panel, _| panel.revealed.is_none()), "forgotten");
        h.vcx.simulate_keystrokes("c");
        assert_eq!(clipboard(&mut h), UNTOUCHED);

        set(&mut h, ConnectionState::Connected(client.clone()));
        assert!(shows(&mut h, "helm-release-hidden"), "hidden again");
        h.vcx.simulate_keystrokes("c");
        assert_eq!(clipboard(&mut h), UNTOUCHED);
        reveal(&mut h);
    }
}
