//! Sound correction for the app, on a thread of its own: starting and stopping a filter takes
//! seconds, and a file chooser stays open as long as the user likes (it gets one more thread).
//! Devices are named by their [`DeviceId`]; no address leaves this module (rule D7).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, sync_channel};

use dc_core::DeviceId;

use super::{Engine, Host, Look, SoundFixError, Status, Store, name_from_file};
use crate::DesktopError;
use crate::mic::DeviceIds;

/// How many requests may wait for the thread.
const ASKS: usize = 8;

/// Opens a file chooser and waits. `Ok(None)`: closed without a file. Blocking.
pub type Picker = Arc<dyn Fn() -> Result<Option<PathBuf>, DesktopError> + Send + Sync>;

/// Where answers go. May block until the app has taken earlier ones.
pub type Sink = Arc<dyn Fn(Answer) + Send + Sync>;

/// What is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    /// Read where it stands.
    Read,
    /// Turn it on (with the chosen profile) or off.
    Set(bool),
    /// Let the user pick a profile file, and import it.
    Choose,
    /// Use an imported profile for this device.
    Use(String),
    /// The file chooser's answer (the thread's own).
    Picked(Result<Option<PathBuf>, DesktopError>),
}

/// One request, for one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The device whose page asks.
    pub device: DeviceId,
    /// The app's number for this request, given back with the answer; `None` for a read.
    pub request: Option<u64>,
    /// What is asked.
    pub what: What,
}

/// Where correction stands for one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Running {
    /// Off.
    Off,
    /// It ended by itself.
    Stopped,
    /// `PipeWire` shows it linked into these headphones.
    On {
        /// How much the level is lowered (0 or less, thousandths of a dB).
        preamp: i64,
    },
    /// Loaded, and these headphones are not an output now.
    Waiting,
    /// These headphones are connected and `PipeWire` does not show it linked.
    NotRunning,
    /// It is on for other headphones (their name, when they are connected).
    Elsewhere(Option<String>),
}

/// A profile, as the page names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    /// Its name.
    pub name: String,
    /// How many filters it has.
    pub filters: usize,
}

/// What the page of one device is drawn from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// The session manager can attach a filter to one output.
    pub smart_filters: bool,
    /// `EasyEffects` runs.
    pub easy_effects: bool,
    /// These headphones are an output of the sound system.
    pub connected: bool,
    /// The profile of this device (the running one while it is on for it).
    pub chosen: Option<Chosen>,
    /// Every imported profile's name.
    pub profiles: Vec<String>,
    /// Where correction stands.
    pub running: Running,
}

/// A change that did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// `PipeWire` did not show it running, so it was removed.
    NotConfirmed,
    /// Turning it on failed for another reason.
    TurnOn(SoundFixError),
    /// Turning it off was not confirmed.
    TurnOff,
    /// The file was not imported.
    Import(SoundFixError),
    /// No file chooser could be opened.
    NoChooser,
}

/// The answer to an [`Ask`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The device asked about.
    pub device: DeviceId,
    /// The request's number.
    pub request: Option<u64>,
    /// The reading after the request, or why there is none.
    pub reading: Result<Reading, DesktopError>,
    /// What did not happen.
    pub failure: Option<Failure>,
    /// The profile just imported.
    pub imported: Option<Chosen>,
}

impl Answer {
    /// The answer when nothing could be asked.
    #[must_use]
    pub fn unread(ask: &Ask, error: DesktopError) -> Self {
        Self {
            device: ask.device,
            request: ask.request,
            reading: Err(error),
            failure: None,
            imported: None,
        }
    }
}

/// Sound correction over an [`Engine`], a [`Store`] and a file chooser.
pub struct SoundFix {
    engine: Engine,
    store: Store,
    ids: DeviceIds,
    picker: Picker,
    /// The headphones whose filter ended by itself, until it is turned on again.
    stopped: Option<DeviceId>,
}

impl SoundFix {
    /// Over `host`, keeping profiles in `store`.
    #[must_use]
    pub fn new(host: Box<dyn Host>, store: Store, ids: DeviceIds, picker: Picker) -> Self {
        Self {
            engine: Engine::new(host),
            store,
            ids,
            picker,
            stopped: None,
        }
    }

    /// Runs it on a thread of its own; answers go to `sink`. `None` when the thread did not
    /// start.
    #[must_use]
    pub fn spawn(mut self, sink: Sink) -> Option<SyncSender<Ask>> {
        let (asks, inbox) = sync_channel::<Ask>(ASKS);
        // The chooser's thread answers through our own queue.
        let own = asks.clone();
        std::thread::Builder::new()
            .name("dc-soundfix".to_owned())
            .spawn(move || {
                while let Ok(ask) = inbox.recv() {
                    if ask.what == What::Choose {
                        self.choose(&ask, own.clone());
                    } else {
                        sink(self.answer(&ask));
                    }
                }
            })
            .map_err(|error| tracing::warn!(%error, "sound correction did not start"))
            .ok()?;
        Some(asks)
    }

