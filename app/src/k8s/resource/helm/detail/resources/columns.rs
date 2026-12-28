//! The Resources table's rows and columns: what each cell shows, and how two
//! objects compare on it.

use super::{Presence, ResourceRow};
use crate::k8s::cluster::discovery::DiscoveredKind;
use crate::k8s::object_ref::ObjectRef;
use crate::k8s::resource::helm::detail::tab_table::TabColumn;
use crate::ui::icon::IconSize;
use crate::ui::style::{self, Tone};
use gpui_kit::*;
use std::cmp::Ordering;
use std::rc::Rc;

/// What makes a name a link: the panel's context, and its discovered kinds,
/// which decide which objects can be followed. One for every row.
pub(super) struct LinkScope {
    pub(super) context_name: String,
    pub(super) kinds: Option<Vec<DiscoveredKind>>,
}

/// One object as the table shows it.
#[derive(Clone)]
pub(in crate::k8s::resource::helm::detail) struct ObjectRow {
    pub(super) resource: ResourceRow,
    pub(super) links: Rc<LinkScope>,
}

/// One column. A closed enum, so a new column fails to compile wherever it
/// isn't handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::k8s::resource::helm::detail) enum ResourceColumn {
    Kind,
    Name,
    Namespace,
    Status,
}

impl TabColumn for ResourceColumn {
    type Row = ObjectRow;
    type RowId = ObjectRef;

    const DEFAULT_ORDER: &'static [ResourceColumn] = &[
        ResourceColumn::Kind,
        ResourceColumn::Name,
        ResourceColumn::Namespace,
        ResourceColumn::Status,
    ];
    const DEFAULT_SORT: (ResourceColumn, bool) = (ResourceColumn::Kind, false);
    const SORT_KEY: &'static str = crate::ui::list_sort::HELM_RESOURCES_KEY;

    fn row_id(row: &ObjectRow) -> ObjectRef {
        row.resource.target.clone()
    }

    fn row_selector(row: &ObjectRow) -> String {
        let target = &row.resource.target;
        format!("helm-resource-{}-{}", target.kind, target.name)
    }

    fn id(self) -> &'static str {
        match self {
            ResourceColumn::Kind => "kind",
            ResourceColumn::Name => "name",
            ResourceColumn::Namespace => "namespace",
            ResourceColumn::Status => "status",
        }
    }

    fn title(self) -> &'static str {
        match self {
            ResourceColumn::Kind => "Kind",
            ResourceColumn::Name => "Name",
            ResourceColumn::Namespace => "Namespace",
            ResourceColumn::Status => "Status",
        }
    }

    fn default_width(self) -> f32 {
        match self {
            ResourceColumn::Kind => 180.,
            ResourceColumn::Name => 260.,
            ResourceColumn::Namespace => 160.,
            ResourceColumn::Status => 120.,
        }
    }

    fn text(self, row: &ObjectRow) -> String {
        let ResourceRow { target, presence } = &row.resource;
        match self {
            ResourceColumn::Kind => target.kind.clone(),
            ResourceColumn::Name => target.name.clone(),
            ResourceColumn::Namespace => target.namespace.clone().unwrap_or_default(),
            ResourceColumn::Status => match presence {
                Presence::Present => "present",
                Presence::Missing => "missing",
                Presence::Unchecked => "not checked",
            }
            .to_string(),
        }
    }

    fn compare(self, a: &ObjectRow, b: &ObjectRow) -> Ordering {
        self.text(a).cmp(&self.text(b))
    }

    /// The name as a `resource-links` reference, and a missing object's status
    /// in the bad tone.
    fn draw(self, row: &ObjectRow, cell: Div, cx: &App) -> Div {
        let ResourceRow { target, presence } = &row.resource;
        match self {
            ResourceColumn::Name => cell.child(crate::ui::link::references(
                format!(
                    "helm-release-resource-link-{}-{}-{}-{}",
                    target.group,
                    target.kind,
                    target.namespace.as_deref().unwrap_or_default(),
                    target.name
                ),
                std::slice::from_ref(target),
                |target| target.name.clone(),
                &row.links.context_name,
                row.links.kinds.as_deref(),
                cx,
            )),
            ResourceColumn::Status => match presence {
                Presence::Present => cell,
                Presence::Missing => cell.text_color(style::status(Tone::Bad, cx)),
                Presence::Unchecked => {
                    use gpui_kit::component::ActiveTheme as _;
                    cell.text_color(cx.theme().muted_foreground)
                }
            }
            .child(self.text(row)),
            ResourceColumn::Kind | ResourceColumn::Namespace => cell.child(self.text(row)),
        }
    }

    /// The kind's icon a reference starts with, and the gap after it.
    fn adornment(self, _row: &ObjectRow, rem: Pixels, cx: &App) -> Pixels {
        match self {
            ResourceColumn::Name => IconSize::Text.logical(cx) + rem * 0.25,
            ResourceColumn::Kind | ResourceColumn::Namespace | ResourceColumn::Status => {
                Pixels::ZERO
            }
        }
    }
}
