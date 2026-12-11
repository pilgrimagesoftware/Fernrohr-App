//! The Settings window: `settings.open` (Settings…, `cmd-,`, the App menu), a
//! single-instance window with a tab per section across the top ([`tabs`]):
//! Keyboard Shortcuts ([`shortcuts`], with the Shortcut Timeout above the
//! list), Appearance ([`appearance`]: Text Size and the theme), Panels, Layouts,
//! Agent Access, Notifications ([`notifications`]: the desktop notifications
//! switch) and Tools ([`tools`]: the `helm` path). Later settings join the tabs rather than each opening a
//! window of its own. Each section groups its controls in titled cards, with
//! hints in the data font ([`card`]).
//!
//! The tabs are buttons - Tab reaches them, Enter or Space shows the section -
//! and Next Tab and Previous Tab step through them. Each Show <section> is a
//! palette command while the window has focus, with no default key: a plain
//! `cmd-<digit>` would tie with the global show-panel keys. Showing a section
//! moves focus into it, so the next Tab reaches its first control.

use crate::command::{Command, CommandRegistry, MenuSlot};
use crate::consts::{SETTINGS_WINDOW_MIN_SIZE, SETTINGS_WINDOW_SIZE};
use gpui_kit::component::{ActiveTheme as _, Root};
use gpui_kit::*;

mod agent_access;
mod appearance;
mod card;
mod layouts;
mod notifications;
mod panels;
mod recorder;
mod rows;
mod shortcut_timeout;
pub mod shortcuts;
mod tabs;
#[cfg(test)]
mod tests;
mod text_size;
pub(crate) mod tools;

pub use shortcuts::ShortcutsSection;

actions!(
    settings,
    [
        OpenSettings,
        ShowKeyboardShortcuts,
        ShowAppearance,
        ShowPanels,
        ShowLayouts,
        ShowAgentAccess,
        ShowNotifications,
        ShowTools,
        OpenAgentAccess
    ]
);

/// The window's key context: where the section commands are bound.
pub(crate) const KEY_CONTEXT: &str = "SettingsWindow";

/// Which section the window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    KeyboardShortcuts,
    Appearance,
    /// Where panels open: a pod's logs in its own or the shared Logs panel.
    Panels,
    /// Lists and removes saved panel layouts (`saved-panel-layouts` design.md
    /// D7). Renaming stays in the saved layouts picker.
    Layouts,
    /// How to register Fernrohr with an agent harness over MCP
    /// (`agent-mcp`), each command copyable.
    AgentAccess,
    /// Whether desktop notifications are posted (`desktop-notifications`).
    Notifications,
    /// External programs Fernrohr runs: the `helm` Helm actions use.
    Tools,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Section::KeyboardShortcuts => "Keyboard Shortcuts",
            Section::Appearance => "Appearance",
            Section::Panels => "Panels",
            Section::Layouts => "Layouts",
            Section::AgentAccess => "Agent Access",
            Section::Notifications => "Notifications",
            Section::Tools => "Tools",
        }
    }

    /// The section's tab's element id.
    pub(crate) fn button_id(self) -> &'static str {
        match self {
            Section::KeyboardShortcuts => "settings-section-shortcuts",
            Section::Appearance => "settings-section-appearance",
            Section::Panels => "settings-section-panels",
            Section::Layouts => "settings-section-layouts",
            Section::AgentAccess => "settings-section-agent-access",
            Section::Notifications => "settings-section-notifications",
            Section::Tools => "settings-section-tools",
        }
    }

    /// The debug selector of the section's tab's title, for layout tests.
    pub(crate) fn label_selector(self) -> &'static str {
        match self {
            Section::KeyboardShortcuts => "settings-section-shortcuts-label",
            Section::Appearance => "settings-section-appearance-label",
            Section::Panels => "settings-section-panels-label",
            Section::Layouts => "settings-section-layouts-label",
            Section::AgentAccess => "settings-section-agent-access-label",
            Section::Notifications => "settings-section-notifications-label",
            Section::Tools => "settings-section-tools-label",
        }
    }
}

/// Registers Settings… and the Keyboard Shortcuts section's own commands.
pub fn register_commands(registry: &mut CommandRegistry) {
    registry.register(Command {
        id: "settings.open",
        title: "Settings…",
        default_binding: "cmd-,",
        context: None,
        action: Box::new(OpenSettings),
        menu: Some(MenuSlot::App),
    });
    for (id, title, default_binding, action) in [
        (
            "settings.show_shortcuts",
            "Settings: Show Keyboard Shortcuts",
            "",
            Box::new(ShowKeyboardShortcuts) as Box<dyn Action>,
        ),
        (
            "settings.show_appearance",
            "Settings: Show Appearance",
            "",
            Box::new(ShowAppearance),
        ),
        (
            "settings.show_panels",
            "Settings: Show Panels",
            "",
            Box::new(ShowPanels),
        ),
        (
            "settings.show_layouts",
            "Settings: Show Layouts",
            "",
            Box::new(ShowLayouts),
        ),
        (
            "settings.show_agent_access",
            "Settings: Show Agent Access",
            "",
            Box::new(ShowAgentAccess),
        ),
        (
            "settings.show_notifications",
            "Settings: Show Notifications",
            "",
            Box::new(ShowNotifications),
        ),
        (
            "settings.show_tools",
            "Settings: Show Tools",
            "",
            Box::new(ShowTools),
        ),
    ] {
        registry.register(Command {
            id,
            title,
            default_binding,
            context: Some(KEY_CONTEXT),
            action,
            menu: None,
        });
    }
    // From anywhere, with Settings open or not: the status menu's "MCP…"
    // (quiet mode, #236) and the palette.
    registry.register(Command {
        id: OPEN_AGENT_ACCESS_COMMAND_ID,
        title: "Open MCP Settings\u{2026}",
        default_binding: "",
        context: None,
        action: Box::new(OpenAgentAccess),
        menu: None,
    });
    tabs::register_commands(registry);
    shortcuts::register_commands(registry);
}