    fn choose(&self, ask: &Ask, own: SyncSender<Ask>) {
        let (device, request) = (ask.device, ask.request);
        let picker = Arc::clone(&self.picker);
        let spawned = std::thread::Builder::new()
            .name("dc-chooser".to_owned())
            .spawn(move || {
                let what = What::Picked(picker());
                // Fails only once the app has gone.
                let _ = own.send(Ask {
                    device,
                    request,
                    what,
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "the file chooser did not start");
        }
    }

    /// Does what `ask` asks (not [`What::Choose`], which [`SoundFix::spawn`] handles) and reads
    /// the result back.
    pub fn answer(&mut self, ask: &Ask) -> Answer {
        let mut failure = None;
        let mut imported = None;
        match &ask.what {
            What::Read | What::Choose | What::Picked(Ok(None)) => {}
            What::Set(true) => failure = self.turn_on(ask.device).err(),
            What::Set(false) => {
                if let Err(error) = self.engine.turn_off() {
                    tracing::warn!(%error, "sound correction was not confirmed off");
                    failure = Some(Failure::TurnOff);
                }
                self.stopped = None;
            }
            What::Use(name) => {
                failure = self
                    .store
                    .choose(ask.device, name)
                    .err()
                    .map(Failure::Import);
            }
            What::Picked(Ok(Some(file))) => {
                let name = name_from_file(file);
                let kept = self.store.import(file, &name).and_then(|profile| {
                    self.store.choose(ask.device, &name)?;
                    Ok(Chosen {
                        filters: profile.filters.len(),
                        name,
                    })
                });
                match kept {
                    Ok(chosen) => imported = Some(chosen),
                    Err(error) => failure = Some(Failure::Import(error)),
                }
            }
            What::Picked(Err(error)) => {
                tracing::warn!(%error, "no file chooser");
                failure = Some(Failure::NoChooser);
            }
        }
        Answer {
            device: ask.device,
            request: ask.request,
            reading: self.read(ask.device),
            failure,
            imported,
        }
    }

    fn turn_on(&mut self, device: DeviceId) -> Result<(), Failure> {
        let go = |s: &mut Self| -> Result<(), SoundFixError> {
            let name = s.store.chosen(device).ok_or(SoundFixError::NoProfile)?;
            let profile = s.store.load(&name)?;
            let look = s.engine.look()?;
            // One that was started and never showed running is replaced.
            if matches!(look.status, Status::NotRunning { .. }) {
                s.engine.turn_off()?;
            }
            let address = look
                .sinks
                .iter()
                .map(|(address, _)| *address)
                .find(|a| s.ids.of(*a) == device)
                .ok_or(SoundFixError::NotConnected)?;
            s.engine.turn_on_at(&name, &profile, address)?;
            s.stopped = None;
            Ok(())
        };
        go(self).map_err(|error| {
            tracing::warn!(%error, "sound correction was not turned on");
            match error {
                SoundFixError::NotConfirmed => Failure::NotConfirmed,
                other @ (SoundFixError::Sound(_)
                | SoundFixError::Profile(_)
                | SoundFixError::NeedsWirePlumber
                | SoundFixError::EasyEffects
                | SoundFixError::AlreadyOn
                | SoundFixError::NotConnected
                | SoundFixError::Several(_)
                | SoundFixError::StillThere
                | SoundFixError::NoProfile
                | SoundFixError::BadName) => Failure::TurnOn(other),
            }
        })
    }

    fn read(&mut self, device: DeviceId) -> Result<Reading, DesktopError> {
        let look = match self.engine.look() {
            Ok(look) => look,
            Err(SoundFixError::NeedsWirePlumber) => Look {
                smart_filters: false,
                easy_effects: false,
                sinks: Vec::new(),
                on_address: None,
                status: Status::Off,
            },
            Err(SoundFixError::Sound(error)) => return Err(error),
            Err(other) => return Err(DesktopError::Refused(other.to_string())),
        };
        let of = |a: [u8; 6]| self.ids.of(a);
        let on = look.on_address.map(of);
        if look.status == Status::Stopped {
            self.stopped = on;
        }
        let connected = look.sinks.iter().any(|(a, _)| of(*a) == device);
        let other = || {
            let name = look
                .sinks
                .iter()
                .find(|(a, _)| Some(of(*a)) == on)
                .map(|(_, name)| name.clone());
            Running::Elsewhere(name)
        };
        let mine = on == Some(device);
        let mut running_profile = None;
        let running = match &look.status {
            Status::Off | Status::Stopped => {
                if self.stopped == Some(device) {
                    Running::Stopped
                } else {
                    Running::Off
                }
            }
            Status::On {
                profile, preamp, ..
            } if mine => {
                running_profile = Some(profile.clone());
                Running::On { preamp: *preamp }
            }
            Status::Waiting { profile } if mine => {
                running_profile = Some(profile.clone());
                Running::Waiting
            }
            Status::NotRunning { profile } if mine => {
                running_profile = Some(profile.clone());
                Running::NotRunning
            }
            Status::On { .. } | Status::Waiting { .. } | Status::NotRunning { .. } => other(),
        };
        let chosen = running_profile
            .or_else(|| self.store.chosen(device))
            .and_then(|name| {
                let filters = self.store.load(&name).ok()?.filters.len();
                Some(Chosen { name, filters })
            });
        Ok(Reading {
            smart_filters: look.smart_filters,
            easy_effects: look.easy_effects,
            connected,
            chosen,
            profiles: self.store.names().unwrap_or_default(),
            running,
        })
    }
}

/// Sound correction on this system, or `None` where it is not available (Windows, macOS, a
/// Linux session without a runtime or data directory).
#[must_use]
#[cfg_attr(
    not(target_os = "linux"),
    expect(clippy::needless_pass_by_value, reason = "Linux keeps the ids")
)]
pub fn for_this_system(ids: DeviceIds) -> Option<SoundFix> {
    #[cfg(target_os = "linux")]
    {
        let host = super::for_this_system()?;
        Some(SoundFix::new(
            host,
            Store::for_user()?,
            ids,
            Arc::new(|| super::picker::choose_file("Choose a ParametricEQ.txt file")),
        ))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = ids;
        None
    }
}
