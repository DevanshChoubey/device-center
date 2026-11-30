//! The cancel guard for awaited WinRT operations.
//!
//! `windows-future` 0.3.2 `AsyncFuture` has no `Drop`, so dropping an awaited operation leaves it
//! running. [`CancelOnDrop`] calls `IAsyncInfo::Cancel` on drop unless the await completed.

use windows::core::Interface;
use windows_future::IAsyncInfo;

use crate::pending::Pending;

/// Cancels the held operation when dropped before [`CancelOnDrop::completed`].
///
/// It holds the operation, not an `IAsyncInfo`: `IAsyncInfo` is `!Send`, which would make the
/// awaiting future `!Send`, while the operation types are `Send`.
pub(crate) struct CancelOnDrop<T: Interface> {
    op: Option<T>,
    state: Pending,
}

impl<T: Interface> CancelOnDrop<T> {
    /// Guards `op`; the caller awaits `op` itself.
    pub(crate) fn new(op: &T) -> Self {
        Self {
            op: Some(op.clone()),
            state: Pending::new(),
        }
    }

    /// The await finished (with a result or an error); dropping no longer cancels.
    pub(crate) fn completed(&mut self) {
        self.state.complete();
    }
}

impl<T: Interface> Drop for CancelOnDrop<T> {
    fn drop(&mut self) {
        if self.state.should_cancel()
            && let Some(op) = self.op.take()
            && let Ok(info) = op.cast::<IAsyncInfo>()
        {
            // A drop cannot report a failed cancel.
            let _ = info.Cancel();
        }
    }
}

/// Awaits a WinRT operation with a [`CancelOnDrop`] guard; yields `windows::core::Result<T>`.
macro_rules! awaited {
    ($op:expr) => {
        match $op {
            Ok(op) => {
                let mut guard = $crate::sys::cancel::CancelOnDrop::new(&op);
                let result = op.await;
                guard.completed();
                result
            }
            Err(e) => Err(e),
        }
    };
}
pub(crate) use awaited;
