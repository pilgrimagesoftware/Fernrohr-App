//! Drawing the Values and Manifest tabs (helm-releases D6): which revision
//! they show, hidden until revealed with the reveal key shown, and once
//! revealed the text as plain monospace lines with Hide and Copy controls.
//! Copy itself - its key, button and feedback - is the Overview tab's too.

use super::commands::{
    COPY_KEY, CopyManifest, CopyOverview, CopyValues, MANIFEST_REVEALED_KEY_CONTEXT,
    OVERVIEW_SHOWN_KEY_CONTEXT, PANEL_KEY_CONTEXT, ToggleReveal, VALUES_REVEALED_KEY_CONTEXT,
};
use super::panel::{HelmReleasePanel, ReleaseTab};
use super::reveal::{RevealState, Revealed};
use crate::ui::copy::{CopiedFeedback, copied_selector, copy_with_feedback};
use crate::ui::key_hint_row::KeyHint;
use crate::ui::style::{self, Tone};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The Copy control's id in `tab`: one per tab, so one tab's "Copied" never
/// shows on the other's control.
pub(super) fn copy_id(tab: ReleaseTab) -> ElementId {
    ElementId::Name(format!("helm-release-copy-{}", tab.id()).into())
}

/// `tab`'s Copy action and the key context it applies in, if the tab has one.
fn copy_action(tab: ReleaseTab) -> Option<(&'static dyn Action, &'static str)> {
    match tab {
        ReleaseTab::Values => Some((&CopyValues, VALUES_REVEALED_KEY_CONTEXT)),
        ReleaseTab::Manifest => Some((&CopyManifest, MANIFEST_REVEALED_KEY_CONTEXT)),
        ReleaseTab::Overview => Some((&CopyOverview, OVERVIEW_SHOWN_KEY_CONTEXT)),
        ReleaseTab::History | ReleaseTab::Notes | ReleaseTab::Resources => None,
    }
}

impl HelmReleasePanel {
    /// What Copy puts on the clipboard from `tab`: the Overview's fields, or
    /// the Values or Manifest text while it is revealed.
    fn copyable_text(&self, tab: ReleaseTab, cx: &App) -> Option<String> {
        match tab {
            ReleaseTab::Overview => self.overview_text(cx),
            _ => self.revealed_text(tab, cx).map(str::to_string),
        }
    }

    /// Copies `tab`'s text and shows `feedback` - only ever offered while
    /// there is some.
    fn copy_tab(&self, tab: ReleaseTab, feedback: &Entity<CopiedFeedback>, cx: &mut App) {
        if let Some(text) = self.copyable_text(tab, cx) {
            copy_with_feedback(&text, feedback, cx);
        }
    }

    /// The current tab's Copy action and its key context, while it has text
    /// to copy.
    fn offered_copy(&self, cx: &App) -> Option<(&'static dyn Action, &'static str)> {
        let offered = match self.tab {
            ReleaseTab::Overview => self.overview_shown(cx),
            tab => self.revealed_text(tab, cx).is_some(),
        };
        offered.then(|| copy_action(self.tab)).flatten()
    }

    /// The panel's key context, plus the current tab's Copy context while it
    /// has text to copy, or the sortable lists' while a table shows. Every
    /// pairing is in `KEY_CONTEXT_GROUPS`.
    pub(super) fn key_context(&self, cx: &App) -> KeyContext {
        let mut context = KeyContext::default();
        context.add(PANEL_KEY_CONTEXT);
        if let Some((_, revealed)) = self.offered_copy(cx) {
            context.add(revealed);
        }
        if matches!(self.tab, ReleaseTab::History | ReleaseTab::Resources) {
            context.add(crate::ui::list_sort::KEY_CONTEXT);
        }
        context
    }

    /// Copy's hint, while there is text to copy.
    pub(super) fn copy_hint(&self, window: &Window, cx: &App) -> Option<KeyHint> {
        let (action, context) = self.offered_copy(cx)?;
        Some(KeyHint::for_action(
            action,
            Some(context),
            COPY_KEY,
            "Copy",
            window,
        ))
    }

