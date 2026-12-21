//! Voice follow controls: the pill in the control bar and the section in Settings.

use std::path::Path;

use eframe::egui;

use super::editor::EditorAction;
use super::widgets::{PillToggle, Switch};

/// Where Whisper models can be downloaded from.
const MODELS_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/tree/main";

/// What the window shows about Voice follow.
#[derive(Debug, Clone, Copy)]
pub struct VoiceView<'a> {
    /// This build can listen.
    pub available: bool,
    /// The presenter turned Voice follow on.
    pub on: bool,
    /// The model is loaded and the microphone is on.
    pub listening: bool,
    /// The Whisper model file in use, once chosen.
    pub model: Option<&'a Path>,
}

impl VoiceView<'_> {
    fn status(&self) -> &'static str {
        match (self.available, self.on, self.listening) {
            (false, _, _) => "Not part of this build.",
            (true, false, _) => "Off.",
            (true, true, false) => "Loading the speech model…",
            (true, true, true) => "Listening. The Script follows what you read aloud.",
        }
    }
}

/// The "Voice" pill in the control bar.
pub fn pill(ui: &mut egui::Ui, view: VoiceView<'_>, width: f32, actions: &mut Vec<EditorAction>) {
    let mut on = view.on;
    let tip = if view.listening {
        "Voice follow is listening: the Script scrolls as you read aloud"
    } else {
        "Voice follow: the Script scrolls as you read aloud, recognised on this computer"
    };
    if ui
        .add(PillToggle::new(&mut on, "Voice", tip, width))
        .changed()
    {
        actions.push(EditorAction::SetVoiceFollow(on));
    }
}

/// The Voice follow part of Settings › Reading.
pub fn settings(ui: &mut egui::Ui, view: VoiceView<'_>, actions: &mut Vec<EditorAction>) {
    ui.add_space(8.0);
    ui.strong("Voice follow");
    ui.add_enabled_ui(view.available, |ui| {
        let mut on = view.on;
        let switch = ui
            .add(Switch::new(&mut on, "Scroll with my voice"))
            .on_hover_text(
                "Listens on the microphone while the Script plays and keeps the line you're \
                 reading on the Reading line. Speech is recognised on this computer.",
            );
        if switch.changed() {
            actions.push(EditorAction::SetVoiceFollow(on));
        }
        ui.horizontal(|ui| {
            let model = view
                .model
                .and_then(Path::file_name)
                .map_or("No model chosen".into(), |name| name.to_string_lossy());
            ui.label(format!("Speech model: {model}"));
            if ui.button("Choose…").clicked() {
                actions.push(EditorAction::ChooseVoiceModel);
            }
        });
    });
    ui.label(egui::RichText::new(view.status()).weak());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(
            egui::RichText::new(
                "Uses a Whisper model file, such as ggml-base.en.bin (English, 142 MB) or \
                 ggml-tiny.en.bin (faster, 75 MB), from ",
            )
            .weak(),
        );
        ui.hyperlink_to("whisper.cpp's models", MODELS_URL);
        ui.label(egui::RichText::new(".").weak());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_says_what_voice_follow_is_doing() {
        let view = VoiceView {
            available: true,
            on: true,
            listening: false,
            model: None,
        };
        assert_eq!(view.status(), "Loading the speech model…");
        let listening = VoiceView {
            listening: true,
            ..view
        };
        assert!(listening.status().starts_with("Listening"));
        let unavailable = VoiceView {
            available: false,
            ..view
        };
        assert_eq!(unavailable.status(), "Not part of this build.");
    }
}
