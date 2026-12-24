//! The Resources tab on the panel: its table's rows and selection, opening the
//! selected object, and the messages around or in place of the table. What the
//! objects are is `resources`'.

use super::columns::{LinkScope, ObjectRow, ResourceColumn};
use super::{Listed, Resources};
use crate::k8s::object_ref::ObjectRef;
use crate::k8s::resource::delete_flow::refusal::{self, Refusal};
use crate::k8s::resource::helm::detail::panel::{HelmReleasePanel, ReleaseTab};
use crate::k8s::resource::helm::detail::tab_table::{PanelTable, TabTable};
use crate::k8s::resource::resource_actions::ActionFailure;
use crate::ui::link::FollowReference;
use crate::ui::nav::OpenMode;
use crate::ui::style::{self, Tone};
use crate::ui::viewer::viewer_for;
use gpui_kit::*;
use std::rc::Rc;

/// The note under a list missing objects from documents that couldn't be
/// read.
pub(crate) const UNREADABLE_NOTE: &str = "helm-release-resources-unreadable";

/// Why Enter opens nothing.
const NOT_LISTED: &str = "The release's objects aren't listed.";
const NOTHING_SELECTED: &str = "No object is selected.";
const SELECTION_HIDDEN: &str =
    "The selected object is hidden by the search. Select another or clear the search.";
const NO_VIEWER: &str = "The cluster doesn't serve the selected object's kind.";
/// The banner that says so, and its Dismiss button.
const OPEN_REFUSAL: &str = "helm-release-open-refusal";
const OPEN_REFUSAL_DISMISS: &str = "helm-release-open-dismiss";
/// What Enter does, as the banner names it.
const OPEN: &str = "Open the selected object";

impl PanelTable for ResourceColumn {
    const TAB: ReleaseTab = ReleaseTab::Resources;
    const SEARCH_PLACEHOLDER: &'static str = "Search kind, name, namespace, status...";
    const NOUN: (&'static str, &'static str) = ("object", "objects");

    fn table(panel: &HelmReleasePanel) -> &TabTable<Self> {
        &panel.resources_tab
    }

    fn table_mut(panel: &mut HelmReleasePanel) -> &mut TabTable<Self> {
        &mut panel.resources_tab
    }

    fn rows(panel: &HelmReleasePanel, cx: &App) -> Vec<ObjectRow> {
        let links = Rc::new(LinkScope {
            context_name: panel.scope.context_name.clone(),
            kinds: panel.discovery.read(cx).kinds().map(<[_]>::to_vec),
        });
        panel
            .resource_rows()
            .iter()
            .map(|resource| ObjectRow {
                resource: resource.clone(),
                links: links.clone(),
            })
            .collect()
    }

    /// The chosen object, while the release still has it.
    fn selected(panel: &HelmReleasePanel, _cx: &App) -> Option<ObjectRef> {
        let chosen = panel.selected_resource.as_ref()?;
        panel
            .resource_rows()
            .iter()
            .any(|row| row.target == *chosen)
            .then(|| chosen.clone())
    }

    fn select(panel: &mut HelmReleasePanel, object: ObjectRef, cx: &mut Context<HelmReleasePanel>) {
        panel.selected_resource = Some(object);
        cx.notify();
    }

    fn is_drawn(panel: &HelmReleasePanel) -> bool {
        panel
            .resources
            .listed()
            .is_some_and(|listed| !listed.is_empty())
    }
}

impl HelmReleasePanel {
    /// What Enter opens: the highlighted object, as the rows and the filter
    /// are now. `Err` says why there is none.
    pub(in crate::k8s::resource::helm::detail) fn resource_to_open(
        &self,
        cx: &App,
    ) -> Result<ObjectRef, &'static str> {
        if !ResourceColumn::is_drawn(self) || self.client(cx).is_none() || self.gone(cx) {
            return Err(NOT_LISTED);
        }
        if ResourceColumn::selected(self, cx).is_none() {
            return Err(NOTHING_SELECTED);
        }
        let target = self
            .shown_row::<ResourceColumn>(cx)
            .ok_or(SELECTION_HIDDEN)?;
        match viewer_for(&target, self.discovery.read(cx).kinds()) {
            Some(_) => Ok(target),
            None => Err(NO_VIEWER),
        }
    }

    /// Why Enter opened nothing, for as long as that still holds: gone once
    /// an object it can open is highlighted, or the tab is left.
    pub(in crate::k8s::resource::helm::detail) fn open_refusal_banner(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let why = self.open_refusal?;
        if self.tab != ReleaseTab::Resources || self.resource_to_open(cx) != Err(why) {
            self.open_refusal = None;
            return None;
        }
        let refusal = Refusal {
            action: OPEN.to_string(),
            failure: ActionFailure {
                message: why.to_string(),
                detail: String::new(),
            },
        };
        let panel = cx.weak_entity();
        Some(refusal::render(
            refusal,
            OPEN_REFUSAL,
            OPEN_REFUSAL_DISMISS,
            move |cx| {
                let _ = panel.update(cx, |this, cx| {
                    this.open_refusal = None;
                    cx.notify();
                });
            },
            cx,
        ))
    }

    /// Follows the selected object to its panel - a `resource-links`
    /// reference, so a missing one opens the not-found panel - or says why it
    /// can't.
    pub(in crate::k8s::resource::helm::detail) fn open_resource(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = match self.resource_to_open(cx) {
            Ok(target) => target,
            Err(why) => {
                self.open_refusal = Some(why);
                cx.notify();
                return;
            }
        };
        window.dispatch_action(
            Box::new(FollowReference {
                context_name: self.scope.context_name.clone(),
                target,
                mode: OpenMode::Foreground,
            }),
            cx,
        );
    }

    /// The deployed revision's objects in their table, or why there are none.
    pub(in crate::k8s::resource::helm::detail) fn resources_tab(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Resources::Unreadable { reason, .. } = &self.resources {
            return div()
                .text_color(style::status(Tone::Bad, cx))
                .child(format!("The deployed revision couldn't be read: {reason}"))
                .into_any_element();
        }
        let Some(listed) = self.resources.listed() else {
            return div().child("\u{2026}").into_any_element();
        };
        if listed.is_empty() {
            return div()
                .child("The deployed revision's manifest declares no objects.")
                .into_any_element();
        }
        let note = unreadable_note(listed, cx);
        self.table_tab::<ResourceColumn>(window, cx)
            .children(note)
            .into_any_element()
    }
}

/// The list may be short: say so rather than let it pass for whole.
fn unreadable_note(listed: &Listed, cx: &App) -> Option<Div> {
    let documents = match listed.unreadable {
        0 => return None,
        1 => "1 document".to_string(),
        count => format!("{count} documents"),
    };
    Some(
        div()
            .debug_selector(|| UNREADABLE_NOTE.into())
            .flex_none()
            .px_2()
            .text_color(style::status(Tone::Warning, cx))
            .child(format!(
                "{documents} in the manifest couldn't be read, so this list may be incomplete."
            )),
    )
}
