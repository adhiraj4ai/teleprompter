//! [`HotkeyService`] backed by the `global-hotkey` crate: Carbon `RegisterEventHotKey` on
//! macOS (no permission needed except for media keys), `RegisterHotKey` on Windows and
//! X11 grabs on Linux.

use std::collections::HashMap;
use std::sync::mpsc;

use global_hotkey::hotkey::{Code, HotKey, Modifiers as HkModifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use super::{Binding, Bindings, HotkeyAction, HotkeyService, Key, Modifiers, RegistrationError};

pub struct GlobalHotkeys {
    manager: GlobalHotKeyManager,
    registered: HashMap<u32, (HotKey, HotkeyAction)>,
    pressed: mpsc::Receiver<u32>,
}

impl GlobalHotkeys {
    /// Must be called on the main thread. `wake` is called from any thread whenever a
    /// hotkey fires, so the app can repaint even while another app has focus.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Result<Self, global_hotkey::Error> {
        let manager = GlobalHotKeyManager::new()?;
        let (sender, pressed) = mpsc::channel();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state() == HotKeyState::Pressed {
                // The receiver only goes away when the app is shutting down.
                if sender.send(event.id()).is_ok() {
                    wake();
                }
            }
        }));
        Ok(Self {
            manager,
            registered: HashMap::new(),
            pressed,
        })
    }
}

impl HotkeyService for GlobalHotkeys {
    fn register(&mut self, bindings: &Bindings) -> Vec<RegistrationError> {
        for (hotkey, _) in self.registered.values() {
            // A failed unregister leaves a stale grab the presenter can't act on; the new
            // registration below reports any clash it causes.
            let _ = self.manager.unregister(*hotkey);
        }
        self.registered.clear();

        let mut errors = Vec::new();
        for (action, binding) in bindings.bound() {
            let hotkey = to_hotkey(binding);
            match self.manager.register(hotkey) {
                Ok(()) => {
                    self.registered.insert(hotkey.id(), (hotkey, action));
                }
                Err(err) => errors.push(RegistrationError {
                    action,
                    binding,
                    reason: err.to_string(),
                }),
            }
        }
        errors
    }

    fn poll(&mut self) -> Vec<HotkeyAction> {
        self.pressed
            .try_iter()
            .filter_map(|id| self.registered.get(&id).map(|(_, action)| *action))
            .collect()
    }
}

fn to_hotkey(binding: Binding) -> HotKey {
    HotKey::new(Some(to_modifiers(binding.modifiers)), to_code(binding.key))
}

fn to_modifiers(modifiers: Modifiers) -> HkModifiers {
    let mut out = HkModifiers::empty();
    out.set(HkModifiers::CONTROL, modifiers.ctrl);
    out.set(HkModifiers::ALT, modifiers.alt);
    out.set(HkModifiers::SHIFT, modifiers.shift);
    out.set(HkModifiers::META, modifiers.command);
    out
}

fn to_code(key: Key) -> Code {
    match key {
        Key::A => Code::KeyA,
        Key::B => Code::KeyB,
        Key::C => Code::KeyC,
        Key::D => Code::KeyD,
        Key::E => Code::KeyE,
        Key::F => Code::KeyF,
        Key::G => Code::KeyG,
        Key::H => Code::KeyH,
        Key::I => Code::KeyI,
        Key::J => Code::KeyJ,
        Key::K => Code::KeyK,
        Key::L => Code::KeyL,
        Key::M => Code::KeyM,
        Key::N => Code::KeyN,
        Key::O => Code::KeyO,
        Key::P => Code::KeyP,
        Key::Q => Code::KeyQ,
        Key::R => Code::KeyR,
        Key::S => Code::KeyS,
        Key::T => Code::KeyT,
        Key::U => Code::KeyU,
        Key::V => Code::KeyV,
        Key::W => Code::KeyW,
        Key::X => Code::KeyX,
        Key::Y => Code::KeyY,
        Key::Z => Code::KeyZ,
        Key::Num0 => Code::Digit0,
        Key::Num1 => Code::Digit1,
        Key::Num2 => Code::Digit2,
        Key::Num3 => Code::Digit3,
        Key::Num4 => Code::Digit4,
        Key::Num5 => Code::Digit5,
        Key::Num6 => Code::Digit6,
        Key::Num7 => Code::Digit7,
        Key::Num8 => Code::Digit8,
        Key::Num9 => Code::Digit9,
        Key::F1 => Code::F1,
        Key::F2 => Code::F2,
        Key::F3 => Code::F3,
        Key::F4 => Code::F4,
        Key::F5 => Code::F5,
        Key::F6 => Code::F6,
        Key::F7 => Code::F7,
        Key::F8 => Code::F8,
        Key::F9 => Code::F9,
        Key::F10 => Code::F10,
        Key::F11 => Code::F11,
        Key::F12 => Code::F12,
        Key::Up => Code::ArrowUp,
        Key::Down => Code::ArrowDown,
        Key::Left => Code::ArrowLeft,
        Key::Right => Code::ArrowRight,
        Key::PageUp => Code::PageUp,
        Key::PageDown => Code::PageDown,
        Key::Home => Code::Home,
        Key::End => Code::End,
        Key::Space => Code::Space,
        Key::Enter => Code::Enter,
        Key::Tab => Code::Tab,
        Key::MediaPlayPause => Code::MediaPlayPause,
        Key::MediaNext => Code::MediaTrackNext,
        Key::MediaPrevious => Code::MediaTrackPrevious,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_maps_to_a_distinct_code() {
        let mut codes: Vec<Code> = Key::ALL.iter().map(|&k| to_code(k)).collect();
        codes.sort_by_key(|c| *c as u32);
        codes.dedup();
        assert_eq!(codes.len(), Key::ALL.len());
    }

    #[test]
    fn modifiers_map_one_to_one() {
        let hk = to_modifiers(Modifiers::CTRL_ALT);
        assert_eq!(hk, HkModifiers::CONTROL | HkModifiers::ALT);
        let all = to_modifiers(Modifiers {
            ctrl: true,
            alt: true,
            shift: true,
            command: true,
        });
        assert!(all.contains(HkModifiers::SHIFT | HkModifiers::META));
    }
}
