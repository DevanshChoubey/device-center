//! A Logitech mouse behind its receiver that keeps its resolution, its rate and its buttons in one stored profile, with
//! the real conversation. The mouse is synthetic, built from what `docs/research/input/logitech.md` ("Stored profiles")
//! describes. These tests are about the copy on disk and what the service says.

use std::path::{Path, PathBuf};

use dc_core::Timestamp;
use dc_core::input::Dpi;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const SIZE: usize = 255;
const DPI_SHIFT: KeyPosition = KeyPosition(5);

pub(super) struct State {
    /// What it calls itself.
    name: &'static [u8],
    list: Vec<u8>,
    pub(super) profile: Vec<u8>,
    /// Its second stored profile, once it has one, and whether that one is in use.
    pub(super) second: Vec<u8>,
    pub(super) on_second: bool,
    writing: Vec<u8>,
    sector: u8,
    /// How many profiles were stored.
    pub(super) stored: usize,
    /// 1: its profiles decide, 2: the computer.
    mode: u8,
    /// Where the copies must be before anything is stored.
    copies: PathBuf,
}

#[derive(Clone)]
pub(super) struct Mouse(Arc<Mutex<State>>);

pub(super) fn sealed(mut sector: Vec<u8>) -> Vec<u8> {
    let body = sector.len().saturating_sub(2);
    let crc = sector[..body].iter().fold(0xFFFF_u16, |crc, byte| {
        (0..8).fold(crc ^ (u16::from(*byte) << 8), |crc: u16, _| {
            (crc << 1) ^ if crc & 0x8000 == 0 { 0 } else { 0x1021 }
        })
    });
    sector.splice(body.., crc.to_be_bytes());
    sector
}

impl Mouse {
    fn new(dir: &Path) -> Self {
        Self::named(dir, NAME)
    }

    pub(super) fn named(dir: &Path, name: &'static [u8]) -> Self {
        let mut list = vec![0xFF; SIZE];
        list.splice(..8, [0, 1, 1, 0xFF, 0, 2, 0, 0xFF]);
        let mut profile = vec![0xFF; SIZE];
        // Every 2 ms; 800, 2400.
        profile.splice(..13, [2, 1, 0, 0x20, 3, 0x60, 9, 0, 0, 0, 0, 0, 0]);
        let buttons = [
            [0x80, 1, 0, 1],
            [0x80, 1, 0, 2],
            [0x80, 1, 0, 4],
            [0x80, 1, 0, 8],
            [0x90, 7, 0, 0],
        ];
        profile.splice(32..52, buttons.concat());
        Self(Arc::new(Mutex::new(State {
            name,
            list: sealed(list),
            profile: sealed(profile),
            second: Vec::new(),
            on_second: false,
            writing: Vec::new(),
            sector: 0,
            stored: 0,
            mode: 1,
            copies: dir.join("key-backups"),
        })))
    }

    /// Gives it a second stored profile, with the same in it.
    pub(super) fn with_two(self) -> Self {
        self.with(|m| {
            m.list[6] = 1;
            m.list = sealed(m.list.clone());
            m.second = m.profile.clone();
        });
        self
    }

    pub(super) fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

/// Its features; the index is the place in the list, from 1.
const FEATURES: [u16; 4] = [0x0005, 0x8100, 0x2201, 0x8060];
const NAME: &[u8] = b"G502 X LIGHTSPEED";

impl State {
    fn in_use(&self) -> &[u8] {
        if self.on_second {
            &self.second
        } else {
            &self.profile
        }
    }

    fn onboard(&mut self, function: u8, p: &[u8]) -> Vec<u8> {
        match function {
            0 => vec![1, 3, 1, 5, 2, 5, 16, 0, 255, 0x0A, 4],
            1 => {
                self.mode = p[0];
                Vec::new()
            }
            2 => vec![self.mode],
            4 => vec![0, if self.on_second { 2 } else { 1 }],
            5 => {
                let sector = match p[1] {
                    0 => &self.list,
                    1 => &self.profile,
                    _ => &self.second,
                };
                sector[usize::from(p[3])..]
                    .iter()
                    .copied()
                    .take(16)
                    .collect()
            }
            6 => {
                let copies = std::fs::read_dir(&self.copies).unwrap();
                // One for each profile that was changed; the profile in use has its own before it is written to.
                let profiles = if self.second.is_empty() { 1 } else { 2 };
                assert!(
                    (1..=profiles).contains(&copies.count()),
                    "a copy is kept first"
                );
                self.writing.clear();
                self.sector = p[1];
                Vec::new()
            }
            7 => {
                self.writing.extend(p);
                Vec::new()
            }
            8 => {
                let new = self.writing[..SIZE].to_vec();
                if self.sector == 2 {
                    self.second = new;
                } else {
                    self.profile = new;
                }
                self.stored = self.stored.saturating_add(1);
                Vec::new()
            }
            0xB => vec![1],
            _ => p.to_vec(),
        }
    }

