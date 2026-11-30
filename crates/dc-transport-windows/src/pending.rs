//! The pure half of the cancel guard: whether a WinRT operation is still outstanding.

/// Tracks whether an awaited WinRT operation has finished.
#[derive(Debug)]
pub struct Pending {
    done: bool,
}

impl Pending {
    /// An operation that is outstanding.
    #[must_use]
    pub fn new() -> Self {
        Self { done: false }
    }

    /// The operation finished, with a result or an error.
    pub fn complete(&mut self) {
        self.done = true;
    }

    /// Whether dropping now must cancel the operation: true until [`Pending::complete`].
    #[must_use]
    pub fn should_cancel(&self) -> bool {
        !self.done
    }
}

impl Default for Pending {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_cancels_until_completed() {
        // Review I3: windows-future 0.3.2 AsyncFuture has no Drop, so a dropped await must cancel.
        let mut p = Pending::new();
        assert!(p.should_cancel());
        p.complete();
        assert!(!p.should_cancel());
    }
}
