//! The Prompter window: scrolls the Script at a constant speed over a translucent background.

use eframe::egui;

use crate::frame_stats::FrameStats;

/// Per-Reading settings, edited from the editor window.
pub struct PrompterSettings {
    pub speed_px_per_sec: f32,
    pub background_alpha: f32,
    pub font_size: f32,
    pub paused: bool,
}

impl Default for PrompterSettings {
    fn default() -> Self {
        Self {
            speed_px_per_sec: 40.0,
            background_alpha: 0.6,
            font_size: 36.0,
            paused: false,
        }
    }
}

const SPEED_STEP_PX_PER_SEC: f32 = 5.0;
const TEXT_MARGIN: f32 = 24.0;

#[derive(Default)]
pub struct Prompter {
    scroll_offset: f32,
    stats: FrameStats,
}

impl Prompter {
    pub fn viewport_id() -> egui::ViewportId {
        egui::ViewportId::from_hash_of("prompter")
    }

    pub fn restart(&mut self) {
        self.scroll_offset = 0.0;
    }

    pub fn stats_summary(&self) -> String {
        self.stats.summary()
    }

    pub fn show(&mut self, ctx: &egui::Context, script: &str, settings: &mut PrompterSettings) {
        let builder = egui::ViewportBuilder::default()
            .with_title("Spike: Prompter")
            .with_inner_size([720.0, 360.0])
            .with_transparent(true)
            .with_has_shadow(false)
            .with_always_on_top();

        ctx.show_viewport_immediate(Self::viewport_id(), builder, |ui, _class| {
            self.frame(ui, script, settings);
        });
    }

    fn frame(&mut self, ui: &mut egui::Ui, script: &str, settings: &mut PrompterSettings) {
        let dt = ui.input(|i| i.stable_dt);
        self.stats.record(dt);
        handle_keys(ui, settings);

        if !settings.paused {
            self.scroll_offset += settings.speed_px_per_sec * dt;
        }

        let rect = ui.max_rect();
        let painter = ui.painter_at(rect);
        let alpha = (settings.background_alpha * 255.0).round() as u8;
        painter.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(alpha));

        let galley = painter.layout(
            script.to_owned(),
            egui::FontId::proportional(settings.font_size),
            egui::Color32::WHITE,
            rect.width() - 2.0 * TEXT_MARGIN,
        );
        let text_top = rect.top() + rect.height() / 3.0 - self.scroll_offset;
        painter.galley(
            egui::pos2(rect.left() + TEXT_MARGIN, text_top),
            galley,
            egui::Color32::WHITE,
        );

        // Keep animating even with no input, so scrolling and frame timing are continuous.
        ui.ctx().request_repaint();
    }
}

fn handle_keys(ui: &egui::Ui, settings: &mut PrompterSettings) {
    ui.input(|i| {
        if i.key_pressed(egui::Key::Space) {
            settings.paused = !settings.paused;
        }
        if i.key_pressed(egui::Key::ArrowUp) {
            settings.speed_px_per_sec += SPEED_STEP_PX_PER_SEC;
        }
        if i.key_pressed(egui::Key::ArrowDown) {
            settings.speed_px_per_sec =
                (settings.speed_px_per_sec - SPEED_STEP_PX_PER_SEC).max(0.0);
        }
    });
}
