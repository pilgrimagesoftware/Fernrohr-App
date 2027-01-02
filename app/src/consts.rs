//! Crate-wide constants: values that are a *decision* (how often to poll, how long to
//! wait) rather than a single element's layout. See `.claude/rules/rust-structure.md`.

use std::time::Duration;

mod mcp;
mod tunnel;

pub(crate) use mcp::*;
pub(crate) use tunnel::*;

/// The product name, as every window title and the About window spell it.
/// Not `env!("CARGO_PKG_NAME")`, which is the lowercase crate name `fernrohr`
/// (`window-title-and-menu` design.md Risks).
pub(crate) const APP_NAME: &str = "Fernrohr";

/// The app id every window is opened with: the Wayland `app_id` and the X11
/// `WM_CLASS`, which Linux desktops match against the installed
/// `fernrohr.desktop` (its name, and its `StartupWMClass`) to give the windows
/// that entry's name and icon and group them under it.
pub(crate) const APP_ID: &str = "fernrohr";

/// The user documentation site's current version, which Help > Fernrohr
/// Documentation opens (#361). The site is published from `docs/site`.
pub(crate) const DOCS_URL: &str = "https://pilgrimagesoftware.github.io/Fernrohr-App/latest/";

/// The macOS bundle identifier (`[package.metadata.packager]`'s `identifier`):
/// the app desktop notifications are posted as. Without it they would be
/// posted as Finder.
#[cfg(target_os = "macos")]
pub(crate) const BUNDLE_IDENTIFIER: &str = "com.pilgrimagesoftware.fernrohr";

/// How long a Helm release action's `helm` run may take before its process
/// group is killed and the run reported failed (`helm-releases` D8).
pub(crate) const HELM_ACTION_TIMEOUT: Duration = Duration::from_secs(600);

/// How many of a release's objects the Resources tab checks at once (one GET
/// each): a large chart, perhaps through a tunnel, doesn't arrive at the API
/// server as one burst its flow control would throttle.
pub(crate) const HELM_RESOURCE_CHECKS: usize = 8;

/// How long `helm version --short` may take when checking the binary.
pub(crate) const HELM_VERSION_TIMEOUT: Duration = Duration::from_secs(10);

/// How many of stderr's last lines a failed `helm` run reports.
pub(crate) const HELM_ERROR_LINES: usize = 5;

/// How long a custom resource list waits for its CRD's printer columns (#352)
/// before listing with the generic columns instead.
pub(crate) const CRD_COLUMNS_TIMEOUT: Duration = Duration::from_secs(5);

/// How long resolving the login shell's `PATH` may take before falling back.
pub(crate) const LOGIN_SHELL_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a list panel's loading or refreshing indicator waits before it
/// shows (`list-loading-indicator` D3), so a quick list never flickers one.
pub(crate) const LIST_INDICATOR_DELAY: Duration = Duration::from_millis(300);

/// How long a copy control - a copy button, a metadata chip - shows that it
/// copied (#187), its check mark and "Copied" in place of the copy icon.
pub(crate) const COPIED_FEEDBACK: Duration = Duration::from_millis(1500);

/// How long a list row flashes after a watch event adds, changes or deletes it
/// (#275) - about one k9s refresh, which keeps its change colour until the
/// next one (2 s by default). A deleted row stays drawn this long, then goes.
pub(crate) const ROW_FLASH: Duration = Duration::from_millis(1600);

/// How long a row flash stays at full strength before it starts to fade - the
/// first part of [`ROW_FLASH`], so the change is seen before it eases away.
pub(crate) const ROW_FLASH_HOLD: Duration = Duration::from_millis(500);

/// How often a list with flashing rows redraws while they fade: one timer per
/// panel, whatever the number of rows flashing.
pub(crate) const ROW_FLASH_TICK: Duration = Duration::from_millis(50);

