//! The Settings pop-up: tabs for how the Prompter looks, the Reading, the mouse,
//! global hotkeys and screen-share safety.

use eframe::egui;

use crate::hotkeys::{Bindings, HotkeyAction};
use crate::platform::ShareSafety;
use crate::reading::{Reading, SpeedLevel};
use crate::settings::{
    Appearance, ClickAction, DoubleClickAction, FontSize, MouseActions, Placement, ReadingFont,
    Rgb, WheelAction,
};

use super::editor::{EditorAction, ShareView};
use super::menu;
use super::widgets::{Switch, Tab, ThinSlider};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Look,
    Reading,
    Mouse,
    Hotkeys,
    Share,
}

impl SettingsTab {
    const ALL: [SettingsTab; 5] = [
        SettingsTab::Look,
        SettingsTab::Reading,
        SettingsTab::Mouse,
        SettingsTab::Hotkeys,
        SettingsTab::Share,
    ];

    fn label(self) -> &'static str {
        match self {
            SettingsTab::Look => "Look",
            SettingsTab::Reading => "Reading",
            SettingsTab::Mouse => "Mouse",
            SettingsTab::Hotkeys => "Hotkeys",
            SettingsTab::Share => "Share",
        }
    }
}

pub struct SettingsView<'a> {
    pub reading: &'a Reading,
    pub pause_on_blur: bool,
    pub resume_on_focus: bool,
    pub target_seconds: Option<u32>,
    pub autosave: bool,
    pub appearance: &'a Appearance,
    pub mouse: MouseActions,
    pub hotkeys: &'a Bindings,
    pub clicker: &'a crate::settings::clicker::Clicker,
    pub share: ShareView,
    pub voice: super::voice::VoiceView<'a>,
}

pub fn popup(
    ui: &mut egui::Ui,
    tab: &mut SettingsTab,
    view: &SettingsView<'_>,
    actions: &mut Vec<EditorAction>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().button_padding = egui::vec2(10.0, 4.0);
        for option in SettingsTab::ALL {
            if ui.add(Tab::new(*tab == option, option.label())).clicked() {
                *tab = option;
            }
        }
    });
    ui.separator();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| match tab {
            SettingsTab::Look => look(ui, view.appearance, view.hotkeys, actions),
            SettingsTab::Reading => reading(ui, view, actions),
            SettingsTab::Mouse => mouse(ui, view.mouse, actions),
            SettingsTab::Hotkeys => {
                super::hotkeys::controls(ui, view.hotkeys, actions);
                super::clicker::controls(ui, view.clicker, actions);
            }
            SettingsTab::Share => share(ui, view.share, actions),
        });
}

fn look(
    ui: &mut egui::Ui,
    appearance: &Appearance,
    hotkeys: &Bindings,
    actions: &mut Vec<EditorAction>,
) {
    let mut edited = appearance.clone();
    egui::Grid::new("look")
        .num_columns(2)
        .spacing([12.0, 10.0])
        .show(ui, |ui| {
            ui.label("Font size");
            let mut points = edited.font_size.points();
            ui.horizontal(|ui| {
                let range = FontSize::MIN..=FontSize::MAX;
                ui.add(ThinSlider::new(&mut points, range, 180.0, "Font size (⌘+ / ⌘−)").step(1.0));
                ui.label(format!("{points:.0} pt"));
            });
            edited.font_size = FontSize::new(points);
            ui.end_row();

            ui.label("Transparency");
            let mut percent = edited.transparency * 100.0;
            ui.horizontal(|ui| {
                let tip = "How much of the screen behind shows through. Text stays solid.";
                ui.add(ThinSlider::new(&mut percent, 0.0..=100.0, 180.0, tip).step(1.0));
                ui.label(format!("{percent:.0} %"));
            });
            edited.set_transparency(percent / 100.0);
            ui.end_row();

            ui.label("Font");
            egui::ComboBox::from_id_salt("reading-font")
                .selected_text(edited.font.label())
                .popup_style(menu::style_modifier())
                .show_ui(ui, |ui| {
                    for font in ReadingFont::ALL {
                        let here = super::fonts::available(ui.ctx(), font);
                        let label = if here {
                            font.label().to_owned()
                        } else {
                            format!("{} (not on this computer)", font.label())
                        };
                        let row = menu::MenuItem::new(&label)
                            .checked(edited.font == font)
                            .enabled(here);
                        if menu::item(ui, row).clicked() {
                            edited.font = font;
                        }
                    }
                });
            ui.end_row();

            ui.label("Text colour");
            color_picker(ui, &mut edited.text_color);
            ui.end_row();

            ui.label("Background");
            color_picker(ui, &mut edited.background_color);
            ui.end_row();

            ui.label("Position");
            egui::ComboBox::from_id_salt("placement")
                .selected_text(edited.placement.label())
                .popup_style(menu::style_modifier())
                .show_ui(ui, |ui| {
                    for preset in Placement::PRESETS {
                        menu::choice(ui, &mut edited.placement, preset, preset.label());
                    }
                });
            ui.end_row();
        });
    ui.add_space(6.0);
    ui.add(Switch::new(&mut edited.always_on_top, "Always on top"));
    ui.add(Switch::new(
        &mut edited.mirror,
        "Mirror the text (for beam-splitter glass)",
    ));
    let toggle = hotkeys
        .get(HotkeyAction::ToggleClickThrough)
        .map_or_else(|| "its hotkey".to_owned(), |b| b.label());
    ui.add(Switch::new(&mut edited.click_through, "Click-through"))
        .on_hover_text(format!(
            "The window ignores the mouse once pop-ups are closed. Press {toggle} to get it back."
        ));
    if &edited != appearance {
        actions.push(EditorAction::SetAppearance(edited));
    }
}

