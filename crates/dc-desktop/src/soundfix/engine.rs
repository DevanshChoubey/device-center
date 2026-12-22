//! Turning correction on and off over a [`Host`], the seam to the sound system.

use std::time::Duration;

use super::SoundFixError;
use super::config::{config, controls, ramp};
use super::graph::{Graph, Sink};
use super::profile::{Profile, ProfileError};
use super::response::safe_preamp;
use crate::DesktopError;

/// How often and how long `PipeWire` is asked whether a change shows.
const CONFIRM_EVERY: Duration = Duration::from_millis(100);
const CONFIRM_TRIES: u32 = 50;
/// The wait between two steps of the way back to plain sound.
const RAMP_EVERY: Duration = Duration::from_millis(100);

/// What is remembered about a filter that was started, to show and stop it later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The imported profile's name.
    pub name: String,
    /// The headphones' address (never shown or logged).
    pub address: [u8; 6],
    /// The profile as it runs: its preamp is the safe one.
    pub applied: Profile,
}

/// The sound system, as sound correction uses it. Blocking.
pub trait Host: Send {
    /// `pw-dump`'s JSON.
    ///
    /// # Errors
    /// [`DesktopError`] when it cannot be read.
    fn dump(&mut self) -> Result<String, DesktopError>;
    /// Runs a filter process with `config` and remembers `record`. It outlives the caller.
    ///
    /// # Errors
    /// [`DesktopError`] when it cannot be started.
    fn start(&mut self, config: &str, record: &Record) -> Result<(), DesktopError>;
    /// What was remembered by the last [`Host::start`] that was not stopped.
    fn record(&mut self) -> Option<Record>;
    /// Whether the filter process of the record is still running.
    fn alive(&mut self) -> bool;
    /// Sets the controls (`Props` value) of the filter node `node`.
    ///
    /// # Errors
    /// [`DesktopError`] when they cannot be sent.
    fn set_controls(&mut self, node: u64, value: &str) -> Result<(), DesktopError>;
    /// Stops our own filter process, if it runs, and forgets the record.
    ///
    /// # Errors
    /// [`DesktopError`] when it would not stop.
    fn stop(&mut self) -> Result<(), DesktopError>;
    /// Waits.
    fn wait(&mut self, time: Duration);
}

/// Connected Bluetooth headphones, as the sound system names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Headphones {
    /// The name shown in the system's sound settings.
    pub name: String,
}

/// What a successful turn-on did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnedOn {
    /// The headphones it is on for.
    pub headphones: Headphones,
    /// How much the level was lowered (0 or less, thousandths of a dB).
    pub preamp: i64,
}

/// Where correction stands, as the sound system reads it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// No filter.
    Off,
    /// The filter process ended by itself; it has been tidied away.
    Stopped,
    /// `PipeWire` shows the filter linked into the headphones.
    On {
        /// The profile's name.
        profile: String,
        /// The headphones.
        headphones: Headphones,
        /// Thousandths of a dB, 0 or less.
        preamp: i64,
        /// `EasyEffects` runs too, so the sound is changed twice.
        easy_effects: bool,
    },
    /// The filter is loaded but those headphones are not connected: nothing is being changed.
    Waiting {
        /// The profile's name.
        profile: String,
    },
    /// The headphones are connected but `PipeWire` does not show the filter linked into them.
    NotRunning {
        /// The profile's name.
        profile: String,
    },
}

/// Which connected headphones a turn-on is for.
enum Want<'a> {
    /// The one whose name contains this (any, when `None`).
    Named(Option<&'a str>),
    /// The one with this address.
    At([u8; 6]),
}

/// Everything the app's page is drawn from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// The session manager can attach a filter to one output.
    pub smart_filters: bool,
    /// `EasyEffects` runs.
    pub easy_effects: bool,
    /// The connected Bluetooth outputs: address and name.
    pub sinks: Vec<([u8; 6], String)>,
    /// The headphones the filter is for, when one was started.
    pub on_address: Option<[u8; 6]>,
    /// Where it stands.
    pub status: Status,
}

