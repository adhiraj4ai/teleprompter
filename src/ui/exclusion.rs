//! Screen-share exclusion for the app's windows.

use std::collections::HashSet;

use eframe::egui;

/// Sends `ContentProtected(true)` to each viewport once.
///
/// egui maps it to `NSWindow.sharingType = .none` on macOS and
/// `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` on Windows.
#[derive(Default)]
pub struct ScreenShareExclusion {
    protected: HashSet<egui::ViewportId>,
}

impl ScreenShareExclusion {
    pub fn ensure(&mut self, ctx: &egui::Context, viewport: egui::ViewportId) {
        if self.protected.insert(viewport) {
            ctx.send_viewport_cmd_to(viewport, egui::ViewportCommand::ContentProtected(true));
        }
    }
}