/// "Target length": a switch, the length as mm:ss, and a button that fits the speed.
fn target_length(ui: &mut egui::Ui, target: Option<u32>, actions: &mut Vec<EditorAction>) {
    use crate::reading::pace::{minutes_seconds, parse_length};
    let text_id = egui::Id::unique("target-length-text");
    let mut on = target.is_some();
    ui.horizontal(|ui| {
        let switch = ui
            .add(Switch::new(&mut on, "Target length"))
            .on_hover_text("Shows elapsed time and whether you're ahead or behind");
        if switch.changed() {
            let length = if on {
                ui.data(|d| d.get_temp::<String>(text_id))
                    .and_then(|t| parse_length(&t))
                    .or(Some(10 * 60))
            } else {
                None
            };
            actions.push(EditorAction::SetTarget(length));
        }
        if let Some(seconds) = target {
            let mut text = ui
                .data(|d| d.get_temp::<String>(text_id))
                .filter(|t| parse_length(t).is_some() || ui.memory(|m| m.has_focus(text_id)))
                .unwrap_or_else(|| minutes_seconds(seconds as f32));
            let field = ui.add(
                egui::TextEdit::singleline(&mut text)
                    .id(text_id)
                    .desired_width(56.0)
                    .hint_text("mm:ss"),
            );
            if field.changed()
                && let Some(length) = parse_length(&text)
                && length != seconds
            {
                actions.push(EditorAction::SetTarget(Some(length)));
            }
            ui.data_mut(|d| d.insert_temp(text_id, text));
            if ui
                .button("Fit speed")
                .on_hover_text("Set the speed so the rest of the Script ends on time")
                .clicked()
            {
                actions.push(EditorAction::FitSpeedToTarget);
            }
        }
    });
}

fn reading(ui: &mut egui::Ui, view: &SettingsView<'_>, actions: &mut Vec<EditorAction>) {
    let reading = view.reading;
    egui::Grid::new("reading")
        .num_columns(2)
        .spacing([12.0, 10.0])
        .show(ui, |ui| {
            ui.label("Scroll speed");
            let mut level = f32::from(reading.speed().get());
            ui.horizontal(|ui| {
                let range = f32::from(SpeedLevel::MIN)..=f32::from(SpeedLevel::MAX);
                let slider =
                    ThinSlider::new(&mut level, range, 180.0, "Scroll speed (↑/↓)").step(1.0);
                if ui.add(slider).changed() {
                    actions.push(EditorAction::SetSpeed(level as u8));
                }
                ui.label(format!("{level:.0}"));
            });
            ui.end_row();
        });
    target_length(ui, view.target_seconds, actions);
    super::voice::settings(ui, view.voice, actions);
    ui.add_space(8.0);
    let mut autosave = view.autosave;
    let switch = ui
        .add(Switch::new(&mut autosave, "Save the Script automatically"))
        .on_hover_text(
            "Saves a moment after you stop typing. An untitled Script is kept safe until \
             you save it.",
        );
    if switch.changed() {
        actions.push(EditorAction::SetAutosave(autosave));
    }
    let mut countdown = reading.countdown_enabled();
    if ui
        .add(Switch::new(
            &mut countdown,
            "3-2-1 Countdown before the Script moves",
        ))
        .changed()
    {
        actions.push(EditorAction::SetCountdown(countdown));
    }
    let mut pause = view.pause_on_blur;
    let switch = ui
        .add(Switch::new(&mut pause, "Pause when I click outside"))
        .on_hover_text(
            "Clicking into another app pauses the Script. Not while click-through is on.",
        );
    if switch.changed() {
        actions.push(EditorAction::SetPauseOnBlur(pause));
    }
    ui.add_enabled_ui(view.pause_on_blur, |ui| {
        let mut resume = view.resume_on_focus;
        let switch = ui
            .add(Switch::new(&mut resume, "Carry on when I come back"))
            .on_hover_text(
                "After a pause from clicking outside, the Script moves again as soon as \
                 Teleprompter has focus. A pause you made yourself stays paused.",
            );
        if switch.changed() {
            actions.push(EditorAction::SetResumeOnFocus(resume));
        }
    });
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(
            "Keys while the Prompter has focus: Space plays or pauses, ←/→ move a \
             paragraph, ⇧←/⇧→ a topic, Home goes to the top, ↑/↓ change speed, \
             ⌘+/⌘− change the font size. From any app, the Focus Teleprompter \
             hotkey (⌃⌥F unless changed under Hotkeys) brings it to the front.",
        )
        .weak(),
    );
}

