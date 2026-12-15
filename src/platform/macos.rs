//! The macOS share test, using ScreenCaptureKit.
//!
//! ScreenCaptureKit lists every window it is willing to capture. If the Prompter window
//! is on that list, an entire-screen share can show it.

use std::sync::Mutex;

use block2::RcBlock;
use objc2_foundation::NSError;
use objc2_screen_capture_kit::SCShareableContent;

use super::share_test::{ShareTestError, ShareTestOutcome, ShareTestResult, ShareTester};

/// `SCStreamErrorUserDeclined`: the presenter refused Screen Recording permission.
const USER_DECLINED: isize = -3801;

/// Title prefix of the Prompter window.
const PROMPTER_TITLE: &str = "Prompter";

pub struct ScreenCaptureKitTest;

impl ShareTester for ScreenCaptureKitTest {
    fn available(&self) -> bool {
        true
    }

    fn start(&self, done: Box<dyn FnOnce(ShareTestResult) + Send>) {
        // The handler is a `Fn` block that ScreenCaptureKit calls once; the slot lets the
        // one-shot `done` be taken out of it.
        let slot = Mutex::new(Some(done));
        let handler = RcBlock::new(
            move |content: *mut SCShareableContent, error: *mut NSError| {
                let result = unsafe { read_result(content, error) };
                if let Some(done) = slot.lock().ok().and_then(|mut slot| slot.take()) {
                    done(result);
                }
            },
        );
        // Safety: the block matches the completion-handler signature and lives as long as
        // ScreenCaptureKit keeps it (it retains the block).
        unsafe {
            SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
                true, true, &handler,
            );
        }
    }
}

/// Safety: `content` and `error` must be the pointers ScreenCaptureKit passed to the
/// completion handler (each either null or a valid object for the call's duration).
unsafe fn read_result(content: *mut SCShareableContent, error: *mut NSError) -> ShareTestResult {
    if let Some(error) = unsafe { error.as_ref() } {
        if error.code() == USER_DECLINED {
            return Err(ShareTestError::PermissionDenied);
        }
        return Err(ShareTestError::Failed(
            error.localizedDescription().to_string(),
        ));
    }
    let Some(content) = (unsafe { content.as_ref() }) else {
        return Err(ShareTestError::Failed("macOS returned nothing".into()));
    };
    let our_pid = std::process::id();
    let windows = unsafe { content.windows() };
    for index in 0..windows.count() {
        let window = windows.objectAtIndex(index);
        let ours = unsafe { window.owningApplication() }
            .is_some_and(|app| u32::try_from(unsafe { app.processID() }) == Ok(our_pid));
        let is_prompter = unsafe { window.title() }
            .is_some_and(|title| title.to_string().starts_with(PROMPTER_TITLE));
        if ours && is_prompter {
            return Ok(ShareTestOutcome::PrompterVisible);
        }
    }
    Ok(ShareTestOutcome::PrompterHidden)
}
