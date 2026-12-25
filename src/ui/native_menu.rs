//! The macOS menu bar, built from [`super::menu_bar::menus`]. Other platforms get a
//! stand-in that does nothing.

use std::path::PathBuf;

#[cfg(not(target_os = "macos"))]
use super::menu_bar::MenuCommand;

/// What the menu bar's checkmarks and enabled states follow.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuState {
    pub topics: bool,
    pub presenting: bool,
    pub preview: bool,
    pub preview_available: bool,
    pub mirror: bool,
    pub always_on_top: bool,
    pub under_camera: bool,
    pub hide_from_shares: bool,
    /// A text field has the keyboard, so plain-key playback items step aside.
    pub typing: bool,
    pub recent: Vec<PathBuf>,
}

#[cfg(target_os = "macos")]
pub use mac::NativeMenu;

#[cfg(not(target_os = "macos"))]
pub struct NativeMenu;

#[cfg(not(target_os = "macos"))]
impl NativeMenu {
    pub fn install(_ctx: &eframe::egui::Context) -> Result<Self, String> {
        Ok(Self)
    }

    pub fn poll(&mut self) -> Vec<MenuCommand> {
        Vec::new()
    }

    pub fn sync(&mut self, _state: &MenuState) {}
}

#[cfg(target_os = "macos")]
mod mac {
    use std::collections::HashMap;
    use std::sync::mpsc;

    use eframe::egui::{self, Key, KeyboardShortcut};
    use muda::accelerator::{Accelerator, Code, Modifiers};
    use muda::{
        AboutMetadata, CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
    };

    use super::super::menu_bar::{self, Entry, MenuCommand, NativeItem, Role};
    use super::MenuState;

    pub struct NativeMenu {
        /// Kept alive for as long as the app runs: dropping it would empty the menu bar.
        _menu: Menu,
        events: mpsc::Receiver<MenuEvent>,
        checks: HashMap<MenuCommand, CheckMenuItem>,
        playback: Vec<MenuItem>,
        preview: Option<CheckMenuItem>,
        recent_menu: Option<Submenu>,
        recent_items: Vec<MenuItem>,
        last: Option<MenuState>,
    }

