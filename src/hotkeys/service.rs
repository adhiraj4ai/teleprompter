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
            "The hotkey {} for \"{}\" could not be set up ({}). Another app may be using it: choose another under Global hotkeys.",
            self.binding.label(),
            self.action.label(),
            self.reason
        )
    }
}

impl std::error::Error for RegistrationError {}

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
