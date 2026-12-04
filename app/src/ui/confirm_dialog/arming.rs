//! Arming (security pass 2, S1): a dialog someone else opens - an agent's
//! approval - can appear, and take focus, while the user is typing elsewhere,
//! and an Enter or Space already on its way would answer it. Such a dialog
//! ignores its confirm keys for [`APPROVAL_ARMING_DELAY`] after it opens:
//! Enter, Space and the confirm shortcuts do nothing until then, while a
//! click, Escape and Cancel work at once. Recoverable dialogs still confirm on
//! Enter once armed, so the keyboard-first tiers hold.

use super::{Alternate, Confirmation, Detail, Handler, show};
use crate::consts::APPROVAL_ARMING_DELAY;
use gpui_kit::{App, Window};
use std::time::Instant;

/// When a dialog's confirm keys start working: `None` at once.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Arming(Option<Instant>);

impl Arming {
    /// Armed from the start: a dialog the user opened.
    pub(super) const NOW: Self = Self(None);

    /// Armed [`APPROVAL_ARMING_DELAY`] from now, by the app's clock - the
    /// test clock in tests.
    fn after_delay(cx: &App) -> Self {
        Self(Some(cx.background_executor().now() + APPROVAL_ARMING_DELAY))
    }

    /// Whether the confirm keys work yet.
    pub(super) fn ready(self, cx: &App) -> bool {
        self.0
            .is_none_or(|armed_at| cx.background_executor().now() >= armed_at)
    }
}

/// What an armed dialog runs: its confirm, an optional alternate confirm,
/// and its cancel.
pub(crate) struct Answers {
    pub(crate) on_confirm: Handler,
    pub(crate) alternate: Option<Alternate>,
    pub(crate) on_cancel: Handler,
}

/// [`super::open_with`] for a dialog the user didn't open: its confirm keys
/// wait to arm. An alternate adds a second confirm button on
/// [`super::ConfirmAlternate`]'s key - only for a recoverable question, whose
/// Enter presses the default.
pub(crate) fn open_armed(
    confirmation: Confirmation,
    details: Vec<Detail>,
    answers: Answers,
    window: &mut Window,
    cx: &mut App,
) {
    debug_assert!(
        answers.alternate.is_none() || confirmation.severity == super::Severity::Recoverable,
        "an alternate confirm is only for a recoverable question"
    );
    let arming = Arming::after_delay(cx);
    show(
        confirmation,
        details,
        answers.on_confirm,
        answers.alternate,
        answers.on_cancel,
        arming,
        window,
        cx,
    );
}
