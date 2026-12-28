//! `Render for ClusterPicker`: assembles the backdrop, logo, and card
//! ([`super::layout`]) around the context list built from [`super::rows::context_row`]
//! and the controls in [`super::rows`], wiring `Command`'s `on_select`/`on_confirm`
//! into the selection logic in [`super::interaction`].

use super::status::Notice;
use super::*;

impl Render for ClusterPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.refocus) {
            window.focus(&self.initial_focus_handle(cx), cx);
        }
        let theme = cx.theme().clone();
        let notice = self.notice(cx);
        self.follow_notice(notice.as_ref());
        // The logo sits outside the card so it reads as app branding rather than
        // as part of the command-palette chrome the card deliberately mimics.
        // Built before the closure: drawing the logo needs the window and
        // `cx` mutably, which the card-building below then borrows again.
        // In a short window it makes way for a notice and its buttons.
        let logo = (notice.is_none()
            || window.viewport_size().height
                >= LOGO_WITH_NOTICE_MIN_HEIGHT.to_pixels(window.rem_size()))
        .then(|| logo::logo(window, cx));
        let gap = crate::ui::space::spacing(cx).section_gap * 1.5;
        let background = theme.background;
        let backdrop = move |content: AnyElement| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(background)
                .child(
                    // Full width, so the card can grow with the window (`layout::card`).
                    div()
                        .w_full()
                        .max_h_full()
                        .px(px(PICKER_SIDE_MARGIN))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(gap)
                        .children(logo.map(|logo| div().flex_none().child(logo)))
                        .child(content),
                )
        };

        let contexts = match &self.contexts {
            Ok(contexts) if !contexts.is_empty() => contexts.clone(),
            Ok(_) => {
                return backdrop(
                    card(cx)
                        .child(header(cx))
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child("No kubeconfig contexts are available."),
                        )
                        .track_focus(&self.focus_handle)
                        .into_any_element(),
                )
                .into_any_element();
            }
            Err(error) => {
                return backdrop(
                    card(cx)
                        .child(header(cx))
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.danger)
                                .child(format!("Could not read kubeconfig: {error}")),
                        )
                        .track_focus(&self.focus_handle)
                        .into_any_element(),
                )
                .into_any_element();
            }
        };

        let this = cx.weak_entity();
        let tunnel_choices = self.tunnel_choices.clone();
        let tunnel_bindings = self.tunnel_bindings.clone();
        let selected = self.selected_context.clone();
        let items: Vec<CommandItem> = contexts
            .iter()
            .enumerate()
            .map(|(row_index, name)| {
                let bound_id = tunnel_bindings.get(name).cloned();
                CommandItem::new().label(name.clone()).child(context_row(
                    name.clone(),
                    row_index,
                    selected.as_deref() == Some(name.as_str()),
                    bound_id,
                    tunnel_choices.clone(),
                    this.clone(),
                ))
            })
            .collect();
        let mut command = Command::new(&self.command_state)
            .min_h(LIST_MIN_HEIGHT)
            .items(items)
            .placeholder("Search contexts...")
            // Keyboard navigation (arrows, or typing to filter) moves the selection;
            // hover moves only `Command`'s own highlight. Both a click and the
            // keyboard select, so Connect and `context.set_tunnel` follow either.
            .on_select({
                let this = this.clone();
                move |index_path, window, cx| {
                    if !window.last_input_was_keyboard() {
                        return;
                    }
                    let _ = this.update(cx, |this, cx| this.follow_keyboard(index_path.row, cx));
                }
            })
            .on_confirm({
                let this = this.clone();
                move |index_path, _window, cx| {
                    let _ = this.update(cx, |this, cx| this.confirm_row(index_path.row, cx));
                }
            });

        command.style().flex_shrink = Some(LIST_SHRINK);

        // Shared by the Copy button and its command, so either shows "Copied".
        let copied = crate::ui::copy::CopiedFeedback::of(&status::COPY_BUTTON.into(), window, cx);
        let status = self.attempt.as_ref().map(|attempt| {
            let context_name = &attempt.context_name;
            let (text, color, controls) = match &notice {
                Some(Notice::Failed { text, reason }) => {
                    // The report leaves the context's name out: it goes to a public
                    // issue.
                    let report = crate::ui::report_issue::ReportError::of(
                        "Couldn't connect to the cluster",
                        Some(reason),
                    );
                    let controls =
                        status::failure_controls(text.clone(), report, copied.clone(), window, cx);
                    (
                        text.clone(),
                        theme.danger,
                        Some(controls.into_any_element()),
                    )
                }
                Some(Notice::Confirm { text, tunnel_id }) => (
                    text.clone(),
                    theme.warning,
                    Some(manual_answers(tunnel_id, window)),
                ),
                None => {
                    let (text, color) = match &attempt.connection.read(cx).state {
                        ConnectionState::WaitingForTunnel => (
                            format!("Waiting for tunnel to {context_name}..."),
                            theme.muted_foreground,
                        ),
                        ConnectionState::Connected(_) => {
                            (format!("Connected to {context_name}"), theme.success)
                        }
                        // A failure is always a notice.
                        ConnectionState::Connecting | ConnectionState::Failed(_) => (
                            format!("Connecting to {context_name}..."),
                            theme.muted_foreground,
                        ),
                    };
                    (text, color, None)
                }
            };
            // The message scrolls in its own box (#551), so a long one never pushes
            // its buttons, Connect or the hints out of the window.
            div()
                .flex()
                .flex_col()
                .min_h_0()
                .items_start()
                .gap_1()
                .text_sm()
                .text_color(color)
                .child(status::message(text, &self.status_scroll))
                .children(controls)
        });

        let connect_disabled = self.selected_context.is_none() || self.is_connect_in_flight(cx);

        let scroll_keys = if notice.is_some() {
            status::scroll_keys(window)
        } else {
            Vec::new()
        };

        backdrop(
            card(cx)
                .key_context(status::KEY_CONTEXT)
                .on_action(cx.listener(Self::scroll_message_up))
                .on_action(cx.listener(Self::scroll_message_down))
                .map(|card| match notice {
                    Some(Notice::Failed { text, .. }) => {
                        card.on_action(move |_: &status::CopyConnectionError, _window, cx| {
                            crate::ui::copy::copy_with_feedback(&text, &copied, cx);
                        })
                    }
                    Some(Notice::Confirm { .. }) | None => card,
                })
                .child(header(cx))
                .child(command)
                .children(status)
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_between()
                        .child(crate::ui::picker_keys::with_key(
                            connect_button(connect_disabled, this.clone()),
                            Some(crate::ui::picker_keys::enter_key()),
                        ))
                        .child(crate::ui::picker_keys::with_key(
                            manage_tunnels_control(),
                            crate::ui::picker_keys::manage_tunnels_key(window),
                        )),
                )
                .child(crate::ui::picker_keys::key_hints(
                    self.selected_context.is_some(),
                    scroll_keys,
                    window,
                    cx,
                ))
                .track_focus(&self.focus_handle)
                .into_any_element(),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod manual_tests;
