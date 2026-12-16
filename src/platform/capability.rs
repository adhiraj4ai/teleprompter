//! How far the OS honours a window's request to stay out of screen captures.

/// The OS and version the app runs on, as far as share safety cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    MacOs { major: u64 },
    Windows { build: u64 },
    Linux,
    Other,
}

/// How much the app can promise about keeping its windows out of shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareSafety {
    /// The OS excludes the windows from capture (Windows 10 2004 and later).
    Hidden,
    /// The windows ask to be excluded, but some capture paths ignore it
    /// (macOS 15+ ScreenCaptureKit captures them anyway).
    HiddenWhereAllowed,
    /// The windows will show in shares.
    MayBeVisible,
    /// The presenter turned hiding off, so the windows show in shares on purpose.
    Off,
}

/// First Windows build with `WDA_EXCLUDEFROMCAPTURE` (Windows 10 version 2004).
pub const FIRST_EXCLUDING_WINDOWS_BUILD: u64 = 19041;

impl Os {
    pub fn share_safety(self) -> ShareSafety {
        match self {
            Os::Windows { build } if build >= FIRST_EXCLUDING_WINDOWS_BUILD => ShareSafety::Hidden,
            Os::MacOs { .. } => ShareSafety::HiddenWhereAllowed,
            Os::Windows { .. } | Os::Linux | Os::Other => ShareSafety::MayBeVisible,
        }
    }

    /// The running OS. An unreadable version counts as the oldest, so the app errs
    /// towards warning.
    pub fn current() -> Self {
        let info = os_info::get();
        let numbers = match info.version() {
            os_info::Version::Semantic(major, minor, patch) => Some((*major, *minor, *patch)),
            _ => None,
        };
        if cfg!(target_os = "macos") {
            Os::MacOs {
                major: numbers.map_or(0, |(major, _, _)| major),
            }
        } else if cfg!(target_os = "windows") {
            Os::Windows {
                build: numbers.map_or(0, |(_, _, build)| build),
            }
        } else if cfg!(target_os = "linux") {
            Os::Linux
        } else {
            Os::Other
        }
    }
}

impl ShareSafety {
    /// The short status shown in the editor.
    pub fn label(self) -> &'static str {
        match self {
            ShareSafety::Hidden => "Hidden from screen shares",
            ShareSafety::HiddenWhereAllowed => "Hidden where macOS allows",
            ShareSafety::MayBeVisible => "May be visible in shares",
            ShareSafety::Off => "Visible in shares",
        }
    }

    /// The longer explanation behind the status.
    pub fn explanation(self) -> &'static str {
        match self {
            ShareSafety::Hidden => {
                "Windows keeps both windows out of screen shares and recordings."
            }
            ShareSafety::HiddenWhereAllowed => {
                "Both windows ask macOS to stay out of shares, but on macOS 15 and later some \
                 apps capture them anyway when you share your entire screen."
            }
            ShareSafety::MayBeVisible => {
                "This system can't keep the windows out of shares (Windows 10 before version \
                 2004, or an unsupported OS). Anyone watching your shared screen may see them."
            }
            ShareSafety::Off => {
                "Hide from Screen Sharing is off, so anyone watching your shared screen or a \
                 recording sees Teleprompter's windows, Script included. Turn it back on in \
                 Settings or the ☰ menu."
            }
        }
    }

    /// The warning badge the Prompter carries, if any.
    pub fn badge(self) -> Option<&'static str> {
        match self {
            ShareSafety::MayBeVisible => Some("⚠ May be visible in shares"),
            ShareSafety::Off => Some("● Visible in shares"),
            ShareSafety::Hidden | ShareSafety::HiddenWhereAllowed => None,
        }
    }

    /// Whether the Prompter should carry a warning badge.
    pub fn needs_badge(self) -> bool {
        self.badge().is_some()
    }

    /// The status once the presenter's choice is taken into account: `Off` when they
    /// turned hiding off, otherwise what this system can do.
    pub fn with_hiding(self, hide: bool) -> ShareSafety {
        if hide { self } else { ShareSafety::Off }
    }

    /// Whether the safe-setup tip is worth showing at first launch.
    pub fn needs_tip(self) -> bool {
        self != ShareSafety::Hidden
    }
}

/// The safe-setup advice shown at first launch and under Help.
pub const SHARE_TIP: &str = "Share a window or app, not your entire screen, or keep the \
    Prompter on a display you don't share.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_hiding_off_shows_a_visible_badge_whatever_the_system() {
        for system in [
            ShareSafety::Hidden,
            ShareSafety::HiddenWhereAllowed,
            ShareSafety::MayBeVisible,
        ] {
            assert_eq!(system.with_hiding(true), system);
            assert_eq!(system.with_hiding(false), ShareSafety::Off);
        }
        assert_eq!(ShareSafety::Off.badge(), Some("● Visible in shares"));
        assert_eq!(ShareSafety::Hidden.badge(), None);
        assert!(
            ShareSafety::HiddenWhereAllowed
                .with_hiding(false)
                .needs_badge()
        );
    }

    #[test]
    fn windows_from_2004_hides_the_windows() {
        assert_eq!(
            Os::Windows { build: 19041 }.share_safety(),
            ShareSafety::Hidden
        );
        assert_eq!(
            Os::Windows { build: 26100 }.share_safety(),
            ShareSafety::Hidden
        );
    }

    #[test]
    fn older_windows_may_show_them_and_gets_a_badge() {
        let safety = Os::Windows { build: 18363 }.share_safety();
        assert_eq!(safety, ShareSafety::MayBeVisible);
        assert!(safety.needs_badge());
        assert_eq!(
            Os::Windows { build: 0 }.share_safety(),
            ShareSafety::MayBeVisible
        );
    }

    #[test]
    fn macos_is_best_effort_on_every_version() {
        for major in [12, 14, 15, 26] {
            let safety = Os::MacOs { major }.share_safety();
            assert_eq!(safety, ShareSafety::HiddenWhereAllowed);
            assert!(!safety.needs_badge());
            assert!(safety.needs_tip());
        }
    }

    #[test]
    fn other_systems_may_show_the_windows() {
        assert_eq!(Os::Linux.share_safety(), ShareSafety::MayBeVisible);
        assert_eq!(Os::Other.share_safety(), ShareSafety::MayBeVisible);
    }

    #[test]
    fn only_a_real_promise_skips_the_tip() {
        assert!(!ShareSafety::Hidden.needs_tip());
        assert!(ShareSafety::MayBeVisible.needs_tip());
    }

    #[test]
    fn the_macos_wording_never_promises_invisibility() {
        assert_eq!(
            ShareSafety::HiddenWhereAllowed.label(),
            "Hidden where macOS allows"
        );
    }
}
