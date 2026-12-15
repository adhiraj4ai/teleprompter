//! Keys and modifier combinations, independent of any keyboard library.

use std::fmt;
use std::str::FromStr;

/// Declares [`Key`] with the name each key is written as in settings and shown in the UI.
macro_rules! keys {
    ($($variant:ident => $name:literal),+ $(,)?) => {
        /// A key that can be part of a hotkey.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Key {
            $($variant),+
        }

        impl Key {
            pub const ALL: &[Key] = &[$(Key::$variant),+];

            /// The name used in settings and shown to the presenter.
            pub fn name(self) -> &'static str {
                match self {
                    $(Key::$variant => $name),+
                }
            }
        }
    };
}

keys! {
    A => "A", B => "B", C => "C", D => "D", E => "E", F => "F", G => "G", H => "H",
    I => "I", J => "J", K => "K", L => "L", M => "M", N => "N", O => "O", P => "P",
    Q => "Q", R => "R", S => "S", T => "T", U => "U", V => "V", W => "W", X => "X",
    Y => "Y", Z => "Z",
    Num0 => "0", Num1 => "1", Num2 => "2", Num3 => "3", Num4 => "4",
    Num5 => "5", Num6 => "6", Num7 => "7", Num8 => "8", Num9 => "9",
    F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6",
    F7 => "F7", F8 => "F8", F9 => "F9", F10 => "F10", F11 => "F11", F12 => "F12",
    Up => "Up", Down => "Down", Left => "Left", Right => "Right",
    PageUp => "PageUp", PageDown => "PageDown", Home => "Home", End => "End",
    Space => "Space", Enter => "Enter", Tab => "Tab",
    MediaPlayPause => "MediaPlayPause",
    MediaNext => "MediaNext",
    MediaPrevious => "MediaPrevious",
}

impl Key {
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|key| key.name().eq_ignore_ascii_case(name))
    }

    /// Media keys are watched with an event tap on macOS, which needs Accessibility
    /// permission. Ordinary keys need none.
    pub fn is_media(self) -> bool {
        matches!(
            self,
            Key::MediaPlayPause | Key::MediaNext | Key::MediaPrevious
        )
    }

    /// Keys used for typing: grabbing one without a modifier would break typing in
    /// every other app.
    pub fn is_typing(self) -> bool {
        // Letters and digits are exactly the keys with one-character names.
        self.name().len() == 1 || matches!(self, Key::Space | Key::Enter | Key::Tab)
    }
}

/// Modifier keys held with a hotkey. `command` is ⌘ on macOS and the Windows key on Windows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub command: bool,
}

impl Modifiers {
    pub const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
        command: false,
    };

    /// ⌃⌥ on macOS, Ctrl+Alt on Windows: the default for every hotkey.
    pub const CTRL_ALT: Self = Self {
        ctrl: true,
        alt: true,
        shift: false,
        command: false,
    };

    pub fn any(self) -> bool {
        self != Self::NONE
    }
}

/// A key with its modifiers, such as Ctrl+Alt+Space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Binding {
    pub modifiers: Modifiers,
    pub key: Key,
}

impl Binding {
    pub const fn new(modifiers: Modifiers, key: Key) -> Self {
        Self { modifiers, key }
    }

    /// How the binding is shown on this OS: ⌃⌥Space on macOS, Ctrl+Alt+Space elsewhere.
    pub fn label(self) -> String {
        if cfg!(target_os = "macos") {
            let m = self.modifiers;
            let symbols = [
                (m.ctrl, "⌃"),
                (m.alt, "⌥"),
                (m.shift, "⇧"),
                (m.command, "⌘"),
            ];
            let prefix: String = symbols
                .iter()
                .filter(|(held, _)| *held)
                .map(|(_, symbol)| *symbol)
                .collect();
            format!("{prefix}{}", self.key.name())
        } else {
            self.to_string()
        }
    }
}

/// The settings-file form: `Ctrl+Alt+Space`.
impl fmt::Display for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = self.modifiers;
        for (held, name) in [
            (m.ctrl, "Ctrl"),
            (m.alt, "Alt"),
            (m.shift, "Shift"),
            (m.command, "Cmd"),
        ] {
            if held {
                write!(f, "{name}+")?;
            }
        }
        f.write_str(self.key.name())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("\"{0}\" is not a hotkey. Write it like Ctrl+Alt+Space.")]
pub struct ParseBindingError(pub String);

impl FromStr for Binding {
    type Err = ParseBindingError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let error = || ParseBindingError(text.to_owned());
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let key = parts.pop().and_then(Key::from_name).ok_or_else(error)?;
        let mut modifiers = Modifiers::NONE;
        for part in parts {
            let held = match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => &mut modifiers.ctrl,
                "alt" | "option" => &mut modifiers.alt,
                "shift" => &mut modifiers.shift,
                "cmd" | "command" | "win" | "super" => &mut modifiers.command,
                _ => return Err(error()),
            };
            if *held {
                return Err(error());
            }
            *held = true;
        }
        Ok(Self { modifiers, key })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bindings_round_trip_through_text() {
        for text in [
            "Ctrl+Alt+Space",
            "Shift+Cmd+F5",
            "PageDown",
            "Ctrl+Alt+MediaNext",
        ] {
            let binding: Binding = text.parse().unwrap();
            assert_eq!(binding.to_string(), text);
        }
    }

    #[test]
    fn parsing_is_lenient_about_case_spacing_and_aliases() {
        let binding: Binding = "control + option + up".parse().unwrap();
        assert_eq!(binding, Binding::new(Modifiers::CTRL_ALT, Key::Up));
    }

    #[test]
    fn malformed_bindings_are_rejected() {
        for text in [
            "",
            "Ctrl+",
            "Ctrl+Alt+Nope",
            "Hyper+A",
            "Ctrl+Ctrl+A",
            "A+Ctrl",
        ] {
            assert!(text.parse::<Binding>().is_err(), "{text}");
        }
    }

    #[test]
    fn typing_keys_and_media_keys_are_told_apart() {
        for key in [Key::A, Key::Z, Key::Num0, Key::Num9, Key::Space, Key::Enter] {
            assert!(key.is_typing(), "{key:?}");
        }
        for key in [Key::F1, Key::Up, Key::PageDown, Key::MediaNext] {
            assert!(!key.is_typing(), "{key:?}");
        }
        assert!(Key::MediaPlayPause.is_media());
        assert!(!Key::Space.is_media());
    }

    #[test]
    fn every_key_name_is_unique_and_parses_back() {
        for &key in Key::ALL {
            assert_eq!(Key::from_name(key.name()), Some(key));
        }
    }
}
