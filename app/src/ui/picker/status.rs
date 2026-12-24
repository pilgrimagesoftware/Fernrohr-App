//! The picker's connection status line (#551): a box of bounded height that scrolls a
//! long message, and what a failure offers below it - Copy and Report….
//!
//! The search field keeps focus while a failure shows, so scrolling and copying are
//! commands of their own on the picker's [`KEY_CONTEXT`] rather than keys of the box.
//! The field takes `pageup` and `pagedown` for itself, hence the default keys here.

use super::*;
use crate::command::{Command as RegisteredCommand, CommandRegistry};
use crate::ui::copy::{CopiedFeedback, copy_with_feedback};
use crate::ui::picker_keys::with_key;
use crate::ui::report_issue::ReportError;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::scroll::ScrollableElement as _;

actions!(
    cluster_picker,
    [
        ScrollConnectionErrorUp,
        ScrollConnectionErrorDown,
        CopyConnectionError
    ]
);

/// The key context the picker's card carries.
pub(crate) const KEY_CONTEXT: &str = "ClusterPicker";

const SCROLL_UP_KEY: &str = "alt-up";
const SCROLL_DOWN_KEY: &str = "alt-down";
const COPY_KEY: &str = "secondary-shift-e";

/// Why the commands can't run while no attempt has failed.
const NO_FAILURE: &str = "No connection has failed";

/// The picker's connection status line, for tests.
pub(crate) const PICKER_STATUS: &str = "picker-status";
/// The box the status line scrolls in.
pub(crate) const STATUS_BOX: &str = "picker-status-box";
/// A failure's Copy button.
pub(crate) const COPY_BUTTON: &str = "picker-copy-error";

/// The tallest the message gets before it scrolls, in rems so it follows the text size.
const MESSAGE_MAX_HEIGHT: Rems = rems(7.5);
/// The shortest a squeezed window makes it: under one line's height, so a one-line
/// message gets no extra space.
const MESSAGE_MIN_HEIGHT: Rems = rems(1.25);

/// How much of the box one key press scrolls, so a line or two carries over.
const SCROLL_STEP: f32 = 0.8;

/// Scroll Connection Error Up and Down, and Copy Connection Error. No menu items: they
/// act on the picker's own message.
pub fn register_commands(registry: &mut CommandRegistry) {
    for (id, title, default_binding, action) in [
        (
            "picker.scroll_error_up",
            "Scroll Connection Error Up",
            SCROLL_UP_KEY,
            Box::new(ScrollConnectionErrorUp) as Box<dyn Action>,
        ),
        (
            "picker.scroll_error_down",
            "Scroll Connection Error Down",
            SCROLL_DOWN_KEY,
            Box::new(ScrollConnectionErrorDown),
        ),
        (
            "picker.copy_error",
            "Copy Connection Error",
            COPY_KEY,
            Box::new(CopyConnectionError),
        ),
    ] {
        registry.register(RegisteredCommand {
            id,
            title,
            default_binding,
            context: Some(KEY_CONTEXT),
            action,
            menu: None,
        });
    }
}

impl ClusterPicker {
    /// The failure the status line shows, as it words it.
    pub(super) fn failure_text(&self, cx: &App) -> Option<String> {
        let attempt = self.attempt.as_ref()?;
        match &attempt.connection.read(cx).state {
            ConnectionState::Failed(reason) => Some(format!(
                "Could not connect to {}: {reason}",
                attempt.context_name
            )),
            _ => None,
        }
    }

    /// Lists this picker's commands in the palette with the reason while no attempt has
    /// failed.
    pub(super) fn register_unavailable_reasons(&self, cx: &mut Context<Self>) {
        let picker = cx.weak_entity();
        crate::command::unavailable::register(
            &self.focus_handle,
            move |action, cx| {
                let action = action.as_any();
                let ours = action.is::<ScrollConnectionErrorUp>()
                    || action.is::<ScrollConnectionErrorDown>()
                    || action.is::<CopyConnectionError>();
                let failed = picker.upgrade()?.read(cx).failure_text(cx).is_some();
                (ours && !failed).then(|| NO_FAILURE.into())
            },
            cx,
        );
    }

    pub(super) fn scroll_error_up(
        &mut self,
        _: &ScrollConnectionErrorUp,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.scroll_status(-SCROLL_STEP, cx);
    }

    pub(super) fn scroll_error_down(
        &mut self,
        _: &ScrollConnectionErrorDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.scroll_status(SCROLL_STEP, cx);
    }

    /// Scrolls the message by `boxes` of its height, down when positive, stopping at
    /// either end.
    fn scroll_status(&mut self, boxes: f32, cx: &mut Context<Self>) {
        let scroll = &self.status_scroll;
        let mut offset = scroll.offset();
        // Offsets run from zero at the top to minus the maximum at the end.
        offset.y =
            (offset.y - scroll.bounds().size.height * boxes).clamp(-scroll.max_offset().y, px(0.));
        scroll.set_offset(offset);
        cx.notify();
    }
}

/// `text` in the status line's scrolling box. Selectable, so part of it can be copied.
pub(super) fn message(text: String, scroll: &ScrollHandle) -> impl IntoElement {
    div()
        .id(STATUS_BOX)
        .debug_selector(|| STATUS_BOX.into())
        .w_full()
        .min_h(MESSAGE_MIN_HEIGHT)
        .max_h(MESSAGE_MAX_HEIGHT)
        .overflow_y_scroll()
        .track_scroll(scroll)
        .vertical_scrollbar(scroll)
        .child(
            div()
                .debug_selector(|| PICKER_STATUS.into())
                // Clear of the scrollbar.
                .pr_3()
                .child(gpui_kit::base::SelectableText::new(PICKER_STATUS, text)),
        )
}

/// Copy, with its key, and Report… below a failure.
pub(super) fn failure_controls(
    text: String,
    report: ReportError,
    feedback: Entity<CopiedFeedback>,
    window: &mut Window,
    cx: &App,
) -> impl IntoElement {
    let copied = feedback.read(cx).shown();
    let copy = Button::new(COPY_BUTTON)
        .icon(if copied {
            IconName::Check
        } else {
            IconName::Copy
        })
        .label(crate::ui::copy::tooltip_text(copied))
        .link()
        .small()
        .on_click(move |_event, _window, cx| copy_with_feedback(&text, &feedback, cx));
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .when(copied, |this| {
            this.debug_selector(|| crate::ui::copy::copied_selector(&COPY_BUTTON.into()))
        })
        .child(with_key(
            copy,
            Kbd::binding_for_action(&CopyConnectionError, Some(KEY_CONTEXT), window),
        ))
        .child(crate::ui::panel_title::report_button(report))
}

/// The keys that scroll the message, for the hint row.
pub(super) fn scroll_keys(window: &mut Window) -> Vec<Kbd> {
    [
        Kbd::binding_for_action(&ScrollConnectionErrorUp, Some(KEY_CONTEXT), window),
        Kbd::binding_for_action(&ScrollConnectionErrorDown, Some(KEY_CONTEXT), window),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(test)]
mod tests;
