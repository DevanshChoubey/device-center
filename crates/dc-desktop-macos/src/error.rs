//! The crate's error: which call failed, and its `OSStatus`.

/// A Core Audio call that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{call} failed (OSStatus {status})")]
pub struct AudioError {
    /// The call and the property it was about.
    pub call: &'static str,
    /// Its `OSStatus`.
    pub status: i32,
}

impl AudioError {
    /// The error of `call` with this status.
    #[must_use]
    pub fn new(call: &'static str, status: i32) -> Self {
        Self { call, status }
    }
}
