//! OS specifics: how far screen-share exclusion can be trusted, and the macOS share test.

mod capability;
#[cfg(target_os = "macos")]
mod macos;
mod screens;
mod share_test;

pub use capability::{FIRST_EXCLUDING_WINDOWS_BUILD, Os, SHARE_TIP, ShareSafety};
pub use screens::screens;
pub use share_test::{
    NoShareTest, ShareTestError, ShareTestOutcome, ShareTestResult, ShareTester, describe,
};

/// The share test for this OS.
pub fn share_tester() -> Box<dyn ShareTester> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::ScreenCaptureKitTest)
    }
    #[cfg(not(target_os = "macos"))]
    {
        Box::new(NoShareTest)
    }
}
