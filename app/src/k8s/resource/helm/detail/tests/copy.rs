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
use kube::core::PartialObjectMeta;
use std::cell::RefCell;
use std::rc::Rc;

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

fn delete(h: &Harness, version: u32) {
    let name = format!("sh.helm.release.v1.web.v{version}");
    h.cluster.delete("/api/v1", "secrets", "shop", &name);
}

/// Uninstalled and installed again with other values, the release is at
/// revision 1 both times: what was revealed of the old one isn't the new one's.
#[gpui_kit::test]
async fn a_reinstall_drops_the_revealed_text(cx: &mut TestAppContext) {
    let mut h = on_tab(cx, "3");
    put(&h.cluster, 1, "deployed");
    delete(&h, 2);
    delete(&h, 3);
    h.wait_for("listed only revision 1", |panel, cx| {
        panel.history(cx).len() == 1 && panel.selected_revision(cx) == Some(1)
    });
    reveal(&mut h);
    delete(&h, 1);
    h.wait_for("saw it uninstalled", |panel, cx| panel.gone(cx));
    assert!(h.read(|panel, _| panel.revealed.is_none()), "forgotten");

    // Revision 1 again, with revision 7's values.
    let mut new = revision("web", 7, "deployed");
    new["metadata"]["name"] = json!("sh.helm.release.v1.web.v1");
    new["metadata"]["labels"]["version"] = json!("1");
    h.cluster.apply("/api/v1", "secrets", new);
    h.wait_for("saw it reinstalled", |panel, cx| {
        panel.selected_revision(cx) == Some(1)
    });
    draw(&mut h);
    assert!(shows(&mut h, "helm-release-hidden"));
    h.vcx.simulate_keystrokes("c");
    assert_eq!(clipboard(&mut h), UNTOUCHED);
    reveal(&mut h);
    h.vcx.simulate_keystrokes("c");
    assert!(clipboard(&mut h).contains("replicaCount: 7"));
}

/// A Secret replaced under its revision, with no gap the panel sees.
#[gpui_kit::test]
async fn a_replaced_revision_drops_the_revealed_text(cx: &mut TestAppContext) {
    let mut h = on_tab(cx, "3");
    reveal(&mut h);
    let mut new = revision("web", 7, "deployed");
    new["metadata"]["name"] = json!("sh.helm.release.v1.web.v3");
    new["metadata"]["labels"]["version"] = json!("3");
    h.cluster.apply("/api/v1", "secrets", new);
    h.wait_for("dropped the text", |panel, _| panel.revealed.is_none());
}

/// An upgrade moves the panel to the new revision: the old one's text goes.
#[gpui_kit::test]
async fn an_upgrade_drops_the_revealed_text(cx: &mut TestAppContext) {
    let mut h = on_tab(cx, "3");
    reveal(&mut h);
    put(&h.cluster, 3, "superseded");
    put(&h.cluster, 4, "deployed");
    h.wait_for("followed the upgrade", |panel, cx| {
        panel.selected_revision(cx) == Some(4)
    });
    assert!(h.read(|panel, _| panel.revealed.is_none()), "forgotten");
}

/// A reveal is answered from the old Secret, but before the panel reads that
/// answer the Secret is replaced and the user reveals again. The old answer
/// must never show under the second reveal.
#[gpui_kit::test]
async fn a_late_answer_never_fills_the_next_reveal(cx: &mut TestAppContext) {
    let mut h = on_tab(cx, "3");
    h.wait_for("read revision 3", |panel, _| panel.detail(3).is_some());
    std::thread::sleep(std::time::Duration::from_millis(100));
    h.vcx.run_until_parked();
    let values = |panel: &HelmReleasePanel, cx: &gpui_kit::App| {
        let text = panel.revealed_text(ReleaseTab::Values, cx);
        text.map(str::to_string)
    };
    let seen: Rc<RefCell<Vec<String>>> = Rc::default();
    let (record, panel) = (seen.clone(), h.panel.clone());
    let _watch = h.vcx.update(|_, cx| {
        cx.observe(&panel, move |panel, cx| {
            record.borrow_mut().extend(values(panel.read(cx), cx));
        })
    });

    let before = h.cluster.gets();
    // Nothing below runs the test executor until the second reveal is asked
    // for, so the first answer waits in its channel.
    h.vcx
        .update(|_, cx| panel.update(cx, |panel, cx| panel.toggle_reveal(cx)));
    for _ in 0..400 {
        if h.cluster.gets() > before {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(h.cluster.gets() > before, "the first reveal was answered");
    std::thread::sleep(std::time::Duration::from_millis(200));

    // Revision 3's Secret, now holding revision 7's values.
    let mut new = revision("web", 7, "deployed");
    new["metadata"]["name"] = json!("sh.helm.release.v1.web.v3");
    new["metadata"]["labels"]["version"] = json!("3");
    h.cluster.apply("/api/v1", "secrets", new.clone());
    new["metadata"]["resourceVersion"] = json!("4"); // three puts, then this
    let meta: PartialObjectMeta<k8s_openapi::api::core::v1::Secret> =
        serde_json::from_value(json!({ "metadata": new["metadata"] })).unwrap();
    let table = h.read(|panel, _| panel.table.clone()).unwrap();
    h.vcx.update(|_, cx| {
        table.update(cx, |table, cx| {
            table.apply(kube_runtime::watcher::Event::Apply(meta));
            cx.notify();
        })
    });
    assert!(h.read(|panel, _| panel.revealed.is_none()), "dropped");
    h.vcx
        .update(|_, cx| panel.update(cx, |panel, cx| panel.toggle_reveal(cx)));
    assert!(h.read(|panel, _| panel.revealed.is_some()), "asked again");

    h.wait_for("revealed the new text", |panel, cx| {
        values(panel, cx).is_some_and(|text| text.contains("replicaCount: 7"))
    });
    let seen = seen.borrow();
    assert!(!seen.is_empty(), "the observer ran");
    assert!(
        seen.iter().all(|text| !text.contains("replicaCount: 3")),
        "the old install's values showed: {seen:?}"
    );
}
