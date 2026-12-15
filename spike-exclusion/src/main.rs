//! Throwaway spike for the ticket "Verify Screen-share exclusion on a real call on macOS".
//!
//! Opens two windows: an editor window (the root viewport) and a Prompter window
//! that scrolls the Script. Both request screen-share exclusion, which can be
//! toggled at runtime to compare what the other side of a call sees.

mod frame_stats;
mod prompter;
mod sample_script;

use eframe::egui;
use prompter::{Prompter, PrompterSettings};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Spike: Script editor")
            .with_inner_size([520.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "exclusion-spike",
        options,
        Box::new(|_cc| Ok(Box::new(SpikeApp::default()))),
    )
}

struct SpikeApp {
    script: String,
    settings: PrompterSettings,
    prompter: Prompter,
    exclusion_enabled: bool,
    /// The exclusion state last sent to the OS, so the command is sent only on change.
    exclusion_applied: Option<bool>,
}

impl Default for SpikeApp {
    fn default() -> Self {
        Self {
            script: sample_script::TEXT.to_owned(),
            settings: PrompterSettings::default(),
            prompter: Prompter::default(),
            exclusion_enabled: true,
            exclusion_applied: None,
        }
    }
}

impl SpikeApp {
    fn apply_exclusion(&mut self, ctx: &egui::Context) {
        if self.exclusion_applied == Some(self.exclusion_enabled) {
            return;
        }
        let command = egui::ViewportCommand::ContentProtected(self.exclusion_enabled);
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, command.clone());
        ctx.send_viewport_cmd_to(Prompter::viewport_id(), command);
        self.exclusion_applied = Some(self.exclusion_enabled);
    }

    fn controls_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Prompter controls");
        ui.checkbox(
            &mut self.exclusion_enabled,
            "Screen-share exclusion (both windows)",
        )
        .on_hover_text("Untick to compare: the windows should then appear in the share.");
        ui.checkbox(
            &mut self.settings.paused,
            "Paused (Space in the Prompter window)",
        );
        ui.add(
            egui::Slider::new(&mut self.settings.speed_px_per_sec, 5.0..=300.0)
                .text("Scroll speed (px/s)"),
        );
        ui.add(
            egui::Slider::new(&mut self.settings.background_alpha, 0.0..=1.0)
                .text("Background opacity"),
        );
        ui.add(egui::Slider::new(&mut self.settings.font_size, 16.0..=72.0).text("Font size"));
        if ui.button("Restart from top").clicked() {
            self.prompter.restart();
        }
        ui.separator();
        ui.label(self.prompter.stats_summary());
        ui.separator();
        ui.heading("Script");
    }
}

impl eframe::App for SpikeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            self.controls_ui(ui);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_sized(
                    ui.available_size(),
                    egui::TextEdit::multiline(&mut self.script),
                );
            });
        });
        self.prompter.show(&ctx, &self.script, &mut self.settings);
        // Sent after the Prompter viewport exists, so its first frame is covered too.
        self.apply_exclusion(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent, so the Prompter window's own background alpha decides what shows through.
        [0.0; 4]
    }
}
