//! What the macOS menu bar holds, as plain data: menus, their items, shortcuts and what
//! each item does. The native menu is built from this (see `native_menu`), so the menus
//! can be checked in tests without a Mac.

use eframe::egui::{Key, KeyboardShortcut, Modifiers};

use crate::reading::Jump;

use super::editor::EditorAction;
use super::menu::keys;

/// What a menu-bar item asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuCommand {
    New,
    Open,
    /// The `n`th Script in Open Recent, counted from 0.
    OpenRecent(usize),
    ClearRecent,
    Save,
    SaveAs,
    Settings,
    Quit,
    Topics,
    Present,
    Preview,
    Mirror,
    AlwaysOnTop,
    PlayPause,
    Faster,
    Slower,
    BackToTop,
    BackParagraph,
    ForwardParagraph,
    PreviousTopic,
    NextTopic,
    Minimise,
    Script,
    ShareTips,
    Focus,
    UnderCamera,
    HideFromShares,
}

/// Items macOS provides itself, with their standard titles and shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeItem {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    BringAllToFront,
}

/// One row of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Command {
        label: &'static str,
        command: MenuCommand,
        shortcut: Option<KeyboardShortcut>,
        /// Shows a checkmark that follows the app's state.
        check: bool,
        /// A plain key such as Space: only active while no text field has the keyboard,
        /// so typing a space never plays the Script.
        playback_key: bool,
    },
    Native(NativeItem),
    /// The Open Recent submenu, filled from the recent Scripts.
    RecentScripts,
    Separator,
}

/// What macOS does specially with a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Normal,
    /// The Window menu: macOS lists open windows in it.
    Window,
    /// The Help menu: macOS adds a search field to it.
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuSpec {
    pub title: &'static str,
    pub role: Role,
    pub entries: Vec<Entry>,
}

const fn plain(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::NONE, key)
}

const fn shift(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::SHIFT, key)
}

fn command(label: &'static str, command: MenuCommand) -> Entry {
    Entry::Command {
        label,
        command,
        shortcut: None,
        check: false,
        playback_key: false,
    }
}

fn with_key(label: &'static str, cmd: MenuCommand, shortcut: KeyboardShortcut) -> Entry {
    Entry::Command {
        label,
        command: cmd,
        shortcut: Some(shortcut),
        check: false,
        playback_key: false,
    }
}

fn toggle(label: &'static str, cmd: MenuCommand, shortcut: Option<KeyboardShortcut>) -> Entry {
    Entry::Command {
        label,
        command: cmd,
        shortcut,
        check: true,
        playback_key: false,
    }
}

fn playback(label: &'static str, cmd: MenuCommand, shortcut: KeyboardShortcut) -> Entry {
    Entry::Command {
        label,
        command: cmd,
        shortcut: Some(shortcut),
        check: false,
        playback_key: true,
    }
}

