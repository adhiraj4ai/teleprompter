//! Voice follow controls: the pill in the control bar and the section in Settings.

use std::path::Path;

use eframe::egui;

use super::editor::EditorAction;
use super::widgets::{PillToggle, Switch};
use crate::voice::SpeechModel;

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
    /// The model in use, when it's one the app offers (not the presenter's own file).
    pub selected: Option<SpeechModel>,
    /// A model being downloaded.
    pub download: Option<DownloadView>,
    /// How many words of the Script the presenter has said so far, while listening.
    pub spoken: usize,
}

/// A model on its way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DownloadView {
    pub model: SpeechModel,
    /// How much has arrived, from 0 to 1, once the size is known.
    pub fraction: Option<f32>,
}

impl VoiceView<'_> {
    fn status(&self) -> &'static str {
        match (self.available, self.on, self.listening) {
            (false, _, _) => "Not part of this build.",
            (true, _, false) if self.download.is_some() => {
                "Downloading the speech model. Voice follow starts when it's ready."
            }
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
        model_picker(ui, view, actions);
    });
    ui.label(egui::RichText::new(view.status()).weak());
    ui.label(
        egui::RichText::new(
            "The first time you pick a model it's downloaded once and kept on this computer.",
        )
        .weak(),
    );
}

/// Choosing a speech model downloads it when it isn't here yet.
fn model_picker(ui: &mut egui::Ui, view: VoiceView<'_>, actions: &mut Vec<EditorAction>) {
    let current = match (view.selected, view.model) {
        (Some(model), _) => model.description(),
        (None, Some(path)) => path.file_name().map_or("Your file".into(), |name| {
            name.to_string_lossy().into_owned()
        }),
        (None, None) => SpeechModel::DEFAULT.description(),
    };
    ui.horizontal(|ui| {
        ui.label("Speech model");
        egui::ComboBox::from_id_salt("voice-model")
            .selected_text(current)
            .show_ui(ui, |ui| {
                for model in SpeechModel::ALL {
                    let chosen = view.selected == Some(model);
                    if ui.selectable_label(chosen, model.description()).clicked() && !chosen {
                        actions.push(EditorAction::SelectVoiceModel(model));
                    }
                }
                ui.separator();
                if ui.selectable_label(false, "Use my own file…").clicked() {
                    actions.push(EditorAction::ChooseVoiceModel);
                }
            });
    });
    if let Some(download) = view.download {
        ui.horizontal(|ui| {
            let bar = match download.fraction {
                Some(fraction) => egui::ProgressBar::new(fraction)
                    .text(format!("Downloading {:.0}%", fraction * 100.0)),
                None => egui::ProgressBar::new(0.0)
                    .text("Downloading…")
                    .animate(true),
            };
            ui.add(bar.desired_width(180.0));
            if ui.button("Cancel").clicked() {
                actions.push(EditorAction::CancelModelDownload);
            }
        });
    }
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
            selected: None,
            download: None,
            spoken: 0,
        };
        assert_eq!(view.status(), "Loading the speech model…");
        let downloading = VoiceView {
            download: Some(DownloadView {
                model: SpeechModel::Base,
                fraction: Some(0.5),
            }),
            ..view
        };
        assert!(downloading.status().starts_with("Downloading"));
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
