//! What `dcx` makes of failing to open the app's pipe on Windows. Pure, so it is tested on every
//! target: an app that runs is never mistaken for none, which would let `dcx` go around it.

use super::ControlError;

// derived-doc: https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--0-499-
// (read 2026-12-06).
/// No pipe of that name: no app runs.
const ERROR_FILE_NOT_FOUND: i32 = 2;
/// The pipe's access list does not let this process in.
const ERROR_ACCESS_DENIED: i32 = 5;
/// Every instance is in use: the app is between two clients, or closing.
const ERROR_PIPE_BUSY: i32 = 231;

/// The next step after an open failed with the system error `os_error`.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// No app runs.
    NoApp,
    /// Try again shortly.
    Wait,
    /// An app runs and cannot be asked.
    Fail(ControlError),
}

/// What an open that failed with `os_error` means; `time_left` says whether waiting longer for
/// a busy pipe is allowed.
pub(super) fn after_open(os_error: Option<i32>, time_left: bool) -> Next {
    match os_error {
        Some(ERROR_FILE_NOT_FOUND) => Next::NoApp,
        Some(ERROR_PIPE_BUSY) if time_left => Next::Wait,
        Some(ERROR_ACCESS_DENIED) => Next::Fail(ControlError::Unsafe(
            "it was opened by another user or another sign-in".to_owned(),
        )),
        Some(_) | None => Next::Fail(ControlError::NotAnswering),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_pipe_means_no_app() {
        assert_eq!(after_open(Some(ERROR_FILE_NOT_FOUND), false), Next::NoApp);
        assert_eq!(after_open(Some(ERROR_PIPE_BUSY), true), Next::Wait);
        // A busy app that stays busy does not answer; it is not absent.
        assert_eq!(
            after_open(Some(ERROR_PIPE_BUSY), false),
            Next::Fail(ControlError::NotAnswering)
        );
        assert!(matches!(
            after_open(Some(ERROR_ACCESS_DENIED), true),
            Next::Fail(ControlError::Unsafe(_))
        ));
        assert_eq!(
            after_open(Some(1_234), true),
            Next::Fail(ControlError::NotAnswering)
        );
        assert_eq!(
            after_open(None, true),
            Next::Fail(ControlError::NotAnswering)
        );
    }
}
