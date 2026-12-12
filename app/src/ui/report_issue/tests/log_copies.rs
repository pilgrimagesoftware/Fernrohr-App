//! The scrubbed log copy lives only as long as something needs it: unticking
//! the log, or closing the window without reporting, deletes it, and so does
//! a report `gh` filed with the text itself; a report that went to the
//! browser keeps it, since the page asks the reporter to attach it.

use std::path::PathBuf;

use gpui_kit::TestAppContext;

use super::super::GhPathOverride;
use super::super::LogPathOverride;
use super::super::gh::REPO;
use super::super::gh::tests::fake_gh;
use super::super::window::Route;
use super::{Opened, fill, is_open, open, setup, wait_until};

/// Opens the window over a scratch log, with `gh` answering `issue create`
/// with `create`, and ticks the log option; returns the copy it saved.
fn ticked(cx: &mut TestAppContext, create: &str) -> (Opened, PathBuf) {
    setup(cx);
    let create = create.to_string();
    let (dir, path) =
        fake_gh(move |_| format!("case \"$1\" in auth) exit 0;; esac\ncat > /dev/null\n{create}"));
    cx.update(|cx| cx.set_global(GhPathOverride(path)));
    let log = dir.join("fernrohr.log");
    std::fs::write(&log, "INFO starting\n").unwrap();
    cx.update(|cx| cx.set_global(LogPathOverride(log)));
    let opened = open(cx, None);
    let view = opened.view.clone();
    wait_until(cx, |cx| cx.update(|cx| view.read(cx).route) == Route::Gh);
    cx.update(|cx| view.update(cx, |view, cx| view.set_attach_log(true, cx)));
    wait_until(cx, |cx| {
        cx.update(|cx| view.read(cx).scrubbed_copy.is_some())
    });
    let copy = cx
        .update(|cx| view.read(cx).scrubbed_copy.clone())
        .expect("a copy");
    assert!(copy.exists());
    (opened, copy)
}

fn filed() -> String {
    format!("echo 'https://github.com/{REPO}/issues/170'")
}

#[gpui_kit::test]
async fn unticking_the_log_deletes_its_copy(cx: &mut TestAppContext) {
    let (opened, copy) = ticked(cx, &filed());
    let view = opened.view.clone();
    cx.update(|cx| view.update(cx, |view, cx| view.set_attach_log(false, cx)));
    wait_until(cx, |_| !copy.exists());
}

#[gpui_kit::test]
async fn closing_without_reporting_deletes_the_copy(cx: &mut TestAppContext) {
    let (mut opened, copy) = ticked(cx, &filed());
    opened.vcx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!is_open(cx), "Escape closed it");
    drop(opened);
    // Released entities go at the next effect flush.
    cx.update(|_| ());
    wait_until(cx, |_| !copy.exists());
}

#[gpui_kit::test]
async fn a_report_gh_filed_deletes_the_copy(cx: &mut TestAppContext) {
    let (mut opened, copy) = ticked(cx, &filed());
    fill(&mut opened, "Pods panel crashes", "Hit refresh twice.");
    let view = opened.view.clone();
    opened
        .vcx
        .update(|window, cx| view.update(cx, |view, cx| view.send(window, cx)));
    drop(opened);
    wait_until(cx, |cx| !is_open(cx) && !copy.exists());
}

#[gpui_kit::test]
async fn a_report_sent_to_the_browser_keeps_the_copy(cx: &mut TestAppContext) {
    let (mut opened, copy) = ticked(cx, "echo 'HTTP 401' >&2\nexit 1");
    fill(&mut opened, "Pods panel crashes", "Hit refresh twice.");
    let view = opened.view.clone();
    opened
        .vcx
        .update(|window, cx| view.update(cx, |view, cx| view.send(window, cx)));
    drop(opened);
    wait_until(cx, |cx| !is_open(cx));
    cx.run_until_parked();
    let url = cx.opened_url().expect("the browser opened");
    assert!(url.contains("Please%20attach"), "{url}");
    assert!(copy.exists(), "the page asks the reporter to attach it");
}
