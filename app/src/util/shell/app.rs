//! The shell's actions and commands, and app start-up: registering every command, binding the keymap, installing the menus and restore hooks.

use super::*;

actions!(
    shell,
    [
        NewWindow,
        ToggleCommandPalette,
        SetContextTunnel,
        SaveLayout,
        ManageLayouts
    ]
);

/// Last known geometry of every window that has closed this run, keyed by
/// `WindowId`. Populated from each window's `on_window_should_close` hook,
/// since under `QuitMode::LastWindowClosed` the app-quit callback fires only
/// after every window is already gone - `cx.windows()` is empty by then, so
/// geometry has to be captured on the way out rather than read at quit time.
#[derive(Default)]
pub(super) struct ClosedWindowLayouts(pub(super) HashMap<WindowId, WindowLayout>);

impl Global for ClosedWindowLayouts {}

/// Where [`init`] was told to persist the workspace, for saves that happen
/// before quit (see [`super::persist::schedule_save`]).
pub(super) struct WorkspacePath(pub(super) PathBuf);

impl Global for WorkspacePath {}

/// The save [`super::persist::schedule_save`] has pending. Replacing it drops,
/// and so cancels, the previous one - that is the debounce.
pub(super) struct PendingSave {
    /// Held only so dropping it cancels the save.
    pub(super) _task: Task<()>,
}

impl Global for PendingSave {}

pub(super) struct SavedDockLayouts(pub(super) crate::config::dock_layouts::DockLayouts);

impl Global for SavedDockLayouts {}

/// Where saved layouts are read from and written to
/// (`saved_layouts::layouts_dir`): `state_dir()/layouts/` in production,
/// overridden with a temp directory in tests (mirroring [`WorkspacePath`])
/// so no test ever touches the real state directory.
pub(super) struct SavedLayoutsDir(pub(super) PathBuf);

impl Global for SavedLayoutsDir {}

pub const NEW_WINDOW_COMMAND_ID: &str = "shell.new_window";
pub const NEW_WINDOW_DEFAULT_BINDING: &str = "cmd-n";
pub const TOGGLE_PALETTE_COMMAND_ID: &str = "shell.toggle_command_palette";
pub const TOGGLE_PALETTE_DEFAULT_BINDING: &str = "cmd-shift-p";
pub const SET_CONTEXT_TUNNEL_COMMAND_ID: &str = "context.set_tunnel";
pub const SET_CONTEXT_TUNNEL_DEFAULT_BINDING: &str = "cmd-shift-b";
/// `saved-panel-layouts` design.md D4's table says `cmd-shift-s`; this
/// codebase spells a cross-platform modified key as `secondary-...`
/// (`secondary-enter`, `secondary-backspace`) rather than the macOS-only
/// `cmd-`, so the registered default is `secondary-shift-s` instead. No
/// other registered command uses `secondary-shift-s` at all (checked by
/// reading every `default_binding` in the registry), so it collides with
/// nothing regardless of scope; `keymap::conflicts` is still the
/// authoritative, context-aware check `tasks.md` 7.1 runs over the full
/// registry.
pub const SAVE_LAYOUT_COMMAND_ID: &str = "layouts.save";
pub const SAVE_LAYOUT_DEFAULT_BINDING: &str = "secondary-shift-s";
/// design.md D4's table: `cmd-shift-o`, spelled cross-platform like
/// [`SAVE_LAYOUT_DEFAULT_BINDING`] above.
pub const MANAGE_LAYOUTS_COMMAND_ID: &str = "layouts.manage";
pub const MANAGE_LAYOUTS_DEFAULT_BINDING: &str = "secondary-shift-o";
/// The key context active while a window shows a connected workspace (its
/// dock, Resource panel and status bar) rather than the cluster picker -
/// `render.rs` tags the workspace body with it, where `layouts.save`'s
/// handler also lives, so commands that only make sense in a connected
/// workspace can be scoped to it.
pub(super) const WORKSPACE_KEY_CONTEXT: &str = "Workspace";

pub fn default_workspace_path() -> PathBuf {
    paths::state_dir().join("workspace.toml")
}

pub fn default_dock_layouts_path() -> PathBuf {
    paths::state_dir().join("dock-layouts.json")
}

/// Where saved layouts live absent a test override (`saved_layouts::
/// layouts_dir`): `state_dir()/layouts/` (`saved-panel-layouts` design.md D2).
pub fn default_saved_layouts_dir() -> PathBuf {
    paths::state_dir().join("layouts")
}