/// The command opening Settings at Agent Access, where the MCP server's
/// setting and agent setup are.
pub const OPEN_AGENT_ACCESS_COMMAND_ID: &str = "settings.open_agent_access";

/// The app-wide handler and the section's raw ↑/↓ bindings. Called once at
/// startup, next to the other windows' handlers.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenSettings, cx: &mut App| open_or_focus(cx));
    cx.on_action(|_: &OpenAgentAccess, cx: &mut App| open_at(Section::AgentAccess, cx));
    cx.bind_keys(shortcuts::list_bindings());
}

/// Opens Settings (or brings it forward) showing `section` - for a command
/// elsewhere that sends the user to one.
pub(crate) fn open_at(section: Section, cx: &mut App) {
    open_or_focus(cx);
    // After `open_or_focus`, which may itself defer bringing the window up.
    cx.defer(move |cx| {
        let Some(handle) = cx
            .try_global::<SettingsWindowHandle>()
            .and_then(|handle| handle.0)
        else {
            return;
        };
        let _ = handle.update(cx, |root, window, cx| {
            if let Ok(view) = root.view().clone().downcast::<SettingsWindow>() {
                view.update(cx, |this, cx| this.show(section, window, cx));
            }
        });
    });
}

/// The one Settings window, if open.
struct SettingsWindowHandle(Option<WindowHandle<Root>>);

impl Global for SettingsWindowHandle {}

/// Opens the Settings window, or brings the open one to the front - the
/// Tunnels window's single-instance pattern.
pub fn open_or_focus(cx: &mut App) {
    if let Some(handle) = cx
        .try_global::<SettingsWindowHandle>()
        .and_then(|handle| handle.0)
        && cx.windows().contains(&handle.into())
    {
        // Deferred: `cmd-,` pressed in the Settings window itself runs while that
        // window is mid-update, where updating it again would fail - and falling
        // through would open a second one.
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, _| window.activate_window());
        });
        return;
    }
    let Ok((window, _)) = gpui_kit::open_window(
        WindowOptions {
            app_id: Some(crate::consts::APP_ID.into()),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                SETTINGS_WINDOW_SIZE,
                cx,
            ))),
            window_min_size: Some(SETTINGS_WINDOW_MIN_SIZE),
            ..Default::default()
        },
        cx,
        |window, cx| {
            crate::ui::theme::watch_window(window, cx);
            let view = cx.new(|cx| SettingsWindow::new(window, cx));
            let focus = view.read(cx).shortcuts.read(cx).list_focus();
            window.focus(&focus, cx);
            view
        },
    )
    .inspect_err(|error| log::warn!("couldn't open the settings window: {error}")) else {
        return;
    };
    let handle = window
        .downcast::<Root>()
        .expect("gpui_kit::open_window roots every window in a Root");
    let _ = handle.update(cx, |_, window, cx| {
        window.on_window_should_close(cx, |_, cx| {
            cx.set_global(SettingsWindowHandle(None));
            true
        });
    });
    cx.set_global(SettingsWindowHandle(Some(handle)));
}

/// Test-only: the section the open Settings window shows, if one is open.
#[cfg(test)]
pub(crate) fn test_shown_section(cx: &mut App) -> Option<Section> {
    let handle = test_window(cx)?;
    handle
        .update(cx, |root, _window, cx| {
            root.view()
                .clone()
                .downcast::<SettingsWindow>()
                .ok()
                .map(|view| view.read(cx).section())
        })
        .ok()
        .flatten()
}

/// Test-only: the open Settings window, if any.
#[cfg(test)]
fn test_window(cx: &App) -> Option<WindowHandle<Root>> {
    cx.try_global::<SettingsWindowHandle>()?.0
}

pub struct SettingsWindow {
    shortcuts: Entity<ShortcutsSection>,
    tools: Entity<tools::ToolsSection>,
    section: Section,
    /// The Appearance section's own focus, where showing it puts focus.
    appearance_focus: FocusHandle,
    /// The Panels section's, likewise.
    panels_focus: FocusHandle,
    /// The Layouts section's, likewise.
    layouts_focus: FocusHandle,
    /// The Agent access section's, likewise.
    agent_access_focus: FocusHandle,
    /// The Notifications section's, likewise.
    notifications_focus: FocusHandle,
    /// The saved layouts the Layouts section shows, read off the main thread
    /// (`layouts::LayoutsCache`) - never by rendering.
    layouts: layouts::LayoutsCache,
}