/// The three "what the mouse does over the Prompter" choices.
fn mouse(ui: &mut egui::Ui, mouse: MouseActions, actions: &mut Vec<EditorAction>) {
    let mut edited = mouse;
    egui::Grid::new("mouse-actions")
        .num_columns(2)
        .spacing([12.0, 10.0])
        .show(ui, |ui| {
            choice(ui, "Wheel", &mut edited.wheel, &WheelAction::ALL, |a| {
                a.label()
            });
            choice(ui, "Click", &mut edited.click, &ClickAction::ALL, |a| {
                a.label()
            });
            choice(
                ui,
                "Double click",
                &mut edited.double_click,
                &DoubleClickAction::ALL,
                |a| a.label(),
            );
        });
    if edited != mouse {
        actions.push(EditorAction::SetMouse(edited));
    }
}

fn share(ui: &mut egui::Ui, share: ShareView, actions: &mut Vec<EditorAction>) {
    let mut hide = share.safety != ShareSafety::Off;
    if ui
        .add(Switch::new(&mut hide, "Hide from screen sharing"))
        .on_hover_text(
            "Keeps Teleprompter's windows out of screen shares and recordings. Turn it off \
             to show the Prompter to your audience on purpose.",
        )
        .changed()
    {
        actions.push(EditorAction::SetHideFromShares(hide));
    }
    ui.add_space(6.0);
    let (icon, colour) = share_badge(share.safety);
    ui.colored_label(colour, format!("{icon} {}", share.safety.label()));
    ui.label(share.safety.explanation());
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if share.test_available {
            let label = if share.test_running {
                "Testing…"
            } else {
                "Test my share"
            };
            let button = ui
                .add_enabled(!share.test_running, egui::Button::new(label))
                .on_hover_text(
                    "Asks macOS whether the Prompter can be captured. Needs Screen Recording \
                     permission. A good sign, not proof.",
                );
            if button.clicked() {
                actions.push(EditorAction::TestShare);
            }
        }
        if ui.button("Screen-share tips").clicked() {
            actions.push(EditorAction::ShowShareTip);
        }
    });
}

/// The icon and colour that sum up how well the window stays out of shares.
pub fn share_badge(safety: ShareSafety) -> (&'static str, egui::Color32) {
    match safety {
        ShareSafety::Hidden => ("✔", egui::Color32::from_rgb(120, 200, 140)),
        ShareSafety::HiddenWhereAllowed => ("ℹ", egui::Color32::from_rgb(230, 200, 110)),
        ShareSafety::MayBeVisible => ("⚠", egui::Color32::from_rgb(240, 120, 110)),
        ShareSafety::Off => ("●", egui::Color32::from_rgb(240, 90, 80)),
    }
}

fn color_picker(ui: &mut egui::Ui, color: &mut Rgb) {
    let mut rgb = [color.0, color.1, color.2];
    if ui.color_edit_button_srgb(&mut rgb).changed() {
        *color = Rgb(rgb[0], rgb[1], rgb[2]);
    }
}

/// A labelled drop-down row in a two-column grid.
fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    options: &[T],
    name: fn(T) -> &'static str,
) {
    ui.label(label);
    egui::ComboBox::from_id_salt(label)
        .selected_text(name(*value))
        .popup_style(menu::style_modifier())
        .show_ui(ui, |ui| {
            for &option in options {
                menu::choice(ui, value, option, name(option));
            }
        });
    ui.end_row();
}