/// The commands this module contributes to the app-wide [`CommandRegistry`].
/// Built here (next to the actions they wrap) rather than centrally, so a
/// command's metadata lives beside the action it dispatches.
pub fn register_commands(registry: &mut CommandRegistry) {
    registry.register(Command {
        id: NEW_WINDOW_COMMAND_ID,
        title: "New Window",
        default_binding: NEW_WINDOW_DEFAULT_BINDING,
        context: None,
        action: Box::new(NewWindow),
        menu: Some(crate::command::MenuSlot::Window),
    });
    registry.register(Command {
        id: TOGGLE_PALETTE_COMMAND_ID,
        title: "Command Palette",
        default_binding: TOGGLE_PALETTE_DEFAULT_BINDING,
        context: None,
        action: Box::new(ToggleCommandPalette),
        menu: Some(crate::command::MenuSlot::View(
            crate::command::ViewGroup::Palette,
        )),
    });
    registry.register(Command {
        id: SET_CONTEXT_TUNNEL_COMMAND_ID,
        title: "Set Tunnel for Context",
        default_binding: SET_CONTEXT_TUNNEL_DEFAULT_BINDING,
        context: None,
        action: Box::new(SetContextTunnel),
        menu: Some(crate::command::MenuSlot::Context(
            crate::command::ContextGroup::Tunnels,
        )),
    });
    registry.register(Command {
        id: SAVE_LAYOUT_COMMAND_ID,
        title: "Save Panel Layout…",
        default_binding: SAVE_LAYOUT_DEFAULT_BINDING,
        // Not context-gated, so it can sit in the Window menu (a menu item is
        // built once at startup). Its handler is on the workspace body, not
        // the window root, so from the cluster picker nothing handles it:
        // the menu item shows disabled (`is_action_available`, which asks
        // the focus path for a handler) and the key does nothing.
        context: None,
        action: Box::new(SaveLayout),
        menu: Some(crate::command::MenuSlot::Window),
    });
    registry.register(Command {
        id: MANAGE_LAYOUTS_COMMAND_ID,
        title: "Saved Layouts…",
        default_binding: MANAGE_LAYOUTS_DEFAULT_BINDING,
        // Available from both window modes (design.md D4's table), unlike
        // `layouts.save` above - so `context: None` rather than
        // `WORKSPACE_KEY_CONTEXT`.
        context: None,
        action: Box::new(ManageLayouts),
        menu: Some(crate::command::MenuSlot::Window),
    });
    crate::ui::picker::register_commands(registry);
    crate::ui::picker::saved_layouts::register_commands(registry);
    crate::ui::menu::register_commands(registry);
    nav::register_commands(registry);
    tunnels::register_commands(registry);
    crate::ui::connections::register_commands(registry);
    crate::k8s::resource::pods::register_commands(registry);
    crate::util::logs::register_commands(registry);
    crate::ui::panel::arrange::register_commands(registry);
    crate::ui::namespace_jump::register_commands(registry);
    crate::util::key_hints::register_commands(registry);
    crate::k8s::resource::pod_detail::register_commands(registry);
    crate::ui::link::register_commands(registry);
    crate::ui::status_bar::register_commands(registry);
    crate::ui::exec_library::commands::register_commands(registry);
    crate::ui::bulk::register_commands(registry);
    crate::ui::kind_actions::register_commands(registry);
    crate::ui::add_context_window::register_commands(registry);
    crate::ui::theme::register_commands(registry);
    crate::k8s::resource::object_detail::register_commands(registry);
    crate::k8s::resource::object_list::register_commands(registry);
    crate::k8s::resource::events_browser::register_commands(registry);
    crate::k8s::resource::helm::list::register_commands(registry);
    crate::k8s::resource::helm::detail::register_commands(registry);
    crate::k8s::resource::helm::actions::register_commands(registry);
    crate::ui::placeholder::register_commands(registry);
    crate::ui::namespace_sets::register_commands(registry);
    crate::ui::table_fit::register_commands(registry);
    crate::ui::resource_panel::register_commands(registry);
    crate::ui::panel::focus::register_commands(registry);
    crate::ui::panel::tabs::register_commands(registry);
    crate::ui::panel::tab_menu::register_commands(registry);
    crate::ui::settings::register_commands(registry);
    crate::ui::text_size::register_commands(registry);
    crate::ui::shortcut_timeout::register_commands(registry);
    crate::ui::logs_panels::register_commands(registry);
    crate::ui::background_mcp::register_commands(registry);
    crate::ui::desktop_notifications::register_commands(registry);
    crate::ui::help::register_commands(registry);
    crate::ui::report_issue::register_commands(registry);
    crate::ui::confirm_dialog::register_commands(registry);
    crate::ui::manual_tunnel::register_commands(registry);
    crate::ui::agent_setup::register_commands(registry);
    crate::ui::list_sort::register_commands(registry);
    crate::ui::list_columns::commands::register_commands(registry);
}

