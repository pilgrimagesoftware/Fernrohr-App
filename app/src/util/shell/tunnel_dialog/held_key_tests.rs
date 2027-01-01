//! A key held since before Set Tunnel opened changes no binding.

use super::open_tunnel_dialog_at;
use crate::config::tunnels::TunnelConfig;
use crate::tunnel::store::TunnelStore;
use crate::ui::held_keys::test_support::{held_keys_press_nothing, host_window};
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