    fn respond(&mut self, q: &[u8]) -> Vec<u8> {
        let (index, function, p) = (q[2], q[3] >> 4, &q[4..]);
        if q[1] != 1 {
            // No device in that slot.
            return vec![0x10, q[1], 0x8F, index, q[3], 8, 0];
        }
        let mut params = if index == 0 {
            let feature = u16::from_be_bytes([p[0], p[1]]);
            let at = FEATURES.iter().position(|f| *f == feature);
            let at = at.map_or(0, |i| u8::try_from(i).unwrap().saturating_add(1));
            if function == 1 {
                vec![4, 5, p[2]]
            } else {
                vec![at]
            }
        } else {
            match (FEATURES[usize::from(index).wrapping_sub(1)], function) {
                (0x0005, 0) => vec![u8::try_from(self.name.len()).unwrap()],
                (0x0005, 1) => self.name[usize::from(p[0])..].to_vec(),
                (0x0005, _) => vec![3],
                (0x8100, _) => self.onboard(function, p),
                (0x2201, 1) => vec![0, 0, 100, 0xE0, 50, 0x64, 0],
                (0x2201, _) => vec![0, self.in_use()[6], self.in_use()[5]],
                (_, 0) => vec![0x8B],
                (_, _) => vec![self.in_use()[0]],
            }
        };
        params.resize(16, 0);
        [&[0x11, 1, index, q[3]], params.as_slice()].concat()
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let ids = (0x046D, 0xC547);
        Ok(vec![Interface {
            model: find(ids.0, ids.1).unwrap(),
            ids,
            name: None,
            identity: b"SYNTHETIC".to_vec(),
            node: "made-up".to_owned(),
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.with(|m| m.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

struct Rig {
    service: InputDevices,
    clock: Clock,
    id: DeviceId,
}

fn rig(mouse: &Mouse, copies_in: Option<&Path>) -> Rig {
    let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
    let bus = Box::new(mouse.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    if let Some(dir) = copies_in {
        service.keep_backups_in(dir);
    }
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    service.read_settings(id).wait().unwrap();
    Rig { service, clock, id }
}

impl Rig {
    fn set(&self, setting: InputSetting) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.set(self.id, setting).wait()
    }

    fn snapshot(&self) -> InputSnapshot {
        self.service.snapshots().remove(0)
    }

    fn value(&self, field: InputField) -> InputSetting {
        let settings = self.snapshot().settings.unwrap();
        settings.values[&field].value().unwrap().shown().clone()
    }
}

const fn dpi(v: u16) -> InputSetting {
    InputSetting::Dpi(Dpi { x: v, y: v })
}

#[test]
fn a_stored_setting_is_changed_after_a_copy_and_goes_back_with_the_buttons() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let before = mouse.with(|m| m.profile.clone());
    let rig = rig(&mouse, Some(dir.path()));
    assert_eq!(rig.value(InputField::Dpi), dpi(2400));
    assert_eq!(rig.set(dpi(2450)), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.value(InputField::Dpi), dpi(2450));
    let rate = InputSetting::PollingRate(1000);
    assert_eq!(rig.set(rate.clone()), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.value(InputField::PollingRate), rate);
    rig.clock.advance(2_000);
    let off = rig.service.set_key(rig.id, DPI_SHIFT, KeyChange::Off);
    assert_eq!(off.wait(), Ok(WriteOutcome::Confirmed));
    let keys = rig.snapshot().keys.unwrap();
    assert_eq!(
        keys.changed_settings,
        [InputField::DpiStages, InputField::PollingRate]
    );
    assert_eq!((keys.changed.len(), keys.has_backup), (1, true));
    assert_eq!(mouse.with(|m| m.stored), 3);
    rig.clock.advance(2_000);
    let back = rig.service.restore_keys(rig.id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    assert_eq!(mouse.with(|m| m.profile.clone()), before);
    // The settings are the old ones again, too.
    assert_eq!(rig.value(InputField::Dpi), dpi(2400));
    assert_eq!(
        rig.value(InputField::PollingRate),
        InputSetting::PollingRate(500)
    );
    assert_eq!(rig.snapshot().keys.unwrap().changed_settings, []);
}

#[test]
fn without_a_place_for_the_copy_nothing_is_stored() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let rig = rig(&mouse, None);
    assert!(matches!(rig.set(dpi(2450)), Err(ApiError::Refused { .. })));
    assert_eq!(mouse.with(|m| m.stored), 0);
    assert_eq!(rig.value(InputField::Dpi), dpi(2400));
}

// Another program switched the profiles off after they were read: nothing is stored, and the page follows.
#[test]
fn a_mode_that_was_changed_elsewhere_is_noticed_before_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let rig = rig(&mouse, Some(dir.path()));
    mouse.with(|m| m.mode = 2);
    let result = rig.set(dpi(2450));
    assert_ne!(result, Ok(WriteOutcome::Confirmed));
    assert_eq!(mouse.with(|m| m.stored), 0);
}

/// Its profile button was pressed after its settings were read: what the page showed was of the first profile, so
/// nothing is written to the second.
#[test]
fn a_profile_chosen_on_the_mouse_meanwhile_is_not_written_to() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path()).with_two();
    let rig = rig(&mouse, Some(dir.path()));
    let before = mouse.with(|m| {
        m.on_second = true;
        (m.profile.clone(), m.second.clone())
    });
    let result = rig.set(dpi(2450));
    assert!(
        matches!(&result, Err(ApiError::Refused { reason }) if reason.contains("another profile")),
        "{result:?}"
    );
    assert_eq!(
        mouse.with(|m| (m.stored, m.profile.clone(), m.second.clone())),
        (0, before.0, before.1)
    );
    // Its settings are read again, and then it can be changed.
    rig.service.read_settings(rig.id).wait().unwrap();
    assert_eq!(rig.set(dpi(2450)), Ok(WriteOutcome::Confirmed));
    assert_eq!(mouse.with(|m| m.stored), 1);
}
