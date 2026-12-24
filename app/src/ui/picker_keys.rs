//! The cluster picker's keyboard hint row: every picker action is reachable from the
//! keyboard as well as the mouse, and this row says how - the same visible-shortcut
//! convention the Pods panel uses. It owns only the hints, not the actions: Enter is
//! `Command`'s own confirm, and the tunnel and Tunnels-window shortcuts are the
//! app-wide `context.set_tunnel` and `tunnels.manage` commands.

use crate::ui::key_hint_row::literal_key;
use crate::ui::tunnels::TunnelsManage;
use crate::util::shell::SetContextTunnel;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The actions with no button of their own: "↑↓ Select  ⌘⇧B Tunnel". Connect and
/// Manage tunnels show their keys beside their buttons ([`with_key`]), so nothing is
/// listed twice. With no context selected the tunnel hint is dimmed: the command
/// has nothing to apply to, as the disabled Connect button says (#363). `scroll_keys`
/// scroll the status line's message; empty while there is none to read.
pub fn key_hints(
    tunnel_enabled: bool,
    scroll_keys: Vec<Kbd>,
    window: &mut Window,
    cx: &App,
) -> impl IntoElement {
    let arrows = div()
        .flex()
        .gap_0p5()
        .child(literal_key("up"))
        .child(literal_key("down"));
    div()
        .debug_selector(|| KEY_HINTS.into())
        .flex()
        .flex_none()
        .flex_wrap()
        .gap(crate::ui::space::spacing(cx).control_gap)
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(hint(arrows.into_any_element(), "Select"))
        .children(
            Kbd::binding_for_action(&SetContextTunnel, None, window).map(|key| {
                hint(key.into_any_element(), "Tunnel")
                    .id("picker-tunnel-hint")
                    .when(!tunnel_enabled, |hint| hint.opacity(DISABLED_HINT_OPACITY))
            }),
        )
        .when(!scroll_keys.is_empty(), |row| {
            let keys = div().flex().gap_0p5().children(scroll_keys);
            row.child(hint(keys.into_any_element(), "Scroll message"))
        })
}

/// The hint row, for tests.
pub(crate) const KEY_HINTS: &str = "picker-key-hints";

/// `button` with its shortcut shown beside it, when it has one.
pub fn with_key(button: impl IntoElement, key: Option<Kbd>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_1()
        .child(button)
        .children(key)
}

/// Enter, the key that confirms the highlighted context.
pub fn enter_key() -> Kbd {
    literal_key("enter")
}

/// Whatever `tunnels.manage` is bound to now.
pub fn manage_tunnels_key(window: &mut Window) -> Option<Kbd> {
    Kbd::binding_for_action(&TunnelsManage, None, window)
}

/// How faint a hint for an action that has nothing to act on is drawn.
const DISABLED_HINT_OPACITY: f32 = 0.5;

fn hint(key: AnyElement, label: &'static str) -> Div {
    div().flex().items_center().gap_1().child(key).child(label)
}
