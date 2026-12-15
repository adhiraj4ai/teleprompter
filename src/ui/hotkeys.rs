//! The "Global hotkeys" settings: a row per action, where clicking the binding waits for
//! the next key combination.

use eframe::egui;

use crate::hotkeys::{Binding, Bindings, HotkeyAction, Key, Modifiers};

use super::editor::EditorAction;

/// Which action, if any, is waiting for a key combination.
fn capture_id() -> egui::Id {
    egui::Id::unique("hotkey-capture")
}

fn capturing(ctx: &egui::Context) -> Option<HotkeyAction> {
    ctx.data(|d| d.get_temp(capture_id()))
}

fn set_capturing(ctx: &egui::Context, action: Option<HotkeyAction>) {
    ctx.data_mut(|d| match action {
        Some(action) => {
            d.insert_temp(capture_id(), action);
        }
        None => d.remove::<HotkeyAction>(capture_id()),
    });
}

/// While an action waits for keys, takes the next key press (so it doesn't also trigger
/// an editor shortcut) and turns it into a rebind. Escape cancels.
/// Call before anything else reads this frame's keys.
pub fn capture_keys(ctx: &egui::Context, actions: &mut Vec<EditorAction>) {
    let Some(action) = capturing(ctx) else {
        return;
    };
    let pressed = ctx.input_mut(|input| {
        let index = input.events.iter().position(|event| {
            matches!(
                event,
                egui::Event::Key {
                    pressed: true,
                    repeat: false,
                    ..
                }
            )
        })?;
        match input.events.remove(index) {
            egui::Event::Key { key, modifiers, .. } => Some((key, modifiers)),
            _ => None,
        }
    });
    let Some((key, modifiers)) = pressed else {
        return;
    };
    set_capturing(ctx, None);
    if key == egui::Key::Escape {
        return;
    }
    // Keys with no hotkey equivalent are ignored rather than half-bound.
    if let Some(key) = from_egui_key(key) {
        let binding = Binding::new(from_egui_modifiers(modifiers), key);
        actions.push(EditorAction::SetHotkey(action, Some(binding)));
    }
}

pub fn controls(ui: &mut egui::Ui, bindings: &Bindings, actions: &mut Vec<EditorAction>) {
    egui::CollapsingHeader::new("Global hotkeys").show(ui, |ui| {
        ui.label("These work while another app is in front. Click one to change it.");
        let waiting = capturing(ui.ctx());
        egui::Grid::new("hotkeys").num_columns(3).show(ui, |ui| {
            for action in HotkeyAction::ALL {
                row(ui, action, bindings.get(action), waiting, actions);
            }
        });
        if let Some(action) = waiting {
            media_keys(ui, action, actions);
        }
        if ui.button("Reset to defaults").clicked() {
            actions.push(EditorAction::ResetHotkeys);
        }
    });
}

fn row(
    ui: &mut egui::Ui,
    action: HotkeyAction,
    binding: Option<Binding>,
    waiting: Option<HotkeyAction>,
    actions: &mut Vec<EditorAction>,
) {
    ui.label(action.label());
    let text = if waiting == Some(action) {
        "Press keys… (Esc cancels)".to_owned()
    } else {
        binding.map_or_else(|| "None".to_owned(), Binding::label)
    };
    if ui.button(text).clicked() {
        let next = (waiting != Some(action)).then_some(action);
        set_capturing(ui.ctx(), next);
    }
    let clear = ui.add_enabled(binding.is_some(), egui::Button::new("✕"));
    if clear.on_hover_text("No hotkey").clicked() {
        actions.push(EditorAction::SetHotkey(action, None));
    }
    ui.end_row();
}

/// Media keys can't be typed into a text field, so they are offered as buttons.
fn media_keys(ui: &mut egui::Ui, action: HotkeyAction, actions: &mut Vec<EditorAction>) {
    ui.horizontal(|ui| {
        ui.label("Or a media key:");
        for (label, key) in [
            ("⏯ Play/pause", Key::MediaPlayPause),
            ("⏭ Next", Key::MediaNext),
            ("⏮ Previous", Key::MediaPrevious),
        ] {
            if ui.button(label).clicked() {
                set_capturing(ui.ctx(), None);
                let binding = Binding::new(Modifiers::NONE, key);
                actions.push(EditorAction::SetHotkey(action, Some(binding)));
            }
        }
    });
}