/// Sound correction over one [`Host`].
pub struct Engine {
    host: Box<dyn Host>,
}

fn matching<'a>(graph: &'a Graph, wanted: Option<&str>) -> Result<&'a Sink, SoundFixError> {
    let wanted = wanted.map(str::to_lowercase);
    let found: Vec<&Sink> = graph
        .sinks
        .iter()
        .filter(|s| {
            wanted
                .as_ref()
                .is_none_or(|w| s.name.to_lowercase().contains(w))
        })
        .collect();
    match found.as_slice() {
        [] => Err(SoundFixError::NotConnected),
        [one] => Ok(one),
        many => Err(SoundFixError::Several(
            many.iter().map(|s| s.name.clone()).collect(),
        )),
    }
}

/// Whether the filter's links (one per channel) all go into `sink`, and there is at least one.
fn plays_into(graph: &Graph, sink: u64) -> bool {
    graph
        .filter
        .as_ref()
        .is_some_and(|f| !f.plays_into.is_empty() && f.plays_into.iter().all(|to| *to == sink))
}

impl Engine {
    /// Correction over `host`.
    #[must_use]
    pub fn new(host: Box<dyn Host>) -> Self {
        Self { host }
    }

    fn graph(&mut self) -> Result<Graph, SoundFixError> {
        // No PipeWire to ask: the same answer as a sound system that cannot do it.
        let dump = self.host.dump().map_err(|e| match e {
            DesktopError::NoService => SoundFixError::NeedsWirePlumber,
            other @ (DesktopError::NotOnThisSystem
            | DesktopError::NoBus(_)
            | DesktopError::Refused(_)
            | DesktopError::Blocked
            | DesktopError::Io(_)) => SoundFixError::Sound(other),
        })?;
        Ok(super::graph::parse(&dump)?)
    }

    /// Reads the graph until `done` says so.
    fn confirm(&mut self, done: impl Fn(&Graph) -> bool) -> Result<bool, SoundFixError> {
        for _ in 0..CONFIRM_TRIES {
            if done(&self.graph()?) {
                return Ok(true);
            }
            self.host.wait(CONFIRM_EVERY);
        }
        Ok(false)
    }

    /// Turns correction on with `profile` for the headphones whose name contains `wanted` (all
    /// of them when `None`; exactly one must fit). Reports success only when `PipeWire` shows the
    /// filter linked; otherwise it is removed again.
    ///
    /// # Errors
    /// [`SoundFixError`]. Nothing is left running after an error.
    pub fn turn_on(
        &mut self,
        name: &str,
        profile: &Profile,
        wanted: Option<&str>,
    ) -> Result<TurnedOn, SoundFixError> {
        self.start_on(name, profile, &Want::Named(wanted))
    }

    /// [`Engine::turn_on`] for the headphones at `address`.
    ///
    /// # Errors
    /// [`SoundFixError`]. Nothing is left running after an error.
    pub fn turn_on_at(
        &mut self,
        name: &str,
        profile: &Profile,
        address: [u8; 6],
    ) -> Result<TurnedOn, SoundFixError> {
        self.start_on(name, profile, &Want::At(address))
    }

