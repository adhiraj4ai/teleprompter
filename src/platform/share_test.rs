//! "Test my share": ask the OS's capture system whether it would capture the Prompter.

use std::fmt;

/// What the capture system reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareTestOutcome {
    /// The Prompter window was not offered for capture.
    PrompterHidden,
    /// The Prompter window can be captured.
    PrompterVisible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShareTestError {
    /// Screen Recording permission was refused.
    PermissionDenied,
    /// The capture system failed for another reason.
    Failed(String),
}

impl fmt::Display for ShareTestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShareTestError::PermissionDenied => {
                f.write_str("Screen Recording permission was refused")
            }
            ShareTestError::Failed(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for ShareTestError {}

pub type ShareTestResult = Result<ShareTestOutcome, ShareTestError>;

/// Runs the share test. `done` is called once, from any thread.
pub trait ShareTester {
    /// Whether this OS has a test at all. The button is hidden when it doesn't.
    fn available(&self) -> bool;

    fn start(&self, done: Box<dyn FnOnce(ShareTestResult) + Send>);
}

/// For systems with no capture test.
pub struct NoShareTest;

impl ShareTester for NoShareTest {
    fn available(&self) -> bool {
        false
    }

    fn start(&self, done: Box<dyn FnOnce(ShareTestResult) + Send>) {
        done(Err(ShareTestError::Failed(
            "there is no share test on this system".into(),
        )));
    }
}

/// How a result reads to the presenter: whether it is good news, and the message.
/// Every message says the test is a signal, not proof.
pub fn describe(result: &ShareTestResult) -> (bool, String) {
    match result {
        Ok(ShareTestOutcome::PrompterHidden) => (
            true,
            "Share test: macOS did not offer the Prompter window for capture. That's a good \
             sign, not proof: check your call's own preview too."
                .into(),
        ),
        Ok(ShareTestOutcome::PrompterVisible) => (
            false,
            format!(
                "Share test: the Prompter window can be captured on this Mac. {}",
                super::SHARE_TIP
            ),
        ),
        Err(ShareTestError::PermissionDenied) => (
            false,
            "Share test needs Screen Recording permission. Allow Teleprompter in System \
             Settings › Privacy & Security › Screen Recording, then try again."
                .into(),
        ),
        Err(ShareTestError::Failed(reason)) => {
            (false, format!("Share test could not run: {reason}."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_prompter_is_good_news_but_not_proof() {
        let (good, text) = describe(&Ok(ShareTestOutcome::PrompterHidden));
        assert!(good);
        assert!(text.contains("not proof"));
    }

    #[test]
    fn a_visible_prompter_comes_with_the_safe_setup_advice() {
        let (good, text) = describe(&Ok(ShareTestOutcome::PrompterVisible));
        assert!(!good);
        assert!(text.contains(crate::platform::SHARE_TIP));
    }

    #[test]
    fn a_refused_permission_says_where_to_allow_it() {
        let (good, text) = describe(&Err(ShareTestError::PermissionDenied));
        assert!(!good);
        assert!(text.contains("Screen Recording"));
    }

    #[test]
    fn other_failures_carry_the_reason() {
        let (good, text) = describe(&Err(ShareTestError::Failed("boom".into())));
        assert!(!good);
        assert!(text.contains("boom"));
    }

    #[test]
    fn systems_without_a_test_say_so() {
        let tester = NoShareTest;
        assert!(!tester.available());
        let (tx, rx) = std::sync::mpsc::channel();
        tester.start(Box::new(move |result| tx.send(result).unwrap()));
        assert!(rx.recv().unwrap().is_err());
    }
}