    /// Handles the current tab's Copy action on `el`, only while there is
    /// text to copy. The key and the palette land here; the button calls
    /// `copy_tab` with the same feedback.
    pub(super) fn handle_copy(&self, el: Div, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.offered_copy(cx).is_none() {
            return el;
        }
        let tab = self.tab;
        let feedback = CopiedFeedback::of(&copy_id(tab), window, cx);
        match tab {
            ReleaseTab::Overview => {
                el.on_action(cx.listener(move |this, _: &CopyOverview, _, cx| {
                    this.copy_tab(tab, &feedback, cx)
                }))
            }
            ReleaseTab::Values => el.on_action(
                cx.listener(move |this, _: &CopyValues, _, cx| this.copy_tab(tab, &feedback, cx)),
            ),
            ReleaseTab::Manifest => {
                el.on_action(cx.listener(move |this, _: &CopyManifest, _, cx| {
                    this.copy_tab(tab, &feedback, cx)
                }))
            }
            ReleaseTab::History | ReleaseTab::Notes | ReleaseTab::Resources => el,
        }
    }

    /// The Copy button, beside Hide or over the Overview: its key, and for
    /// a moment after any copy a check mark and "Copied".
    pub(super) fn copy_control(
        &self,
        tab: ReleaseTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = copy_id(tab);
        let feedback = CopiedFeedback::of(&id, window, cx);
        let copied = feedback.read(cx).shown();
        let selector = copied_selector(&id);
        let key = copy_action(tab)
            .and_then(|(action, context)| Kbd::binding_for_action(action, Some(context), window));
        let this = cx.weak_entity();
        let button = Button::new(id)
            .label(if copied {
                "Copied".to_string()
            } else {
                format!("Copy {}", tab.title())
            })
            .when(copied, |button| button.icon(IconName::Check))
            .children(key)
            .xsmall()
            .ghost()
            .debug_selector(|| "helm-release-copy".into())
            .on_click(move |_, _window, cx| {
                let _ = this.update(cx, |this, cx| this.copy_tab(tab, &feedback, cx));
            });
        div()
            .when(copied, |el| el.debug_selector(move || selector))
            .child(button)
    }

    pub(super) fn text_tab(
        &self,
        tab: ReleaseTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let what = match tab {
            ReleaseTab::Values => "values",
            _ => "manifest",
        };
        let Some(version) = self.selected_revision(cx) else {
            return div().into_any_element();
        };
        let reveal_key = Kbd::binding_for_action(&ToggleReveal, Some(PANEL_KEY_CONTEXT), window);
        let this = cx.weak_entity();
        let toggle = move |label: &'static str| {
            let this = this.clone();
            Button::new(SharedString::from(format!("helm-release-{label}")))
                .label(label)
                .children(reveal_key.clone())
                .xsmall()
                .debug_selector(move || format!("helm-release-{}", label.to_lowercase()))
                .on_click(move |_, _window, cx| {
                    let _ = this.update(cx, |this, cx| this.toggle_reveal(cx));
                })
        };
        let heading = div()
            .text_color(cx.theme().muted_foreground)
            .debug_selector(|| "helm-release-text-revision".into())
            .child(format!("Revision {version}'s {what}"));
        let body = match &self.revealed {
            Some(Revealed {
                tab: shown,
                version: of,
                state,
                ..
            }) if *shown == tab && *of == version => match state {
                RevealState::Loading => div().child("\u{2026}").into_any_element(),
                RevealState::Failed(reason) => div()
                    .text_color(style::status(Tone::Bad, cx))
                    .child(format!(
                        "Couldn't read revision {version}'s {what}: {reason}"
                    ))
                    .into_any_element(),
                RevealState::Shown(_) => {
                    let copy = self.copy_control(tab, window, cx);
                    let text = self.revealed_text(tab, cx).unwrap_or_default();
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().flex().gap_2().child(toggle("Hide")).child(copy))
                        .child(
                            super::render::selectable_lines("helm-release-text", text, cx)
                                .debug_selector(|| "helm-release-text".into()),
                        )
                        .into_any_element()
                }
            },
            _ => div()
                .flex()
                .items_center()
                .gap_2()
                .debug_selector(|| "helm-release-hidden".into())
                .child(format!(
                    "The {what} are hidden: they can hold passwords and keys."
                ))
                .child(toggle("Reveal"))
                .into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(heading)
            .child(body)
            .into_any_element()
    }
}
