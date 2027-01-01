//! The app's one confirmation dialog: a question whose names are set apart
//! ([`ConfirmText`]), Cancel, and a destructive confirm button - each button
//! showing its key from the live keymap, `⏎` and `esc`, in the hint rows'
//! `Kbd` style (`keyboard-first.md`). Delete, Close Window and Close Group all
//! ask through it, so every confirmation reads, looks and keys alike.
//!
//! Two tiers, by [`Severity`] (Fernrohr#168, `keyboard-first.md`):
//! - *Recoverable*: Enter confirms wherever focus is in the dialog - the
//!   dialog's own `Confirm` runs the confirm button's handler, so the `⏎` it
//!   shows is true.
//! - *Irreversible*: the dialog opens with focus on Cancel and Enter cancels.
//!   The danger-styled confirm button runs only when clicked, reached with Tab
//!   and pressed, or on its deliberate shortcut - [`ConfirmIrreversible`],
//!   `cmd-backspace` (`ctrl-backspace` off macOS) by default - which it shows.
//!
//! Escape cancels in both; Tab reaches both buttons, and Enter or Space presses
//! the focused one. Owns the dialog; what confirming does is the caller's.
//!
//! [`open_with`] adds what a caller asking on someone else's behalf needs
//! (`agent-mcp`'s action approval): labelled detail rows under the question,
//! and a callback for every way the dialog is turned down.
//! [`open_armed`] is for a dialog the user didn't open - an agent's approval:
//! its confirm keys and clicks wait to arm ([`arming`]). It and [`open_with_alternate`]
//! can add a second, broader way to confirm, between Cancel and the default confirm button, on its own
//! key ([`ConfirmAlternate`], `cmd-enter` by default): an agent's connection
//! allowed until its client exits rather than for one session (App#490). Enter
//! still presses the default.

use crate::ui::confirm_text::ConfirmText;
use crate::ui::held_keys::OpenGuardedDialog as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::dialog::{Cancel, Confirm, DialogFooter, DialogId};
use gpui_kit::component::h_flex;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

mod arming;
mod enter;
mod fresh_key;
mod keys;

use arming::Arming;
pub(crate) use arming::{Answers, open_armed};
pub(crate) use enter::enter_runs_confirm;
pub(crate) use keys::alternate_key_text;

actions!(confirm_dialog, [ConfirmIrreversible, ConfirmAlternate]);

/// The registered command for [`ConfirmIrreversible`], and its default key.
const CONFIRM_IRREVERSIBLE_ID: &str = "dialog.confirm_irreversible";
const CONFIRM_IRREVERSIBLE_KEY: &str = "secondary-backspace";
/// The registered command for [`ConfirmAlternate`], and its default key.
const CONFIRM_ALTERNATE_ID: &str = "dialog.confirm_alternate";
const CONFIRM_ALTERNATE_KEY: &str = "secondary-enter";

/// The key context gpui-component binds the dialog's Enter and Escape in.
const DIALOG_KEY_CONTEXT: &str = "Dialog";
/// Their default keys, the hint's fallback when the keymap has none.
const CONFIRM_KEY: &str = "enter";
const CANCEL_KEY: &str = "escape";

/// The width of a dialog with an alternate button: three labelled buttons,
/// each with its key, are wider than the dialog's default 448 px, and a button
/// drawn past the dialog's edge can't be pressed: the press lands on the
/// backdrop, which ignores it.
pub(crate) const ALTERNATE_DIALOG_WIDTH: Pixels = px(640.);

/// How hard what a confirmation confirms is to undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Severity {
    /// Gone for good - a deleted cluster object, a discarded unsaved edit:
    /// Enter cancels, and confirming takes a deliberate press.
    Irreversible,
    /// Can be redone - a stopped forward, a disconnect, an ended shell: Enter
    /// confirms.
    Recoverable,
}

/// What a confirmation asks.
pub(crate) struct Confirmation {
    /// "Delete Secret?"
    pub(crate) title: SharedString,
    /// What confirming does or loses, naming the objects it touches.
    pub(crate) body: ConfirmText,
    /// The confirm button's label: "Delete".
    pub(crate) confirm: SharedString,
    /// The buttons' ids are `<id_prefix>-cancel` and `<id_prefix>-confirm`.
    pub(crate) id_prefix: &'static str,
    pub(crate) severity: Severity,
}

