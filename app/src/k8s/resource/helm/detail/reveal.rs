//! Revealing a revision's values or manifest (helm-releases D6): fetched only
//! when the user asks, for the one tab and revision on screen, kept as a
//! [`SecretValue`], and dropped on hide, on a tab or revision change, when the
//! revision's Secret changes or goes, when the connection goes, and with the
//! panel. A manifest is redacted before it is kept.

use super::panel::{HelmReleasePanel, ReleaseTab};
use super::refused::Attempt;
use crate::k8s::cluster::connection::ConnectionState;
use crate::k8s::resource::helm::decode_release;
use crate::k8s::resource::helm::manifest::redacted_manifest;
use crate::k8s::resource::secret_value::SecretValue;
use crate::ui::copy::{CopiedFeedback, copy_with_feedback};
use gpui_kit::*;
use k8s_openapi::api::core::v1::Secret;
use kube::Api;

/// The text revealed in one tab, for one revision.
pub(crate) struct Revealed {
    pub(crate) tab: ReleaseTab,
    pub(crate) version: u32,
    /// The revision Secret's, when it was asked for: a reinstalled release
    /// numbers its revisions from 1 again.
    pub(crate) resource_version: String,
    pub(crate) state: RevealState,
}

pub(crate) enum RevealState {
    Loading,
    Shown(SecretValue),
    Failed(String),
}

impl HelmReleasePanel {
    /// The text revealed in `tab` for the selected revision, if it is.
    pub(crate) fn revealed_text(&self, tab: ReleaseTab, cx: &App) -> Option<&str> {
        let version = self.selected_revision(cx)?;
        match &self.revealed {
            Some(Revealed {
                tab: shown,
                version: of,
                state: RevealState::Shown(text),
                ..
            }) if *shown == tab && *of == version => text.expose(),
            _ => None,
        }
    }

    /// Drops the revealed text unless its revision is still the selected one
    /// and its Secret the one it was read from. Called on every change to the
    /// release's Secrets.
    pub(super) fn drop_outdated_reveal(&mut self, cx: &App) {
        let Some(revealed) = &self.revealed else {
            return;
        };
        let current = self.selected_revision(cx) == Some(revealed.version)
            && self.history(cx).iter().any(|revision| {
                revision.version == revealed.version
                    && revision.resource_version == revealed.resource_version
            });
        if !current {
            self.revealed = None;
        }
    }

    /// `r`: reveals the current tab's text for the selected revision, or
    /// hides it if it shows.
    pub(super) fn toggle_reveal(&mut self, cx: &mut Context<Self>) {
        if !self.tab.hidden_until_revealed() {
            return;
        }
        if self.revealed.take().is_some() {
            cx.notify();
            return;
        }
        let Some(version) = self.selected_revision(cx) else {
            return;
        };
        let Some(revision) = self
            .history(cx)
            .into_iter()
            .find(|revision| revision.version == version)
        else {
            return;
        };
        let ConnectionState::Connected(client) = &self.connection.read(cx).state else {
            return;
        };
        let (client, namespace, tab) = (client.clone(), self.key.namespace.clone(), self.tab);
        let release_name = self.key.name.clone();
        let resource_version = revision.resource_version.clone();
        self.revealed = Some(Revealed {
            tab,
            version,
            resource_version: revision.resource_version.clone(),
            state: RevealState::Loading,
        });
        let rx = crate::runtime::spawn_stream(cx, 1, move |tx| async move {
            let api: Api<Secret> = Api::namespaced(client, &namespace);
            let text = match api.get(&revision.secret).await {
                Ok(secret) => tokio::task::spawn_blocking(move || part(&secret, tab))
                    .await
                    .unwrap_or_else(|_| Err("the revision couldn't be read".to_string())),
                Err(error) => {
                    // Names the release, never the Secret or the request.
                    log::warn!(
                        "fetching revision {version} of Helm release {namespace}/{release_name} failed: {}",
                        crate::k8s::error::kind(&error)
                    );
                    Err("the revision couldn't be fetched".to_string())
                }
            };
            let _ = tx.send(text).await;
        });
        cx.spawn(async move |this, cx| {
            crate::runtime::drain(rx, |text| {
                let _ = this.update(cx, |this, cx| {
                    // Only if the same reveal is still asked for.
                    if let Some(revealed) = &mut this.revealed
                        && revealed.tab == tab
                        && revealed.version == version
                        && revealed.resource_version == resource_version
                    {
                        revealed.state = match text {
                            Ok(text) => RevealState::Shown(text),
                            Err(reason) => RevealState::Failed(reason),
                        };
                        cx.notify();
                    }
                });
            })
            .await;
        })
        .detach();
        cx.notify();
    }

    /// From History: shows the selected revision's values or manifest. While
    /// the filter hides that revision, says so instead: no row is highlighted
    /// then.
    pub(super) fn view(&mut self, tab: ReleaseTab, cx: &mut Context<Self>) {
        let attempt = Attempt::View(tab);
        if let Some(why) = self.why_not(attempt, cx) {
            self.refuse(attempt, why, cx);
            return;
        }
        let Some(version) = self.shown_selection(cx) else {
            return;
        };
        self.selected = Some(version);
        self.show(tab, cx);
    }

    /// Copies `tab`'s revealed text and shows `feedback` - only ever offered
    /// while the text shows.
    pub(super) fn copy_revealed(
        &self,
        tab: ReleaseTab,
        feedback: &Entity<CopiedFeedback>,
        cx: &mut App,
    ) {
        if let Some(text) = self.revealed_text(tab, cx) {
            let text = text.to_string();
            copy_with_feedback(&text, feedback, cx);
        }
    }
}

/// `tab`'s text from a revision Secret: its values, or its manifest redacted.
fn part(secret: &Secret, tab: ReleaseTab) -> Result<SecretValue, String> {
    let payload = secret
        .data
        .as_ref()
        .and_then(|data| data.get("release"))
        .ok_or_else(|| "the revision holds no release".to_string())?;
    let release = decode_release(&payload.0).map_err(|error| error.to_string())?;
    match tab {
        ReleaseTab::Values => Ok(release.values),
        _ => {
            let manifest = release.manifest.expose().unwrap_or_default();
            Ok(SecretValue::new(redacted_manifest(manifest).into_bytes()))
        }
    }
}
