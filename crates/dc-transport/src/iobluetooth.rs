//! The macOS (IOBluetooth) backend's entry point. The backend itself lives in
//! `dc-transport-macos` and is wired in by the macOS track.

#[cfg(target_os = "macos")]
use std::sync::Arc;

#[cfg(target_os = "macos")]
use crate::{BoxFuture, Transport, TransportError};

/// Opens the IOBluetooth stack. Until the macOS track lands this answers
/// [`TransportError::Unsupported`].
#[cfg(target_os = "macos")]
pub(crate) fn open_system() -> BoxFuture<'static, Result<Arc<dyn Transport>, TransportError>> {
    Box::pin(async {
        Err(TransportError::Unsupported {
            reason: "device-center reaches Bluetooth devices only on Linux so far",
        })
    })
}
