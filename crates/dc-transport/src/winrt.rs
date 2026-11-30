//! The Windows (WinRT) backend's entry point. The backend itself lives in `dc-transport-windows`
//! and is wired in by the Windows track.

#[cfg(target_os = "windows")]
use std::sync::Arc;

#[cfg(target_os = "windows")]
use crate::{BoxFuture, Transport, TransportError};

/// Opens the WinRT Bluetooth stack. Until the Windows track lands this answers
/// [`TransportError::Unsupported`].
#[cfg(target_os = "windows")]
pub(crate) fn open_system() -> BoxFuture<'static, Result<Arc<dyn Transport>, TransportError>> {
    Box::pin(async {
        Err(TransportError::Unsupported {
            reason: "device-center reaches Bluetooth devices only on Linux so far",
        })
    })
}