    impl NativeMenu {
        /// Builds the menu bar and puts it in place of the default one.
        pub fn install(ctx: &egui::Context) -> Result<Self, String> {
            let (sender, events) = mpsc::channel();
            let wake = ctx.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
                // The app may be gone while the menu still fires; nothing to do then.
                let _ = sender.send(event);
                wake.request_repaint();
            })));

            let menu = Menu::new();
            let mut built = Self {
                _menu: Menu::new(),
                events,
                checks: HashMap::new(),
                playback: Vec::new(),
                preview: None,
                recent_menu: None,
                recent_items: Vec::new(),
                last: None,
            };
            for spec in menu_bar::menus() {
                let submenu = Submenu::new(spec.title, true);
                for entry in &spec.entries {
                    built.add_entry(&submenu, entry)?;
                }
                menu.append(&submenu).map_err(|e| e.to_string())?;
                match spec.role {
                    Role::Window => submenu.set_as_windows_menu_for_nsapp(),
                    Role::Help => submenu.set_as_help_menu_for_nsapp(),
                    Role::Normal => {}
                }
            }
            menu.init_for_nsapp();
            built._menu = menu;
            Ok(built)
        }

        fn add_entry(&mut self, parent: &Submenu, entry: &Entry) -> Result<(), String> {
            let result = match entry {
                Entry::Separator => parent.append(&PredefinedMenuItem::separator()),
                Entry::Native(item) => parent.append(&native(*item)),
                Entry::RecentScripts => {
                    let recent = Submenu::new("Open Recent", false);
                    let clear = MenuItem::with_id(
                        menu_bar::item_id(MenuCommand::ClearRecent),
                        "Clear Menu",
                        true,
                        None,
                    );
                    recent
                        .append(&PredefinedMenuItem::separator())
                        .map_err(|e| e.to_string())?;
                    recent.append(&clear).map_err(|e| e.to_string())?;
                    let appended = parent.append(&recent);
                    self.recent_menu = Some(recent);
                    appended
                }
                Entry::Command {
                    label,
                    command,
                    shortcut,
                    check,
                    playback_key,
                } => {
                    let id = menu_bar::item_id(*command);
                    let accelerator = shortcut.and_then(accelerator);
                    if *check {
                        let item = CheckMenuItem::with_id(id, label, true, false, accelerator);
                        let appended = parent.append(&item);
                        if *command == MenuCommand::Preview {
                            self.preview = Some(item.clone());
                        }
                        self.checks.insert(*command, item);
                        appended
                    } else {
                        let item = MenuItem::with_id(id, label, true, accelerator);
                        let appended = parent.append(&item);
                        if *playback_key {
                            self.playback.push(item);
                        }
                        appended
                    }
                }
            };
            result.map_err(|e| e.to_string())
        }

        /// Commands picked from the menu bar since the last call.
        pub fn poll(&mut self) -> Vec<MenuCommand> {
            self.events
                .try_iter()
                .filter_map(|event| menu_bar::command_for_id(&event.id().0))
                .collect()
        }

        /// Brings checkmarks, enabled states and Open Recent up to date.
        pub fn sync(&mut self, state: &MenuState) {
            if self.last.as_ref() == Some(state) {
                return;
            }
            let last = self.last.take().unwrap_or_default();
            let first = last == MenuState::default() && self.recent_items.is_empty();
            for (command, on) in [
                (MenuCommand::Topics, state.topics),
                (MenuCommand::Present, state.presenting),
                (MenuCommand::Preview, state.preview),
                (MenuCommand::Mirror, state.mirror),
                (MenuCommand::AlwaysOnTop, state.always_on_top),
                (MenuCommand::UnderCamera, state.under_camera),
                (MenuCommand::HideFromShares, state.hide_from_shares),
            ] {
                if let Some(item) = self.checks.get(&command) {
                    item.set_checked(on);
                }
            }
            if let Some(preview) = &self.preview {
                preview.set_enabled(state.preview_available);
            }
            if first || state.typing != last.typing {
                for item in &self.playback {
                    item.set_enabled(!state.typing);
                }
            }
            if first || state.recent != last.recent {
                self.rebuild_recent(&state.recent);
            }
            self.last = Some(state.clone());
        }

        fn rebuild_recent(&mut self, recent: &[std::path::PathBuf]) {
            let Some(menu) = &self.recent_menu else {
                return;
            };
            for item in self.recent_items.drain(..) {
                // Removing an item the menu no longer has is harmless.
                let _ = menu.remove(&item);
            }
            for (index, path) in recent.iter().enumerate() {
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                let item = MenuItem::with_id(
                    menu_bar::item_id(MenuCommand::OpenRecent(index)),
                    name,
                    true,
                    None,
                );
                // Above the separator and "Clear Menu", keeping the list's order.
                if menu.insert(&item, index).is_ok() {
                    self.recent_items.push(item);
                }
            }
            menu.set_enabled(!recent.is_empty());
        }
    }

    fn native(item: NativeItem) -> PredefinedMenuItem {
        match item {
            NativeItem::About => PredefinedMenuItem::about(
                Some("About Teleprompter"),
                Some(AboutMetadata {
                    name: Some("Teleprompter".to_owned()),
                    version: Some(env!("CARGO_PKG_VERSION").to_owned()),
                    ..Default::default()
                }),
            ),
            NativeItem::Services => PredefinedMenuItem::services(None),
            NativeItem::Hide => PredefinedMenuItem::hide(Some("Hide Teleprompter")),
            NativeItem::HideOthers => PredefinedMenuItem::hide_others(None),
            NativeItem::ShowAll => PredefinedMenuItem::show_all(None),
            NativeItem::Undo => PredefinedMenuItem::undo(None),
            NativeItem::Redo => PredefinedMenuItem::redo(None),
            NativeItem::Cut => PredefinedMenuItem::cut(None),
            NativeItem::Copy => PredefinedMenuItem::copy(None),
            NativeItem::Paste => PredefinedMenuItem::paste(None),
            NativeItem::SelectAll => PredefinedMenuItem::select_all(None),
            NativeItem::BringAllToFront => PredefinedMenuItem::bring_all_to_front(None),
        }
    }

    /// The menu-bar form of a shortcut, when the key has one.
    fn accelerator(shortcut: KeyboardShortcut) -> Option<Accelerator> {
        let m = shortcut.modifiers;
        let mut mods = Modifiers::empty();
        mods.set(Modifiers::META, m.command || m.mac_cmd);
        mods.set(Modifiers::SHIFT, m.shift);
        mods.set(Modifiers::ALT, m.alt);
        mods.set(Modifiers::CONTROL, m.ctrl);
        Some(Accelerator::new(mods, code(shortcut.logical_key)?))
    }

    fn code(key: Key) -> Option<Code> {
        Some(match key {
            Key::A => Code::KeyA,
            Key::C => Code::KeyC,
            Key::E => Code::KeyE,
            Key::F => Code::KeyF,
            Key::M => Code::KeyM,
            Key::N => Code::KeyN,
            Key::O => Code::KeyO,
            Key::P => Code::KeyP,
            Key::Q => Code::KeyQ,
            Key::S => Code::KeyS,
            Key::T => Code::KeyT,
            Key::Comma => Code::Comma,
            Key::Space => Code::Space,
            Key::ArrowUp => Code::ArrowUp,
            Key::ArrowDown => Code::ArrowDown,
            Key::ArrowLeft => Code::ArrowLeft,
            Key::ArrowRight => Code::ArrowRight,
            Key::Home => Code::Home,
            _ => return None,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_menu_shortcut_has_a_native_key() {
            for entry in menu_bar::menus().into_iter().flat_map(|m| m.entries) {
                if let Entry::Command {
                    shortcut: Some(shortcut),
                    label,
                    ..
                } = entry
                {
                    assert!(accelerator(shortcut).is_some(), "{label}");
                }
            }
        }
    }
}
