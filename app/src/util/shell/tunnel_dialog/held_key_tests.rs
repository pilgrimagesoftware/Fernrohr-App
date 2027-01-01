//! A key held since before Set Tunnel opened changes no binding, and the
//! chooser opens on the current one.

use super::open_tunnel_dialog_at;
use crate::config::tunnels::TunnelConfig;
use crate::tunnel::store::TunnelStore;
use crate::ui::confirm_dialog::deliver_first_frame;
use crate::ui::held_keys::test_support::{
    drawn, held_keys_press_nothing, host_window, key_down, key_up, tap,
};
use crate::util::shell::test_support::temp_tunnels_path;
use gpui_kit::TestAppContext;

/// A store in a scratch file, with `dev` bound to `zebra`, the first of two tunnels.
fn bound_store() -> (std::path::PathBuf, TunnelStore) {
    let path = temp_tunnels_path();
    let store = TunnelStore::new(path.clone());
    for (id, name) in [("zebra", "Zebra"), ("zulu", "Zulu")] {
        let config = TunnelConfig {
            name: name.into(),
            bastion_user: "ops".into(),
            bastion_host: "bastion.example.com".into(),
            bastion_port: 22,
            ..Default::default()
        };
        store.create(id, config, None).expect("created");
    }
    store.bind("dev", "zebra").expect("bound");
    (path, store)
}

#[gpui_kit::test]
async fn set_tunnel_ignores_a_held_key(cx: &mut TestAppContext) {
    let mut vcx = host_window(cx);
    let (path, _store) = bound_store();
    held_keys_press_nothing(&mut vcx, "set-tunnel-direct", move |window, cx| {
        open_tunnel_dialog_at(path.clone(), "dev".into(), window, cx);
    });
}

/// Nothing held reaches Direct, which would remove the binding, even with the
/// focus moved onto it.
#[gpui_kit::test]
async fn a_held_key_keeps_the_binding(cx: &mut TestAppContext) {
    let mut vcx = host_window(cx);
    let (path, store) = bound_store();
    vcx.update(|window, cx| open_tunnel_dialog_at(path, "dev".into(), window, cx));
    deliver_first_frame(&mut vcx);
    key_down(&mut vcx, "shift-tab", false);
    for key in ["enter", "space"] {
        key_down(&mut vcx, key, true);
        key_up(&mut vcx, key);
    }
    assert!(drawn(&mut vcx, "set-tunnel-direct"), "still asking");
    assert_eq!(store.binding_for("dev").as_deref(), Some("zebra"));

    tap(&mut vcx, "enter");
    assert_eq!(store.binding_for("dev"), None, "a fresh Enter picks Direct");
}

/// Enter keeps what is set: focus opens on the checked tunnel, not on Direct.
#[gpui_kit::test]
async fn set_tunnel_opens_on_the_current_tunnel(cx: &mut TestAppContext) {
    let mut vcx = host_window(cx);
    let (path, store) = bound_store();
    vcx.update(|window, cx| open_tunnel_dialog_at(path, "dev".into(), window, cx));
    deliver_first_frame(&mut vcx);
    tap(&mut vcx, "enter");
    assert!(!drawn(&mut vcx, "set-tunnel-direct"), "answered");
    assert_eq!(store.binding_for("dev").as_deref(), Some("zebra"));
}