/// The most live changes a list's store keeps for its panels to read (#275).
/// A panel that hasn't drawn since more than this many changes just misses the
/// oldest flashes; nothing else depends on the journal.
pub(crate) const ROW_FLASH_JOURNAL: usize = 512;

/// A row flash's strength at its peak: the change tone's opacity behind the
/// row's text, low enough that text and muted text keep 4.5:1 in either theme
/// (`ui::style`'s `a_flashing_row_keeps_its_text_readable`).
pub(crate) const ROW_FLASH_ALPHA: f32 = 0.22;

/// How long before an OIDC id-token's expiry it is already renewed (#188), so
/// it can't lapse between the check and the requests it authorizes.
pub(crate) const OIDC_EXPIRY_MARGIN: Duration = Duration::from_secs(60);

/// How long one request to an OIDC issuer may take, connecting included
/// (#188): discovery, then the token refresh.
pub(crate) const OIDC_ISSUER_TIMEOUT: Duration = Duration::from_secs(15);

/// `connection-status-bar` design.md decision 2: a paused connection's status bar item
/// escalates from its reason's usual color to danger once it has been paused this long.
/// A single named constant so the "arbitrary" 30 seconds (design.md's own word) is easy
/// to find and retune after real use, rather than a literal buried in `severity`.
pub(crate) const STATUS_ESCALATE_AFTER: Duration = Duration::from_secs(30);

/// #121: a pod whose last container restart finished within this window shows
/// its restart count in the bad tone (red) - it is restarting *now*, whatever its
/// total.
pub(crate) const RECENT_RESTART_WINDOW: Duration = Duration::from_secs(15 * 60);

/// #121: above this many restarts (and none recent), a pod's restart count shows
/// in the serious tone (orange) rather than the warning tone (yellow).
pub(crate) const MANY_RESTARTS: i32 = 10;

/// #150: a Logs panel following a label selector starts each container at its
/// last this many lines, as `kubectl logs -l` starts at its last 10 - a
/// workload's pods' whole histories at once would bury the live lines.
pub(crate) const LABEL_LOGS_TAIL_LINES: i64 = 100;

/// #150: at most this many containers stream into one label-following Logs
/// panel at once - a log request each - like `kubectl logs -l`'s
/// `--max-log-requests`. The panel says how many more matched.
pub(crate) const LABEL_LOGS_MAX_STREAMS: usize = 20;

/// `selector-logs`: the hues a label-following Logs panel draws its pods' tags
/// in, one per pod by its name (`logs::line::pod_colour`). Spread round the
/// wheel so neighbours differ, with no plain red, which reads as an error.
/// Each is made to meet the text contrast floor against the background.
pub(crate) const LABEL_LOGS_POD_HUES: [f32; 8] = [
    0.58, // blue
    0.33, // green
    0.08, // orange
    0.83, // magenta
    0.50, // teal
    0.13, // amber
    0.72, // violet
    0.94, // pink
];

/// `connection-status-bar` design decision 4: how often the status bar refreshes elapsed
/// time and re-checks the escalation threshold while any item it shows is not connected.
/// Idle (fully connected) windows run no timer at all, so this only ever wakes a window
/// with a problem to show.
pub(crate) const STATUS_TICK_INTERVAL: Duration = Duration::from_secs(1);

/// How often the Connections window redraws while a row shows how long a
/// client-scoped allowance has been held (security pass 2026-12-18, S1). The
/// age reads in whole minutes, so a tick every 30 s keeps it at most one
/// minute behind, and the window ticks only while such a row is listed.
pub(crate) const CONNECTIONS_AGE_TICK: Duration = Duration::from_secs(30);

/// How long ago a date may be and still read as "3 days ago" in a Helm
/// release's Overview (#572). From then on it reads as a local date.
pub(crate) const RELATIVE_DATE_LIMIT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// How often a Helm release's Overview redraws so its relative dates don't go
/// stale. They read in whole minutes at the finest, as `CONNECTIONS_AGE_TICK`'s.
pub(crate) const RELATIVE_DATE_TICK: Duration = Duration::from_secs(30);

