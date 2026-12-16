//! The seam between the app and the OS's global hotkey registration.

use std::fmt;

use super::{Binding, Bindings, HotkeyAction};

/// A hotkey the OS would not register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationError {
    pub action: HotkeyAction,
    pub binding: Binding,
    pub reason: String,
}

impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "The hotkey {} for \"{}\" is taken by another app or another Teleprompter window: choose another under Global hotkeys.",
            self.binding.label(),
            self.action.label(),
        )
    }
}

impl std::error::Error for RegistrationError {}

/// One notice for every hotkey the OS refused in one go, instead of a line each.
/// `None` when nothing was refused.
pub fn refused_notice(errors: &[RegistrationError]) -> Option<String> {
    match errors {
        [] => None,
        [one] => Some(one.to_string()),
        many => {
            let keys: Vec<String> = many.iter().map(|e| e.binding.label()).collect();
            Some(format!(
                "{} global hotkeys ({}) are taken by another app or another Teleprompter window: \
                 choose others under Global hotkeys.",
                many.len(),
                keys.join(", ")
            ))
        }
    }
}

/// Registers hotkeys system-wide and reports which were pressed.
pub trait HotkeyService {
    /// Replaces every registration with `bindings`. Returns one error per binding the
    /// OS refused; the others still work.
    fn register(&mut self, bindings: &Bindings) -> Vec<RegistrationError>;

    /// The actions whose hotkeys were pressed since the last call.
    fn poll(&mut self) -> Vec<HotkeyAction>;
}

/// Used when global hotkeys are unavailable: registers nothing and reports nothing.
pub struct NoHotkeys;

impl HotkeyService for NoHotkeys {
    fn register(&mut self, _bindings: &Bindings) -> Vec<RegistrationError> {
        Vec::new()
    }

    fn poll(&mut self) -> Vec<HotkeyAction> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkeys::{Key, Modifiers};

    fn refused(action: HotkeyAction, key: Key) -> RegistrationError {
        RegistrationError {
            action,
            binding: Binding {
                modifiers: Modifiers {
                    ctrl: true,
                    alt: true,
                    ..Modifiers::NONE
                },
                key,
            },
            reason: "HotKey { mods: .., id: 589886 }".into(),
        }
    }

    #[test]
    fn nothing_refused_means_no_notice() {
        assert_eq!(refused_notice(&[]), None);
    }

    #[test]
    fn one_refusal_names_the_key_and_action_without_the_raw_error() {
        let text = refused_notice(&[refused(HotkeyAction::PlayPause, Key::Space)]).unwrap();
        assert!(text.contains("Play / pause"), "{text}");
        assert!(!text.contains("HotKey {"), "{text}");
    }

    #[test]
    fn many_refusals_collapse_into_one_short_notice() {
        let text = refused_notice(&[
            refused(HotkeyAction::PlayPause, Key::Space),
            refused(HotkeyAction::Faster, Key::Up),
            refused(HotkeyAction::Slower, Key::Down),
        ])
        .unwrap();
        assert!(text.starts_with("3 global hotkeys"), "{text}");
        assert!(text.contains("another Teleprompter window"), "{text}");
        assert!(!text.contains("HotKey {"), "{text}");
    }
}