impl SettingsWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // A save, rename or removal anywhere re-reads the list while the
        // Layouts section is the one shown; the next show re-reads it anyway.
        cx.observe_global::<crate::util::shell::SavedLayoutsChanged>(|this: &mut Self, cx| {
            if this.section == Section::Layouts {
                this.reload_layouts(cx);
            }
        })
        .detach();
        Self {
            shortcuts: cx.new(|cx| ShortcutsSection::new(window, cx)),
            tools: cx.new(|cx| tools::ToolsSection::new(window, cx)),
            section: Section::default(),
            appearance_focus: cx.focus_handle(),
            panels_focus: cx.focus_handle(),
            layouts_focus: cx.focus_handle(),
            agent_access_focus: cx.focus_handle(),
            notifications_focus: cx.focus_handle(),
            layouts: layouts::LayoutsCache::default(),
        }
    }

    /// Shows `section` and puts focus in it: the shortcuts list, or the top of
    /// the Appearance section, so Tab goes on to its first control.
    fn show(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        self.section = section;
        match section {
            Section::KeyboardShortcuts => {
                let focus = self.shortcuts.read(cx).list_focus();
                window.focus(&focus, cx);
            }
            Section::Appearance => window.focus(&self.appearance_focus, cx),
            Section::Panels => window.focus(&self.panels_focus, cx),
            Section::Layouts => {
                window.focus(&self.layouts_focus, cx);
                self.reload_layouts(cx);
            }
            Section::AgentAccess => window.focus(&self.agent_access_focus, cx),
            Section::Notifications => window.focus(&self.notifications_focus, cx),
            // Straight into the one field, ready to type a path.
            Section::Tools => {
                let focus = self.tools.read(cx).field_focus(cx);
                window.focus(&focus, cx);
            }
        }
        cx.notify();
    }

    /// Test-only: the section shown.
    #[cfg(test)]
    pub(crate) fn section(&self) -> Section {
        self.section
    }

    /// Test-only: the Keyboard Shortcuts section.
    #[cfg(test)]
    fn shortcuts(&self) -> Entity<ShortcutsSection> {
        self.shortcuts.clone()
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let space = crate::ui::space::spacing(cx);
        let content = match self.section {
            Section::KeyboardShortcuts => div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                // Inset like the Shortcuts list below it, whose own top inset
                // is the gap between the two.
                .child(
                    div().px(space.panel_inset).pt(space.panel_inset).child(
                        card::card("Two-key shortcuts", cx)
                            .child(shortcut_timeout::row(cx))
                            .child(card::hint(
                                "How long a key that starts a longer shortcut, and is a \
                                 shortcut itself, waits for the next key.",
                                cx,
                            )),
                    ),
                )
                .child(div().flex_1().min_h_0().child(self.shortcuts.clone()))
                .into_any_element(),
            Section::Appearance => div()
                .flex_1()
                .min_w_0()
                .track_focus(&self.appearance_focus)
                .child(appearance::section(window, cx))
                .into_any_element(),
            Section::Panels => div()
                .flex_1()
                .min_w_0()
                .track_focus(&self.panels_focus)
                .child(panels::section(cx))
                .into_any_element(),
            Section::Layouts => div()
                .flex_1()
                .min_w_0()
                .track_focus(&self.layouts_focus)
                .child(layouts::section(&self.layouts, cx))
                .into_any_element(),
            Section::AgentAccess => div()
                .id("settings-agent-access")
                .flex_1()
                .min_w_0()
                .overflow_y_scroll()
                .track_focus(&self.agent_access_focus)
                .child(agent_access::section(window, cx))
                .into_any_element(),
            Section::Notifications => div()
                .flex_1()
                .min_w_0()
                .track_focus(&self.notifications_focus)
                .child(notifications::section(cx))
                .into_any_element(),
            Section::Tools => div()
                .flex_1()
                .min_w_0()
                .child(self.tools.clone())
                .into_any_element(),
        };
        div()
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(|this, _: &ShowKeyboardShortcuts, window, cx| {
                this.show(Section::KeyboardShortcuts, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowAppearance, window, cx| {
                this.show(Section::Appearance, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowPanels, window, cx| {
                this.show(Section::Panels, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowLayouts, window, cx| {
                this.show(Section::Layouts, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowAgentAccess, window, cx| {
                this.show(Section::AgentAccess, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowNotifications, window, cx| {
                this.show(Section::Notifications, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &ShowTools, window, cx| {
                    this.show(Section::Tools, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &tabs::NextTab, window, cx| {
                this.show(this.section.stepped(1), window, cx)
            }))
            .on_action(cx.listener(|this, _: &tabs::PreviousTab, window, cx| {
                this.show(this.section.stepped(-1), window, cx)
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.tab_bar(cx))
            .child(div().flex_1().min_h_0().flex().child(content))
    }
}