fn from_egui_modifiers(modifiers: egui::Modifiers) -> Modifiers {
    Modifiers {
        ctrl: modifiers.ctrl,
        alt: modifiers.alt,
        shift: modifiers.shift,
        command: modifiers.mac_cmd,
    }
}

fn from_egui_key(key: egui::Key) -> Option<Key> {
    use egui::Key as E;
    let key = match key {
        E::A => Key::A,
        E::B => Key::B,
        E::C => Key::C,
        E::D => Key::D,
        E::E => Key::E,
        E::F => Key::F,
        E::G => Key::G,
        E::H => Key::H,
        E::I => Key::I,
        E::J => Key::J,
        E::K => Key::K,
        E::L => Key::L,
        E::M => Key::M,
        E::N => Key::N,
        E::O => Key::O,
        E::P => Key::P,
        E::Q => Key::Q,
        E::R => Key::R,
        E::S => Key::S,
        E::T => Key::T,
        E::U => Key::U,
        E::V => Key::V,
        E::W => Key::W,
        E::X => Key::X,
        E::Y => Key::Y,
        E::Z => Key::Z,
        E::Num0 => Key::Num0,
        E::Num1 => Key::Num1,
        E::Num2 => Key::Num2,
        E::Num3 => Key::Num3,
        E::Num4 => Key::Num4,
        E::Num5 => Key::Num5,
        E::Num6 => Key::Num6,
        E::Num7 => Key::Num7,
        E::Num8 => Key::Num8,
        E::Num9 => Key::Num9,
        E::F1 => Key::F1,
        E::F2 => Key::F2,
        E::F3 => Key::F3,
        E::F4 => Key::F4,
        E::F5 => Key::F5,
        E::F6 => Key::F6,
        E::F7 => Key::F7,
        E::F8 => Key::F8,
        E::F9 => Key::F9,
        E::F10 => Key::F10,
        E::F11 => Key::F11,
        E::F12 => Key::F12,
        E::ArrowUp => Key::Up,
        E::ArrowDown => Key::Down,
        E::ArrowLeft => Key::Left,
        E::ArrowRight => Key::Right,
        E::PageUp => Key::PageUp,
        E::PageDown => Key::PageDown,
        E::Home => Key::Home,
        E::End => Key::End,
        E::Space => Key::Space,
        E::Enter => Key::Enter,
        E::Tab => Key::Tab,
        _ => return None,
    };
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_carry_over_with_cmd_as_command() {
        let egui_mods = egui::Modifiers {
            ctrl: true,
            alt: true,
            mac_cmd: true,
            ..egui::Modifiers::NONE
        };
        let mods = from_egui_modifiers(egui_mods);
        assert!(mods.ctrl && mods.alt && mods.command && !mods.shift);
    }

    #[test]
    fn keys_without_a_hotkey_equivalent_are_skipped() {
        assert_eq!(from_egui_key(egui::Key::Space), Some(Key::Space));
        assert_eq!(from_egui_key(egui::Key::PageDown), Some(Key::PageDown));
        assert_eq!(from_egui_key(egui::Key::Escape), None);
    }

    #[test]
    fn a_captured_key_combination_becomes_a_rebind() {
        let ctx = egui::Context::default();
        set_capturing(&ctx, Some(HotkeyAction::Faster));
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::F8,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::SHIFT,
            }],
            ..Default::default()
        };
        let mut actions = Vec::new();
        let mut output = ctx.run_ui(input, |ui| capture_keys(ui.ctx(), &mut actions));
        output.textures_delta.clear();

        let shift = Modifiers {
            shift: true,
            ..Modifiers::NONE
        };
        assert_eq!(
            actions,
            [EditorAction::SetHotkey(
                HotkeyAction::Faster,
                Some(Binding::new(shift, Key::F8))
            )]
        );
        assert_eq!(capturing(&ctx), None);
    }
}
