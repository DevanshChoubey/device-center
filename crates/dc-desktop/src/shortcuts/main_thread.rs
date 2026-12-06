//! Hot keys that live on the app's main thread (macOS).
//!
//! Carbon delivers a hot key to the application's event target, which only the main thread's
//! run loop dispatches (`HIToolbox` `CarbonEvents.h`, `RegisterEventHotKey`). The desktop thread
//! cannot own them, so it gets a [`MainKeysProxy`], a [`NativeHotKeys`] that hands each call to
//! the [`MainKeys`] the app keeps on its main thread and pumps from its event loop
//! ([`MainKeys::pump`]). The proxy waits a bounded time for each answer; nothing on the main
//! thread ever waits for the desktop thread. Shaped like the tray's `TrayProxy`.

use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::time::Duration;

use super::own::{NativeHotKeys, PressFn};
use super::{Keys, ShortcutError};
use crate::DesktopError;
use crate::service::Wake;

/// How many calls may wait for the main thread.
const REQUESTS: usize = 16;
/// How long a call waits for the main thread to answer.
pub const KEYS_WAIT: Duration = Duration::from_secs(5);

/// The hot keys themselves, on the main thread. The real ones are Carbon's; tests use fakes.
pub trait MainHotKeys {
    /// Gets ready; each later press goes to `on_press` with its number, on the main thread.
    ///
    /// # Errors
    /// When the system's hot keys cannot be used.
    fn start(&mut self, on_press: PressFn) -> Result<(), ShortcutError>;

    /// Registers `keys` under `number`.
    ///
    /// # Errors
    /// [`ShortcutError::NotAccepted`] when the system refuses them.
    fn register(&mut self, number: u32, keys: Keys) -> Result<(), ShortcutError>;

    /// Takes away what is registered under `number`.
    fn unregister(&mut self, number: u32);

    /// Takes every hot key away.
    fn stop(&mut self);
}

type Reply = SyncSender<Result<(), ShortcutError>>;

enum Request {
    Start(PressFn, Reply),
    Register(u32, Keys, Reply),
    Unregister(u32),
    Stop,
}

/// The desktop thread's end: a [`NativeHotKeys`] that asks the [`MainKeys`].
pub struct MainKeysProxy {
    requests: SyncSender<Request>,
    wake: Wake,
    wait: Duration,
}

/// The main thread's end: makes the hot keys on the first start and acts on every call.
pub struct MainKeys {
    requests: Receiver<Request>,
    make: Box<dyn FnMut() -> Box<dyn MainHotKeys>>,
    native: Option<Box<dyn MainHotKeys>>,
}

/// A proxy and the main-thread hot keys it asks. `make` builds them (on the main thread, on the
/// first start); `wake` gets the main thread's loop to call [`MainKeys::pump`]; each call waits
/// `wait` for its answer.
pub fn main_thread_keys(
    make: Box<dyn FnMut() -> Box<dyn MainHotKeys>>,
    wake: Wake,
    wait: Duration,
) -> (MainKeysProxy, MainKeys) {
    let (tx, rx) = sync_channel(REQUESTS);
    (
        MainKeysProxy {
            requests: tx,
            wake,
            wait,
        },
        MainKeys {
            requests: rx,
            make,
            native: None,
        },
    )
}

impl MainKeysProxy {
    fn send(&self, request: Request) -> Result<(), ShortcutError> {
        match self.requests.try_send(request) {
            Ok(()) => {
                (self.wake)();
                Ok(())
            }
            Err(TrySendError::Full(_)) => Err(DesktopError::Refused(
                "the window's loop is not taking shortcut requests".to_owned(),
            )
            .into()),
            Err(TrySendError::Disconnected(_)) => Err(DesktopError::NoService.into()),
        }
    }

    fn call(&self, request: impl FnOnce(Reply) -> Request) -> Result<(), ShortcutError> {
        let (reply, answer) = sync_channel(1);
        self.send(request(reply))?;
        match answer.recv_timeout(self.wait) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err(DesktopError::Refused(
                "the window's loop did not answer in time".to_owned(),
            )
            .into()),
            Err(RecvTimeoutError::Disconnected) => Err(DesktopError::NoService.into()),
        }
    }
}

impl NativeHotKeys for MainKeysProxy {
    fn start(&mut self, on_press: PressFn) -> Result<(), ShortcutError> {
        self.call(|reply| Request::Start(on_press, reply))
    }

    fn register(&mut self, number: u32, keys: Keys) -> Result<(), ShortcutError> {
        self.call(|reply| Request::Register(number, keys, reply))
    }

    fn unregister(&mut self, number: u32) {
        if let Err(error) = self.send(Request::Unregister(number)) {
            tracing::debug!(%error, "a shortcut was not taken away");
        }
    }

    fn stop(&mut self) {
        if let Err(error) = self.send(Request::Stop) {
            tracing::debug!(%error, "the shortcuts were not stopped");
        }
    }
}

impl MainKeys {
    /// Acts on every waiting call. Call it on the main thread, from the event loop, each time
    /// the proxy wakes it; it never blocks.
    pub fn pump(&mut self) {
        while let Ok(request) = self.requests.try_recv() {
            match request {
                Request::Start(on_press, reply) => {
                    let native = self.native.get_or_insert_with(&mut self.make);
                    // The proxy may have stopped waiting; then its start failed for it.
                    drop(reply.try_send(native.start(on_press)));
                }
                Request::Register(number, keys, reply) => {
                    let result = match self.native.as_mut() {
                        Some(native) => native.register(number, keys),
                        None => Err(DesktopError::NotOnThisSystem.into()),
                    };
                    if reply.try_send(result.clone()).is_err() && result.is_ok() {
                        // Nobody heard that it worked: take it away again, so what the app
                        // shows (not set) stays true.
                        if let Some(native) = self.native.as_mut() {
                            native.unregister(number);
                        }
                    }
                }
                Request::Unregister(number) => {
                    if let Some(native) = self.native.as_mut() {
                        native.unregister(number);
                    }
                }
                Request::Stop => {
                    if let Some(mut native) = self.native.take() {
                        native.stop();
                    }
                }
            }
        }
    }
}
