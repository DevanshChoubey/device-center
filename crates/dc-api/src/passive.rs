//! The devices for a program that runs beside the app and must never be in its way: a desktop
//! widget that starts at login (`dcx batteries --passive`).
//!
//! Only one program can hold a device's control channel. So this never opens one: while the app
//! runs, the devices are the app's, over the local connection ([`crate::control`]); while it does
//! not, they are what the system says of them (paired, connected), with no reading. It goes over to
//! the app when the app starts and back when it closes.
//!
//! On Linux the app's socket appearing wakes it, and nothing else does. Elsewhere it looks every
//! 30 s while the app is not running.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::control::{Client, ControlError};
use crate::{ApiError, DeviceManager, DeviceSnapshot, ManagerConfig, Repaint};

#[cfg(target_os = "linux")]
mod inotify;
#[cfg(not(target_os = "linux"))]
mod now_and_then;

#[cfg(target_os = "linux")]
use inotify::{Wake, Watch};
#[cfg(not(target_os = "linux"))]
use now_and_then::{Wake, Watch};

/// How long to leave Bluetooth, or an app that does not answer, alone after it could not be used.
const AGAIN: Duration = Duration::from_mins(1);

/// Starts a device manager with the configuration given, which has [`ManagerConfig::passive`] set.
/// Called off the UI thread, and again later when it failed.
pub type Starter = Box<dyn FnMut(ManagerConfig, Repaint) -> Result<DeviceManager, ApiError> + Send>;
type Finder = Box<dyn Fn(Repaint) -> Result<Option<Client>, ControlError> + Send>;

/// The devices at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beside {
    /// Whether they are the running app's. If not, nothing was read from them.
    pub from_app: bool,
    /// The devices.
    pub devices: Vec<DeviceSnapshot>,
    /// What keeps the app's devices, or without it the system's, from being shown.
    pub problem: Option<String>,
}

#[derive(Default)]
struct Slot {
    client: Option<Client>,
    manager: Option<DeviceManager>,
    app_problem: Option<String>,
    /// Why there is no `manager`.
    no_manager: Option<String>,
    ready: bool,
}

struct Shared {
    slot: Mutex<Slot>,
    stop: AtomicBool,
}

impl Shared {
    fn slot(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The devices, followed until this is dropped.
pub struct Passive {
    shared: Arc<Shared>,
    wake: Wake,
}

impl std::fmt::Debug for Passive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Passive").finish_non_exhaustive()
    }
}

impl Passive {
    /// Follows the devices of this user's app, or of `start` while there is none. `key` is the one
    /// the app derives ids with ([`crate::load_or_create_id_key`]). `repaint` is
    /// called after every change. Returns at once.
    ///
    /// # Errors
    /// [`ApiError::Startup`] when its thread cannot be started.
    pub fn start(key: [u8; 32], start: Starter, repaint: Repaint) -> Result<Self, ApiError> {
        #[cfg(unix)]
        let base = crate::control::base();
        #[cfg(not(unix))]
        let base = None;
        Self::follow(key, start, Box::new(Client::find), base, repaint, AGAIN)
    }

    /// Follows only `start`, whether an app runs or not. For replayed devices.
    ///
    /// # Errors
    /// As [`Passive::start`].
    pub fn without_app(key: [u8; 32], start: Starter, repaint: Repaint) -> Result<Self, ApiError> {
        Self::follow(key, start, Box::new(|_| Ok(None)), None, repaint, AGAIN)
    }

    fn follow(
        key: [u8; 32],
        start: Starter,
        find: Finder,
        base: Option<PathBuf>,
        repaint: Repaint,
        again: Duration,
    ) -> Result<Self, ApiError> {
        let failed = |e: std::io::Error| ApiError::Startup(e.kind().to_string());
        let (wake, watch) = Watch::new(base).map_err(failed)?;
        let shared = Arc::new(Shared {
            slot: Mutex::default(),
            stop: AtomicBool::new(false),
        });
        let worker = Worker {
            shared: Arc::clone(&shared),
            wake: wake.clone(),
            watch,
            key,
            start,
            find,
            repaint,
            again,
        };
        std::thread::Builder::new()
            .name("dc-passive".to_owned())
            .spawn(move || worker.run())
            .map_err(failed)?;
        Ok(Self { shared, wake })
    }

