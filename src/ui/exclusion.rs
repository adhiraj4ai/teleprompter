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
        // Debug builds only: lets screenshots of the UI be taken while developing.
        #[cfg(debug_assertions)]
        if std::env::var_os("TELEPROMPTER_DEV_CAPTURABLE").is_some() {
            return;
        }
        if self.protected.insert(viewport) {
            ctx.send_viewport_cmd_to(viewport, egui::ViewportCommand::ContentProtected(true));
        }
    }

    /// Drops a closed viewport so reopening it reapplies screen-share exclusion.
    pub fn forget(&mut self, viewport: egui::ViewportId) {
        self.protected.remove(&viewport);
    }
}
