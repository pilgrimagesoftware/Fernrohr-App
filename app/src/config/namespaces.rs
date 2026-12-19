//! Named namespace sets (`namespace-sets`): `namespace-sets.toml` in the
//! preference directory, a file the user may edit by hand, like `keymap.toml`.
//!
//! The sets are an ordered list - a set's position is its quick-selection
//! digit, so a map, which would reorder on a rename, won't do. A set's
//! identity is its random [`SetId`] (a UUID v4), which a rename keeps, so a panel switched
//! to a set follows it (`namespace-set-reference` D1); its name is unique too,
//! but is only what the user sees. A set always has at least one namespace,
//! since an empty include set means the same as "all namespaces". Namespaces
//! are kept sorted and unique, the same rule as a panel's scope.

use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;
use uuid::Uuid;

/// Every saved set, in the order they were made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NamespaceSetsConfig {
    pub sets: Vec<NamespaceSetConfig>,
}

/// A set's identity: a random UUID v4, kept through a rename and, being
/// random, never taken by a later set - so a layout saved while following a
/// deleted set can't come back following a different one
/// (`namespace-set-reference` D1). What a panel or a context default switched
/// to the set stores. Written as the UUID's hyphenated string.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct SetId(pub Uuid);

impl SetId {
    /// What a set read without a usable id holds until
    /// [`NamespaceSetsConfig::assign_ids`] gives it one: a file written before
    /// ids, one edited by hand, or a numeric id from an unreleased develop
    /// build. The nil UUID, so never a real id.
    pub const UNASSIGNED: SetId = SetId(Uuid::nil());

    /// A new, random id.
    pub fn random() -> SetId {
        SetId(Uuid::new_v4())
    }

    /// Whether this is a real id rather than [`Self::UNASSIGNED`].
    pub fn is_assigned(self) -> bool {
        self != Self::UNASSIGNED
    }
}

/// Reads anything that isn't a UUID string - a number, a malformed string, a
/// table - as [`SetId::UNASSIGNED`] rather than failing, so one bad id can't
/// make the whole sets file, a workspace or a saved layout unreadable. The set
/// gets a fresh id at load; a panel or default holding it restores static.
impl<'de> Deserialize<'de> for SetId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Id(Uuid),
            Other(serde::de::IgnoredAny),
        }
        Ok(match Raw::deserialize(deserializer)? {
            Raw::Id(id) => SetId(id),
            Raw::Other(_) => SetId::UNASSIGNED,
        })
    }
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
        if !id.is_assigned() {
            return None;
        }
        self.sets.iter().find(|set| set.id == id)
    }

    /// Gives every set without a usable id - or with one an earlier set in the
    /// file already has - a fresh one. Whether it changed anything, so the
    /// store saves the ids back only once.
    pub fn assign_ids(&mut self) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut changed = false;
        for set in &mut self.sets {
            if !set.id.is_assigned() || !seen.insert(set.id) {
                set.id = SetId::random();
                seen.insert(set.id);
                changed = true;
            }
        }
        changed
    }

    /// Adds a set named `name` holding `namespaces`, after the others; its id.
    pub fn create(&mut self, name: &str, namespaces: Vec<String>) -> Result<SetId, SetError> {
        let name = self.check_name(name, None)?;
        let namespaces = normalized(namespaces);
        if namespaces.is_empty() {
            return Err(SetError::NoNamespaces);
        }
        let id = SetId::random();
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
