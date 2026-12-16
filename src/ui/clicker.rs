//! Presentation clicker keys: the Settings section, key capture for Custom, and turning
//! this frame's key presses into clicker actions.

use eframe::egui;

use crate::settings::clicker::{Clicker, ClickerAction, ClickerKey, ClickerPreset};

use super::editor::EditorAction;
use super::menu;

/// The key a press of `key` (with or without Shift) stands for.
pub fn clicker_key(shift: bool, key: egui::Key) -> ClickerKey {
    ClickerKey {
        shift,
        key: key.name().to_owned(),
    }
}

/// Keys Teleprompter already uses without ⌘, from the menu bar's own table (the
/// Playback menu's plain keys), so a clicker key can't take one over.
pub fn reserved() -> Vec<(ClickerKey, String)> {
    use super::menu_bar::{Entry, menus};
    menus()
        .into_iter()
        .flat_map(|menu| menu.entries)
        .filter_map(|entry| match entry {
            Entry::Command {
                label,
                shortcut: Some(shortcut),
                playback_key: true,
                ..
            } => Some((
                clicker_key(shortcut.modifiers.shift, shortcut.logical_key),
                label.to_owned(),
            )),
            _ => None,
        })
        .collect()
}

/// Takes this frame's clicker keys out of `input` and returns what they do. Escape is
/// left alone while `escape_closes` (it closes the pop-ups first).
pub fn take_actions(
    input: &mut egui::InputState,
    clicker: &Clicker,
    escape_closes: bool,
) -> Vec<ClickerAction> {
    let mut actions = Vec::new();
    for (key, action) in clicker.bindings() {
        let Some(egui_key) = egui::Key::from_name(&key.key) else {
            continue;
        };
        if escape_closes && egui_key == egui::Key::Escape {
            continue;
        }
        let modifiers = if key.shift {
            egui::Modifiers::SHIFT
        } else {
            egui::Modifiers::NONE
        };
        if input.consume_key(modifiers, egui_key) {
            actions.push(action);
        }
    }
    actions
}

fn capture_id() -> egui::Id {
    egui::Id::unique("clicker-capture")
}

fn capturing(ctx: &egui::Context) -> Option<ClickerAction> {
    ctx.data(|d| d.get_temp(capture_id()))
}

fn set_capturing(ctx: &egui::Context, action: Option<ClickerAction>) {
    ctx.data_mut(|d| match action {
        Some(action) => {
            d.insert_temp(capture_id(), action);
        }
        None => d.remove::<ClickerAction>(capture_id()),
    });
}

/// While an action waits for its clicker key, takes the next key press and turns it into
/// a custom key. Escape cancels; presses with ⌘, ⌃ or ⌥ are skipped, since clickers
/// don't send them. Call before anything else reads this frame's keys.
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
    if modifiers.command || modifiers.ctrl || modifiers.alt {
        return;
    }
    set_capturing(ctx, None);
    if key != egui::Key::Escape {
        actions.push(EditorAction::SetClickerKey(
            action,
            clicker_key(modifiers.shift, key),
        ));
    }
}

