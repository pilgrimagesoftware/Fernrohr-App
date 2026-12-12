use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: Theme,
    pub text_size: TextSize,
    /// The window edge a new window's Resource panel opens on. Moving the panel
    /// in a window doesn't change it; Make Resource Panel's Side the Default does.
    pub resource_side: ResourceSide,
    /// How far back a new pod detail panel's Events tab looks
    /// (`pod-events-time-window` 2.2). Each panel can change its own.
    pub pod_events_window: PodEventsWindow,
    /// How long a chord whose keys so far are also a whole binding waits for
    /// its next key (`pending-chord-indicator`).
    pub shortcut_timeout_secs: ShortcutTimeout,
    /// Whether opening a pod's logs opens a Logs panel of its own or reuses
    /// the one Logs panel (`logs-panel-instancing`). Each open can do the
    /// other once.
    pub logs_panels: LogsPanels,
    /// Whether the MCP server keeps serving once the last window closes and
    /// the app runs on in the menu bar (quiet mode, #236; macOS).
    pub background_mcp: BackgroundMcp,
    /// Whether Fernrohr posts desktop notifications when a context needs the
    /// user while another application is active (`desktop-notifications`).
    pub desktop_notifications: DesktopNotifications,
    /// The `helm` binary Helm release actions run (`helm-releases` D8), when
    /// it isn't the one on the login shell's PATH. Absent means look it up.
    pub helm_path: Option<String>,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            text_size: TextSize::DEFAULT,
            resource_side: ResourceSide::default(),
            pod_events_window: PodEventsWindow::default(),
            shortcut_timeout_secs: ShortcutTimeout::DEFAULT,
            logs_panels: LogsPanels::default(),
            background_mcp: BackgroundMcp::default(),
            desktop_notifications: DesktopNotifications::default(),
            helm_path: None,
        }
    }
}

/// The Shortcut timeout preference, in whole seconds from
/// [`ShortcutTimeout::MIN`] to [`ShortcutTimeout::MAX`].
///
/// Stored as the bare number (`shortcut_timeout_secs = 3`). Read through a
/// wide integer and clamped, so a hand-edited value out of range - even one
/// too big for the field, or negative - loads as the nearest allowed value
/// instead of failing the whole file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "i64", into = "i64")]
pub struct ShortcutTimeout(u8);

impl ShortcutTimeout {
    pub const MIN: Self = Self(crate::consts::SHORTCUT_TIMEOUT_MIN_SECS);
    pub const MAX: Self = Self(crate::consts::SHORTCUT_TIMEOUT_MAX_SECS);
    pub const DEFAULT: Self = Self(crate::consts::SHORTCUT_TIMEOUT_DEFAULT_SECS);

    pub fn secs(self) -> u8 {
        self.0
    }

    pub fn duration(self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.0))
    }

    /// One second longer, or unchanged at [`ShortcutTimeout::MAX`].
    pub fn increase(self) -> Self {
        Self::from(i64::from(self.0) + 1)
    }

    /// One second shorter, or unchanged at [`ShortcutTimeout::MIN`].
    pub fn decrease(self) -> Self {
        Self::from(i64::from(self.0) - 1)
    }
}

impl Default for ShortcutTimeout {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Clamps into [`ShortcutTimeout::MIN`]..=[`ShortcutTimeout::MAX`].
impl From<i64> for ShortcutTimeout {
    fn from(secs: i64) -> Self {
        let clamped = secs.clamp(i64::from(Self::MIN.0), i64::from(Self::MAX.0));
        Self(u8::try_from(clamped).expect("clamped into the u8 range"))
    }
}

impl From<ShortcutTimeout> for i64 {
    fn from(timeout: ShortcutTimeout) -> Self {
        i64::from(timeout.0)
    }
}

/// The text-size preference: a percentage of the default size, always one of
/// [`TextSize::STEPS`]. `ui::text_size` turns it into the app's text scale.
///
/// Stored as the bare percentage (`text_size = 110`). A hand-edited value
/// between steps or out of range loads as the nearest step instead of
/// failing the whole file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u16", into = "u16")]
pub struct TextSize(u16);

impl TextSize {
    /// Every size, in percent: [`crate::consts::TEXT_SIZE_STEPS`].
    pub const STEPS: [u16; 8] = crate::consts::TEXT_SIZE_STEPS;
    pub const DEFAULT: Self = Self(100);
    pub const MIN: Self = Self(Self::STEPS[0]);
    pub const MAX: Self = Self(Self::STEPS[Self::STEPS.len() - 1]);

    pub fn percent(self) -> u16 {
        self.0
    }

    /// The multiplier for sizes and spacing: 1.0 at the default.
    pub fn factor(self) -> f32 {
        f32::from(self.0) / 100.
    }

