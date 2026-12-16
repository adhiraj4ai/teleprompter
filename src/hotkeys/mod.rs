//! Global hotkeys: control the Reading while another app has focus.
//!
//! `key` and `bindings` are pure and hold the rules (defaults, conflicts, keys that must
//! never be grabbed). `service` is the seam to the OS; `global` implements it.

mod bindings;
mod global;
mod key;
mod service;

pub use bindings::{BindingError, Bindings, HotkeyAction, known_clash};
pub use global::GlobalHotkeys;
pub use key::{Binding, Key, Modifiers, ParseBindingError};
pub use service::{HotkeyService, NoHotkeys, RegistrationError, refused_notice};

/// True when binding `binding` needs a permission the presenter should be told about
/// first: media keys on macOS are watched with an event tap, which needs Accessibility.
pub fn needs_permission(binding: Binding) -> bool {
    cfg!(target_os = "macos") && binding.key.is_media()
}