/// `unwatchable-kinds`: how often a list panel re-lists a kind it can't watch -
/// one whose discovery has no `watch` verb, or whose list carries no
/// `resourceVersion` to start a watch from (`componentstatuses`).
pub(crate) const LIST_POLL_INTERVAL: Duration = Duration::from_secs(30);

/// How long API discovery waits for one API group before reporting it unavailable
/// (`discovery-resilience`). kube retries a 503 with a backoff that can run for
/// minutes, and the other groups' kinds wait for the slowest group, so a dead
/// aggregated API must not hold the Resource panel's list back longer than this.
pub(crate) const DISCOVERY_GROUP_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a window must stop moving or resizing before its layout is saved
/// (Fernrohr#51). A drag fires a bounds change per frame; this coalesces them
/// into one write, while keeping a kill or crash from losing the layout.
pub(crate) const BOUNDS_SAVE_DEBOUNCE: Duration = Duration::from_millis(500);

/// The Resource panel's starting width, and how far its divider may be dragged. The
/// minimum keeps kind names readable; the maximum keeps the dock usable.
pub const RESOURCE_PANEL_WIDTH: gpui_kit::Pixels = gpui_kit::px(255.);
pub const RESOURCE_PANEL_MIN_WIDTH: gpui_kit::Pixels = gpui_kit::px(180.);
pub const RESOURCE_PANEL_MAX_WIDTH: gpui_kit::Pixels = gpui_kit::px(520.);

/// The Tunnels window's starting size (centered on screen) and the smallest it may be
/// resized to: room for the tunnel list above the editor, no more.
pub const TUNNELS_WINDOW_SIZE: gpui_kit::Size<gpui_kit::Pixels> =
    gpui_kit::size(gpui_kit::px(720.), gpui_kit::px(560.));
pub const TUNNELS_WINDOW_MIN_SIZE: gpui_kit::Size<gpui_kit::Pixels> =
    gpui_kit::size(gpui_kit::px(560.), gpui_kit::px(440.));

/// The Connections window's starting size (centered on screen) and the smallest it may be
/// resized to: a few rows of holders and the row's three icon buttons.
pub const CONNECTIONS_WINDOW_SIZE: gpui_kit::Size<gpui_kit::Pixels> =
    gpui_kit::size(gpui_kit::px(720.), gpui_kit::px(480.));
pub const CONNECTIONS_WINDOW_MIN_SIZE: gpui_kit::Size<gpui_kit::Pixels> =
    gpui_kit::size(gpui_kit::px(520.), gpui_kit::px(320.));

/// The Settings window's starting size (centered on screen) and the smallest it may be
/// resized to: the sections sidebar beside a list of every command and its key.
pub const SETTINGS_WINDOW_SIZE: gpui_kit::Size<gpui_kit::Pixels> =
    gpui_kit::size(gpui_kit::px(820.), gpui_kit::px(600.));
pub const SETTINGS_WINDOW_MIN_SIZE: gpui_kit::Size<gpui_kit::Pixels> =
    gpui_kit::size(gpui_kit::px(600.), gpui_kit::px(420.));

/// `pod-configuration-tab` 5.1: a ConfigMap value longer than this many characters, or
/// spanning more than one line, is large and starts collapsed. Secret values never collapse.
pub const COLLAPSE_VALUE_OVER_CHARS: usize = 100;

/// `pod-configuration-tab` 5.1: a collapsed value shows its first line's first this-many
/// characters plus an ellipsis.
pub const COLLAPSED_VALUE_PREVIEW_CHARS: usize = 20;

/// `visual-refresh-typography-spacing` design.md: every text size, in percent of the
/// default, that Increase/Decrease Text Size and the Settings stepper step through.
/// 10% steps from 90 to 150, plus an 85% floor for dense screens. Ascending.
pub(crate) const TEXT_SIZE_STEPS: [u16; 8] = [85, 90, 100, 110, 120, 130, 140, 150];

