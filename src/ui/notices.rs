//! User-visible notices: every failure the presenter should know about ends up here.

use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub level: NoticeLevel,
    pub text: String,
    /// When it was first on screen, in seconds. `None` until then, so a tip that has to
    /// wait still gets its full time.
    first_shown: Option<f64>,
}

/// How long a tip stays, and how much of that is spent fading out, in seconds. Tips go
/// away on their own; problems stay until dismissed.
const TIP_SECONDS: f64 = 6.5;
const FADE_SECONDS: f64 = 0.7;

/// A queue of dismissible notices shown at the top of the editor window.
#[derive(Default)]
pub struct Notices {
    items: Vec<Notice>,
}

fn seconds_left(notice: &Notice, now: f64) -> f64 {
    TIP_SECONDS - notice.first_shown.map_or(0.0, |start| now - start)
}

/// 1 while a notice is up, falling to 0 as a tip's time runs out.
fn opacity(notice: &Notice, now: f64) -> f32 {
    if notice.level == NoticeLevel::Error {
        return 1.0;
    }
    (seconds_left(notice, now) / FADE_SECONDS).clamp(0.0, 1.0) as f32
}

/// A small cross, drawn rather than typed: the app's font has no such character.
pub(super) fn close_mark(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Dismiss"));
    let grey = if response.hovered() { 255 } else { 150 };
    super::icons::paint(
        ui.painter(),
        super::icons::Icon::Close,
        egui::Rect::from_center_size(rect.center(), egui::vec2(12.0, 12.0)),
        egui::Color32::from_gray(grey),
    );
    response.on_hover_text("Dismiss")
}

impl Notices {
    pub fn error(&mut self, text: impl Into<String>) {
        self.push(NoticeLevel::Error, text.into());
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.push(NoticeLevel::Info, text.into());
    }

    fn push(&mut self, level: NoticeLevel, text: String) {
        // The same message twice in a row adds nothing.
        if self.items.last().is_some_and(|n| n.text == text) {
            return;
        }
        self.items.push(Notice {
            level,
            text,
            first_shown: None,
        });
    }

    /// Takes away notices starting with `prefix`, such as one that no longer applies.
    pub fn dismiss_matching(&mut self, prefix: &str) {
        self.items.retain(|n| !n.text.starts_with(prefix));
    }

    pub fn items(&self) -> &[Notice] {
        &self.items
    }

    /// Starts the clock of tips about to be shown at `now`, and drops the ones whose time
    /// is up.
    pub fn tick(&mut self, now: f64) {
        for notice in &mut self.items {
            notice.first_shown.get_or_insert(now);
        }
        self.items
            .retain(|n| n.level == NoticeLevel::Error || seconds_left(n, now) > 0.0);
    }

    /// Draws the notices as small toasts: a coloured dot, the text, and a close mark.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let mut dismissed = None;
        let now = ui.input(|i| i.time);
        // The newest few only, so a burst never walls off the Script.
        let first = self.items.len().saturating_sub(3);
        for (index, notice) in self.items.iter().enumerate().skip(first) {
            let (dot, text) = match notice.level {
                NoticeLevel::Info => (super::theme::ACCENT, egui::Color32::from_gray(225)),
                NoticeLevel::Error => (
                    egui::Color32::from_rgb(0xFF, 0x6B, 0x6B),
                    egui::Color32::from_rgb(0xFF, 0xB4, 0xB4),
                ),
            };
            let opacity = opacity(notice, now);
            egui::Frame::new()
                .fill(egui::Color32::from_rgba_unmultiplied(22, 23, 28, 235))
                .corner_radius(16)
                .inner_margin(egui::Margin::symmetric(14, 8))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_white_alpha(30)))
                .shadow(egui::Shadow {
                    offset: [0, 4],
                    blur: 16,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(90),
                })
                .multiply_with_opacity(opacity)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 16.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 3.5, dot);
                        ui.label(egui::RichText::new(&notice.text).color(text));
                        if close_mark(ui).clicked() {
                            dismissed = Some(index);
                        }
                    });
                });
            ui.add_space(6.0);
        }
        if self.items.iter().any(|n| n.level == NoticeLevel::Info) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        }
        if let Some(index) = dismissed {
            self.items.remove(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_notice_is_shown_once() {
        let mut notices = Notices::default();
        notices.error("Could not read file");
        notices.error("Could not read file");
        notices.info("Saved");
        assert_eq!(notices.items().len(), 2);
        assert_eq!(notices.items()[0].level, NoticeLevel::Error);
    }

    #[test]
    fn tips_fade_away_but_problems_stay() {
        let mut notices = Notices::default();
        notices.error("Could not read file");
        notices.info("Saved");
        // However long it took to get on screen, a tip starts fresh.
        notices.tick(500.0);
        assert_eq!(notices.items().len(), 2);
        assert_eq!(opacity(&notices.items()[1], 503.0), 1.0);
        notices.tick(506.2);
        assert!(opacity(&notices.items()[1], 506.2) < 0.5);
        notices.tick(507.0);
        assert_eq!(notices.items().len(), 1);
        assert_eq!(notices.items()[0].level, NoticeLevel::Error);
    }
}
