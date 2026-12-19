//! Re-pointing a [`PanelScope`] at other namespaces: a static list, or the
//! namespaces of a set the panel follows (`namespace-set-reference`). The rest
//! of the scope - target, context, instance, pin - carries over unchanged.

use super::PanelScope;

impl PanelScope {
    /// The same scope pointed at a different namespace - what the title bar's
    /// namespace picker produces. A static list: a panel switched to a set and
    /// then scoped by hand stops following it (`namespace-set-reference` D6).
    pub fn scoped_to(&self, mut namespaces: Vec<String>) -> Self {
        namespaces.sort_unstable();
        namespaces.dedup();
        Self {
            namespaces,
            set: None,
            ..self.clone()
        }
    }

    /// The same scope over `namespaces`, following `set` - or, with `None`, a
    /// static list, as [`Self::scoped_to`] makes.
    pub fn bound_to(
        &self,
        namespaces: Vec<String>,
        set: Option<crate::config::namespaces::SetId>,
    ) -> Self {
        Self {
            set,
            ..self.scoped_to(namespaces)
        }
    }
}
