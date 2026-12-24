//! The History table's rows and columns: what each cell shows, and how two
//! revisions compare on it.

use crate::k8s::resource::helm::detail::fetch::Fetched;
use crate::k8s::resource::helm::list::Chart;
use crate::k8s::resource::helm::{HelmStatus, Revision};
use crate::ui::list_search::Query;
use jiff::Timestamp;
use std::cmp::Ordering;

/// One revision as History shows it: its labels, and - once fetched - what its
/// payload says.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RevisionRow {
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

    /// Whether any column's text contains `query`.
    pub(super) fn matches(&self, query: &Query) -> bool {
        query.matches_any(HistoryColumn::DEFAULT_ORDER.map(|column| column.text(self)))
    }

    fn deployed_at(&self) -> Option<Timestamp> {
        self.updated.parse().ok()
    }
}

/// One column. A closed enum, so a new column fails to compile wherever it
/// isn't handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HistoryColumn {
    Revision,
    Status,
    Updated,
    Chart,
    AppVersion,
    Description,
}

impl HistoryColumn {
    pub(super) const DEFAULT_ORDER: [HistoryColumn; 6] = [
        HistoryColumn::Revision,
        HistoryColumn::Status,
        HistoryColumn::Updated,
        HistoryColumn::Chart,
        HistoryColumn::AppVersion,
        HistoryColumn::Description,
    ];

    pub(super) fn id(self) -> &'static str {
        match self {
            HistoryColumn::Revision => "revision",
            HistoryColumn::Status => "status",
            HistoryColumn::Updated => "updated",
            HistoryColumn::Chart => "chart",
            HistoryColumn::AppVersion => "app_version",
            HistoryColumn::Description => "description",
        }
    }

    pub(super) fn title(self) -> &'static str {
        match self {
            HistoryColumn::Revision => "Revision",
            HistoryColumn::Status => "Status",
            HistoryColumn::Updated => "Updated",
            HistoryColumn::Chart => "Chart",
            HistoryColumn::AppVersion => "App Version",
            HistoryColumn::Description => "Description",
        }
    }

    pub(super) fn default_width(self) -> f32 {
        match self {
            HistoryColumn::Revision => 80.,
            HistoryColumn::Status => 170.,
            HistoryColumn::Updated => 200.,
            HistoryColumn::Chart => 200.,
            HistoryColumn::AppVersion => 110.,
            HistoryColumn::Description => 260.,
        }
    }

    /// The column an id names - a remembered sort may name one this build lacks.
    pub(super) fn from_id(id: &str) -> Option<Self> {
        Self::DEFAULT_ORDER.into_iter().find(|col| col.id() == id)
    }

    /// The text `row` shows here. The deployed revision's status carries a
    /// marker, so it stands out without color.
    pub(super) fn text(self, row: &RevisionRow) -> String {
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
    pub(super) fn compare(self, a: &RevisionRow, b: &RevisionRow) -> Ordering {
        match self {
            HistoryColumn::Revision => a.version.cmp(&b.version),
            HistoryColumn::Updated => a.deployed_at().cmp(&b.deployed_at()),
            HistoryColumn::Status
            | HistoryColumn::Chart
            | HistoryColumn::AppVersion
            | HistoryColumn::Description => self.text(a).cmp(&self.text(b)),
        }
    }
}