/// Registers [`ConfirmIrreversible`], so its key is bound like every other
/// command's and `keymap.toml` can rebind it.
pub fn register_commands(registry: &mut crate::command::CommandRegistry) {
    registry.register(crate::command::Command {
        id: CONFIRM_IRREVERSIBLE_ID,
        title: "Confirm Irreversible Action",
        default_binding: CONFIRM_IRREVERSIBLE_KEY,
        context: Some(DIALOG_KEY_CONTEXT),
        action: Box::new(ConfirmIrreversible),
        menu: None,
    });
    registry.register(crate::command::Command {
        id: CONFIRM_ALTERNATE_ID,
        title: "Confirm with the Dialog's Other Choice",
        default_binding: CONFIRM_ALTERNATE_KEY,
        context: Some(DIALOG_KEY_CONTEXT),
        action: Box::new(ConfirmAlternate),
        menu: None,
    });
}

/// The ids [`open`] gives `id_prefix`'s buttons.
pub(crate) fn cancel_id(id_prefix: &str) -> SharedString {
    format!("{id_prefix}-cancel").into()
}
pub(crate) fn confirm_id(id_prefix: &str) -> SharedString {
    format!("{id_prefix}-confirm").into()
}
/// The id an alternate confirm ([`open_armed`]) gives `id_prefix`'s button.
pub(crate) fn alternate_id(id_prefix: &str) -> SharedString {
    format!("{id_prefix}-alternate").into()
}

/// What a dialog button runs.
pub(crate) type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A dialog's second way to confirm: its button's label, and what it does.
pub(crate) type Alternate = (SharedString, Handler);

/// One labelled row under a confirmation's question: "Replicas", "2 → 3".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Detail {
    pub(crate) label: SharedString,
    pub(crate) value: SharedString,
}

/// Asks `confirmation`, running `on_confirm` only if the user confirms - the
/// confirm button, or the tier's key: Enter when recoverable, the
/// [`ConfirmIrreversible`] shortcut when not. Cancel, or Escape, does nothing.
pub(crate) fn open(
    confirmation: Confirmation,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    open_with(
        confirmation,
        Vec::new(),
        on_confirm,
        |_window, _cx| {},
        window,
        cx,
    );
}

/// [`open`], with `details` listed under the question, and `on_cancel` run
/// when the user turns it down - Cancel, Escape, or Enter on Cancel.
pub(crate) fn open_with(
    confirmation: Confirmation,
    details: Vec<Detail>,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    on_cancel: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let arming = Arming::now(window, cx);
    show(
        confirmation,
        details,
        Rc::new(on_confirm),
        None,
        Rc::new(on_cancel),
        arming,
        window,
        cx,
    );
}

/// [`open`], with a second confirm button labelled `alternate` that runs
/// `on_alternate`: clicked, pressed when focused, or on [`ConfirmAlternate`]'s
/// key; `details` under the question and `on_cancel` as for [`open_with`].
/// Only for a recoverable confirmation, whose Enter presses the default.
/// For a question the user asked for - closing a window an agent shares
/// (security pass 2, S7); an agent's own question uses [`open_armed`].
#[allow(clippy::too_many_arguments)] // Each is one part of the question; a struct would only rename them.
pub(crate) fn open_with_alternate(
    confirmation: Confirmation,
    details: Vec<Detail>,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    alternate: impl Into<SharedString>,
    on_alternate: impl Fn(&mut Window, &mut App) + 'static,
    on_cancel: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    debug_assert_eq!(confirmation.severity, Severity::Recoverable);
    let arming = Arming::now(window, cx);
    show(
        confirmation,
        details,
        Rc::new(on_confirm),
        Some((alternate.into(), Rc::new(on_alternate))),
        Rc::new(on_cancel),
        arming,
        window,
        cx,
    );
}

