//! A dongle played from a recording, for tests and for `dcx headset --replay`.
//!
//! One item per line; `#` starts a comment:
//!
//! - `dongle <vendor> <product>`: the listed dongle this is, in hex. First.
//! - `out <bytes>`: the next report we write, without padding. Anything else is an error.
//! - `in <bytes>`: a report the dongle then sends, or has when it is asked for one, or, before the first
//!   `out`, sends by itself.
//! - `unplug`: from here on the dongle is gone.
//! - `interface <number>`: the USB interface it is, for a model whose number changes.
//! - `denied`: the system does not let this user open it.
//! - `system <status> <capacity>`: what the kernel's battery files say.
//! - `entry <name> [<serial>]`: the kernel's list has the battery under this name.
//!
//! When the recording is over, a read finds nothing and a write is an error.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use dc_protocol::headsets::BatteryReport;
use dc_protocol::headsets::guard::Frame;
use dc_protocol::headsets::kernel::{self, PowerSupply};
use dc_protocol::headsets::models::find;
use thiserror::Error;

use super::{Dongle, HidBus, HidError, HidLink, SystemEntry};

/// A line of a recording that cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("line {line}: {problem}")]
pub struct RecordingError {
    /// Which line, from 1.
    pub line: usize,
    /// What is wrong with it.
    pub problem: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Out(Vec<u8>),
    In(Vec<u8>),
    Unplug,
}

#[derive(Debug)]
struct State {
    dongle: Dongle,
    steps: VecDeque<Step>,
    denied: bool,
    unplugged: bool,
    system: Option<(String, String)>,
    entries: Vec<SystemEntry>,
}

/// A recording of one dongle. Clones share it, so a test can see what is left.
#[derive(Debug, Clone)]
pub struct RecordedHid(Arc<Mutex<State>>);

impl RecordedHid {
    /// Reads a recording.
    ///
    /// # Errors
    /// [`RecordingError`] for the first line that is not one of the module's items.
    pub fn parse(recording: &str) -> Result<Self, RecordingError> {
        let mut state: Option<State> = None;
        for (at, line) in recording.lines().enumerate() {
            let line_number = at.saturating_add(1);
            let error = |problem| RecordingError {
                line: line_number,
                problem,
            };
            let line = line.split('#').next().unwrap_or("").trim();
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            if word.is_empty() {
                continue;
            }
            if word == "dongle" {
                let mut ids = rest.split(' ').map(|id| u16::from_str_radix(id, 16).ok());
                let (vendor, product) = (ids.next().flatten(), ids.next().flatten());
                let found = vendor
                    .zip(product)
                    .and_then(|(v, p)| Some((find(v, p)?, p)));
                let (model, product) = found.ok_or(error("not a listed dongle"))?;
                state = Some(State {
                    dongle: Dongle {
                        model,
                        product,
                        identity: format!("recorded {product:04x}").into_bytes(),
                        node: "recorded".to_owned(),
                        interface: model.interface.unwrap_or(0),
                        report_len: 64,
                    },
                    steps: VecDeque::new(),
                    denied: false,
                    unplugged: false,
                    system: None,
                    entries: Vec::new(),
                });
                continue;
            }
            let state = state.as_mut().ok_or(error("the first item is `dongle`"))?;
            match word {
                "out" => state
                    .steps
                    .push_back(Step::Out(hex(rest).ok_or(error("not hex bytes"))?)),
                "in" => state
                    .steps
                    .push_back(Step::In(hex(rest).ok_or(error("not hex bytes"))?)),
                "unplug" => state.steps.push_back(Step::Unplug),
                "denied" => state.denied = true,
                "interface" => {
                    state.dongle.interface = rest.parse().map_err(|_| error("not a number"))?;
                }
                "system" => {
                    let (status, capacity) =
                        rest.rsplit_once(' ').ok_or(error("status and capacity"))?;
                    state.system = Some((status.to_owned(), capacity.to_owned()));
                }
                "entry" => {
                    let (name, serial) = rest.split_once(' ').unwrap_or((rest, ""));
                    state.entries.push(SystemEntry {
                        name: name.to_owned(),
                        serials: vec![serial.to_owned()],
                    });
                }
                _ => return Err(error("not an item of a recording")),
            }
        }
        state
            .map(|s| Self(Arc::new(Mutex::new(s))))
            .ok_or(RecordingError {
                line: 1,
                problem: "there is no dongle",
            })
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Whether everything in the recording has happened.
    #[must_use]
    pub fn finished(&self) -> bool {
        self.with(|s| s.steps.is_empty())
    }

    /// Adds the steps of another recording of the same dongle, for what comes later in a test. Its
    /// `denied` and `system` replace the current ones, and the dongle is plugged in again.
    ///
    /// # Errors
    /// [`RecordingError`], as [`Self::parse`].
    pub fn then(&self, recording: &str) -> Result<(), RecordingError> {
        let next = Self::parse(recording)?;
        let (steps, denied, system) =
            next.with(|s| (std::mem::take(&mut s.steps), s.denied, s.system.take()));
        self.with(|s| {
            s.steps.extend(steps);
            s.denied = denied;
            s.system = system;
            s.unplugged = false;
        });
        Ok(())
    }

    /// The dongle is pulled out now.
    pub fn unplug(&self) {
        self.with(|s| s.unplugged = true);
    }
}

fn hex(text: &str) -> Option<Vec<u8>> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).ok())
        .collect::<Option<Vec<u8>>>()
        .filter(|b| !b.is_empty())
}

