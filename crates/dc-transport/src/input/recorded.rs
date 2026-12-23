//! Mice and keyboards played from a recording, for tests and `--replay`.
//!
//! One item per line; `#` starts a comment:
//!
//! - `device <vendor> <product>`: a listed device, in hex. What follows, up to the next one, is about it.
//! - `via <vendor> <product> <name>`: a keyboard that no list has, recognised by its descriptor.
//! - `out <bytes>`: the next report we send. Anything else is an error.
//! - `in <bytes>`: the answer the next read gets.
//! - `silent`: the next read gets no answer in time.
//! - `unplug`: from here on it is gone.
//! - `denied`: the system does not let this user open it.
//! - `system`: a driver of the system reads its batteries.
//!
//! Bytes are hex; `00*80` is 80 times `00`. When the recording is over, sending or reading is an error.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use dc_protocol::input::{Frame, find, via};
use thiserror::Error;

use super::{HidError, InputBus, InputLink, Interface};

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
struct Device {
    interface: Interface,
    steps: VecDeque<Step>,
    denied: bool,
    unplugged: bool,
    system: bool,
}

/// A recording. Clones share it, so a test can see what is left.
#[derive(Debug, Clone)]
pub struct RecordedInput(Arc<Mutex<Vec<Device>>>);

impl RecordedInput {
    /// Reads a recording.
    ///
    /// # Errors
    /// [`RecordingError`] for the first line that is not one of the module's items.
    pub fn parse(recording: &str) -> Result<Self, RecordingError> {
        let mut devices: Vec<Device> = Vec::new();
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
            if word == "device" || word == "via" {
                let mut parts = rest.splitn(3, ' ');
                let mut id = || u16::from_str_radix(parts.next()?, 16).ok();
                let ids = id().zip(id()).ok_or(error("not two USB ids"))?;
                let name = parts.next().map(str::to_owned);
                let (model, name) = if word == "via" {
                    (&via::MODEL, name)
                } else {
                    let listed = find(ids.0, ids.1).ok_or(error("not a listed device"))?;
                    (listed, None)
                };
                let node = format!("recorded{}", devices.len());
                devices.push(Device {
                    interface: Interface {
                        model,
                        ids,
                        name,
                        identity: node.clone().into_bytes(),
                        node,
                    },
                    steps: VecDeque::new(),
                    denied: false,
                    unplugged: false,
                    system: false,
                });
                continue;
            }
            let device = devices
                .last_mut()
                .ok_or(error("the first item is `device`"))?;
            let bytes = || hex(rest).ok_or(error("not hex bytes"));
            match word {
                "out" => device.steps.push_back(Step::Out(bytes()?)),
                "in" => device.steps.push_back(Step::In(bytes()?)),
                "silent" => device.steps.push_back(Step::In(Vec::new())),
                "unplug" => device.steps.push_back(Step::Unplug),
                "denied" => device.denied = true,
                "system" => device.system = true,
                _ => return Err(error("not an item of a recording")),
            }
        }
        if devices.is_empty() {
            return Err(RecordingError {
                line: 1,
                problem: "there is no device",
            });
        }
        Ok(Self(Arc::new(Mutex::new(devices))))
    }

    fn with<T>(&self, f: impl FnOnce(&mut Vec<Device>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Whether everything in the recording has happened.
    #[must_use]
    pub fn finished(&self) -> bool {
        self.with(|d| d.iter().all(|d| d.steps.is_empty()))
    }

    /// The device at `index` is pulled out now.
    pub fn unplug(&self, index: usize) {
        self.set_unplugged(index, true);
    }

    /// The device at `index` is plugged in again now.
    pub fn plug(&self, index: usize) {
        self.set_unplugged(index, false);
    }

    fn set_unplugged(&self, index: usize, unplugged: bool) {
        self.with(|d| {
            if let Some(device) = d.get_mut(index) {
                device.unplugged = unplugged;
            }
        });
    }
}

fn hex(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for item in text.split_whitespace() {
        let (byte, times) = item.split_once('*').unwrap_or((item, "1"));
        let byte = u8::from_str_radix(byte, 16).ok()?;
        let times: usize = times.parse().ok().filter(|t| *t <= 1024)?;
        out.resize(out.len().checked_add(times)?, byte);
    }
    (!out.is_empty()).then_some(out)
}

impl InputBus for RecordedInput {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(self.with(|d| {
            d.iter()
                .filter(|d| !d.unplugged)
                .map(|d| d.interface.clone())
                .collect()
        }))
    }

    fn system_has_battery(&self, interface: &Interface) -> bool {
        self.with(|d| d.iter().any(|d| d.interface == *interface && d.system))
    }

    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        let index = self.with(|d| {
            let index = d
                .iter()
                .position(|d| d.interface == *interface && !d.unplugged)
                .ok_or(HidError::Unplugged)?;
            match d.get(index) {
                Some(d) if d.denied => Err(HidError::PermissionDenied),
                Some(_) | None => Ok(index),
            }
        })?;
        Ok(Box::new(Link {
            recording: self.clone(),
            index,
        }))
    }
}

struct Link {
    recording: RecordedInput,
    index: usize,
}

impl Link {
    fn step(&self) -> Result<Step, HidError> {
        self.recording.with(|d| {
            let device = d.get_mut(self.index).ok_or(HidError::Unplugged)?;
            if device.steps.front() == Some(&Step::Unplug) {
                device.steps.pop_front();
                device.unplugged = true;
            }
            if device.unplugged {
                return Err(HidError::Unplugged);
            }
            device
                .steps
                .pop_front()
                .ok_or_else(|| HidError::Os("the recording is over".to_owned()))
        })
    }
}

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        match self.step()? {
            Step::Out(bytes) if bytes == frame.bytes() => Ok(()),
            Step::Out(_) | Step::In(_) | Step::Unplug => Err(HidError::Os(
                "the recording has another report here".to_owned(),
            )),
        }
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        match self.step()? {
            Step::In(bytes) => Ok(bytes),
            Step::Out(_) | Step::Unplug => {
                Err(HidError::Os("the recording has no answer here".to_owned()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_recording_names_the_line() {
        for (recording, line) in [
            ("out 00", 1),
            ("device 1532 ffff", 1),
            ("device 1532 00ab\nout zz", 2),
            ("device 1532 00ab\nout 00*9999", 2),
            ("device 1532 00ab\n\njump", 3),
            ("", 1),
        ] {
            assert_eq!(RecordedInput::parse(recording).unwrap_err().line, line);
        }
    }

    #[test]
    fn plays_each_device_in_order() {
        let bus =
            RecordedInput::parse("device 1532 00ab\nin 01 00*2\nunplug\ndevice 1532 00aa\ndenied")
                .unwrap();
        let found = bus.interfaces().unwrap();
        assert_eq!(found.len(), 2);
        let mut link = bus.open(&found[0]).unwrap();
        assert_eq!(link.fetch(), Ok(vec![1, 0, 0]));
        assert_eq!(link.fetch(), Err(HidError::Unplugged));
        assert_eq!(bus.open(&found[1]).err(), Some(HidError::PermissionDenied));
        assert_eq!(bus.interfaces().unwrap().len(), 1);
    }
}