/// `pending-chord-indicator`: the Shortcut timeout preference's range and default,
/// in whole seconds - how long a chord whose keys so far are also a whole
/// binding waits for its next key before the shorter binding runs.
pub(crate) const SHORTCUT_TIMEOUT_MIN_SECS: u8 = 1;
pub(crate) const SHORTCUT_TIMEOUT_MAX_SECS: u8 = 10;
pub(crate) const SHORTCUT_TIMEOUT_DEFAULT_SECS: u8 = 3;

/// GPUI's own wait before it flushes an ambiguous pending chord - its
/// crate-private `PENDING_INPUT_TIMEOUT` in gpui 0.3.0, which can't be read
/// from here. The status bar pauses that timer for the rest of the preference
/// and lets this much run out at the end, so the total is the preference. A test
/// pins the total wait, so a GPUI release that changes this fails it.
pub(crate) const GPUI_PENDING_INPUT_TIMEOUT: Duration = Duration::from_secs(1);

/// The frame and data roles' size at 100% text size: the rem every window uses,
/// gpui-component's own default, which every size the app used before the
/// text-size preference is relative to.
pub(crate) const DEFAULT_FONT_SIZE: f32 = 16.;
/// The code role's size at 100% text size: gpui-component's default mono size.
pub(crate) const DEFAULT_MONO_FONT_SIZE: f32 = 13.;

/// `resource-kind-icons`: how many device sizes the kind-icon raster cache keeps
/// at once (`ui::icon::element`). Three roles (text, small, header) on 1x and 2x
/// displays are six sizes in steady use; twice that leaves room for a text-size
/// change's new sizes before the old ones age out. Asking for one more size
/// releases the oldest.
pub(crate) const ICON_RASTER_SIZES: usize = 12;

/// How often a pod's Events tab re-checks its time window, so events age out of
/// it while the panel sits open (`pod-events-time-window` D2).
pub(crate) const POD_EVENTS_WINDOW_TICK: Duration = Duration::from_secs(60);

/// How long a quick look's selection must rest on a pod before the popover
/// restarts its event watch there, so scanning with Up/Down doesn't churn a
/// watch per row (`pod-quick-look` D2). The pod's fields follow at once.
pub(crate) const QUICK_LOOK_EVENTS_DEBOUNCE: Duration = Duration::from_millis(250);

/// The quick look's width bounds (`0-quick-look-layout`): as wide as its
/// fields need, at least `QUICK_LOOK_MIN_WIDTH`, and at most this share of the
/// window, itself capped at `QUICK_LOOK_MAX_WIDTH` - a long value past that
/// ellipsizes rather than widening the popover off the window.
pub(crate) const QUICK_LOOK_MIN_WIDTH: f32 = 320.;
pub(crate) const QUICK_LOOK_MAX_WIDTH: f32 = 720.;
pub(crate) const QUICK_LOOK_MAX_WIDTH_FRACTION: f32 = 0.6;

/// How often a Terminating pod's detail panel re-renders, so its grace period
/// counts down by the second (`live-detail-panels`).
pub(crate) const TERMINATING_COUNTDOWN_TICK: Duration = Duration::from_secs(1);

/// How opaque a detail panel draws a deleted object's last known state, kept
/// on screen below its "deleted at" banner (`live-detail-panels`).
pub(crate) const STALE_OPACITY: f32 = 0.6;