    /// Whether it is known if the app runs, and the devices are listed or cannot be.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.shared.slot().ready
    }

    /// The devices now. All of them are from one side: never some of the app's and some not.
    #[must_use]
    pub fn devices(&self) -> Beside {
        let slot = self.shared.slot();
        if let Some(client) = &slot.client {
            let devices = client.devices();
            let problem = client.problem().map(|e| e.to_string());
            // Asked after reading them: a connection that ended has no devices.
            if !client.closed() {
                return Beside {
                    from_app: true,
                    devices,
                    problem,
                };
            }
        }
        // As it is now: it lists again when Bluetooth goes on or off.
        let listing = slot.manager.as_ref().and_then(|m| m.listed().poll());
        Beside {
            from_app: false,
            devices: slot.manager.as_ref().map_or_default(DeviceManager::devices),
            problem: slot
                .app_problem
                .clone()
                .or_else(|| slot.no_manager.clone())
                .or_else(|| listing.and_then(Result::err).map(|e| e.to_string())),
        }
    }
}

impl Drop for Passive {
    // Does not wait: the thread may be inside a call that takes seconds to give up.
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.wake.wake();
    }
}

struct Worker {
    shared: Arc<Shared>,
    wake: Wake,
    watch: Watch,
    key: [u8; 32],
    start: Starter,
    find: Finder,
    repaint: Repaint,
    /// How long until what could not be used is tried again.
    again: Duration,
}

impl Worker {
    fn run(mut self) {
        while !self.shared.stop.load(Ordering::SeqCst) {
            // Before looking, so an app that starts right after the look is not missed.
            self.watch.arm();
            self.look_for_app();
            self.keep_manager();
            self.shared.slot().ready = true;
            (self.repaint)();
            let limit = {
                let slot = self.shared.slot();
                (slot.manager.is_none() || slot.app_problem.is_some()).then_some(self.again)
            };
            self.watch.wait(limit);
        }
        // Outside the lock: closing them can wait for their threads.
        let ended = std::mem::take(&mut *self.shared.slot());
        drop(ended);
    }

    /// Goes over to the app, once it has sent every device, or away from one that closed.
    fn look_for_app(&self) {
        let old = {
            let mut slot = self.shared.slot();
            match &slot.client {
                Some(client) if !client.closed() => return,
                Some(_) | None => slot.client.take(),
            }
        };
        drop(old);
        let (wake, repaint) = (self.wake.clone(), Arc::clone(&self.repaint));
        let changed: Repaint = Arc::new(move || {
            repaint();
            // The connection may have ended.
            wake.wake();
        });
        let (client, problem) = match (self.find)(changed) {
            Ok(Some(client)) => {
                // An app that cannot list (Bluetooth is off) is kept: it says when it can.
                let _ = client.listed().wait();
                (Some(client), None)
            }
            Ok(None) => (None, None),
            Err(e) => (None, Some(e.to_string())),
        };
        let mut slot = self.shared.slot();
        slot.client = client;
        slot.app_problem = problem;
    }

    /// Keeps the passive manager running, also beside the app: it is listed already when the app
    /// closes, so no device goes missing in between.
    fn keep_manager(&mut self) {
        if self.shared.slot().manager.is_some() {
            return;
        }
        let config = ManagerConfig {
            passive: true,
            ..ManagerConfig::new(self.key)
        };
        let started = (self.start)(config, Arc::clone(&self.repaint));
        let (manager, problem) = match started {
            Ok(manager) => {
                let _ = manager.listed().wait();
                (Some(manager), None)
            }
            Err(e) => (None, Some(e.to_string())),
        };
        let mut slot = self.shared.slot();
        slot.manager = manager;
        slot.no_manager = problem;
    }
}

#[cfg(all(test, unix))]
mod tests;
