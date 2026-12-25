//! A Logitech mouse behind its receiver that keeps its resolution, its rate and its buttons in one stored profile, with
//! the real conversation. The mouse is synthetic, built from what `docs/research/input/logitech.md` ("Stored profiles")
//! describes. These tests are about the copy on disk and what the service says.

use std::path::{Path, PathBuf};

use dc_core::Timestamp;
use dc_core::input::Dpi;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::tests_walk::{Trouble, Truth, Walked};
use super::*;
use crate::peripherals::Kind;

const SIZE: usize = 255;
const DPI_SHIFT: KeyPosition = KeyPosition(5);

struct State {
    list: Vec<u8>,
    profile: Vec<u8>,
    /// The sectors after those of its profiles.
    macros: BTreeMap<u8, Vec<u8>>,
    writing: Vec<u8>,
    /// The sector that is written.
    target: u8,
    /// How many profiles were stored.
    stored: usize,
    /// What it says it is: 3 a mouse, 0 a keyboard.
    kind: u8,
    /// 1: its profiles decide, 2: the computer.
    mode: u8,
    /// Where the copies must be before anything is stored.
    copies: PathBuf,
    /// Profile 3, when that is not as the others.
    third: Option<Vec<u8>>,
    /// Whether this is a random walk: then what must hold at each write is looked at there.
    walks: bool,
    trouble: Option<(usize, Trouble)>,
    /// How often it was plugged in. A handle from before is dead.
    plugs: usize,
}

#[derive(Clone)]
pub(super) struct Mouse(Arc<Mutex<State>>);

fn sealed(mut sector: Vec<u8>) -> Vec<u8> {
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
            list: sealed(list),
            profile: sealed(profile),
            macros: (6..16).map(|n| (n, vec![0xFF; SIZE])).collect(),
            writing: Vec::new(),
            target: 0,
            stored: 0,
            kind: 3,
            mode: 1,
            copies: dir.join("key-backups"),
            third: None,
            walks: false,
            trouble: None,
            plugs: 0,
        })))
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

/// Its features; the index is the place in the list, from 1.
const FEATURES: [u16; 4] = [0x0005, 0x8100, 0x2201, 0x8060];
const NAME: &[u8] = b"G502 X LIGHTSPEED";

impl State {
    fn onboard(&mut self, function: u8, p: &[u8]) -> Vec<u8> {
        match function {
            0 => vec![1, 3, 1, 5, 2, 5, 16, 0, 255, 0x0A, 4],
            1 => {
                self.mode = p[0];
                Vec::new()
            }
            2 => vec![self.mode],
            4 => vec![0, 1],
            5 => {
                let sector = match p[1] {
                    0 => &self.list,
                    3 if self.third.is_some() => self.third.as_ref().unwrap(),
                    n => self.macros.get(&n).unwrap_or(&self.profile),
                };
                sector[usize::from(p[3])..]
                    .iter()
                    .copied()
                    .take(16)
                    .collect()
            }
            6 => {
                let copies = std::fs::read_dir(&self.copies).unwrap();
                assert!(self.walks || copies.count() == 1, "a copy is kept first");
                self.writing.clear();
                self.target = p[1];
                Vec::new()
            }
            7 => {
                self.writing.extend(p);
                Vec::new()
            }
            8 => {
                let sector = self.writing[..SIZE].to_vec();
                let plays = bindings(&self.profile).any(|(_, b)| b[..2] == [0, self.target]);
                if let Some(place) = self.macros.get_mut(&self.target) {
                    assert!(!plays, "no button plays what is there");
                    let blank = |s: &[u8]| s[..SIZE - 2].iter().all(|b| *b == 0xFF);
                    assert!(
                        blank(place) || blank(&sector),
                        "it was empty, or is emptied"
                    );
                    *place = sector;
                    return Vec::new();
                }
                self.profile = sector;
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
                (0x0005, 0) => vec![u8::try_from(NAME.len()).unwrap()],
                (0x0005, 1) => NAME[usize::from(p[0])..].to_vec(),
                (0x0005, _) => vec![self.kind],
                (0x8100, _) => self.onboard(function, p),
                (0x2201, 1) => vec![0, 0, 100, 0xE0, 50, 0x64, 0],
                (0x2201, _) => vec![0, self.profile[6], self.profile[5]],
                (_, 0) => vec![0x8B],
                (_, _) => vec![self.profile[0]],
            }
        };
        params.resize(16, 0);
        [&[0x11, 1, index, q[3]], params.as_slice()].concat()
    }
}