/// How many chunks of typed input may wait for the shell's stdin before the
/// terminal refuses more - room for a paste or a burst of keys, not a log.
pub(crate) const EXEC_INPUT_QUEUE: usize = 256;
/// How long a shell's terminal size must hold before it is sent to the
/// container (`embedded-exec-terminal` decision 1): a drag that resizes the
/// panel many times sends only the size it ends at.
pub(crate) const EXEC_RESIZE_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(120);
/// How long a shell's exit status may take to arrive once its output has
/// ended. A connection that drops uncleanly may never deliver one; past this
/// the session ends as a lost connection rather than staying "running".
pub(crate) const EXEC_STATUS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
/// How long a note about refused input stays under the shell.
pub(crate) const EXEC_INPUT_NOTICE: std::time::Duration = std::time::Duration::from_secs(4);

/// A port-forward started from a resource row (`k9s-remaining-keybindings` 4):
/// how often its Pod is checked to still be Running, and how a failed check
/// backs off before trying again - the SSH tunnels' own pace.
pub(crate) const PORT_FORWARD_HEALTH_CHECK_INTERVAL: Duration = Duration::from_secs(10);
pub(crate) const PORT_FORWARD_BACKOFF_INITIAL: Duration = Duration::from_secs(1);
pub(crate) const PORT_FORWARD_BACKOFF_MAX: Duration = Duration::from_secs(30);

/// A watch whose stream keeps failing (network, a 5xx) logs its first failure and then
/// every this-many after, so a watch failing forever says so without flooding the log.
pub(crate) const WATCH_ERROR_LOG_EVERY: u32 = 20;

/// How long a port-forward's accept loop waits after the listener fails to
/// accept (out of file descriptors, say) before trying again, so a lasting
/// failure doesn't spin and flood the log.
pub(crate) const PORT_FORWARD_ACCEPT_ERROR_PAUSE: Duration = Duration::from_millis(100);

/// `config::saved_layouts::slugify`'s filename stem for a display name that
/// slugifies to nothing (all punctuation, or non-ASCII with no ASCII
/// fallback) - `saved-panel-layouts` design.md D2.
pub(crate) const SAVED_LAYOUT_PLACEHOLDER_STEM: &str = "layout";

/// `SavedLayout.version`: bumped on a breaking change to its on-disk shape
/// (`saved-panel-layouts` design.md D2).
pub(crate) const SAVED_LAYOUT_SCHEMA_VERSION: u32 = 1;

/// #186: how tall a Node detail panel's embedded Pods table draws, below its
/// fields - the table scrolls within this, rather than growing the whole
/// detail view with the node's pod count.
pub(crate) const NODE_PODS_REGION_HEIGHT: gpui_kit::Pixels = gpui_kit::px(320.);

/// How long quitting waits for desktop notifications still up to be withdrawn
/// (`desktop-notifications` D1) before it goes on without them.
pub(crate) const NOTIFY_QUIT_FLUSH: Duration = Duration::from_millis(500);

/// How long the notification worker waits for macOS's answer to the first
/// request for permission to post (`desktop-notifications` D4): a stored
/// answer comes back at once, while a user reading the permission prompt
/// mustn't hold up the posts and withdrawals queued behind it.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // read only by the macOS backend
pub(crate) const NOTIFY_AUTHORIZATION_WAIT: Duration = Duration::from_secs(1);

/// How long a credential refresh after a 401 may run before Fernrohr posts
/// that the context needs the user to sign in (`desktop-notifications` D6): an
/// exec plugin waiting for a browser sign-in blocks rather than failing.
pub(crate) const REAUTH_NOTIFY_AFTER: Duration = Duration::from_secs(10);

/// `app-logging`: name of the application log file inside the per-user log directory.
pub(crate) const LOG_FILE_NAME: &str = "fernrohr.log";

/// `app-logging`: the most lines `app_log::read_tail` returns.
pub(crate) const LOG_TAIL_LINES: usize = 200;

/// `app-logging`: the most bytes `app_log::read_tail` reads from the end of the log.
pub(crate) const LOG_TAIL_BYTES: usize = 24 * 1024;

