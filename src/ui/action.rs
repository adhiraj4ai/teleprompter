//! Everything the presenter can ask for in the window, and the questions the app can ask.

use std::path::PathBuf;

use crate::hotkeys::{Binding, HotkeyAction};
use crate::platform::ShareSafety;
use crate::reading::Jump;
use crate::settings::{Appearance, MouseActions, MouseInput, Point};

/// What the presenter asked for in the window this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum UiAction {
    Open,
    OpenPath(PathBuf),
    New,
    Save,
    SaveAs,
    Quit,
    /// The editor buffer changed.
    TextChanged,
    TogglePlay,
    Faster,
    Slower,
    SetCountdown(bool),
    Jump(Jump),
    FontLarger,
    FontSmaller,
    FontReset,
    SetAppearance(Appearance),
    SetMouse(MouseActions),
    /// Bind (or with `None`, unbind) a global hotkey.
    SetHotkey(HotkeyAction, Option<Binding>),
    ResetHotkeys,
    /// Go ahead with a binding that needs an OS permission.
    AllowPermission,
    /// Move to this scroll offset, as the progress bar does.
    Seek(f32),
    /// The wheel, a click or a double click over the Script.
    Mouse(MouseInput),
    /// The window was dragged to a new spot.
    Moved(Point),
    /// The saved spot was off screen, so the window went back to top-centre.
    PlacementReset,
    ShowShareTip,
    DismissShareTip,
    TestShare,
    SaveThenContinue,
    DiscardThenContinue,
    OpenLossy,
    /// Go to the Section the presenter was in last time.
    Resume,
    ClearRecent,
    CancelChoice,
}

/// A question waiting for the presenter's answer before the app goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingChoice<Next> {
    UnsavedChanges {
        name: String,
        then: Next,
    },
    OpenLossy {
        path: PathBuf,
    },
    /// Offer to go back to Section `section`, titled `title`.
    Resume {
        title: String,
        section: usize,
    },
    /// Explain the permission `binding` needs before binding it to `action`.
    HotkeyPermission {
        action: HotkeyAction,
        binding: Binding,
    },
    /// The safe-setup advice for screen sharing.
    ShareTip,
}

/// What the window shows about screen-share safety.
#[derive(Debug, Clone, Copy)]
pub struct ShareView {
    pub safety: ShareSafety,
    /// "Test my share" exists on this OS.
    pub test_available: bool,
    pub test_running: bool,
}
