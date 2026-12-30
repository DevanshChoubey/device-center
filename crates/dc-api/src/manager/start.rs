//! Starting the manager: on its own runtime and `dc-api` thread, with a transport given or
//! built there (the OS Bluetooth stack for [`DeviceManager::start_system`]).

use std::sync::Arc;
use std::time::Duration;

use dc_core::Clock;
use dc_transport::{Transport, TransportError};

use crate::{ApiError, DeviceManager, ManagerConfig, Repaint};

/// How long [`DeviceManager::start_system`] waits for the OS Bluetooth service.
pub const SYSTEM_START_TIMEOUT: Duration = Duration::from_secs(10);

/// How long the end of the runtime waits for blocking calls still running.
const BLOCKING_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);

/// The [`ApiError`] for a transport that could not start: `Unsupported` is a refusal, anything
/// else a transport failure.
#[expect(
    clippy::needless_pass_by_value,
    reason = "used as the `map_err` function, which hands over the error by value"
)]
fn api_error(e: TransportError) -> ApiError {
    match e {
        TransportError::Unsupported { reason } => ApiError::NotSupported { reason },
        TransportError::ServiceGone => ApiError::BluetoothServiceGone,
        TransportError::AdapterMissing
        | TransportError::AdapterOff
        | TransportError::NotPaired
        | TransportError::NotConnected
        | TransportError::ProfileBusy
        | TransportError::HeldBySystem
        | TransportError::ConnectionRefused
        | TransportError::Timeout
        | TransportError::ServiceNotFound
        | TransportError::NotOnThisPlatform
        | TransportError::Os(_)
        | TransportError::PermissionDenied => ApiError::Transport(e.to_string()),
    }
}

/// The configuration on the computer's own Bluetooth: macOS talks to AirPods itself, so there the
/// link of this app is opened only when the person chose it.
fn for_this_system(mut config: ManagerConfig, macos: bool) -> ManagerConfig {
    config.asks_before_apples_link |= macos;
    config
}

impl DeviceManager {
    /// Starts the manager on its own runtime (2 worker threads) and a `dc-api` thread.
    ///
    /// Returns at once; the first listing of paired devices runs in the background (see
    /// [`DeviceManager::listed`]). `repaint` is called whenever a snapshot changes or a ticket is
    /// answered.
    ///
    /// # Errors
    /// [`ApiError::Startup`] if the runtime or its thread cannot be created.
    pub fn start(
        transport: Arc<dyn Transport>,
        clock: Clock,
        repaint: Repaint,
        config: ManagerConfig,
    ) -> Result<Self, ApiError> {
        Self::start_built(move || async move { Ok(transport) }, clock, repaint, config)
    }

    /// Starts the manager on the operating system's Bluetooth stack, as [`DeviceManager::start`]
    /// does with a transport: BlueZ over D-Bus on Linux, WinRT on Windows, IOBluetooth on macOS
    /// (`dc_transport::system_transport`). The connection is made on the manager's runtime, and
    /// this call blocks until it is made or fails, for up to [`SYSTEM_START_TIMEOUT`]. Call it off
    /// the UI thread (rule D1), for example from a start-up thread whose result the UI polls;
    /// never on the UI thread, which must not block.
    ///
    /// # Errors
    /// - [`ApiError::Transport`] if the stack cannot be reached (no system bus, no answer in time).
    /// - [`ApiError::Startup`] if the runtime or its thread cannot be created.
    /// - [`ApiError::NotSupported`] if this operating system or build has no working Bluetooth
    ///   backend (the backend says why).
    pub fn start_system(
        clock: Clock,
        repaint: Repaint,
        config: ManagerConfig,
    ) -> Result<Self, ApiError> {
        let config = for_this_system(config, cfg!(target_os = "macos"));
        Self::start_built(
            || async {
                #[cfg(feature = "testing")]
                if let Some(error) = crate::testing::system_bluetooth_withheld() {
                    return Err(api_error(error));
                }
                dc_transport::system_transport().await.map_err(api_error)
            },
            clock,
            repaint,
            config,
        )
    }

    /// Starts the manager with the transport `build` makes on the manager's runtime.
    fn start_built<B, F>(
        build: B,
        clock: Clock,
        repaint: Repaint,
        config: ManagerConfig,
    ) -> Result<Self, ApiError>
    where
        B: FnOnce() -> F + Send + 'static,
        F: Future<Output = Result<Arc<dyn Transport>, ApiError>>,
    {
        Self::start_built_within(build, SYSTEM_START_TIMEOUT, clock, repaint, config)
    }

