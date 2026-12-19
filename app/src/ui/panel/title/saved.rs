//! What a panel's saved state keeps of its [`PanelScope`] beyond the panel's
//! own fields: its instance number, whether it is pinned, and the namespace
//! set it follows.

use super::PanelScope;
use crate::config::namespaces::SetId;
use serde::Deserialize as _;

/// The key a panel's saved state holds its set's id under, beside
/// `namespaces` (`namespace-set-reference` D2): an older build reads
/// `namespaces` and ignores this.
const SET_KEY: &str = "namespace_set";

/// The instance number a panel's saved state holds (`open-panel-new-instance`
/// D5), 0 when it holds none - every layout saved before instances existed.
pub fn saved_instance(state: &serde_json::Value) -> u32 {
    state["instance"]
        .as_u64()
        .and_then(|instance| u32::try_from(instance).ok())
        .unwrap_or(0)
}

/// Whether a panel's saved state says it's pinned - `false` when it says
/// nothing, as every layout from before pinning does.
pub fn saved_pinned(state: &serde_json::Value) -> bool {
    state["pinned"].as_bool().unwrap_or(false)
}

/// The namespace set a panel's saved state says it follows - `None` when it
/// says nothing, as every layout from before set references does, which so
/// loads as a static list (`namespace-set-reference` D5).
/// An id that isn't a UUID string - a number from an unreleased develop
/// build included - reads as none, so the panel restores static.
pub fn saved_set(state: &serde_json::Value) -> Option<SetId> {
    state
        .get(SET_KEY)
        .and_then(|id| SetId::deserialize(id).ok())
        .filter(|id| id.is_assigned())
}

/// A panel's saved `state` with what `scope` keeps beyond the panel's own
/// fields: its instance number unless it's the first, `pinned` when it's
/// pinned, and the set it follows when it follows one - so a first, unpinned,
/// static panel saves exactly as it did before.
pub fn with_saved_scope(scope: &PanelScope, mut state: serde_json::Value) -> serde_json::Value {
    if scope.instance != 0 {
        state["instance"] = scope.instance.into();
    }
    if scope.pinned {
        state["pinned"] = true.into();
    }
    if let Some(set) = scope.set {
        state[SET_KEY] = set.0.to_string().into();
    }
    state
}