/// The dialog [`open_with`], [`open_with_alternate`] and [`open_armed`] show.
/// Until `arming` is ready, every route to a confirm does nothing; every
/// cancel works at once. A press outside the dialog does nothing either
/// (App#520): only Escape, Cancel and the close control turn it down.
#[allow(clippy::too_many_arguments)] // Each is one part of the question; a struct would only rename them.
fn show(
    confirmation: Confirmation,
    details: Vec<Detail>,
    on_confirm: Handler,
    alternate: Option<Alternate>,
    on_cancel: Handler,
    arming: Arming,
    window: &mut Window,
    cx: &mut App,
) -> DialogId {
    let Confirmation {
        title,
        body,
        confirm,
        id_prefix,
        severity,
    } = confirmation;
    let irreversible = severity == Severity::Irreversible;
    // The button focus starts on: Cancel when irreversible, so Enter cancels;
    // otherwise the default confirm button, which Enter then presses. Focused
    // as the dialog opens, so gpui-kit's own first-control focus (0.12) leaves
    // it where it is.
    let (cancel_focus, alternate_focus, confirm_focus) =
        (cx.focus_handle(), cx.focus_handle(), cx.focus_handle());
    let start = if irreversible {
        cancel_focus.clone()
    } else {
        confirm_focus.clone()
    };
    let id = window.open_guarded_dialog(cx, move |dialog, window, cx| {
        // The user has the dialog in front of them: the window is active and
        // focus is on one of its buttons. Arming counts from then (S7).
        let attending = window.is_window_active()
            && [&cancel_focus, &alternate_focus, &confirm_focus]
                .iter()
                .any(|focus| focus.contains_focused(window, cx));
        arming.attend(attending, cx);
        // One each: every handler below outlives this frame.
        let (ok_armed, shortcut_armed) = (arming.clone(), arming.clone());
        let (key_down, key_up) = (arming.clone(), arming.clone());
        let (alt_key_armed, alt_enter_armed, alt_click_armed) =
            (arming.clone(), arming.clone(), arming.clone());
        let (enter_armed, click_armed) = (arming.clone(), arming.clone());
        let (on_ok, on_click) = (on_confirm.clone(), on_confirm.clone());
        let (on_enter, on_shortcut) = (on_confirm.clone(), on_confirm.clone());
        let (cancel_on_ok, cancel_on_escape) = (on_cancel.clone(), on_cancel.clone());
        let (cancel_on_enter, cancel_on_click) = (on_cancel.clone(), on_cancel.clone());
        let confirm_key = if irreversible {
            button_key(&ConfirmIrreversible, CONFIRM_IRREVERSIBLE_KEY, window)
        } else {
            button_key(&Confirm { secondary: false }, CONFIRM_KEY, window)
        };
        dialog
            .overlay_closable(false)
            .when(alternate.is_some(), |dialog| {
                dialog.w(ALTERNATE_DIALOG_WIDTH)
            })
            .title(title.clone())
            .child(body.render(cx))
            .when(!details.is_empty(), |dialog| {
                dialog.child(render_details(&details, cx))
            })
            // Escape, and the dialog's own close control.
            .on_cancel(move |_event, window, cx| {
                cancel_on_escape(window, cx);
                true
            })
            // Enter: when recoverable, closes, then acts - the click path's
            // order - and returns false, as the dialog is already closed.
            // Closing after acting would close any dialog the action opened
            // instead of this one. When irreversible, Enter only closes.
            .on_ok(move |_event, window, cx| {
                if !irreversible && !ok_armed.key_ready(cx) {
                    return false;
                }
                window.close_dialog(cx);
                if irreversible {
                    cancel_on_ok(window, cx);
                } else {
                    on_ok(window, cx);
                }
                false
            })
            .footer(
                DialogFooter::new().child(
                    // The buttons' parent, so the shortcut is heard from either.
                    // Wrapping, so with wider text the buttons go onto another
                    // row rather than past the dialog's edge.
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .justify_end()
                        .gap_2()
                        // Every key pressed and let go here: a confirm key
                        // pressed before the dialog armed holds the others
                        // back until it is let go - after the button it
                        // presses on release has decided.
                        .capture_key_down(move |event, window, cx| {
                            key_down.key_pressed(event, window, cx);
                            enter_runs_confirm(event, window, cx);
                        })
                        .capture_key_up(move |event, _, cx| {
                            let (key_up, key) = (key_up.clone(), event.keystroke.key.clone());
                            cx.defer(move |_| key_up.key_released(&key));
                        })
                        .when(irreversible, |buttons| {
                            buttons.on_action(move |action: &ConfirmIrreversible, window, cx| {
                                if !shortcut_armed.shortcut_ready(action, cx) {
                                    return;
                                }
                                window.close_dialog(cx);
                                on_shortcut(window, cx);
                            })
                        })
                        .when_some(alternate.clone(), |buttons, (_, on_alternate)| {
                            buttons.on_action(move |action: &ConfirmAlternate, window, cx| {
                                if !alt_key_armed.shortcut_ready(action, cx) {
                                    return;
                                }
                                window.close_dialog(cx);
                                on_alternate(window, cx);
                            })
                        })
                        // Each button's parent hears the dialog's Enter
                        // (`Confirm`) first while that button has focus, so
                        // Enter presses the focused button - Cancel cancels,
                        // even when recoverable.
                        .child(
                            div()
                                .on_action(move |_: &Confirm, window, cx| {
                                    window.close_dialog(cx);
                                    cancel_on_enter(window, cx);
                                })
                                .child(
                                    Button::new(cancel_id(id_prefix))
                                        .track_focus(&cancel_focus)
                                        .label("Cancel")
                                        .child(button_key(&Cancel, CANCEL_KEY, window))
                                        .on_click(move |_event, window, cx| {
                                            window.close_dialog(cx);
                                            cancel_on_click(window, cx);
                                        }),
                                ),
                        )
                        .when_some(alternate.clone(), |buttons, (label, on_alternate)| {
                            let (on_alt_enter, on_alt_click) =
                                (on_alternate.clone(), on_alternate.clone());
                            buttons.child(
                                div()
                                    .on_action(move |_: &Confirm, window, cx| {
                                        if !alt_enter_armed.key_ready(cx) {
                                            return;
                                        }
                                        window.close_dialog(cx);
                                        on_alt_enter(window, cx);
                                    })
                                    .child(
                                        Button::new(alternate_id(id_prefix))
                                            .track_focus(&alternate_focus)
                                            .label(label)
                                            .child(button_key(
                                                &ConfirmAlternate,
                                                CONFIRM_ALTERNATE_KEY,
                                                window,
                                            ))
                                            .on_click(move |event, window, cx| {
                                                if !alt_click_armed.answers(event, cx) {
                                                    return;
                                                }
                                                window.close_dialog(cx);
                                                on_alt_click(window, cx);
                                            }),
                                    ),
                            )
                        })
                        .child(
                            div()
                                .on_action(move |_: &Confirm, window, cx| {
                                    if !enter_armed.key_ready(cx) {
                                        return;
                                    }
                                    window.close_dialog(cx);
                                    on_enter(window, cx);
                                })
                                .child(
                                    Button::new(confirm_id(id_prefix))
                                        .track_focus(&confirm_focus)
                                        .label(confirm.clone())
                                        .child(confirm_key)
                                        .with_variant(ButtonVariant::Danger)
                                        .on_click(move |event, window, cx| {
                                            if !click_armed.answers(event, cx) {
                                                return;
                                            }
                                            window.close_dialog(cx);
                                            on_click(window, cx);
                                        }),
                                ),
                        ),
                ),
            )
    });
    start.focus(window, cx);
    id
}

