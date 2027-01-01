//! The Overview tab: the release's fields, each value selectable, the whole
//! set copied as `Label: value` lines (#569), and its dates readable at a
//! glance with the exact time beside them (#572). Copy's key, button and
//! feedback are `text_tab`'s.

use super::fetch::Fetched;
use super::panel::{HelmReleasePanel, ReleaseTab};
use crate::consts::{RELATIVE_DATE_LIMIT, RELATIVE_DATE_TICK};
use crate::ui::style::{self, Tone};
use crate::ui::typography::TypeRole as _;
use crate::util::count::counted;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use jiff::Timestamp;
use jiff::tz::TimeZone;

/// What a field holds, which decides how it is drawn. It is copied as is.
enum FieldValue {
    Text(String),
    /// A time as Helm recorded it, normally RFC 3339.
    Date(String),
}

impl FieldValue {
    fn raw(&self) -> &str {
        match self {
            Self::Text(raw) | Self::Date(raw) => raw,
        }
    }
}

impl HelmReleasePanel {
    /// The Overview's fields, top to bottom; empty until the release lists.
    /// A value not read yet, or that the release doesn't have, is empty.
    fn overview_fields(&self, cx: &App) -> Vec<(&'static str, FieldValue)> {
        let history = self.history(cx);
        let Some(latest) = history.first() else {
            return Vec::new();
        };
        let detail = self.detail(latest.version);
        let info = detail.map(|detail| &detail.info);
        let text = |value: Option<&str>| FieldValue::Text(value.unwrap_or_default().to_string());
        let date = |value: Option<&str>| FieldValue::Date(value.unwrap_or_default().to_string());
        let chart = detail.map(|detail| format!("{}-{}", detail.chart.name, detail.chart.version));
        vec![
            ("Name", text(Some(&self.key.name))),
            ("Namespace", text(Some(&self.key.namespace))),
            ("Status", text(Some(&latest.status))),
            ("Revision", FieldValue::Text(latest.version.to_string())),
            ("Chart", text(chart.as_deref())),
            (
                "App version",
                text(detail.and_then(|detail| detail.chart.app_version.as_deref())),
            ),
            (
                "First deployed",
                date(info.and_then(|info| info.first_deployed.as_deref())),
            ),
            (
                "Last deployed",
                date(info.and_then(|info| info.last_deployed.as_deref())),
            ),
            (
                "Description",
                text(info.and_then(|info| info.description.as_deref())),
            ),
        ]
    }

    /// Whether the Overview has fields on screen: connected, and the release
    /// listed.
    pub(super) fn overview_shown(&self, cx: &App) -> bool {
        self.client(cx).is_some() && !self.history(cx).is_empty()
    }

    /// The Overview's fields as `Label: value` lines, without the empty ones,
    /// while they show. Dates are as Helm recorded them: "3 days ago" means
    /// nothing once pasted.
    pub(super) fn overview_text(&self, cx: &App) -> Option<String> {
        if !self.overview_shown(cx) {
            return None;
        }
        let lines: Vec<String> = self
            .overview_fields(cx)
            .iter()
            .filter(|(_, value)| !value.raw().is_empty())
            .map(|(label, value)| format!("{label}: {}", value.raw()))
            .collect();
        Some(lines.join("\n"))
    }

    pub(super) fn overview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let fields = self.overview_fields(cx);
        if fields.is_empty() {
            return div().into_any_element();
        }
        self.date_tick = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RELATIVE_DATE_TICK).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
        let now = Timestamp::now();
        // ponytail: jiff caches the system zone and rereads it only every few
        // minutes. Keep it in the panel, set off-thread, if that ever shows.
        let zone = TimeZone::system();
        let unreadable =
            self.history(cx)
                .first()
                .and_then(|latest| match self.fetched(latest.version) {
                    Some(Fetched::Unreadable(reason)) => Some(format!(
                        "Revision {} couldn't be read: {reason}",
                        latest.version
                    )),
                    _ => None,
                });
        let values = fields.into_iter().enumerate().map(|(ix, (label, value))| {
            let shown = match value {
                FieldValue::Text(text) => text,
                FieldValue::Date(raw) => readable_date(&raw, now, &zone),
            };
            field(ix, label, shown, cx)
        });
        let values = div()
            .flex()
            .flex_col()
            .gap_1()
            .debug_selector(|| "helm-release-overview".into())
            .children(values);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .child(self.copy_control(ReleaseTab::Overview, window, cx)),
            )
            .children(
                unreadable.map(|text| div().text_color(style::status(Tone::Bad, cx)).child(text)),
            )
            .child(values)
            .into_any_element()
    }
}

/// One field: its label, and its value as text that drag-selects together with
/// the other values, in order.
fn field(ix: usize, label: &'static str, value: String, cx: &App) -> Div {
    div()
        .flex()
        .gap_2()
        .child(
            div()
                .flex_none()
                .w(px(140.))
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .data_font()
                .debug_selector(move || format!("helm-release-field-{label}"))
                .child(
                    gpui_kit::base::SelectableText::new(("helm-release-overview", ix), value)
                        .document_order(ix as u64),
                ),
        )
}

/// `raw`, an RFC 3339 time, as it reads best at `now`, then `raw` itself:
/// "3 days ago (…)", or its date in `zone` once [`RELATIVE_DATE_LIMIT`] has
/// passed. A time still to come, as from a cluster whose clock is ahead, is a
/// date too, never "ago". Anything else shows as written.
pub(super) fn readable_date(raw: &str, now: Timestamp, zone: &TimeZone) -> String {
    let Ok(at) = raw.parse::<Timestamp>() else {
        return raw.to_string();
    };
    let age = now.duration_since(at);
    let readable = match u64::try_from(age.as_secs()) {
        Ok(secs) if !age.is_negative() && secs < RELATIVE_DATE_LIMIT.as_secs() => ago(secs),
        _ => at.to_zoned(zone.clone()).strftime("%b %-d, %Y").to_string(),
    };
    format!("{readable} ({raw})")
}

/// "3 days ago": the single largest whole unit, rounded down. Nothing finer
/// than a minute, which [`RELATIVE_DATE_TICK`] couldn't keep true.
fn ago(secs: u64) -> String {
    let (count, one, many) = match secs {
        0..60 => return "less than a minute ago".to_string(),
        60..3_600 => (secs / 60, "minute", "minutes"),
        3_600..86_400 => (secs / 3_600, "hour", "hours"),
        _ => (secs / 86_400, "day", "days"),
    };
    format!("{} ago", counted(count, one, many))
}
