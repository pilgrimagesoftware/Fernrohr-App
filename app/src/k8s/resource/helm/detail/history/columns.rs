//! The History table's rows and columns: what each cell shows, and how two
//! revisions compare on it.

use crate::k8s::resource::helm::detail::fetch::Fetched;
use crate::k8s::resource::helm::detail::tab_table::TabColumn;
use crate::k8s::resource::helm::list::{Chart, status_icon, status_tone};
use crate::k8s::resource::helm::{HelmStatus, Revision};
use gpui_kit::*;
use jiff::Timestamp;
use std::cmp::Ordering;

/// One revision as History shows it: its labels, and - once fetched - what its
/// payload says.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::k8s::resource::helm::detail) struct RevisionRow {
    pub(super) version: u32,
    /// As Helm last labelled it.
    pub(super) status: String,
    /// When it was deployed, as Helm wrote it.
    updated: String,
    pub(super) chart: Chart,
    app_version: String,
    description: String,
}

impl RevisionRow {
    pub(super) fn new(revision: &Revision, fetched: Option<&Fetched>) -> Self {
        let mut row = Self {
            version: revision.version,
            status: revision.status.clone(),
            updated: String::new(),
            chart: Chart::Loading,
            app_version: String::new(),
            description: String::new(),
        };
        match fetched {
            Some(Fetched::Ready(detail)) => {
                row.chart = Chart::Known(format!("{}-{}", detail.chart.name, detail.chart.version));
                row.app_version = detail.chart.app_version.clone().unwrap_or_default();
                row.updated = detail.info.last_deployed.clone().unwrap_or_default();
                row.description = detail.info.description.clone().unwrap_or_default();
            }
            Some(Fetched::Unreadable(_)) => row.chart = Chart::Unreadable,
            Some(Fetched::Loading) | None => {}
        }
        row
    }

    fn deployed_at(&self) -> Option<Timestamp> {
        self.updated.parse().ok()
    }
}

/// One column. A closed enum, so a new column fails to compile wherever it
/// isn't handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::k8s::resource::helm::detail) enum HistoryColumn {
    Revision,
    Status,
    Updated,
    Chart,
    AppVersion,
    Description,
}

impl TabColumn for HistoryColumn {
    type Row = RevisionRow;
    type RowId = u32;

    const DEFAULT_ORDER: &'static [HistoryColumn] = &[
        HistoryColumn::Revision,
        HistoryColumn::Status,
        HistoryColumn::Updated,
        HistoryColumn::Chart,
        HistoryColumn::AppVersion,
        HistoryColumn::Description,
    ];
    /// Newest first.
    const DEFAULT_SORT: (HistoryColumn, bool) = (HistoryColumn::Revision, true);
    const SORT_KEY: &'static str = crate::ui::list_sort::HELM_HISTORY_KEY;

    fn row_id(row: &RevisionRow) -> u32 {
        row.version
    }

    fn row_selector(row: &RevisionRow) -> String {
        format!("helm-history-{}", row.version)
    }

    fn is_read(row: &RevisionRow) -> bool {
        row.chart != Chart::Loading
    }

    fn id(self) -> &'static str {
        match self {
            HistoryColumn::Revision => "revision",
            HistoryColumn::Status => "status",
            HistoryColumn::Updated => "updated",
            HistoryColumn::Chart => "chart",
            HistoryColumn::AppVersion => "app_version",
            HistoryColumn::Description => "description",
        }
    }

    fn title(self) -> &'static str {
        match self {
            HistoryColumn::Revision => "Revision",
            HistoryColumn::Status => "Status",
            HistoryColumn::Updated => "Updated",
            HistoryColumn::Chart => "Chart",
            HistoryColumn::AppVersion => "App Version",
            HistoryColumn::Description => "Description",
        }
    }

    fn default_width(self) -> f32 {
        match self {
            HistoryColumn::Revision => 80.,
            HistoryColumn::Status => 170.,
            HistoryColumn::Updated => 200.,
            HistoryColumn::Chart => 200.,
            HistoryColumn::AppVersion => 110.,
            HistoryColumn::Description => 260.,
        }
    }

    /// The text `row` shows here. The deployed revision's status carries a
    /// marker, so it stands out without color.
    fn text(self, row: &RevisionRow) -> String {
        match self {
            HistoryColumn::Revision => row.version.to_string(),
            HistoryColumn::Status => match HelmStatus::parse(&row.status) {
                HelmStatus::Deployed => format!("{} \u{2190} deployed", row.status),
                _ => row.status.clone(),
            },
            HistoryColumn::Updated => row.updated.clone(),
            HistoryColumn::Chart => match &row.chart {
                Chart::Loading => "\u{2026}".to_string(),
                Chart::Known(chart) => chart.clone(),
                Chart::Unreadable => "couldn't be read".to_string(),
            },
            HistoryColumn::AppVersion => row.app_version.clone(),
            HistoryColumn::Description => row.description.clone(),
        }
    }

    /// How `a` and `b` compare here, ascending: Revision as a number, Updated
    /// as a time (oldest first, undated before any), the rest as text.
    fn compare(self, a: &RevisionRow, b: &RevisionRow) -> Ordering {
        match self {
            HistoryColumn::Revision => a.version.cmp(&b.version),
            HistoryColumn::Updated => a.deployed_at().cmp(&b.deployed_at()),
            HistoryColumn::Status
            | HistoryColumn::Chart
            | HistoryColumn::AppVersion
            | HistoryColumn::Description => self.text(a).cmp(&self.text(b)),
        }
    }

    /// Drawn as the Helm Releases list draws its cells: a status in its tone,
    /// with an icon for a failed or in-progress one, and an unreadable chart in
    /// the bad tone.
    fn draw(self, row: &RevisionRow, cell: Div, cx: &App) -> Div {
        use crate::ui::style::{self, Tone};
        use gpui_kit::component::{Icon, Sizable as _};
        let text = self.text(row);
        match self {
            HistoryColumn::Status => cell
                .text_color(style::status(status_tone(&row.status), cx))
                .children(status_icon(&row.status).map(|icon| Icon::new(icon).xsmall()))
                .child(text),
            HistoryColumn::Chart if row.chart == Chart::Unreadable => {
                cell.text_color(style::status(Tone::Bad, cx)).child(text)
            }
            HistoryColumn::Revision
            | HistoryColumn::Updated
            | HistoryColumn::Chart
            | HistoryColumn::AppVersion
            | HistoryColumn::Description => cell.child(text),
        }
    }

    /// The Status cell's icon.
    fn adornment(self, row: &RevisionRow, rem: Pixels, _cx: &App) -> Pixels {
        if self == HistoryColumn::Status && status_icon(&row.status).is_some() {
            crate::ui::table_fit::status_icon_adornment(rem)
        } else {
            Pixels::ZERO
        }
    }
}
