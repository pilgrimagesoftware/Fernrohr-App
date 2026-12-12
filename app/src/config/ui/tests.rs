//! `UiConfig`'s TOML: round trips, defaults for missing keys, and names.

use super::*;

#[test]
fn round_trips_through_toml() {
    let config = UiConfig {
        theme: Theme::Dark,
        text_size: TextSize::from(120),
        resource_side: ResourceSide::Right,
        pod_events_window: PodEventsWindow::Hours6,
        shortcut_timeout_secs: ShortcutTimeout::from(7),
        logs_panels: LogsPanels::Reuse,
        background_mcp: BackgroundMcp::StopWithLastWindow,
        desktop_notifications: DesktopNotifications::Off,
        helm_path: Some("/opt/helm/bin/helm".into()),
    };
    let text = toml::to_string(&config).unwrap();
    let parsed: UiConfig = toml::from_str(&text).unwrap();
    assert_eq!(parsed, config);
}

/// #236: stored by name, and a file from before it keeps the MCP server
/// running in the background.
#[test]
fn background_mcp_is_stored_by_name_and_defaults_to_keep_running() {
    let parsed: UiConfig = toml::from_str("background_mcp = \"stop_with_last_window\"").unwrap();
    assert_eq!(parsed.background_mcp, BackgroundMcp::StopWithLastWindow);
    let old: UiConfig = toml::from_str("theme = \"dark\"").unwrap();
    assert_eq!(old.background_mcp, BackgroundMcp::KeepRunning);
}

/// `logs-panel-instancing`: stored by name, and a file from before it
/// existed opens each pod's logs in its own panel.
#[test]
fn logs_panels_is_stored_by_name_and_defaults_to_per_pod() {
    let parsed: UiConfig = toml::from_str("theme = \"dark\"\n").unwrap();
    assert_eq!(parsed.logs_panels, LogsPanels::PerPod);
    let reuse = UiConfig {
        logs_panels: LogsPanels::Reuse,
        ..UiConfig::default()
    };
    assert!(
        toml::to_string(&reuse)
            .unwrap()
            .contains("logs_panels = \"reuse\"")
    );
    let per_pod: UiConfig = toml::from_str("logs_panels = \"per_pod\"\n").unwrap();
    assert_eq!(per_pod.logs_panels, LogsPanels::PerPod);
    assert_eq!(LogsPanels::PerPod.flipped(), LogsPanels::Reuse);
    assert_eq!(LogsPanels::Reuse.flipped(), LogsPanels::PerPod);
}

#[test]
fn tolerates_unknown_fields() {
    let parsed: UiConfig = toml::from_str("theme = \"light\"\nfuture_field = 42\n").unwrap();
    assert_eq!(parsed.theme, Theme::Light);
}

#[test]
fn a_file_without_a_text_size_loads_the_default() {
    let parsed: UiConfig = toml::from_str("theme = \"dark\"\n").unwrap();
    assert_eq!(parsed.text_size, TextSize::DEFAULT);
}

#[test]
fn the_resource_side_is_stored_by_name_and_defaults_to_left() {
    let parsed: UiConfig = toml::from_str("resource_side = \"right\"\n").unwrap();
    assert_eq!(parsed.resource_side, ResourceSide::Right);
    let parsed: UiConfig = toml::from_str("theme = \"dark\"\n").unwrap();
    assert_eq!(parsed.resource_side, ResourceSide::Left);
}

#[test]
fn the_pod_events_window_is_stored_by_name_and_defaults_to_an_hour() {
    let parsed: UiConfig = toml::from_str("pod_events_window = \"6h\"\n").unwrap();
    assert_eq!(parsed.pod_events_window, PodEventsWindow::Hours6);
    let parsed: UiConfig = toml::from_str("theme = \"dark\"\n").unwrap();
    assert_eq!(parsed.pod_events_window, PodEventsWindow::Hour1);
    let text = toml::to_string(&UiConfig {
        pod_events_window: PodEventsWindow::All,
        ..UiConfig::default()
    })
    .unwrap();
    assert!(text.contains("pod_events_window = \"all\""), "{text}");
}