/// The buttons of a stored profile in both layers.
fn bindings(profile: &[u8]) -> impl Iterator<Item = (KeyPosition, [u8; 4])> {
    [(0_u8, 32_usize), (1, 96)]
        .into_iter()
        .flat_map(|(layer, from)| {
            let all = profile[from..][..64].as_chunks::<4>().0.iter();
            (1_u8..).zip(all).map(move |(button, binding)| {
                let position = KeyPosition(u16::from_be_bytes([layer, button]));
                (position, *binding)
            })
        })
}

impl State {
    /// The same, unless something goes wrong once.
    fn troubled(&mut self, q: &[u8]) -> Result<Vec<u8>, HidError> {
        let trouble = self.trouble.take_if(|(after, _)| *after == 0);
        if let Some((after, _)) = &mut self.trouble {
            *after = after.saturating_sub(1);
        }
        match trouble.map(|(_, t)| t) {
            None => Ok(self.respond(q)),
            Some(Trouble::Refuses) => {
                let mut error = vec![0x11, q[1], 0xFF, q[2], q[3], 2];
                error.resize(20, 0);
                Ok(error)
            }
            Some(Trouble::Garbles) => {
                let mut answer = self.respond(q);
                // A part of a sector, which has a checksum.
                if answer.len() == 20 && q[3] >> 4 == 5 && q[2] == 2 {
                    answer[7] ^= 0x10;
                }
                Ok(answer)
            }
            Some(Trouble::Pulled(arrives)) => {
                if arrives {
                    let _ = self.respond(q);
                }
                self.writing.clear();
                self.plugs = self.plugs.saturating_add(1);
                Err(HidError::Unplugged)
            }
        }
    }
}

impl Walked for Mouse {
    const BUTTONS: [KeyPosition; 3] = [DPI_SHIFT, KeyPosition(3), KeyPosition(4)];
    const PLACES: std::ops::Range<u16> = 6..12;

    fn made(dir: &Path, _: &'static str) -> Self {
        let mouse = Self::new(dir);
        mouse.with(|m| m.walks = true);
        mouse
    }

    fn truth(&self) -> Truth {
        self.with(|m| {
            let full = |s: &[u8]| s[..SIZE - 2].iter().any(|b| *b != 0xFF);
            let there = m.macros.iter().filter(|(_, s)| full(s));
            let used = bindings(&m.profile).filter(|(_, b)| b[0] == 0);
            let used: Vec<_> = used.map(|(at, b)| (at, u16::from(b[1]))).collect();
            // It has the same bytes in each of its five profiles.
            let in_each = |(at, n): (KeyPosition, u16)| (1..=5).map(move |p| (p, at, n));
            Truth {
                macros: there.map(|(n, s)| (u16::from(*n), s.clone())).collect(),
                uses: used.into_iter().flat_map(in_each).collect(),
                blocks: bindings(&m.profile)
                    .map(|(at, b)| (at, b.to_vec()))
                    .collect(),
            }
        })
    }

    fn put(&self, place: u16, theirs: Option<u8>) {
        let mut bytes = vec![0xFF; SIZE];
        if let Some(key) = theirs {
            bytes.splice(..7, [0x43, 0, key, 0x44, 0, key, 0xFF]);
        }
        let place = u8::try_from(place).unwrap();
        self.with(|m| m.macros.insert(place, sealed(bytes)));
    }