    fn start_on(
        &mut self,
        name: &str,
        profile: &Profile,
        want: &Want<'_>,
    ) -> Result<TurnedOn, SoundFixError> {
        let graph = self.graph()?;
        if !graph.smart_filters {
            return Err(SoundFixError::NeedsWirePlumber);
        }
        if graph.easy_effects {
            return Err(SoundFixError::EasyEffects);
        }
        if self.host.record().is_some() {
            // A process without its filter (PipeWire restarted under it) corrects nothing.
            if self.host.alive() && graph.filter.is_some() {
                return Err(SoundFixError::AlreadyOn);
            }
            self.host.stop()?;
        }
        if graph.filter.is_some() {
            return Err(SoundFixError::AlreadyOn);
        }
        let sink = match want {
            Want::Named(wanted) => matching(&graph, *wanted)?,
            Want::At(address) => graph
                .sinks
                .iter()
                .find(|s| s.address == *address)
                .ok_or(SoundFixError::NotConnected)?,
        }
        .clone();
        if profile.filters.is_empty() {
            return Err(ProfileError::Empty.into());
        }
        let mut applied = profile.clone();
        applied.preamp = safe_preamp(profile)?;
        let record = Record {
            name: name.to_owned(),
            address: sink.address,
            applied: applied.clone(),
        };
        self.host.start(&config(&applied, sink.address), &record)?;
        let linked = self.confirm(|g| plays_into(g, sink.node));
        match linked {
            Ok(true) => Ok(TurnedOn {
                headphones: Headphones { name: sink.name },
                preamp: applied.preamp,
            }),
            Ok(false) => {
                self.host.stop()?;
                Err(SoundFixError::NotConfirmed)
            }
            Err(e) => {
                self.host.stop()?;
                Err(e)
            }
        }
    }

    /// Turns correction off and removes it, bringing the level back up in small steps. Returns
    /// whether anything was on.
    ///
    /// # Errors
    /// [`SoundFixError`].
    pub fn turn_off(&mut self) -> Result<bool, SoundFixError> {
        let Some(record) = self.host.record() else {
            return Ok(false);
        };
        let was_running = self.host.alive();
        // A filter nothing plays through needs no steps; a graph that cannot be read gets none,
        // and is still stopped.
        if was_running
            && let Ok(graph) = self.graph()
            && let Some(filter) = graph.filter
            && !filter.plays_into.is_empty()
        {
            for step in ramp(&record.applied) {
                if self
                    .host
                    .set_controls(filter.node, &controls(&step))
                    .is_err()
                {
                    break;
                }
                self.host.wait(RAMP_EVERY);
            }
        }
        self.host.stop()?;
        if was_running && !self.confirm(|g| g.filter.is_none())? {
            return Err(SoundFixError::StillThere);
        }
        Ok(was_running)
    }

    /// The sound system and where correction stands, in one reading.
    ///
    /// # Errors
    /// [`SoundFixError`] when the sound system cannot be read.
    pub fn look(&mut self) -> Result<Look, SoundFixError> {
        let on_address = self.host.record().map(|r| r.address);
        let status = self.status()?;
        let graph = self.graph()?;
        Ok(Look {
            smart_filters: graph.smart_filters,
            easy_effects: graph.easy_effects,
            sinks: graph
                .sinks
                .iter()
                .map(|s| (s.address, s.name.clone()))
                .collect(),
            on_address,
            status,
        })
    }

    /// Where correction stands now.
    ///
    /// # Errors
    /// [`SoundFixError`] when the sound system cannot be read.
    pub fn status(&mut self) -> Result<Status, SoundFixError> {
        let Some(record) = self.host.record() else {
            return Ok(Status::Off);
        };
        if !self.host.alive() {
            self.host.stop()?;
            return Ok(Status::Stopped);
        }
        let graph = self.graph()?;
        if graph.filter.is_none() {
            self.host.stop()?;
            return Ok(Status::Stopped);
        }
        let profile = record.name;
        let Some(sink) = graph.sinks.iter().find(|s| s.address == record.address) else {
            return Ok(Status::Waiting { profile });
        };
        Ok(if plays_into(&graph, sink.node) {
            Status::On {
                profile,
                headphones: Headphones {
                    name: sink.name.clone(),
                },
                preamp: record.applied.preamp,
                easy_effects: graph.easy_effects,
            }
        } else {
            Status::NotRunning { profile }
        })
    }
}
