//! How a list panel offers the column chooser: the action on its root, the
//! button in its search row and the key in its hint row.

use super::ColumnHost;
use super::chooser;
use super::commands::{ChooseColumns, PANEL_KEY_CONTEXT};
use crate::ui::icon_tooltip::with_tooltip_text;
use crate::ui::key_hint_row::KeyHint;
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement as _, KeyContext, Styled as _, Window,
};

/// The chooser button's element id.
pub(crate) const BUTTON_ID: &str = "choose-columns";
/// What its tooltip says, before its key.
pub(crate) const BUTTON_LABEL: &str = "Choose columns";

/// `panel`, a list panel's root, opening the chooser on [`ChooseColumns`].
pub(crate) fn on_choose_columns<P: ColumnHost, E: InteractiveElement>(
    panel: E,
    cx: &mut Context<P>,
) -> E {
    panel.on_action(cx.listener(|_, _: &ChooseColumns, window, cx| {
        let host = cx.entity();
        // The chooser reads the panel, which this update still holds.
        window.defer(cx, move |window, cx| chooser::open(host, window, cx));
    }))
}

/// The search row's button that opens the chooser.
pub(crate) fn choose_button<P: ColumnHost>(window: &Window, cx: &Context<P>) -> AnyElement {
    let host = cx.entity();
    with_tooltip_text(
        "choose-columns-tooltip",
        button_tooltip(window),
        Button::new(BUTTON_ID)
            .icon(IconName::Columns3Cog)
            .ghost()
            .small()
            .on_click(move |_, window, cx| chooser::open(host.clone(), window, cx)),
    )
    .flex_none()
    .into_any_element()
}

/// The button's tooltip: what it does, and its key from the live keymap if it
/// has one.
fn button_tooltip(window: &Window) -> String {
    let key = KeyContext::parse(PANEL_KEY_CONTEXT)
        .ok()
        .and_then(|context| {
            window.highest_precedence_binding_for_action_in_context(&ChooseColumns, context)
        })
        .map(|binding| {
            let keys = binding.keystrokes().iter();
            keys.map(|key| Kbd::format(key.inner()))
                .collect::<Vec<_>>()
                .join(" ")
        });
    match key {
        Some(key) => format!("{BUTTON_LABEL} ({key})"),
        None => BUTTON_LABEL.to_string(),
    }
}

/// The hint row's entry for the chooser.
pub(crate) fn choose_hint(window: &Window) -> KeyHint {
    KeyHint::for_action(&ChooseColumns, Some(PANEL_KEY_CONTEXT), "Columns", window)
}