    fn bind(&self, button: KeyPosition, place: u16) {
        let at = usize::from(button.0).saturating_mul(4).saturating_add(28);
        self.with(|m| {
            let mut profile = m.profile.clone();
            let to = [0, u8::try_from(place).unwrap(), 0, 0];
            profile[at..][..4].copy_from_slice(&to);
            m.profile = sealed(profile);
        });
    }

    fn plug_again(&self) {
        self.with(|m| m.plugs = m.plugs.saturating_add(1));
    }

    fn trouble(&self, trouble: Option<(usize, Trouble)>) {
        self.with(|m| m.trouble = trouble);
    }

    fn damage(&self, damaged: bool) -> bool {
        self.with(|m| {
            let mut third = m.profile.clone();
            third[60] ^= 1;
            m.third = damaged.then_some(third);
        });
        true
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
        let plugs = self.with(|m| m.plugs);
        Ok(Box::new(Link(self.clone(), Vec::new(), plugs)))
    }
}

struct Link(Mouse, Vec<u8>, usize);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        if self.0.with(|m| m.plugs) != self.2 {
            return Err(HidError::Unplugged);
        }
        self.1 = self.0.with(|m| m.troubled(frame.bytes()))?;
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
    rig_at(
        mouse,
        copies_in,
        Clock::fixed(Timestamp::from_millis(1_000_000)),
    )
}

fn rig_at(mouse: &Mouse, copies_in: Option<&Path>, clock: Clock) -> Rig {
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

#[test]
fn a_macro_goes_into_an_empty_sector_and_the_sector_is_emptied_again() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let before = mouse.with(|m| (m.profile.clone(), m.macros.clone()));
    // A second later each time it is asked: the memory rests between the macro and its button, too.
    let now = std::sync::atomic::AtomicI64::new(0);
    let tick = move || Timestamp::from_millis(now.fetch_add(1_000, Ordering::Relaxed));
    let clock = Clock::from_source(Arc::new(tick));
    let rig = rig_at(&mouse, Some(dir.path()), clock);
    let step = MacroStep {
        press: MacroPress::Key(KeyStroke::new(1, 6).unwrap()),
        wait_ms: 50,
    };
    let copy = Macro::new(vec![step], MacroPlay::Times(1)).unwrap();
    let macros = || {
        rig.service.listed().wait().unwrap();
        rig.snapshot().macros.unwrap().value().unwrap().clone()
    };
    let stored = rig.service.store_macro(rig.id, DPI_SHIFT, "Copy", copy);
    assert_eq!(stored.wait(), Ok(MacroEnd::Done));
    let one = macros().stored.remove(0);
    // This mouse has the same bytes in each of its five profiles, and all of them are looked at.
    assert_eq!((one.there, one.on.len()), (MacroThere::Whole, 5));
    assert_eq!(
        rig.snapshot().macro_on(DPI_SHIFT).map(|m| m.id),
        Some(one.id)
    );
    // One sector is not empty any more, and the button points to its start.
    let changed: Vec<u8> = mouse.with(|m| {
        let changed = m.macros.iter().filter(|(n, s)| before.1[*n] != **s);
        changed.map(|(n, _)| *n).collect()
    });
    let [sector] = changed[..] else {
        panic!("one sector");
    };
    assert_eq!(
        mouse.with(|m| m.profile[48..52].to_vec()),
        [0, sector, 0, 0]
    );
    let refused = rig.service.delete_macro(rig.id, one.id).wait();
    assert!(matches!(refused, Err(ApiError::Refused { .. })), "in use");
    let back = rig.service.set_key(rig.id, DPI_SHIFT, KeyChange::Original);
    assert_eq!(back.wait(), Ok(WriteOutcome::Confirmed));
    assert_eq!(mouse.with(|m| m.profile.clone()), before.0);
    let gone = rig.service.delete_macro(rig.id, one.id).wait();
    assert_eq!(gone, Ok(MacroEnd::Done));
    assert_eq!(macros().stored, []);
    assert_eq!(
        mouse.with(|m| m.macros[&sector].clone()),
        sealed(vec![0xFF; SIZE])
    );
}