#[test]
fn text_size_is_stored_as_a_bare_percentage() {
    let config = UiConfig {
        theme: Theme::System,
        text_size: TextSize::from(130),
        ..UiConfig::default()
    };
    let text = toml::to_string(&config).unwrap();
    assert!(text.contains("text_size = 130"), "{text}");
}

#[test]
fn an_off_step_or_out_of_range_size_loads_as_the_nearest_step() {
    for (stored, loaded) in [(115, 110), (104, 100), (87, 85), (0, 85), (400, 150)] {
        let parsed: UiConfig = toml::from_str(&format!("text_size = {stored}\n")).unwrap();
        assert_eq!(parsed.text_size.percent(), loaded, "stored {stored}");
    }
}

#[test]
fn increase_and_decrease_walk_every_step_and_stop_at_the_bounds() {
    let mut size = TextSize::MIN;
    let mut seen = vec![size.percent()];
    while size != TextSize::MAX {
        size = size.increase();
        seen.push(size.percent());
    }
    assert_eq!(seen, TextSize::STEPS);
    assert_eq!(TextSize::MAX.increase(), TextSize::MAX);
    assert_eq!(TextSize::MIN.decrease(), TextSize::MIN);
    assert_eq!(TextSize::DEFAULT.decrease().percent(), 90);
    assert_eq!(TextSize::DEFAULT.increase().percent(), 110);
}

#[test]
fn the_default_is_100_percent_and_a_factor_of_one() {
    assert_eq!(TextSize::default().percent(), 100);
    assert_eq!(TextSize::DEFAULT.factor(), 1.0);
    assert_eq!(TextSize::MAX.factor(), 1.5);
}

#[test]
fn the_shortcut_timeout_defaults_to_three_and_is_a_bare_number() {
    let parsed: UiConfig = toml::from_str("theme = \"dark\"\n").unwrap();
    assert_eq!(parsed.shortcut_timeout_secs, ShortcutTimeout::DEFAULT);
    assert_eq!(parsed.shortcut_timeout_secs.secs(), 3);
    let config = UiConfig {
        shortcut_timeout_secs: ShortcutTimeout::from(6),
        ..UiConfig::default()
    };
    assert!(
        toml::to_string(&config)
            .unwrap()
            .contains("shortcut_timeout_secs = 6\n")
    );
}

/// Spec: "Out-of-range value in the file" - clamped, the rest kept.
#[test]
fn an_out_of_range_shortcut_timeout_clamps_and_keeps_the_rest() {
    for (written, loads) in [("30", 10), ("300", 10), ("0", 1), ("-4", 1)] {
        let parsed: UiConfig = toml::from_str(&format!(
            "theme = \"dark\"\ntext_size = 120\nshortcut_timeout_secs = {written}\n"
        ))
        .unwrap();
        assert_eq!(parsed.shortcut_timeout_secs.secs(), loads, "{written}");
        assert_eq!(parsed.theme, Theme::Dark, "{written} keeps the theme");
        assert_eq!(parsed.text_size, TextSize::from(120));
    }
}

#[test]
fn the_shortcut_timeout_steps_by_a_second_within_its_range() {
    assert_eq!(ShortcutTimeout::DEFAULT.increase().secs(), 4);
    assert_eq!(ShortcutTimeout::DEFAULT.decrease().secs(), 2);
    assert_eq!(ShortcutTimeout::MAX.increase(), ShortcutTimeout::MAX);
    assert_eq!(ShortcutTimeout::MIN.decrease(), ShortcutTimeout::MIN);
}

/// `desktop-notifications`: stored by name, and a file from before it posts
/// notifications.
#[test]
fn desktop_notifications_are_stored_by_name_and_default_to_on() {
    let old: UiConfig = toml::from_str("theme = \"dark\"\n").unwrap();
    assert_eq!(old.desktop_notifications, DesktopNotifications::On);
    let off: UiConfig = toml::from_str("desktop_notifications = \"off\"\n").unwrap();
    assert_eq!(off.desktop_notifications, DesktopNotifications::Off);
    assert_eq!(
        DesktopNotifications::On.toggled(),
        DesktopNotifications::Off
    );
    assert_eq!(
        DesktopNotifications::Off.toggled(),
        DesktopNotifications::On
    );
}