/// The menu bar, left to right. The first menu is the app menu.
pub fn menus() -> Vec<MenuSpec> {
    use Entry::{Native, RecentScripts, Separator};
    use MenuCommand as C;
    vec![
        MenuSpec {
            title: "Teleprompter",
            role: Role::Normal,
            entries: vec![
                Native(NativeItem::About),
                Separator,
                with_key("Settings…", C::Settings, keys::SETTINGS),
                Separator,
                Native(NativeItem::Services),
                Separator,
                Native(NativeItem::Hide),
                Native(NativeItem::HideOthers),
                Native(NativeItem::ShowAll),
                Separator,
                with_key("Quit Teleprompter", C::Quit, keys::QUIT),
            ],
        },
        MenuSpec {
            title: "File",
            role: Role::Normal,
            entries: vec![
                with_key("New", C::New, keys::NEW),
                with_key("Open…", C::Open, keys::OPEN),
                RecentScripts,
                Separator,
                with_key("Save", C::Save, keys::SAVE),
                with_key("Save As…", C::SaveAs, keys::SAVE_AS),
            ],
        },
        MenuSpec {
            title: "Edit",
            role: Role::Normal,
            entries: vec![
                Native(NativeItem::Undo),
                Native(NativeItem::Redo),
                Separator,
                Native(NativeItem::Cut),
                Native(NativeItem::Copy),
                Native(NativeItem::Paste),
                Native(NativeItem::SelectAll),
            ],
        },
        MenuSpec {
            title: "View",
            role: Role::Normal,
            entries: vec![
                toggle("Presentation Mode", C::Present, Some(keys::PRESENT)),
                toggle("Topics", C::Topics, Some(keys::TOPICS)),
                toggle("Script Preview", C::Preview, Some(keys::PREVIEW)),
                Separator,
                toggle("Mirror Text", C::Mirror, None),
                toggle("Always on Top", C::AlwaysOnTop, None),
                Separator,
                toggle(
                    "Place Under Camera",
                    C::UnderCamera,
                    Some(keys::UNDER_CAMERA),
                ),
                Separator,
                toggle("Hide from Screen Sharing", C::HideFromShares, None),
            ],
        },
        MenuSpec {
            title: "Playback",
            role: Role::Normal,
            entries: vec![
                playback("Play / Pause", C::PlayPause, plain(Key::Space)),
                Separator,
                playback("Faster", C::Faster, plain(Key::ArrowUp)),
                playback("Slower", C::Slower, plain(Key::ArrowDown)),
                Separator,
                playback("Back to the Top", C::BackToTop, plain(Key::Home)),
                playback("Back a Paragraph", C::BackParagraph, plain(Key::ArrowLeft)),
                playback(
                    "Forward a Paragraph",
                    C::ForwardParagraph,
                    plain(Key::ArrowRight),
                ),
                playback("Previous Topic", C::PreviousTopic, shift(Key::ArrowLeft)),
                playback("Next Topic", C::NextTopic, shift(Key::ArrowRight)),
            ],
        },
        MenuSpec {
            title: "Window",
            role: Role::Window,
            entries: vec![
                with_key("Minimize", C::Minimise, keys::MINIMISE),
                command("Focus Teleprompter", C::Focus),
                Separator,
                with_key("Script", C::Script, keys::SCRIPT),
                command("Settings", C::Settings),
                Separator,
                Native(NativeItem::BringAllToFront),
            ],
        },
        MenuSpec {
            title: "Help",
            role: Role::Help,
            entries: vec![command("Screen-Share Tips", C::ShareTips)],
        },
    ]
}

/// The app action a menu command stands for, when it is one. `None` for commands the
/// player window handles itself (pop-ups, topics, preview, minimise) and for the
/// toggles that need the current settings (mirror, always on top).
pub fn editor_action(command: MenuCommand, recent: &[std::path::PathBuf]) -> Option<EditorAction> {
    use MenuCommand as C;
    Some(match command {
        C::New => EditorAction::New,
        C::Open => EditorAction::Open,
        C::OpenRecent(index) => EditorAction::OpenPath(recent.get(index)?.clone()),
        C::ClearRecent => EditorAction::ClearRecent,
        C::Save => EditorAction::Save,
        C::SaveAs => EditorAction::SaveAs,
        C::Quit => EditorAction::Quit,
        C::PlayPause => EditorAction::TogglePlay,
        C::Faster => EditorAction::Faster,
        C::Slower => EditorAction::Slower,
        C::BackToTop => EditorAction::Jump(Jump::Top),
        C::BackParagraph => EditorAction::Jump(Jump::PreviousParagraph),
        C::ForwardParagraph => EditorAction::Jump(Jump::NextParagraph),
        C::PreviousTopic => EditorAction::Jump(Jump::PreviousSection),
        C::NextTopic => EditorAction::Jump(Jump::NextSection),
        C::ShareTips => EditorAction::ShowShareTip,
        C::UnderCamera => EditorAction::ToggleUnderCamera,
        C::Settings
        | C::Topics
        | C::Present
        | C::Preview
        | C::Mirror
        | C::AlwaysOnTop
        | C::HideFromShares
        | C::Minimise
        | C::Script
        | C::Focus => return None,
    })
}

