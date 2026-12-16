//! Screen-share exclusion for the app's windows.

use std::collections::HashMap;

use eframe::egui;

/// Whether windows should be kept out of shares: the presenter's setting, unless the
/// development override (debug builds, `TELEPROMPTER_DEV_CAPTURABLE`) makes them
/// capturable for screenshots.
pub fn effective_protection(hide_from_shares: bool, dev_capturable: bool) -> bool {
    hide_from_shares && !dev_capturable
}

fn dev_capturable() -> bool {
    cfg!(debug_assertions) && std::env::var_os("TELEPROMPTER_DEV_CAPTURABLE").is_some()
}

/// Sends `ContentProtected` to each viewport whenever its value should change.
///
/// egui maps it to `NSWindow.sharingType = .none` on macOS and
/// `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` on Windows.
#[derive(Default)]
pub struct ScreenShareExclusion {
    applied: HashMap<egui::ViewportId, bool>,
}

impl ScreenShareExclusion {
    /// Makes `viewport` hidden from shares or capturable, per `hide_from_shares`.
    pub fn ensure(
        &mut self,
        ctx: &egui::Context,
        viewport: egui::ViewportId,
        hide_from_shares: bool,
    ) {
        let protect = effective_protection(hide_from_shares, dev_capturable());
        if self.needs_command(viewport, protect) {
            ctx.send_viewport_cmd_to(viewport, egui::ViewportCommand::ContentProtected(protect));
        }
    }

    /// Records `protect` for `viewport`; true when it differs from what was sent.
    fn needs_command(&mut self, viewport: egui::ViewportId, protect: bool) -> bool {
        // A new window starts capturable, so "capturable" needs no command.
        let current = self.applied.get(&viewport).copied().unwrap_or(false);
        self.applied.insert(viewport, protect);
        current != protect
    }

    /// Drops a closed viewport so reopening it reapplies the setting.
    pub fn forget(&mut self, viewport: egui::ViewportId) {
        self.applied.remove(&viewport);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_decides_unless_the_dev_override_is_on() {
        assert!(effective_protection(true, false));
        assert!(!effective_protection(false, false));
        assert!(!effective_protection(true, true));
    }

    #[test]
    fn a_command_goes_out_only_when_the_value_changes() {
        let mut exclusion = ScreenShareExclusion::default();
        let window = egui::ViewportId::ROOT;
        assert!(exclusion.needs_command(window, true));
        assert!(!exclusion.needs_command(window, true));
        assert!(
            exclusion.needs_command(window, false),
            "turning hiding off applies live"
        );
        assert!(exclusion.needs_command(window, true));
        exclusion.forget(window);
        assert!(
            exclusion.needs_command(window, true),
            "a reopened window gets it again"
        );
    }
}
