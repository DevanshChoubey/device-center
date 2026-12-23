//! The mice and keyboards on USB, as the app holds them.
//!
//! `dc_api::input_devices` finds and reads them on a thread of its own; this type keeps the last list
//! it gave. Nothing here waits: `InputHub::tick` looks at what is there. Nothing can be changed.

use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use dc_api::input_devices::{InputDevices, InputSnapshot};
use dc_api::{ApiError, Repaint};
use dc_core::Clock;

/// The mice and keyboards of this computer.
#[derive(Default)]
pub struct InputHub {
    starting: Option<Receiver<InputDevices>>,
    service: Option<InputDevices>,
    list: Vec<InputSnapshot>,
}

impl InputHub {
    /// Starts looking for them on a thread of its own, which also reads the id key (`key`). Without a
    /// key, or on a system where they are not supported yet, there are none.
    #[must_use]
    pub fn start(
        key: impl FnOnce() -> Option<[u8; 32]> + Send + 'static,
        clock: Clock,
        repaint: Repaint,
    ) -> Self {
        let (tx, starting) = sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("dc-input-devices".to_owned())
            .spawn(move || {
                let Some(key) = key() else { return };
                match InputDevices::start(key, clock, repaint.clone()) {
                    Ok(devices) => {
                        // The app is gone when this fails; dropping them closes every device.
                        let _ = tx.send(devices);
                        repaint();
                    }
                    Err(ApiError::NotSupported { .. }) => {}
                    Err(error) => tracing::warn!(%error, "the mice and keyboards are not read"),
                }
            });
        if let Err(error) = thread {
            tracing::warn!(%error, "the mice and keyboards are not read");
        }
        Self {
            starting: Some(starting),
            ..Self::default()
        }
    }

    /// The hub on a service that runs already (tests).
    #[cfg(any(test, feature = "test-seams"))]
    #[must_use]
    pub fn on(service: InputDevices) -> Self {
        Self {
            service: Some(service),
            ..Self::default()
        }
    }

    /// The devices as of the last tick.
    #[must_use]
    pub fn list(&self) -> &[InputSnapshot] {
        &self.list
    }

    /// Takes in what happened since the last call; whether there is anything new to draw.
    pub(crate) fn tick(&mut self) -> bool {
        match self.starting.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(Ok(service)) => {
                self.service = Some(service);
                self.starting = None;
            }
            Some(Err(TryRecvError::Disconnected)) => self.starting = None,
        }
        let Some(service) = &self.service else {
            return false;
        };
        let list = service.snapshots();
        let changed = list != self.list;
        self.list = list;
        changed
    }
}