/// The id a native menu item carries, so its clicks can be traced back.
pub fn item_id(command: MenuCommand) -> String {
    match command {
        MenuCommand::OpenRecent(index) => format!("recent:{index}"),
        other => format!("{other:?}"),
    }
}

/// The command behind a native item's id.
pub fn command_for_id(id: &str) -> Option<MenuCommand> {
    if let Some(index) = id.strip_prefix("recent:") {
        return index.parse().ok().map(MenuCommand::OpenRecent);
    }
    all_commands().into_iter().find(|c| item_id(*c) == id)
}

/// Every command that has a fixed menu item (Open Recent's entries are made on the fly).
pub fn all_commands() -> Vec<MenuCommand> {
    menus()
        .into_iter()
        .flat_map(|menu| menu.entries)
        .filter_map(|entry| match entry {
            Entry::Command { command, .. } => Some(command),
            Entry::RecentScripts => Some(MenuCommand::ClearRecent),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::path::PathBuf;

    fn shortcuts() -> Vec<KeyboardShortcut> {
        menus()
            .into_iter()
            .flat_map(|m| m.entries)
            .filter_map(|e| match e {
                Entry::Command { shortcut, .. } => shortcut,
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_menu_bar_has_the_standard_mac_menus_in_order() {
        let titles: Vec<_> = menus().iter().map(|m| m.title).collect();
        assert_eq!(
            titles,
            [
                "Teleprompter",
                "File",
                "Edit",
                "View",
                "Playback",
                "Window",
                "Help"
            ]
        );
        let roles: Vec<_> = menus().iter().map(|m| m.role).collect();
        assert_eq!(roles[5], Role::Window);
        assert_eq!(roles[6], Role::Help);
    }

    #[test]
    fn no_two_items_share_a_shortcut() {
        let all = shortcuts();
        let unique: HashSet<_> = all.iter().map(|s| (s.modifiers, s.logical_key)).collect();
        assert_eq!(unique.len(), all.len());
    }

    #[test]
    fn menu_shortcuts_match_the_in_app_ones() {
        let all = shortcuts();
        for key in [
            keys::NEW,
            keys::OPEN,
            keys::SAVE,
            keys::SAVE_AS,
            keys::QUIT,
            keys::SETTINGS,
            keys::TOPICS,
            keys::PREVIEW,
            keys::MINIMISE,
            keys::SCRIPT,
        ] {
            assert!(all.contains(&key), "{key:?} is missing from the menu bar");
        }
    }

    #[test]
    fn plain_keys_are_only_on_playback_items() {
        for entry in menus().into_iter().flat_map(|m| m.entries) {
            if let Entry::Command {
                shortcut: Some(shortcut),
                playback_key,
                label,
                ..
            } = entry
            {
                let has_cmd = shortcut.modifiers.command;
                assert_eq!(playback_key, !has_cmd, "{label}");
            }
        }
    }

    #[test]
    fn ids_lead_back_to_their_commands() {
        for command in all_commands() {
            assert_eq!(command_for_id(&item_id(command)), Some(command));
        }
        assert_eq!(command_for_id("recent:2"), Some(MenuCommand::OpenRecent(2)));
        assert_eq!(command_for_id("recent:x"), None);
        assert_eq!(command_for_id("nonsense"), None);
    }

    #[test]
    fn menu_commands_become_the_same_actions_as_the_buttons() {
        let recent = vec![PathBuf::from("/a.md"), PathBuf::from("/b.md")];
        assert_eq!(
            editor_action(MenuCommand::PlayPause, &recent),
            Some(EditorAction::TogglePlay)
        );
        assert_eq!(
            editor_action(MenuCommand::NextTopic, &recent),
            Some(EditorAction::Jump(Jump::NextSection))
        );
        assert_eq!(
            editor_action(MenuCommand::OpenRecent(1), &recent),
            Some(EditorAction::OpenPath(PathBuf::from("/b.md")))
        );
        assert_eq!(editor_action(MenuCommand::OpenRecent(5), &recent), None);
        assert_eq!(editor_action(MenuCommand::Topics, &recent), None);
    }
}