impl HidBus for RecordedHid {
    fn dongles(&self) -> Result<Vec<Dongle>, HidError> {
        Ok(self.with(|s| {
            if s.unplugged {
                Vec::new()
            } else {
                vec![s.dongle.clone()]
            }
        }))
    }

    fn system_battery(&self, dongle: &Dongle) -> Option<BatteryReport> {
        self.with(|s| {
            let (status, capacity) = s.system.as_ref()?;
            kernel::battery(
                dongle.model.family,
                PowerSupply {
                    status: Some(status),
                    capacity: Some(capacity),
                    ..PowerSupply::default()
                },
            )
        })
    }

    fn system_entries(&self, _dongle: &Dongle) -> Vec<SystemEntry> {
        self.with(|s| s.entries.clone())
    }

    fn open(&self, _dongle: &Dongle) -> Result<Box<dyn HidLink>, HidError> {
        self.with(|s| {
            if s.unplugged {
                Err(HidError::Unplugged)
            } else if s.denied {
                Err(HidError::PermissionDenied)
            } else {
                Ok(())
            }
        })?;
        Ok(Box::new(self.clone()))
    }
}

impl HidLink for RecordedHid {
    fn write(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.with(|s| {
            // What was sent and never read is lost, as on a real node that is closed.
            while matches!(s.steps.front(), Some(Step::In(_))) {
                s.steps.pop_front();
            }
            match s.steps.pop_front() {
                Some(Step::Out(bytes)) if bytes == frame.bytes() => Ok(()),
                Some(Step::Unplug) => {
                    s.unplugged = true;
                    Err(HidError::Unplugged)
                }
                other => {
                    if let Some(step) = other {
                        s.steps.push_front(step);
                    }
                    Err(HidError::Os(
                        "the recording has another report here".to_owned(),
                    ))
                }
            }
        })
    }

    fn read(&mut self, _limit: Duration) -> Result<Option<Vec<u8>>, HidError> {
        self.with(|s| match s.steps.front() {
            Some(Step::In(_)) => Ok(s.steps.pop_front().and_then(|step| match step {
                Step::In(bytes) => Some(bytes),
                Step::Out(_) | Step::Unplug => None,
            })),
            Some(Step::Unplug) => {
                s.unplugged = true;
                s.steps.pop_front();
                Err(HidError::Unplugged)
            }
            Some(Step::Out(_)) | None if s.unplugged => Err(HidError::Unplugged),
            Some(Step::Out(_)) | None => Ok(None),
        })
    }

    fn set_feature(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.write(frame)
    }

    fn feature_report(
        &mut self,
        _report: u8,
        _after: Duration,
    ) -> Result<Option<Vec<u8>>, HidError> {
        self.read(Duration::ZERO)
    }

    /// The recording's next `in` line is what the device has when it is asked.
    fn input_report(&mut self, _report: u8, _after: Duration) -> Result<Option<Vec<u8>>, HidError> {
        self.read(Duration::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use dc_protocol::headsets::guard::{Request, encode};

    use super::*;

    const LIMIT: Duration = Duration::from_millis(1);

    #[test]
    fn plays_a_recording_in_order_and_takes_nothing_else() {
        let bus = RecordedHid::parse(
            "# a comment\ndongle 1038 2202\nin b9 03\nout 00 b0 # status\nin b0 03 02 03\nunplug\n",
        )
        .unwrap();
        let dongle = bus.dongles().unwrap().remove(0);
        let mut link = bus.open(&dongle).unwrap();
        let status = encode(dongle.model, Request::Status, None).unwrap();
        assert_eq!(link.read(LIMIT), Ok(Some(vec![0xB9, 3])));
        assert_eq!(link.read(LIMIT), Ok(None));
        link.write(&status).unwrap();
        assert!(!bus.finished());
        assert_eq!(link.read(LIMIT), Ok(Some(vec![0xB0, 3, 2, 3])));
        assert_eq!(link.read(LIMIT), Err(HidError::Unplugged));
        assert!(bus.finished() && bus.dongles().unwrap().is_empty());
        assert!(link.write(&status).is_err());
    }

    #[test]
    fn a_wrong_recording_names_the_line() {
        for (recording, line) in [
            ("out 00", 1),
            ("dongle 1038 ffff", 1),
            ("dongle 1038 2202\nout zz", 2),
            ("dongle 1038 2202\n\njump", 3),
            ("", 1),
        ] {
            assert_eq!(RecordedHid::parse(recording).unwrap_err().line, line);
        }
    }
}