#[test]
fn a_place_that_is_used_again_has_one_record() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let before = mouse.with(|m| (m.profile.clone(), m.macros.clone()));
    let now = std::sync::atomic::AtomicI64::new(0);
    let tick = move || Timestamp::from_millis(now.fetch_add(1_000, Ordering::Relaxed));
    let rig = rig_at(&mouse, Some(dir.path()), Clock::from_source(Arc::new(tick)));
    let store = |name: &str, usage| {
        let press = MacroPress::Key(KeyStroke::new(0, usage).unwrap());
        let new = Macro::new(vec![MacroStep { press, wait_ms: 50 }], MacroPlay::Times(1)).unwrap();
        let stored = rig.service.store_macro(rig.id, DPI_SHIFT, name, new);
        assert_eq!(stored.wait(), Ok(MacroEnd::Done));
    };
    let stored = || {
        rig.service.read_macros(rig.id).wait().unwrap();
        rig.snapshot()
            .macros
            .unwrap()
            .value()
            .unwrap()
            .stored
            .clone()
    };
    store("First", 4);
    // Another program empties the place, and the button is as it was.
    mouse.with(|m| (m.profile, m.macros) = before);
    let [gone] = &stored()[..] else {
        panic!("one entry");
    };
    assert_eq!((gone.there, gone.can_delete), (MacroThere::Gone, false));
    rig.service.read_keys(rig.id).wait().unwrap();
    store("Second", 5);
    let names: Vec<String> = stored().into_iter().map(|m| m.name).collect();
    assert_eq!(names, ["Second"], "the first one is not shown");
    let files = std::fs::read_dir(dir.path().join("macro-copies")).unwrap();
    assert_eq!(files.count(), 2, "its copy stays, hidden");
}

#[test]
fn only_a_real_no_says_that_the_mouse_has_no_memory() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let rig = rig(&mouse, Some(dir.path()));
    let whole = mouse.with(|m| m.profile.clone());
    let read = || rig.service.read_macros(rig.id).wait();
    // A profile that is not whole, by its checksum: that can be over in a moment.
    let damage = || mouse.with(|m| m.profile[60] ^= 1);
    damage();
    let why = read().err().map_or_default(|e| e.to_string());
    assert!(why.contains("damaged"), "{why}");
    let said = rig.snapshot().macros;
    assert!(matches!(said, Some(Reading::Error(_))), "{said:?}");
    mouse.with(|m| m.profile = whole);
    assert_eq!(read(), Ok(()));
    // What was read stays, and is old, when a later reading gives nothing certain.
    damage();
    assert!(read().is_err());
    let Some(Reading::Value { freshness, .. }) = rig.snapshot().macros else {
        panic!("it was read before");
    };
    assert!(matches!(freshness, dc_core::Freshness::Stale { .. }));
}

// The owner allowed this for mice only. A keyboard at the same receiver can have the same memory.
#[test]
fn a_keyboard_at_the_receiver_is_never_asked_for_macros_nor_given_one() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    mouse.with(|m| m.kind = 0);
    let before = mouse.with(|m| (m.profile.clone(), m.macros.clone()));
    let rig = rig(&mouse, Some(dir.path()));
    assert_eq!(rig.snapshot().peripheral.kind, Kind::Keyboard);
    assert!(!rig.snapshot().stores_macros);
    let read = rig.service.read_macros(rig.id).wait();
    assert!(matches!(read, Err(ApiError::NotSupported { .. })));
    let step = MacroStep {
        press: MacroPress::Key(KeyStroke::new(0, 4).unwrap()),
        wait_ms: 50,
    };
    let new = Macro::new(vec![step], MacroPlay::Times(1)).unwrap();
    let stored = rig.service.store_macro(rig.id, DPI_SHIFT, "a", new);
    assert!(matches!(stored.wait(), Err(ApiError::NotSupported { .. })));
    assert_eq!(rig.snapshot().macros, None);
    assert_eq!(
        mouse.with(|m| (m.profile.clone(), m.macros.clone())),
        before
    );
}