/// The "Presentation clicker" section of Settings > Hotkeys.
pub fn controls(ui: &mut egui::Ui, clicker: &Clicker, actions: &mut Vec<EditorAction>) {
    ui.add_space(10.0);
    ui.separator();
    ui.strong("Presentation clicker");
    ui.weak("Clicker buttons work while Teleprompter is the app in front.");
    ui.add_space(4.0);
    let mut preset = clicker.preset;
    ui.horizontal(|ui| {
        ui.label("Keys");
        egui::ComboBox::from_id_salt("clicker-preset")
            .selected_text(preset.label())
            .popup_style(menu::style_modifier())
            .show_ui(ui, |ui| {
                for option in ClickerPreset::ALL {
                    menu::choice(ui, &mut preset, option, option.label());
                }
            });
    });
    if preset != clicker.preset {
        let mut changed = clicker.clone();
        if preset == ClickerPreset::Custom && changed.custom.is_empty() {
            // Start Custom from the standard keys, one per action.
            for (key, action) in crate::settings::clicker::standard() {
                if !changed.custom.iter().any(|(_, a)| *a == action) {
                    changed.custom.push((key, action));
                }
            }
        }
        changed.preset = preset;
        actions.push(EditorAction::SetClicker(changed));
    }
    if clicker.preset == ClickerPreset::Off {
        return;
    }
    let custom = clicker.preset == ClickerPreset::Custom;
    let waiting = capturing(ui.ctx());
    egui::Grid::new("clicker-keys")
        .num_columns(if custom { 3 } else { 2 })
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            for action in ClickerAction::ALL {
                ui.label(action.label());
                let keys: Vec<String> =
                    clicker.keys_for(action).iter().map(|k| k.label()).collect();
                let text = if waiting == Some(action) {
                    "Press your clicker button… (Esc cancels)".to_owned()
                } else if keys.is_empty() {
                    "—".to_owned()
                } else {
                    keys.join(", ")
                };
                if custom {
                    if ui
                        .button(text)
                        .on_hover_text("Click, then press the clicker button")
                        .clicked()
                    {
                        set_capturing(ui.ctx(), Some(action));
                    }
                    if !keys.is_empty() && ui.small_button("Clear").clicked() {
                        let mut changed = clicker.clone();
                        changed.clear_custom(action);
                        actions.push(EditorAction::SetClicker(changed));
                    }
                } else {
                    ui.weak(text);
                }
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_playback_keys_are_reserved() {
        let reserved: Vec<ClickerKey> = reserved().into_iter().map(|(k, _)| k).collect();
        for key in [
            clicker_key(false, egui::Key::Space),
            clicker_key(false, egui::Key::ArrowRight),
            clicker_key(true, egui::Key::ArrowLeft),
            clicker_key(false, egui::Key::Home),
        ] {
            assert!(reserved.contains(&key), "{key:?}");
        }
    }

    #[test]
    fn the_standard_keys_clash_with_nothing_the_app_uses() {
        let reserved: Vec<ClickerKey> = reserved().into_iter().map(|(k, _)| k).collect();
        for (key, _) in crate::settings::clicker::standard() {
            assert!(!reserved.contains(&key), "{key:?}");
            assert!(egui::Key::from_name(&key.key).is_some(), "{key:?}");
        }
    }

    fn press(key: egui::Key, modifiers: egui::Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        }
    }

    fn actions_for(raw: egui::RawInput, escape_closes: bool) -> Vec<ClickerAction> {
        let ctx = egui::Context::default();
        let mut found = Vec::new();
        let mut output = ctx.run_ui(raw, |ui| {
            found = ui
                .ctx()
                .input_mut(|i| take_actions(i, &Clicker::default(), escape_closes));
        });
        output.textures_delta.clear();
        found
    }

    #[test]
    fn page_down_goes_to_the_next_paragraph() {
        let found = actions_for(press(egui::Key::PageDown, egui::Modifiers::NONE), false);
        assert_eq!(found, vec![ClickerAction::NextParagraph]);
    }

    #[test]
    fn shift_f5_resumes_rather_than_starting_over() {
        let found = actions_for(press(egui::Key::F5, egui::Modifiers::SHIFT), false);
        assert_eq!(found, vec![ClickerAction::Resume]);
        let found = actions_for(press(egui::Key::F5, egui::Modifiers::NONE), false);
        assert_eq!(found, vec![ClickerAction::PlayFromTop]);
    }

    #[test]
    fn escape_closes_pop_ups_before_it_pauses() {
        let esc = || press(egui::Key::Escape, egui::Modifiers::NONE);
        assert!(actions_for(esc(), true).is_empty());
        assert_eq!(actions_for(esc(), false), vec![ClickerAction::Pause]);
    }

    #[test]
    fn a_captured_press_becomes_a_custom_key() {
        let ctx = egui::Context::default();
        set_capturing(&ctx, Some(ClickerAction::Pause));
        let mut actions = Vec::new();
        let mut output = ctx.run_ui(press(egui::Key::P, egui::Modifiers::NONE), |ui| {
            capture_keys(ui.ctx(), &mut actions);
        });
        output.textures_delta.clear();
        assert_eq!(
            actions,
            vec![EditorAction::SetClickerKey(
                ClickerAction::Pause,
                ClickerKey::new("P")
            )]
        );
        assert_eq!(capturing(&ctx), None);
    }
}