/// Builds the command registry, binds its commands' actions - each to
/// `keymap_path`'s override if it has one, otherwise its default - stores
/// the registry as a global so [`MainWindow`] can build palette items from
/// it, and arranges for the workspace to be persisted at `workspace_path`
/// when the app is about to quit (see [`save`]).
pub fn init(cx: &mut App, workspace_path: PathBuf, keymap_path: &Path) {
    let mut registry = CommandRegistry::new();
    register_commands(&mut registry);
    let keymap = keymap::load(keymap_path, &registry);

    // Every registered command, from the registry itself - not a hand-kept list,
    // which is how `tunnels.manage` ended up with a menu item but no key.
    let bindings = keymap::bindings(&registry, &keymap, cx);
    cx.bind_keys(bindings);
    // Kept for the keybindings editor, which edits it live (`keymap::apply`).
    cx.set_global(keymap::LiveKeymap::new(keymap_path.to_path_buf(), keymap));
    cx.bind_keys(crate::ui::resource_panel::panel_bindings());
    let tab_bindings = crate::ui::panel::focus::tab_bindings(cx);
    cx.bind_keys(tab_bindings);
    cx.bind_keys(crate::ui::list_keys::bindings(&[
        crate::k8s::resource::object_list::LIST_KEY_CONTEXT,
        crate::k8s::resource::pods::PANEL_KEY_CONTEXT,
        crate::k8s::resource::helm::list::LIST_KEY_CONTEXT,
        crate::ui::list_columns::commands::CHOOSER_LIST_KEY_CONTEXT,
    ]));
    super::panel_focus::register_unfocused_fallbacks(cx);
    crate::ui::settings::init(cx);
    crate::ui::key_hint_row::init(cx);
    crate::ui::exec_library::window::init(cx);
    crate::tunnel::manual::ManualConfirmations::init(cx);
    crate::ui::manual_tunnel::register_handler(cx);
    crate::ui::text_size::register_handlers(cx);
    crate::ui::shortcut_timeout::register_handlers(cx);
    crate::ui::logs_panels::register_handlers(cx);
    crate::ui::background_mcp::register_handlers(cx);
    crate::ui::desktop_notifications::register_handlers(cx);
    crate::ui::theme::register_handlers(cx);
    crate::ui::help::register_handler(cx);
    crate::ui::report_issue::register_handler(cx);
    crate::ui::agent_setup::register_handler(cx);
    cx.on_action(|_: &tunnels::TunnelsManage, cx: &mut App| {
        tunnels::open_or_focus(cx);
    });
    cx.on_action(
        |_: &crate::ui::connections::ConnectionsOpen, cx: &mut App| {
            crate::ui::connections::open_or_focus(cx);
        },
    );
    cx.on_action(|_: &NewWindow, cx: &mut App| {
        open_window(cx, WindowLayout::default()).detach_and_log_err(cx);
    });
    // `window-context-bar` design.md decision 2: closing a window releases every
    // hold it took, wherever it took them - the registry already knows which
    // contexts a closed window used, so this needs no window-specific state.
    cx.on_window_closed(|cx, window_id| {
        ClusterRegistry::release_window(cx, window_id);
    })
    .detach();

    crate::ui::menu::init(&registry, cx);
    cx.set_global(registry);
    crate::k8s::resource::pods::register_restore(cx);
    crate::k8s::resource::pod_detail::register_restore(cx);
    crate::k8s::resource::object_detail::register_restore(cx);
    crate::util::logs::register_restore(cx);
    crate::k8s::resource::exec::register_restore(cx);
    crate::k8s::resource::object_list::register_restore(cx);
    crate::k8s::resource::events_browser::register_restore(cx);
    crate::k8s::resource::helm::list::register_restore(cx);
    crate::k8s::resource::helm::detail::register_restore(cx);
    crate::ui::placeholder::register_restore(cx);
    crate::ui::unrestored::register_restore(cx);
    let dock_layouts_path = default_dock_layouts_path();
    cx.set_global(SavedDockLayouts(crate::config::dock_layouts::load(
        &dock_layouts_path,
    )));

    cx.set_global(SavedLayoutsDir(default_saved_layouts_dir()));
    cx.set_global(WorkspacePath(workspace_path.clone()));
    cx.on_app_quit(move |cx| {
        save(cx, &workspace_path);
        if let Some(layouts) = cx.try_global::<SavedDockLayouts>()
            && let Err(error) = crate::config::dock_layouts::save(&dock_layouts_path, &layouts.0)
        {
            log::warn!(
                "couldn't save dock layouts to {}: {error}",
                dock_layouts_path.display()
            );
        }
        // GPUI's quit path tears down windows but never runs the `Drop` glue on
        // app-scoped globals - `ClusterRegistry`, and so every live `RegistryHandle`/
        // `SshTunnel`/`SshTransport` it holds - so nothing would otherwise kill this
        // run's own `ssh` forwards before the process exits. Runs synchronously here,
        // not inside the returned future, so it's done before this observer even
        // returns rather than racing GPUI's shutdown timeout. See `util::pidfile`.
        crate::util::pidfile::kill_live_forwards();
        async {}
    })
    .detach();
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod theme_tests;