#[cfg(test)]
mod tests;

/// The status line's Proceed and Cancel buttons.
pub(crate) const PICKER_PROCEED_ID: &str = "picker-manual-proceed";
pub(crate) const PICKER_CANCEL_ID: &str = "picker-manual-cancel";

/// Proceed and Cancel for `tunnel_id`, each showing its command's key; each answers
/// that tunnel, for every context waiting on it.
fn manual_answers(tunnel_id: &str, window: &mut Window) -> AnyElement {
    use crate::tunnel::manual::{Decision, ManualConfirmations};
    use crate::ui::manual_tunnel::{CancelManualTunnel, ProceedManualTunnel};
    use gpui_kit::component::Sizable as _;
    use gpui_kit::component::button::{Button, ButtonVariants as _};
    use gpui_kit::component::kbd::Kbd;
    let button = |id: &'static str, label: &'static str, decision: Decision| {
        let tunnel_id = tunnel_id.to_string();
        let button = Button::new(id).label(label).small();
        let button = match decision {
            Decision::Proceed => button.primary(),
            Decision::Cancel => button.outline(),
        };
        button.on_click(move |_event, _window, cx| {
            ManualConfirmations::resolve(cx, &tunnel_id, decision);
        })
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .child(crate::ui::picker_keys::with_key(
            button(PICKER_PROCEED_ID, "Proceed", Decision::Proceed),
            Kbd::binding_for_action(&ProceedManualTunnel, None, window),
        ))
        .child(crate::ui::picker_keys::with_key(
            button(PICKER_CANCEL_ID, "Cancel", Decision::Cancel),
            Kbd::binding_for_action(&CancelManualTunnel, None, window),
        ))
        .into_any_element()
}
