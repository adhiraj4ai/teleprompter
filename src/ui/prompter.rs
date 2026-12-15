//! The Prompter window: shows the Script for the presenter to read.

use eframe::egui;

use crate::script::{Block, ScriptDocument};

pub const FONT_SIZE: f32 = 40.0;

pub fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("prompter")
}

pub fn show(ctx: &egui::Context, document: &ScriptDocument) {
    let builder = egui::ViewportBuilder::default()
        .with_title(format!("Prompter: {}", document.display_name()))
        .with_inner_size([800.0, 300.0])
        .with_always_on_top();

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        egui::CentralPanel::default().show(ui, |ui| {
            for block in document.blocks() {
                match block {
                    Block::Paragraph(text) => {
                        ui.label(egui::RichText::new(text).size(FONT_SIZE));
                    }
                }
                ui.add_space(FONT_SIZE * 0.6);
            }
        });
    });
}
