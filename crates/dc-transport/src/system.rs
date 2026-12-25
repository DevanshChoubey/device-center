//! The operating system's Bluetooth stack, chosen at compile time.

use std::sync::Arc;

use crate::{BoxFuture, Transport, TransportError};

/// Opens the Bluetooth stack of this operating system: BlueZ on Linux, WinRT on Windows,
/// IOBluetooth on macOS. Anywhere else it answers [`TransportError::Unsupported`].
///
/// The future is `Send`.
pub fn system_transport() -> BoxFuture<'static, Result<Arc<dyn Transport>, TransportError>> {
    #[cfg(target_os = "linux")]
    {
        Box::pin(async {
            let bluez = crate::BluezTransport::new().await?;
            let transport: Arc<dyn Transport> = Arc::new(bluez);
            Ok(transport)
        })
    }
    #[cfg(target_os = "windows")]
    {
        crate::winrt::open_system()
    }
    #[cfg(target_os = "macos")]
    {
        crate::iobluetooth::open_system()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        Box::pin(async {
            Err(TransportError::Unsupported {
                reason: "device-center has no Bluetooth backend for this operating system",
            })
        })
    }
}

/// The name of the backend [`system_transport`] opens on this build: `"BlueZ"`, `"WinRT"`,
/// `"IOBluetooth"` or `"none"`. It touches no OS stack.
pub fn system_backend() -> &'static str {
    if cfg!(target_os = "linux") {
        "BlueZ"
    } else if cfg!(target_os = "windows") {
        "WinRT"
    } else if cfg!(target_os = "macos") {
        "IOBluetooth"
    } else {
        "none"
    }
}

/// The version of Windows (`10.0.26100.1`), or `None` when it does not say and on every other
/// system.
#[must_use]
pub fn system_version() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        dc_transport_windows::system_version()
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// The stack `work` gets, in bytes: what the main thread has on Linux and macOS.
const WORK_STACK: usize = 8 * 1024 * 1024;

/// Runs `work` while the main thread serves the OS Bluetooth stack's callbacks, for a program
/// with no UI loop of its own; call it from the main thread. On macOS, IOBluetooth delivers every
/// callback on the main thread's run loop, so the main thread runs that loop meanwhile; elsewhere it
/// just waits. `work` has a thread of its own everywhere, with the same stack: the main thread's differs,
/// and on Windows it is 1 MiB, which a command can need more of.
///
/// # Errors
/// The panic `work` ended with, or why its thread could not start.
pub fn run_with_main_loop<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> std::thread::Result<T> {
    #[cfg(target_os = "macos")]
    {
        dc_transport_macos::run_with_main_loop(work, WORK_STACK)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let worker = std::thread::Builder::new()
            .name("dc-main-work".to_owned())
            .stack_size(WORK_STACK)
            .spawn(work);
        match worker {
            Ok(worker) => worker.join(),
            Err(error) => Err(Box::new(error.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_starts_bluez() {
        assert_eq!(system_backend(), "BlueZ");
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn windows_starts_winrt() {
        assert_eq!(system_backend(), "WinRT");
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_starts_iobluetooth() {
        assert_eq!(system_backend(), "IOBluetooth");
    }
}