    /// One step larger, or unchanged at [`TextSize::MAX`].
    pub fn increase(self) -> Self {
        Self::STEPS
            .iter()
            .find(|&&step| step > self.0)
            .map_or(self, |&step| Self(step))
    }

    /// One step smaller, or unchanged at [`TextSize::MIN`].
    pub fn decrease(self) -> Self {
        Self::STEPS
            .iter()
            .rev()
            .find(|&&step| step < self.0)
            .map_or(self, |&step| Self(step))
    }
}

impl Default for TextSize {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Snaps to the nearest step; a tie goes to the smaller one.
impl From<u16> for TextSize {
    fn from(percent: u16) -> Self {
        let nearest = Self::STEPS
            .into_iter()
            .min_by_key(|&step| step.abs_diff(percent))
            .expect("STEPS is not empty");
        Self(nearest)
    }
}

impl From<TextSize> for u16 {
    fn from(size: TextSize) -> Self {
        size.0
    }
}

/// The user's theme preference - `theme::init`/`theme::watch_window` resolve
/// `System` to whichever `ThemeMode` the OS reports, once at startup and
/// again on every live appearance change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

/// Where a pod's logs open (`logs-panel-instancing`). Stored as
/// `logs_panels = "per_pod"` or `"reuse"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogsPanels {
    /// Each pod's logs in a Logs panel of its own; opening them again focuses
    /// it.
    #[default]
    PerPod,
    /// Every pod's logs in the one Logs panel, which follows the selection.
    Reuse,
}

impl LogsPanels {
    /// The other way - what a flipped open does.
    pub fn flipped(self) -> Self {
        match self {
            LogsPanels::PerPod => LogsPanels::Reuse,
            LogsPanels::Reuse => LogsPanels::PerPod,
        }
    }
}

/// Whether desktop notifications are posted (`desktop-notifications`).
/// Stored as `desktop_notifications = "on"` or `"off"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesktopNotifications {
    /// Posted while Fernrohr isn't the active application.
    #[default]
    On,
    /// Never posted; the in-app prompts are unchanged.
    Off,
}

impl DesktopNotifications {
    /// The other value - what Toggle Desktop Notifications sets.
    pub fn toggled(self) -> Self {
        match self {
            DesktopNotifications::On => DesktopNotifications::Off,
            DesktopNotifications::Off => DesktopNotifications::On,
        }
    }
}

/// What the MCP server does when the last window closes (quiet mode, #236).
/// Stored as `background_mcp = "keep_running"` or `"stop_with_last_window"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundMcp {
    /// It keeps serving with no window open.
    #[default]
    KeepRunning,
    /// It stops, and starts again when a main window opens.
    StopWithLastWindow,
}

/// A window edge the Resource panel docks to. `ui::resource_panel` draws it;
/// this is the stored vocabulary (`resource_side = "right"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceSide {
    #[default]
    Left,
    Right,
}

/// How far back a pod's Events tab looks: events last seen within it are shown,
/// the rest counted as hidden. Stored as `pod_events_window = "1h"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PodEventsWindow {
    #[serde(rename = "15m")]
    Minutes15,
    #[default]
    #[serde(rename = "1h")]
    Hour1,
    #[serde(rename = "6h")]
    Hours6,
    #[serde(rename = "24h")]
    Hours24,
    #[serde(rename = "all")]
    All,
}

impl PodEventsWindow {
    /// Every window, shortest first.
    pub const ALL: [Self; 5] = [
        Self::Minutes15,
        Self::Hour1,
        Self::Hours6,
        Self::Hours24,
        Self::All,
    ];

    /// How far back it reaches; `None` for All.
    pub fn span(self) -> Option<std::time::Duration> {
        let minutes = match self {
            Self::Minutes15 => 15,
            Self::Hour1 => 60,
            Self::Hours6 => 6 * 60,
            Self::Hours24 => 24 * 60,
            Self::All => return None,
        };
        Some(std::time::Duration::from_secs(minutes * 60))
    }

    /// The next shorter window, or this one when it's already the shortest.
    pub fn shorter(self) -> Self {
        let at = Self::ALL
            .iter()
            .position(|window| *window == self)
            .unwrap_or(0);
        Self::ALL[at.saturating_sub(1)]
    }

    /// The next longer window, or this one when it's already All.
    pub fn longer(self) -> Self {
        let at = Self::ALL
            .iter()
            .position(|window| *window == self)
            .unwrap_or(0);
        Self::ALL[(at + 1).min(Self::ALL.len() - 1)]
    }

    /// What the selector and the empty-state wording call it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Minutes15 => "15 minutes",
            Self::Hour1 => "1 hour",
            Self::Hours6 => "6 hours",
            Self::Hours24 => "24 hours",
            Self::All => "All",
        }
    }
}

#[cfg(test)]
mod tests;
