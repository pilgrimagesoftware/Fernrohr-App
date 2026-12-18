//! Named namespace sets (`namespace-sets`): `namespace-sets.toml` in the
//! preference directory, a file the user may edit by hand, like `keymap.toml`.
//!
//! The sets are an ordered list - a set's position is its quick-selection
//! digit, so a map, which would reorder on a rename, won't do. A set's
//! identity is its numeric [`SetId`], which a rename keeps, so a panel switched
//! to a set follows it (`namespace-set-reference` D1); its name is unique too,
//! but is only what the user sees. A set always has at least one namespace,
//! since an empty include set means the same as "all namespaces". Namespaces
//! are kept sorted and unique, the same rule as a panel's scope.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Every saved set, in the order they were made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NamespaceSetsConfig {
    /// The largest id ever handed out, kept past a delete so a later set
    /// never takes a deleted set's id - a layout saved while following that
    /// set mustn't come back following a different one. Absent (0) in files
    /// from before ids; older builds ignore it.
    #[serde(skip_serializing_if = "is_unassigned")]
    pub last_id: SetId,
    pub sets: Vec<NamespaceSetConfig>,
}

fn is_unassigned(id: &SetId) -> bool {
    *id == SetId::UNASSIGNED
}

/// A set's identity: unique within `namespace-sets.toml`, kept through a
/// rename, and never reused by a later set (`namespace-set-reference` D1).
/// What a panel or a context default switched to the set stores.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct SetId(pub u32);

impl SetId {
    /// What a set read from a file written before ids existed - or edited by
    /// hand without one - holds until [`NamespaceSetsConfig::assign_ids`]
    /// gives it a real id. Never a real id.
    pub const UNASSIGNED: SetId = SetId(0);
}

/// One named set of namespaces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamespaceSetConfig {
    /// [`SetId::UNASSIGNED`] when the file had none; the store assigns one at
    /// load. Written before the name, so a hand-edited file reads id first.
    #[serde(default)]
    pub id: SetId,
    pub name: String,
    pub namespaces: Vec<String>,
}

/// Why a set can't be saved as asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetError {
    /// The name is empty, or only spaces.
    EmptyName,
    /// Another set already has the name.
    NameTaken,
    /// The set would have no namespaces.
    NoNamespaces,
    /// No set has the name.
    NotFound,
}

impl fmt::Display for SetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SetError::EmptyName => "A set needs a name.",
            SetError::NameTaken => "That name is taken.",
            SetError::NoNamespaces => "A set needs at least one namespace.",
            SetError::NotFound => "There is no set with that name.",
        })
    }
}

impl std::error::Error for SetError {}

/// `namespaces` sorted and without repeats - a panel scope's own order.
fn normalized(mut namespaces: Vec<String>) -> Vec<String> {
    namespaces.sort_unstable();
    namespaces.dedup();
    namespaces
}

impl NamespaceSetsConfig {
    /// The set named `name`.
    pub fn find(&self, name: &str) -> Option<&NamespaceSetConfig> {
        self.sets.iter().find(|set| set.name == name)
    }

    /// The set with id `id`, whatever it's called now.
    pub fn find_by_id(&self, id: SetId) -> Option<&NamespaceSetConfig> {
        if id == SetId::UNASSIGNED {
            return None;
        }
        self.sets.iter().find(|set| set.id == id)
    }

    /// Gives every set without an id - or with one an earlier set in the file
    /// already has - a fresh id, in file order. Whether it changed anything, so
    /// the store saves the ids back only once.
    pub fn assign_ids(&mut self) -> bool {
        let mut next = self.next_id();
        let mut seen = std::collections::BTreeSet::new();
        let mut changed = false;
        for set in &mut self.sets {
            if set.id == SetId::UNASSIGNED || !seen.insert(set.id) {
                set.id = next;
                seen.insert(next);
                self.last_id = next;
                next = SetId(next.0 + 1);
                changed = true;
            }
        }
        changed
    }

    /// One past the largest id held or ever handed out: what a new set gets,
    /// so no set ever takes a deleted set's id.
    fn next_id(&self) -> SetId {
        let held = self.sets.iter().map(|set| set.id.0).max().unwrap_or(0);
        SetId(held.max(self.last_id.0).saturating_add(1))
    }

    /// Adds a set named `name` holding `namespaces`, after the others; its id.
    pub fn create(&mut self, name: &str, namespaces: Vec<String>) -> Result<SetId, SetError> {
        let name = self.check_name(name, None)?;
        let namespaces = normalized(namespaces);
        if namespaces.is_empty() {
            return Err(SetError::NoNamespaces);
        }
        let id = self.next_id();
        self.last_id = id;
        self.sets.push(NamespaceSetConfig {
            id,
            name,
            namespaces,
        });
        Ok(id)
    }

    /// Renames the set `from` to `to`, keeping its place.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), SetError> {
        let to = self.check_name(to, Some(from))?;
        let set = self.find_mut(from)?;
        set.name = to;
        Ok(())
    }

    /// Adds `namespace` to the set `name`, or removes it. A set's last
    /// namespace can't be removed.
    pub fn apply_to(&mut self, name: &str, namespace: &str, add: bool) -> Result<(), SetError> {
        let set = self.find_mut(name)?;
        let mut namespaces = set.namespaces.clone();
        if add {
            namespaces.push(namespace.to_string());
        } else {
            namespaces.retain(|held| held != namespace);
        }
        let namespaces = normalized(namespaces);
        if namespaces.is_empty() {
            return Err(SetError::NoNamespaces);
        }
        set.namespaces = namespaces;
        Ok(())
    }

    /// Deletes the set `name`; whether there was one.
    pub fn remove_set(&mut self, name: &str) -> bool {
        let before = self.sets.len();
        self.sets.retain(|set| set.name != name);
        self.sets.len() != before
    }

    fn find_mut(&mut self, name: &str) -> Result<&mut NamespaceSetConfig, SetError> {
        self.sets
            .iter_mut()
            .find(|set| set.name == name)
            .ok_or(SetError::NotFound)
    }

    /// `name` trimmed, if it's non-empty and no set but `except` has it.
    fn check_name(&self, name: &str, except: Option<&str>) -> Result<String, SetError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(SetError::EmptyName);
        }
        let taken = self
            .sets
            .iter()
            .any(|set| set.name == name && Some(set.name.as_str()) != except);
        if taken {
            return Err(SetError::NameTaken);
        }
        Ok(name.to_string())
    }
}

#[cfg(test)]
mod tests;
