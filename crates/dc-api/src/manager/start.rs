//! Starting the manager: on its own runtime and `dc-api` thread, with a transport given or
//! built there (the OS Bluetooth stack for [`DeviceManager::start_system`]).

use std::sync::Arc;
use std::time::Duration;

use dc_core::Clock;
use dc_transport::Transport;

use crate::{ApiError, DeviceManager, ManagerConfig, Repaint};

/// How long [`DeviceManager::start_system`] waits for the OS Bluetooth service.
pub const SYSTEM_START_TIMEOUT: Duration = Duration::from_secs(10);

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
    /// does with a transport: BlueZ over D-Bus on Linux. The connection to BlueZ is made on the
    /// manager's runtime, and this call blocks until it is made or fails, for up to
    /// [`SYSTEM_START_TIMEOUT`]. Call it off the UI thread (rule D1), for example from a
    /// start-up thread whose result the UI polls; never on the UI thread, which must not block.
    ///
    /// # Errors
    /// - [`ApiError::Transport`] if BlueZ cannot be reached (no system bus, no answer in time).
    /// - [`ApiError::Startup`] if the runtime or its thread cannot be created.
    /// - [`ApiError::NotSupported`] on Windows and macOS, whose Bluetooth backends are not
    ///   written yet.
    pub fn start_system(
        clock: Clock,
        repaint: Repaint,
        config: ManagerConfig,
    ) -> Result<Self, ApiError> {
        #[cfg(target_os = "linux")]
        {
            Self::start_built(
                || async {
                    let bluez = dc_transport::BluezTransport::new()
                        .await
                        .map_err(|e| ApiError::Transport(e.to_string()))?;
                    let transport: Arc<dyn Transport> = Arc::new(bluez);
                    Ok(transport)
                },
                clock,
                repaint,
                config,
            )
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (clock, repaint, config);
            Err(ApiError::NotSupported {
                reason: "device-center reaches Bluetooth devices only on Linux so far",
            })
        }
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
                // Dropped here, on a plain thread: pending tickets answer `Shutdown`.
                drop(runtime);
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
        };
        let fixture = dc_transport::parse("").unwrap();
        Arc::new(dc_transport::RecordedTransport::new(device, fixture))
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

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn start_system_is_not_supported_off_linux() {
        let result = DeviceManager::start_system(
            Clock::system(),
            Arc::new(|| {}),
            ManagerConfig::new([0; 32]),
        );
        assert!(matches!(result, Err(ApiError::NotSupported { .. })));
    }
}