/// `details` as label/value rows: labels muted, values as they are, long
/// ones wrapping.
fn render_details(details: &[Detail], cx: &App) -> impl IntoElement {
    use gpui_kit::component::{ActiveTheme as _, v_flex};
    let muted = cx.theme().muted_foreground;
    // Bounded and scrolling: a long value (an agent's ConfigMap write) is
    // shown whole, so all of it can be read, without pushing the buttons off.
    v_flex()
        .id("confirm-details")
        .mt_2()
        .gap_1()
        .max_h(px(240.))
        .overflow_y_scroll()
        .children(details.iter().map(|detail| {
            h_flex()
                .gap_3()
                .items_start()
                .child(
                    div()
                        .w(px(96.))
                        .flex_none()
                        .text_color(muted)
                        .child(detail.label.clone()),
                )
                .child(div().flex_1().min_w_0().child(detail.value.clone()))
        }))
}

/// Moves focus to the first tab stop inside `dialog`. Tab order runs through
/// the whole window, and the dialog draws last, so the stop after it may be
/// one behind it: step on until focus is back inside - as gpui-base's own Tab
/// does in a focus trap - and leave it on `dialog` if no stop inside is found.
pub(crate) fn focus_first_stop_in(dialog: &FocusHandle, window: &mut Window, cx: &mut App) {
    /// More stops than any window here has, so a lap always comes back round.
    const MAX_STEPS: usize = 200;
    for _ in 0..MAX_STEPS {
        window.focus_next(cx);
        if dialog.contains_focused(window, cx) && !dialog.is_focused(window) {
            return;
        }
    }
    window.focus(dialog, cx);
}

/// Enter's and Escape's keys in a dialog, for another dialog's own confirm and
/// cancel buttons to show as these do.
pub(crate) fn confirm_key(window: &Window) -> Kbd {
    button_key(&Confirm { secondary: false }, CONFIRM_KEY, window)
}
pub(crate) fn cancel_key(window: &Window) -> Kbd {
    button_key(&Cancel, CANCEL_KEY, window)
}

/// Draws a frame and delivers the next one, as the platform would after a
/// dialog opens - tests have no frame loop - so an irreversible dialog's focus
/// moves to Cancel. Test-only.
#[cfg(test)]
pub(crate) fn deliver_first_frame(vcx: &mut VisualTestContext) {
    use gpui_kit::test::TestWindowExt as _;
    vcx.run_until_parked();
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.simulate_next_frame(cx);
        window.render_frame(cx);
    });
    vcx.run_until_parked();
}

/// The key that triggers `action` in a dialog, as the keymap binds it -
/// `fallback` if it binds none - drawn as the hint rows draw keys.
fn button_key(action: &dyn Action, fallback: &str, window: &Window) -> Kbd {
    crate::ui::key_hint_row::live_key(action, Some(DIALOG_KEY_CONTEXT), fallback, window)
}

#[cfg(test)]
mod tests;
