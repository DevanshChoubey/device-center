//! The crate's error: which call failed, and its `HRESULT`.

/// A Core Audio or WinRT call that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{call} failed (HRESULT 0x{code:08X})")]
pub struct AudioError {
    /// The call, as Windows names it.
    pub call: &'static str,
    /// Its `HRESULT`, as an unsigned number.
    pub code: u32,
}

impl AudioError {
    /// The error of `call` with this `HRESULT`.
    #[must_use]
    pub fn new(call: &'static str, code: u32) -> Self {
        Self { call, code }
    }
}
