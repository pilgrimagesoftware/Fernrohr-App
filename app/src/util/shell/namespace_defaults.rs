//! Each context's default namespace scope (`warp-all-to-namespace`): what Warp All
//! to Namespace sets, and what a namespaced list opened afterwards in that context
//! starts scoped to. App-wide - one default per context, whichever window opens
//! the panel - and saved with the workspace (`WorkspaceConfig::namespace_defaults`).
//!
//! A default set by Apply Namespace Set to Context follows the set
//! (`namespace-set-reference`): it holds the set's id beside its namespaces as
//! last resolved (`WorkspaceConfig::namespace_default_sets`), so a panel opened
//! later gets the set's current namespaces, and a deleted set leaves the last
//! ones as a static list.

use crate::config::namespaces::{NamespaceSetsConfig, SetId};
use crate::ui::namespace_sets::store::NamespaceSets;
use gpui_kit::{App, Global};
use std::collections::BTreeMap;

/// One context's default: its namespaces as last resolved, and the set it
/// follows, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ContextDefault {
    namespaces: Vec<String>,
    set: Option<SetId>,
}

/// Context name to its default namespace scope.
#[derive(Default)]
pub(super) struct NamespaceDefaults(BTreeMap<String, ContextDefault>);

impl Global for NamespaceDefaults {}

impl NamespaceDefaults {
    /// Replaces every default with what the saved workspace held: `defaults`'
    /// namespaces, each following its set in `sets`, if it names one. A set id
    /// for a context with no namespaces saved is dropped - that file wasn't
    /// written by this app - and so is one that didn't read as a UUID (a
    /// numeric id from an unreleased develop build): that default is static.
    pub(super) fn load(
        cx: &mut App,
        defaults: BTreeMap<String, Vec<String>>,
        sets: &BTreeMap<String, SetId>,
    ) {
        let defaults = defaults
            .into_iter()
            .map(|(context, namespaces)| {
                let set = sets.get(&context).copied().filter(|id| id.is_assigned());
                (context, ContextDefault { namespaces, set })
            })
            .collect();
        cx.set_global(Self(defaults));
    }

    /// Every default, for saving: the namespaces, and the sets followed.
    pub(super) fn snapshot(cx: &App) -> (BTreeMap<String, Vec<String>>, BTreeMap<String, SetId>) {
        let Some(defaults) = cx.try_global::<Self>() else {
            return Default::default();
        };
        let namespaces = defaults
            .0
            .iter()
            .map(|(context, default)| (context.clone(), default.namespaces.clone()))
            .collect();
        let sets = defaults
            .0
            .iter()
            .filter_map(|(context, default)| Some((context.clone(), default.set?)))
            .collect();
        (namespaces, sets)
    }

    /// `context_name`'s default namespace scope, if one was set: a followed
    /// set's current namespaces with its id, or - for a static default, or a
    /// set that's gone - the saved namespaces with none.
    pub(super) fn get(cx: &App, context_name: &str) -> Option<(Vec<String>, Option<SetId>)> {
        let default = cx.try_global::<Self>()?.0.get(context_name)?;
        Some(resolve(
            default.set,
            &default.namespaces,
            NamespaceSets::get(cx),
        ))
    }

    /// Makes `namespaces` `context_name`'s default, following `set` if given,
    /// and schedules a save.
    pub(super) fn set(
        cx: &mut App,
        context_name: &str,
        namespaces: Vec<String>,
        set: Option<SetId>,
    ) {
        cx.default_global::<Self>()
            .0
            .insert(context_name.to_string(), ContextDefault { namespaces, set });
        super::persist::schedule_save(cx);
    }

    /// Brings every default that follows a set up to the set as it now stands
    /// (`namespace-set-reference` D4): its current namespaces, or - when the set
    /// is gone - a static list of the namespaces it last had. Schedules a save
    /// when anything changed; run by every window on each change to the sets,
    /// which is harmless, since a second run finds nothing to do.
    pub(super) fn follow_sets(cx: &mut App) {
        let Some(defaults) = cx.try_global::<Self>() else {
            return;
        };
        let sets = NamespaceSets::get(cx);
        let changed: Vec<(String, ContextDefault)> = defaults
            .0
            .iter()
            .filter(|(_, default)| default.set.is_some())
            .filter_map(|(context, default)| {
                let (namespaces, set) = resolve(default.set, &default.namespaces, sets);
                let next = ContextDefault { namespaces, set };
                (next != *default).then(|| (context.clone(), next))
            })
            .collect();
        if changed.is_empty() {
            return;
        }
        let defaults = cx.default_global::<Self>();
        for (context, next) in changed {
            defaults.0.insert(context, next);
        }
        super::persist::schedule_save(cx);
    }
}

/// What a scope following `set` - or static, with `None` - and saved as
/// `saved` resolves to against `sets` (`namespace-set-reference` D3): a set
/// that's still there gives its current namespaces and keeps its id; one that's
/// gone gives `saved`, static.
pub(super) fn resolve(
    set: Option<SetId>,
    saved: &[String],
    sets: &NamespaceSetsConfig,
) -> (Vec<String>, Option<SetId>) {
    match set.and_then(|id| sets.find_by_id(id)) {
        Some(found) => (found.namespaces.clone(), Some(found.id)),
        None => (saved.to_vec(), None),
    }
}

#[cfg(test)]
mod tests;
