//! Why a key did nothing in the release detail panel (#585): Rollback, `v` and
//! `m` in History, Enter in Resources. Nothing was attempted, so this is kept
//! apart from `helm::actions`' state and never takes the place of a rollback or
//! uninstall that failed. That `helm` can't run at all is `helm::actions`' to
//! say, since the release list says it too.

use super::panel::{HelmReleasePanel, ReleaseTab};
use crate::k8s::resource::delete_flow::refusal;
use gpui_kit::*;

/// The banner, and its Dismiss button.
const BANNER: &str = "helm-release-refused";
const DISMISS: &str = "helm-release-refused-dismiss";

/// Why nothing can act on the selected revision while the filter hides it.
const REVISION_HIDDEN: &str =
    "The selected revision is hidden by History's search. Select another or clear the search.";

/// What a key asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Attempt {
    Rollback,
    /// The selected revision's values or manifest, by the tab that shows it.
    View(ReleaseTab),
    OpenResource,
}

/// An [`Attempt`] that did nothing, why, and the tab it was made on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Refused {
    attempt: Attempt,
    why: &'static str,
    tab: ReleaseTab,
}

impl HelmReleasePanel {
    /// Why `attempt` would do nothing now, if it would: what its key and the
    /// palette both say.
    pub(super) fn why_not(&self, attempt: Attempt, cx: &App) -> Option<&'static str> {
        match attempt {
            Attempt::Rollback => self.rollback_target(cx).err(),
            Attempt::View(_) => {
                let hidden =
                    self.selected_revision(cx).is_some() && self.shown_selection(cx).is_none();
                hidden.then_some(REVISION_HIDDEN)
            }
            Attempt::OpenResource => self.resource_to_open(cx).err(),
        }
    }

    /// Why the last key did nothing. Test-only.
    #[cfg(test)]
    pub(in crate::k8s::resource::helm) fn refused_why(&self) -> Option<&'static str> {
        self.refused.map(|refused| refused.why)
    }

    /// Says on the panel why `attempt` did nothing.
    pub(super) fn refuse(&mut self, attempt: Attempt, why: &'static str, cx: &mut Context<Self>) {
        self.refused = Some(Refused {
            attempt,
            why,
            tab: self.tab,
        });
        cx.notify();
    }

    /// Why the last key did nothing, for as long as that still holds: gone
    /// once it would do something, or its tab is left.
    pub(super) fn refused_banner(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Refused { attempt, why, tab } = self.refused?;
        if self.tab != tab || self.why_not(attempt, cx) != Some(why) {
            self.refused = None;
            return None;
        }
        let what = match attempt {
            Attempt::Rollback => format!("roll back {}", self.key.name),
            Attempt::View(tab) => {
                format!("show the revision's {}", tab.title().to_lowercase())
            }
            Attempt::OpenResource => "open an object".to_string(),
        };
        let panel = cx.weak_entity();
        Some(refusal::render_reason(
            &what,
            why,
            BANNER,
            DISMISS,
            move |cx| {
                let _ = panel.update(cx, |this, cx| {
                    this.refused = None;
                    cx.notify();
                });
            },
            cx,
        ))
    }

    /// The selected revision, or why no key may act on it.
    pub(super) fn revision_to_act_on(&self, cx: &App) -> Result<u32, &'static str> {
        self.shown_selection(cx).ok_or(REVISION_HIDDEN)
    }
}
