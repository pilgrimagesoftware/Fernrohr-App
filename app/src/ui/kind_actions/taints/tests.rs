use super::{choose, taint_button_id};
use crate::k8s::resource::kind_actions::Taint;
use crate::ui::held_keys::test_support::{held_keys_press_nothing, host_window};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
async fn the_taint_chooser_ignores_a_held_key(cx: &mut TestAppContext) {
    let mut vcx = host_window(cx);
    let taints = ["first", "second"].map(|key| Taint {
        key: key.into(),
        value: None,
        effect: "NoSchedule".into(),
        raw: serde_json::Value::Null,
    });
    held_keys_press_nothing(&mut vcx, &taint_button_id(0), move |window, cx| {
        choose(taints.to_vec(), |_, _, _| {}, window, cx);
    });
}
