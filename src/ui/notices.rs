//! User-visible notices: every failure the presenter should know about ends up here.

use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub level: NoticeLevel,
    pub text: String,
}

/// A queue of dismissible notices shown at the top of the editor window.
#[derive(Default)]
pub struct Notices {
    items: Vec<Notice>,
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
        self.items.push(Notice { level, text });
    }

    /// Takes away notices starting with `prefix`, such as one that no longer applies.
    pub fn dismiss_matching(&mut self, prefix: &str) {
        self.items.retain(|n| !n.text.starts_with(prefix));
    }

    pub fn items(&self) -> &[Notice] {
        &self.items
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let mut dismissed = None;
        for (index, notice) in self.items.iter().enumerate() {
            let color = match notice.level {
                NoticeLevel::Info => ui.visuals().text_color(),
                NoticeLevel::Error => ui.visuals().error_fg_color,
            };
            ui.horizontal(|ui| {
                ui.colored_label(color, &notice.text);
                if ui.small_button("Dismiss").clicked() {
                    dismissed = Some(index);
                }
            });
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
}