/// `report-issue`: the Report Issue window's starting size, roomy enough for
/// the form without scrolling.
pub(crate) const REPORT_WINDOW_SIZE: gpui_kit::Size<gpui_kit::Pixels> =
    gpui_kit::size(gpui_kit::px(560.), gpui_kit::px(720.));

/// `report-issue`: the smallest the Report Issue window can be made.
pub(crate) const REPORT_WINDOW_MIN_SIZE: gpui_kit::Size<gpui_kit::Pixels> =
    gpui_kit::size(gpui_kit::px(420.), gpui_kit::px(480.));

/// `report-issue`: how many screenshots a report can name.
pub(crate) const REPORT_MAX_SCREENSHOTS: usize = 5;

/// How many objects a bulk action (`bulk-select-list-actions`) sends requests
/// for at once: enough that a large batch doesn't crawl, few enough that it
/// doesn't burst the API server's rate limit.
pub(crate) const BULK_CONCURRENCY: usize = 4;

/// The most Logs panels bulk View Logs opens without asking first.
pub(crate) const BULK_LOGS_WITHOUT_CONFIRM: usize = 5;

/// How long bulk Drain waits for one pod's eviction. The client retries a
/// refused eviction - a PodDisruptionBudget allowing no disruption answers 429 -
/// with backoff for minutes, as `kubectl drain` keeps retrying; past this the pod
/// is reported as not evicted, so the rest of the batch isn't held up.
pub(crate) const BULK_EVICTION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// The exec library's file, in the preference directory
/// (`exec-command-library`).
pub(crate) const EXEC_LIBRARY_FILE: &str = "exec-library.toml";

/// The Exec Library window's starting and smallest sizes.
pub(crate) const EXEC_LIBRARY_WINDOW_SIZE: gpui_kit::Size<gpui_kit::Pixels> =
    gpui_kit::size(gpui_kit::px(720.), gpui_kit::px(520.));
pub(crate) const EXEC_LIBRARY_WINDOW_MIN_SIZE: gpui_kit::Size<gpui_kit::Pixels> =
    gpui_kit::size(gpui_kit::px(480.), gpui_kit::px(320.));

/// The most a Helm release's payload may decompress to (helm-releases D2). A
/// real release is a few hundred KiB at most; past this the payload is refused
/// as unreadable, so a hostile Secret can't exhaust memory.
pub(crate) const HELM_RELEASE_MAX_DECODED_BYTES: u64 = 32 * 1024 * 1024;

/// How much of a failed credential plugin's stderr a connection failure or
/// error panel shows (`k8s::error::credential_plugin_failure`), in characters:
/// enough for its own explanation ("run `<tool> login`"), not a dump.
pub(crate) const CREDENTIAL_PLUGIN_STDERR_LIMIT: usize = 1000;

/// How deep `k8s::error::credential_plugin_failure` follows an error's
/// `source()` chain looking for the auth layer's error. Real chains are a few
/// links long; the cap stops a cyclic `source()` from looping forever.
pub(crate) const ERROR_SOURCE_DEPTH_LIMIT: usize = 32;

/// The column chooser's width, in pixels: room for its four buttons, each with
/// its key, on one line, on Linux too, where key names are longest.
pub(crate) const COLUMN_CHOOSER_WIDTH: f32 = 680.;

/// How tall the column chooser's list may grow, in pixels, before it scrolls.
/// The longest built-in list fits; a custom resource may have more columns.
pub(crate) const COLUMN_CHOOSER_LIST_HEIGHT: f32 = 360.;

#[cfg(test)]
mod tests {
    /// The checked-in desktop entry groups windows by the app id they open with.
    #[test]
    fn the_desktop_entry_matches_the_window_app_id() {
        let entry = include_str!("../assets/linux/fernrohr.desktop");
        assert!(
            entry
                .lines()
                .any(|line| line == format!("StartupWMClass={}", super::APP_ID)),
            "fernrohr.desktop's StartupWMClass must be {}",
            super::APP_ID
        );
    }
}