    fn start_built_within<B, F>(
        build: B,
        limit: Duration,
        clock: Clock,
        repaint: Repaint,
        config: ManagerConfig,
    ) -> Result<Self, ApiError>
    where
        B: FnOnce() -> F + Send + 'static,
        F: Future<Output = Result<Arc<dyn Transport>, ApiError>>,
    {
        crate::ui_guard::may_block("DeviceManager::start");
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("dc-api-worker")
            .enable_all()
            .build()
            .map_err(|e| ApiError::Startup(e.to_string()))?;
        let (started_tx, started_rx) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("dc-api".to_owned())
            .spawn(move || {
                let outcome = runtime.block_on(async {
                    tokio::time::timeout(limit, build())
                        .await
                        .unwrap_or_else(|_| {
                            Err(ApiError::Transport(format!(
                                "the Bluetooth service did not answer within {} s",
                                limit.as_secs()
                            )))
                        })
                });
                match outcome {
                    Ok(transport) => {
                        let (manager, task) = Self::build(
                            runtime.handle().clone(),
                            transport,
                            clock,
                            repaint,
                            config,
                        );
                        if started_tx.send(Ok(manager)).is_ok() {
                            runtime.block_on(task);
                        }
                    }
                    Err(error) => {
                        let _ = started_tx.send(Err(error));
                    }
                }
                // Ended here, on a plain thread: pending tickets answer `Shutdown`. A blocking call
                // that never returns (a wedged Bluetooth socket) is left behind after the limit.
                runtime.shutdown_timeout(BLOCKING_LIMIT);
            })
            .map_err(|e| ApiError::Startup(e.to_string()))?;
        started_rx.recv().unwrap_or_else(|_| {
            Err(ApiError::Startup(
                "the background worker stopped while starting".to_owned(),
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use dc_transport::{BtAddr, PairedDevice};
    use tokio::runtime::Handle;

    use super::*;

    fn recorded() -> Arc<dyn Transport> {
        let device = PairedDevice {
            addr: BtAddr([2, 0, 0, 0, 0, 1]),
            name: Some("Studio Cans".to_owned()),
            modalias: None,
            uuids: Vec::new(),
            connected: true,
            identity_known: true,
        };
        let fixture = dc_transport::parse("").unwrap();
        Arc::new(dc_transport::RecordedTransport::new(device, fixture))
    }

    #[test]
    fn on_macos_the_link_to_airpods_is_always_asked_for() {
        let asks = |macos| {
            super::for_this_system(ManagerConfig::new([0; 32]), macos).asks_before_apples_link
        };
        assert!(asks(true));
        assert!(!asks(false));
    }

    #[test]
    fn start_built_reports_the_builder_error() {
        let result = DeviceManager::start_built(
            || async { Err(ApiError::Transport("no system bus".to_owned())) },
            Clock::system(),
            Arc::new(|| {}),
            ManagerConfig::new([0; 32]),
        );
        assert_eq!(
            result.err(),
            Some(ApiError::Transport("no system bus".to_owned()))
        );
    }

    #[test]
    fn start_built_builds_the_transport_on_the_manager_runtime() {
        // The builder runs inside the manager's runtime (BluezTransport::new needs one).
        let manager = DeviceManager::start_built(
            || async {
                Handle::try_current().map_err(|e| ApiError::Startup(e.to_string()))?;
                Ok(recorded())
            },
            Clock::system(),
            Arc::new(|| {}),
            ManagerConfig::new([0; 32]),
        )
        .unwrap();
        assert_eq!(manager.listed().wait(), Ok(()));
        assert_eq!(manager.devices().len(), 1);
        assert_eq!(manager.shutdown().wait(), Ok(()));
    }

    #[test]
    fn start_built_times_out_a_builder_that_never_answers() {
        let result = DeviceManager::start_built_within(
            std::future::pending,
            Duration::from_millis(50),
            Clock::system(),
            Arc::new(|| {}),
            ManagerConfig::new([0; 32]),
        );
        assert!(
            matches!(&result, Err(ApiError::Transport(m)) if m.contains("did not answer")),
            "{result:?}"
        );
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    #[test]
    fn start_system_is_not_supported_off_linux() {
        let result = DeviceManager::start_system(
            Clock::system(),
            Arc::new(|| {}),
            ManagerConfig::new([0; 32]),
        );
        assert!(matches!(result, Err(ApiError::NotSupported { .. })));
    }

    #[test]
    fn start_maps_unsupported_to_not_supported() {
        // Behaviour defined here (Calls made item 3).
        assert!(matches!(
            api_error(TransportError::Unsupported {
                reason: "no backend"
            }),
            ApiError::NotSupported {
                reason: "no backend"
            }
        ));
        assert!(matches!(
            api_error(TransportError::AdapterOff),
            ApiError::Transport(m) if m == "the Bluetooth adapter is switched off"
        ));
        let result = DeviceManager::start_built(
            || async {
                Err(api_error(TransportError::Unsupported {
                    reason: "no backend",
                }))
            },
            Clock::system(),
            Arc::new(|| {}),
            ManagerConfig::new([0; 32]),
        );
        assert!(
            matches!(
                result,
                Err(ApiError::NotSupported {
                    reason: "no backend"
                })
            ),
            "{result:?}"
        );
    }
}
