//! The control bar's stream controls: jump to top, jump to bottom, and the
//! Follow toggle with its key - shared by a pod's bar and a label panel's.
//! Split from `render` so that file stays the line list's.

use super::*;
use commands::FOLLOW_KEY;
use gpui_kit::prelude::FluentBuilder as _;

/// Jump to top, jump to bottom, and the Follow toggle with its key - for a
/// pod's stream and a label panel's alike.
pub(super) fn stream_controls(
    line_count: usize,
    following: bool,
    window: &Window,
    cx: &Context<LogsPanel>,
) -> impl IntoElement + use<> {
    let follow_key = gpui_kit::component::kbd::Kbd::binding_for_action(
        &ToggleFollow,
        Some(PANEL_KEY_CONTEXT),
        window,
    )
    .unwrap_or_else(|| {
        gpui_kit::component::kbd::Kbd::new(
            crate::util::keystroke::parse(FOLLOW_KEY).expect("valid keybinding"),
        )
    });
    let this_top = cx.weak_entity();
    let this_bottom = cx.weak_entity();
    let this_follow = cx.weak_entity();
    div()
        .flex()
        .items_center()
        .gap(crate::ui::space::spacing(cx).control_gap)
        .child(
            Button::new("logs-jump-top")
                .icon(gpui_kit::assets::IconName::ArrowUp)
                .xsmall()
                .ghost()
                .tab_stop(false)
                .tooltip("Jump to top")
                .on_click(move |_event, _window, cx| {
                    let _ = this_top.update(cx, |this: &mut LogsPanel, cx| {
                        this.view.update(cx, |view, _| view.scroll_up());
                        this.scroll_handle
                            .scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
                        cx.notify();
                    });
                }),
        )
        .child(
            Button::new("logs-jump-bottom")
                .icon(gpui_kit::assets::IconName::ArrowDown)
                .xsmall()
                .ghost()
                .tab_stop(false)
                .tooltip("Jump to bottom")
                .on_click(move |_event, _window, cx| {
                    let _ = this_bottom.update(cx, |this: &mut LogsPanel, cx| {
                        this.view.update(cx, |view, _| view.scroll_to_bottom());
                        this.scroll_to_newest(line_count);
                        cx.notify();
                    });
                }),
        )
        .child(follow_key)
        .child(
            // On is the accent fill, like the current choice in Settings;
            // off is plain. `toggled` keeps the pressed state for assistive
            // technology.
            Button::new("logs-follow")
                .label("Follow")
                .xsmall()
                .when(following, |button| button.primary())
                .when(!following, |button| button.ghost())
                .tab_stop(false)
                .toggled(following)
                .tooltip(follow_tooltip(following))
                .debug_selector(move || follow_selector(following).into())
                .on_click(move |_event, _window, cx| {
                    let _ = this_follow.update(cx, |this: &mut LogsPanel, cx| {
                        this.toggle_follow(cx);
                    });
                }),
        )
}

/// The Follow button while following, for tests.
pub(super) const FOLLOW_ON: &str = "logs-follow-on";
/// The Follow button while paused, for tests.
pub(super) const FOLLOW_OFF: &str = "logs-follow-off";

fn follow_selector(following: bool) -> &'static str {
    if following { FOLLOW_ON } else { FOLLOW_OFF }
}

/// The Follow button's tooltip names the state it is in and what a click does.
pub(super) fn follow_tooltip(following: bool) -> &'static str {
    if following {
        "Following new lines - click to stop"
    } else {
        "Follow new lines as they arrive"
    }
}
