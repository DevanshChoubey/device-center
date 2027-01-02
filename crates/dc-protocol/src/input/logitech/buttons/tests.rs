//! A made-up mouse that keeps its memory as the real ones do that `docs/research/input/logitech.md` describes: it checks
//! nothing itself but the length of what it is given. Its first profile and its list are derived-upstream (`sector`).

use std::sync::atomic::{AtomicI64, Ordering};

use dc_core::Timestamp;
use dc_core::input::{Dpi, DpiStages, InputSetting, Limits, Unstored};
use dc_core::input_keys::{KeyAction, KeyStroke, MediaKey, MouseButton, MouseFunction};
use proptest::prelude::*;

use super::super::sector::tests::{list, profile, shape};
use super::super::wire::{
    ADJUSTABLE_DPI, DEVICE_NAME, EXTENDED_DPI, EXTENDED_RATE, ONBOARD_PROFILES, REPORT_RATE, ROOT,
    ROOT_FEATURE,
};
use super::*;
use crate::input::settings::{self, Settings};
use crate::input::{Family, find, guard, keys, unstored};

/// What goes wrong when it is written to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    /// It takes the data and keeps what it had.
    Keeps,
    /// The first profile that is stored has another byte.
    Garbles,
    /// All of them have.
    AlwaysGarbles,
    /// It is silent from the fifth part of the first profile on, for that part alone.
    LosesAPart,
    /// It is gone from the fifth part on.
    Gone,
    /// It falls asleep then: its receiver says that it is not there.
    Sleeps,
}

#[derive(Debug, Clone)]
struct Mouse {
    name: &'static str,
    kind: u8,
    says: [u8; 11],
    /// 1: its profiles decide, 2: the computer.
    mode: u8,
    /// Sector 0 and the five profiles.
    memory: Vec<Vec<u8>>,
    used: [u8; 2],
    step: u8,
    /// What the sensor works with when the computer decides.
    dpi: u16,
    rate: u8,
    fault: Fault,
    /// The profile that is being written, and what came.
    writing: Option<(u8, usize, Vec<u8>)>,
    /// How many were stored.
    stored: u32,
    /// Every report that changes something.
    sent: Vec<Vec<u8>>,
    away: bool,
    asleep: bool,
}

impl Default for Mouse {
    fn default() -> Self {
        let mut memory = vec![list()];
        memory.extend(std::iter::repeat_n(profile(), 5));
        Self {
            name: "G502 X LIGHTSPEED",
            kind: 3,
            says: [1, 3, 1, 5, 2, 11, 16, 0, 255, 0x0A, 4],
            mode: 1,
            memory,
            used: [0, 1],
            step: 3,
            dpi: 800,
            rate: 1,
            fault: Fault::None,
            writing: None,
            stored: 0,
            sent: Vec::new(),
            away: false,
            asleep: false,
        }
    }
}

const FEATURES: [u16; 6] = [
    DEVICE_NAME,
    ONBOARD_PROFILES,
    ADJUSTABLE_DPI,
    REPORT_RATE,
    EXTENDED_DPI,
    EXTENDED_RATE,
];

impl Mouse {
    /// What its own answer makes of its memory; the classic layout for one that is not known.
    fn shape(&self) -> Shape {
        Shape::of(&self.says).unwrap_or_else(shape)
    }

    /// A mouse whose memory has format 7 has the extended features in place of the others.
    fn has(&self, feature: u16) -> bool {
        match feature {
            ADJUSTABLE_DPI | REPORT_RATE => !self.shape().is_wide(),
            EXTENDED_DPI | EXTENDED_RATE => self.shape().is_wide(),
            _ => true,
        }
    }

    fn profile(&self) -> &[u8] {
        &self.memory[usize::from(self.used[1])]
    }

    fn put(&mut self, change: impl FnOnce(&mut [u8])) {
        let at = usize::from(self.used[1]);
        change(&mut self.memory[at]);
        sector::seal(&mut self.memory[at]);
    }

    fn finish(&mut self) -> bool {
        let Some((number, size, mut data)) = self.writing.take() else {
            return false;
        };
        if data.len() < size {
            return false;
        }
        data.truncate(size);
        self.stored = self.stored.saturating_add(1);
        match self.fault {
            Fault::Garbles if self.stored == 1 => data[100] ^= 1,
            Fault::AlwaysGarbles => data[100] ^= 1,
            Fault::Keeps => return true,
            Fault::None | Fault::Garbles | Fault::LosesAPart | Fault::Gone | Fault::Sleeps => {}
        }
        self.memory[usize::from(number)] = data;
        true
    }

    /// `None` is an error, an empty answer silence.
    fn onboard(&mut self, function: u8, p: &[u8]) -> Option<Vec<u8>> {
        match function {
            0 => return Some(self.says.to_vec()),
            2 => return Some(vec![self.mode]),
            4 => return Some(self.used.to_vec()),
            5 => {
                let at = usize::from(u16::from_be_bytes([p[2], p[3]]));
                let sector = self.memory.get(usize::from(p[1])).filter(|_| p[0] == 0)?;
                return sector.get(at..at.checked_add(16)?).map(<[u8]>::to_vec);
            }
            0xB => return Some(vec![self.step]),
            _ => {}
        }
        match function {
            1 => self.mode = p[0],
            3 => {
                let on = sector::switched_on(&self.memory[0], 5)?;
                self.used = on.contains(&p[1]).then_some([0, p[1]])?;
            }
            6 => {
                let size = usize::from(u16::from_be_bytes([p[4], p[5]]));
                self.writing = Some((p[1], size, Vec::new()));
            }
            7 => {
                let (_, _, data) = self.writing.as_mut()?;
                if data.len() == 64 && self.stored == 0 {
                    match self.fault {
                        Fault::LosesAPart => {
                            // What is there is what came before it.
                            let old = &mut self.memory[usize::from(self.used[1])];
                            old[..64].copy_from_slice(data);
                            self.stored = 1;
                            return Some(Vec::new());
                        }
                        Fault::Gone => {
                            self.away = true;
                            return Some(Vec::new());
                        }
                        Fault::Sleeps => {
                            self.asleep = true;
                            return None;
                        }
                        Fault::None | Fault::Keeps | Fault::Garbles | Fault::AlwaysGarbles => {}
                    }
                }
                data.extend(p);
            }
            8 => return self.finish().then(|| vec![0]),
            0xC => self.step = p[0],
            other => panic!("function {other} was asked"),
        }
        Some(p.to_vec())
    }

    fn params(&mut self, feature: u16, function: u8, p: &[u8]) -> Option<Vec<u8>> {
        let decided = self.mode == 1;
        let sector = self.profile().to_vec();
        Some(match (feature, function) {
            (ONBOARD_PROFILES, _) => return self.onboard(function, p),
            (DEVICE_NAME, 0) => vec![u8::try_from(self.name.len()).unwrap()],
            (DEVICE_NAME, 1) => self.name.as_bytes()[usize::from(p[0])..].to_vec(),
            (DEVICE_NAME, 2) => vec![self.kind],
            (ADJUSTABLE_DPI, 1) => vec![0, 0, 100, 0xE0, 50, 0x64, 0],
            (ADJUSTABLE_DPI, 2) => {
                let steps = self.shape().resolutions(&sector).unwrap_or_default();
                let step = steps.get(usize::from(self.step)).copied();
                let [h, l] = step.filter(|_| decided).unwrap_or(self.dpi).to_be_bytes();
                vec![0, h, l]
            }
            (ADJUSTABLE_DPI, 3) if !decided => {
                self.dpi = u16::from_be_bytes([p[1], p[2]]);
                p.to_vec()
            }
            (REPORT_RATE, 0) => vec![0b1000_1011],
            (REPORT_RATE, 1) if decided => vec![sector::rates(&sector)[0]],
            (REPORT_RATE, 1) => vec![self.rate],
            (REPORT_RATE, 2) if !decided => {
                self.rate = p[0];
                p.to_vec()
            }
            (EXTENDED_DPI, 1) => vec![0, 5, 3],
            (EXTENDED_DPI, 2) => vec![0, 0, p[2], 0, 100, 0xE0, 50, 0x64, 0],
            (EXTENDED_DPI, 5) => {
                // As the profile has it: both axes and the lift-off distance.
                let at = usize::from(self.step).checked_mul(5)?.checked_add(4)?;
                let &[xl, xh, yl, yh, height] = sector.get(at..)?.first_chunk()?;
                vec![0, xh, xl, 3, 0x20, yh, yl, 3, 0x20, height]
            }
            (EXTENDED_RATE, 1) => vec![0, 0x7F],
            (EXTENDED_RATE, 2) => vec![sector::rates(&sector)[usize::from(p[0] == 0)]],
            _ => return None,
        })
    }

    fn answer(&mut self, q: &[u8]) -> Vec<u8> {
        if self.away {
            return Vec::new();
        }
        if self.asleep {
            return vec![
                0x10,
                q[1],
                0x8F,
                q[2],
                q[3],
                super::super::CONNECT_FAILED,
                0,
            ];
        }
        let (device, index, byte, p) = (q[1], q[2], q[3], &q[4..]);
        assert_eq!(device, 1);
        let params = if index == ROOT {
            Some(if byte >> 4 == 1 {
                vec![4, 5, p[2]]
            } else {
                let feature = u16::from_be_bytes([p[0], p[1]]);
                let at = FEATURES.iter().position(|f| *f == feature && self.has(*f));
                vec![at.map_or(0, |i| u8::try_from(i.saturating_add(1)).unwrap())]
            })
        } else {
            let feature = FEATURES[usize::from(index.saturating_sub(1))];
            let command = guard::Frame::logitech(feature, q.to_vec()).unwrap();
            if matches!(command.command().purpose, guard::Purpose::Change { .. }) {
                self.sent.push(q.to_vec());
            }
            self.params(feature, byte >> 4, p)
        };
        if self.asleep {
            return vec![
                0x10,
                device,
                0x8F,
                index,
                byte,
                super::super::CONNECT_FAILED,
                0,
            ];
        }
        let Some(mut params) = params else {
            return vec![0x11, device, 0xFF, index, byte, 2]
                .into_iter()
                .chain([0; 14])
                .collect();
        };
        if params.is_empty() {
            return params;
        }
        params.resize(16, 0);
        [&[0x11, device, index, byte], params.as_slice()].concat()
    }

    /// The functions that were sent to change the memory or what is used, in order.
    fn did(&self) -> Vec<u8> {
        let all = self.sent.iter().filter(|q| q[2] == 2);
        all.map(|q| q[3] >> 4).collect()
    }
}

/// The receiver of the G502 X LIGHTSPEED.
fn model() -> &'static Model {
    find(0x046D, 0xC547).unwrap()
}

const IDS: (u16, u16) = (0x046D, 0xC547);

/// A time so long after the one before that the memory may be written to again.
fn rested() -> Timestamp {
    static LAST: AtomicI64 = AtomicI64::new(0);
    at(LAST.fetch_add(3_600_000, Ordering::Relaxed))
}

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

macro_rules! run {
    ($talk:expr, $mouse:expr) => {{
        let mut talk = $talk;
        let mut last = Vec::new();
        let mut exchanges = 0_u32;
        while let Some(next) = talk.next() {
            exchanges = exchanges.saturating_add(1);
            assert!(exchanges < 1000, "never ends");
            if let Some(frame) = next.frame {
                assert!(guard::allowed(Family::Logitech, frame.bytes()));
                assert_ne!(frame.bytes()[2..4], [ROOT, 0x20], "{ROOT_FEATURE}");
                last = $mouse.answer(frame.bytes());
            }
            talk.answer(&last);
        }
        talk
    }};
}

fn read(mouse: &mut Mouse) -> KeyOutcome {
    run!(keys::read(model(), 1, IDS).unwrap(), mouse).outcome()
}

fn read_of(mouse: &mut Mouse) -> KeyReading {
    let end = read(mouse);
    let KeyOutcome::Read(reading) = end else {
        panic!("{end:?}");
    };
    reading
}

fn copy_of(mouse: &mut Mouse) -> KeyBackup {
    keys::back_up(&read_of(mouse)).unwrap()
}

fn change(mouse: &mut Mouse, copy: &mut KeyBackup, button: u16, to: KeyChange) -> KeyOutcome {
    let talk = keys::change(model(), 1, copy, KeyPosition(button), to, rested()).unwrap();
    run!(talk, mouse).outcome()
}

fn restore(mouse: &mut Mouse, copy: &mut KeyBackup) -> KeyOutcome {
    run!(keys::restore(model(), 1, copy, rested()).unwrap(), mouse).outcome()
}

fn settings_of(mouse: &mut Mouse) -> Settings {
    run!(settings::read(model(), 1).unwrap(), mouse).settings()
}

fn set(mouse: &mut Mouse, copy: &mut KeyBackup, to: &InputSetting) -> Settings {
    let known = settings_of(mouse);
    assert!(settings::is_stored(&known, to));
    assert!(settings::change(model(), 1, &known, to).is_none());
    let talk = settings::change_stored(model(), 1, &known, to, copy, rested()).unwrap();
    run!(talk, mouse).settings()
}

fn value(settings: &Settings, field: InputField) -> InputSetting {
    let found = settings.values.iter().find(|v| v.0 == field);
    found.unwrap().1.clone().unwrap()
}

fn why(settings: &Settings, field: InputField) -> Option<&str> {
    let offer = settings.offers.iter().find(|o| o.field == field).unwrap();
    offer.read_only.as_deref()
}

fn action(reading: &KeyReading, button: u16) -> KeyAction {
    let key = reading.map.keys.iter().find(|k| k.position.0 == button);
    key.unwrap().action
}

const fn dpi(v: u16) -> Dpi {
    Dpi { x: v, y: v }
}

fn key_a() -> KeyChange {
    KeyChange::Key(KeyStroke::new(0, 4).unwrap())
}

#[test]
fn every_button_of_the_mouse_is_read() {
    let mut mouse = Mouse::default();
    let reading = read_of(&mut mouse);
    assert_eq!(reading.map.profile, 1);
    assert_eq!(reading.map.keys.len(), 22, "both layers");
    assert_eq!(action(&reading, 4), KeyAction::Mouse(MouseButton::Back));
    let tilt = KeyAction::Function(MouseFunction::ScrollLeft);
    assert_eq!(action(&reading, 7), tilt);
    let fixed: Vec<u16> = reading
        .offers
        .iter()
        .filter(|o| o.read_only.is_some())
        .map(|o| o.position.0)
        .collect();
    assert_eq!(fixed, [1, 2, 0x101, 0x102]);
    assert_eq!(reading.offers[4].name, "DPI shift button");
    assert!(!reading.not_tried);
    assert_eq!(mouse.sent, Vec::<Vec<u8>>::new());
    // It was not seen on this one, by its name.
    mouse.name = "PRO X";
    assert!(read_of(&mut mouse).not_tried);
}

#[test]
fn a_button_is_changed_in_the_profile_and_nothing_else_is() {
    let mut mouse = Mouse::default();
    let before = mouse.memory.clone();
    let mut copy = copy_of(&mut mouse);
    let KeyOutcome::Confirmed(now) = change(&mut mouse, &mut copy, 5, key_a()) else {
        panic!("not confirmed");
    };
    let KeyChange::Key(a) = key_a() else {
        return;
    };
    assert_eq!(action(&now, 5), KeyAction::Key(a));
    let differ: Vec<usize> = (0..255)
        .filter(|i| before[1][*i] != mouse.memory[1][*i])
        .collect();
    assert_eq!(differ, [48, 49, 51, 253, 254]);
    assert_eq!(
        (&before[0], &before[2..]),
        (&mouse.memory[0], &mouse.memory[2..])
    );
    // One profile, once: begun, sixteen parts, ended; then another profile, back, and the step it was at.
    let written = [&[6][..], &[7; 16], &[8, 3, 3, 0xC]].concat();
    assert_eq!(mouse.did(), written);
    assert_eq!((mouse.used, mouse.step), ([0, 1], 3));
    let changed: Vec<u16> = keys::changed(&copy, &now)
        .unwrap()
        .iter()
        .map(|b| b.position.0)
        .collect();
    assert_eq!(changed, [5]);
}

#[test]
fn every_kind_of_change_is_taken_and_the_original_comes_back() {
    let mut mouse = Mouse::default();
    let before = mouse.memory.clone();
    let mut copy = copy_of(&mut mouse);
    for to in [
        KeyChange::Off,
        KeyChange::Media(MediaKey::Mute),
        KeyChange::Mouse(MouseButton::Middle),
        KeyChange::Mouse(MouseButton::WheelUp),
        key_a(),
        KeyChange::Original,
    ] {
        let done = change(&mut mouse, &mut copy, 11, to);
        assert!(matches!(done, KeyOutcome::Confirmed(_)), "{to:?}: {done:?}");
    }
    assert_eq!(mouse.memory, before);
    // What it does already is not stored again.
    mouse.sent.clear();
    let same = change(&mut mouse, &mut copy, 11, KeyChange::Original);
    assert!(matches!(same, KeyOutcome::Read(_)));
    assert_eq!(mouse.did(), Vec::<u8>::new());
}

#[test]
fn the_main_buttons_and_macros_are_never_changed() {
    let mut mouse = Mouse::default();
    mouse.put(|s| shape().set_binding(s, 0, 9, [0, 6, 0, 0]));
    let mut copy = copy_of(&mut mouse);
    for (button, why) in [(1, MAIN), (2, MAIN), (9, MACRO)] {
        let refused = keys::change(
            model(),
            1,
            &mut copy,
            KeyPosition(button),
            KeyChange::Off,
            at(0),
        );
        assert_eq!(refused.err(), Some(NotChanged::ReadOnly(why)));
    }
    for button in [0, 12, 300] {
        let refused = keys::change(
            model(),
            1,
            &mut copy,
            KeyPosition(button),
            KeyChange::Off,
            at(0),
        );
        assert_eq!(refused.err(), Some(NotChanged::NoSuchKey));
    }
}

// A profile without a left click: no copy is made of it, so nothing can be stored.
#[test]
fn a_profile_without_a_left_click_is_only_read() {
    let mut mouse = Mouse::default();
    mouse.put(|s| shape().set_binding(s, 0, 1, [0x80, 1, 0, 2]));
    let reading = read_of(&mut mouse);
    assert!(keys::back_up(&reading).is_none());
    assert!(reading.offers.iter().all(|o| o.read_only.is_some()));
    let settings = settings_of(&mut mouse);
    assert_eq!(settings.stored, None);
    assert_eq!(why(&settings, InputField::PollingRate), Some(DAMAGED));
}

#[test]
fn what_is_stored_wrongly_is_put_back() {
    for fault in [Fault::Garbles, Fault::LosesAPart] {
        let mut mouse = Mouse {
            fault,
            ..Mouse::default()
        };
        let before = mouse.memory.clone();
        let mut copy = copy_of(&mut mouse);
        let KeyOutcome::Differs(now, places) = change(&mut mouse, &mut copy, 5, key_a()) else {
            panic!("{fault:?}: not told");
        };
        assert_eq!(mouse.memory, before, "{fault:?}");
        assert_eq!(places, [KeyPosition(5)]);
        assert!(now.offers[4].read_only.is_none());
    }
}

#[test]
fn a_change_the_mouse_does_not_take_is_told() {
    let mut mouse = Mouse {
        fault: Fault::Keeps,
        ..Mouse::default()
    };
    let mut copy = copy_of(&mut mouse);
    let end = change(&mut mouse, &mut copy, 5, key_a());
    assert!(matches!(end, KeyOutcome::Differs(_, p) if p == [KeyPosition(5)]));
    // It has what it had: nothing more is written.
    assert_eq!(mouse.stored, 1);
}

#[test]
fn a_mouse_that_is_gone_while_it_is_written_is_not_confirmed_and_can_be_repaired() {
    let mut mouse = Mouse {
        fault: Fault::Gone,
        ..Mouse::default()
    };
    let before = mouse.memory.clone();
    let mut copy = copy_of(&mut mouse);
    let end = change(&mut mouse, &mut copy, 5, key_a());
    assert!(matches!(end, KeyOutcome::NotConfirmed(_)), "{end:?}");
    // It comes back with a broken profile and takes one of the factory instead.
    (mouse.away, mouse.fault, mouse.used) = (false, Fault::None, [1, 1]);
    mouse.memory[1][40..].fill(0xFF);
    let reading = read_of(&mut mouse);
    assert!(reading.offers.iter().all(|o| o.read_only.is_some()));
    let end = restore(&mut mouse, &mut copy);
    assert!(matches!(end, KeyOutcome::Confirmed(_)), "{end:?}");
    assert_eq!((&mouse.memory, mouse.used), (&before, [0, 1]));
}

// The damaged bytes are never stored in place of the copy.
#[test]
fn a_repair_that_fails_is_told() {
    let mut mouse = Mouse {
        fault: Fault::AlwaysGarbles,
        ..Mouse::default()
    };
    let mut copy = copy_of(&mut mouse);
    mouse.memory[1][40] ^= 0x55;
    let end = restore(&mut mouse, &mut copy);
    assert!(matches!(end, KeyOutcome::Differs(..)), "{end:?}");
    assert_eq!(mouse.stored, 1);
}

#[test]
fn restoring_brings_buttons_steps_and_rate_back_and_leaves_the_rest() {
    let mut mouse = Mouse::default();
    mouse.put(|s| shape().set_binding(s, 0, 10, [0, 6, 0, 0]));
    let mut copy = copy_of(&mut mouse);
    // Changed elsewhere: two buttons, one of them with G-Shift, the rate, a step, a colour, a macro.
    mouse.put(|s| {
        shape().set_binding(s, 0, 4, [0xFF; 4]);
        shape().set_binding(s, 1, 6, [0x80, 2, 0, 9]);
        shape().set_binding(s, 0, 10, [0x90, 3, 0, 0]);
        sector::set_rate(s, false, 8);
        shape().set_resolutions(s, &[400]);
        s[14] = 7;
    });
    let now = read_of(&mut mouse);
    assert_eq!(
        keys::changed_settings(&copy, &now),
        Ok(vec![InputField::DpiStages, InputField::PollingRate])
    );
    let KeyOutcome::Differs(_, left) = restore(&mut mouse, &mut copy) else {
        panic!("the macro cannot come back");
    };
    assert_eq!(left, [KeyPosition(10)]);
    let after = mouse.profile();
    assert_eq!(after[..13], copy.stored()[..13]);
    assert_eq!(shape().binding(after, 0, 4), Some([0x80, 1, 0, 8]));
    assert_eq!(shape().binding(after, 1, 6), Some([0xFF; 4]));
    assert_eq!(shape().binding(after, 0, 10), Some([0x90, 3, 0, 0]));
    assert_eq!(after[14], 7);
    let now = read_of(&mut mouse);
    assert_eq!(keys::changed_settings(&copy, &now), Ok(Vec::new()));
}

#[test]
fn a_copy_of_another_mouse_or_profile_is_not_used() {
    let mut mouse = Mouse::default();
    let copy = copy_of(&mut mouse);
    mouse.used = [0, 2];
    let end = change(&mut mouse, &mut copy.clone(), 5, key_a());
    assert!(matches!(end, KeyOutcome::Refused(NotChanged::OtherProfile)));
    mouse.used = [0, 1];
    mouse.name = "G502 X PLUS";
    let end = restore(&mut mouse, &mut copy.clone());
    assert!(matches!(end, KeyOutcome::Refused(NotChanged::OtherDevice)));
    let known = settings_of(&mut mouse);
    let rate = InputSetting::PollingRate(125);
    let talk =
        settings::change_stored(model(), 1, &known, &rate, &mut copy.clone(), at(0)).unwrap();
    let said = run!(talk, mouse).settings();
    assert_eq!(
        why(&said, InputField::PollingRate),
        Some("the mouse changed to another profile meanwhile; try again")
    );
    assert_eq!(mouse.sent, Vec::<Vec<u8>>::new());
}

#[test]
fn a_memory_that_is_not_known_is_never_written() {
    let refused = |mut mouse: Mouse, reason: &'static str| {
        let end = read(&mut mouse);
        let right = matches!(end, KeyOutcome::Refused(NotChanged::ReadOnly(w)) if w == reason);
        assert!(right, "{end:?}");
        let settings = settings_of(&mut mouse);
        assert_eq!(settings.stored, None);
        for field in [InputField::Dpi, InputField::PollingRate] {
            assert_eq!(why(&settings, field), Some(reason));
        }
        assert_eq!(mouse.sent, Vec::<Vec<u8>>::new());
    };
    for (index, other) in [(1, 6), (1, 8), (2, 2), (8, 254)] {
        let mut mouse = Mouse::default();
        mouse.says[index] = other;
        refused(mouse, super::super::stored::FORMAT);
    }
    // The list of profiles with a wrong checksum, a profile that is switched off, one of the factory.
    let mut mouse = Mouse::default();
    mouse.memory[0][30] = 0;
    refused(
        mouse,
        "the mouse's own list of profiles is damaged, so nothing is stored on it",
    );
    let mut mouse = Mouse {
        used: [0, 4],
        ..Mouse::default()
    };
    let end = read(&mut mouse);
    assert!(matches!(end, KeyOutcome::Refused(NotChanged::ReadOnly(_))));
    let mut mouse = Mouse {
        used: [1, 1],
        ..Mouse::default()
    };
    let end = read(&mut mouse);
    assert!(matches!(end, KeyOutcome::Refused(NotChanged::ReadOnly(_))));
}

#[test]
fn a_keyboard_has_no_buttons_and_its_profiles_stay() {
    let mut keyboard = Mouse {
        kind: 0,
        ..Mouse::default()
    };
    let end = read(&mut keyboard);
    assert!(matches!(
        end,
        KeyOutcome::NotRead(ReadError::ModelNotRecognised)
    ));
    let settings = settings_of(&mut keyboard);
    assert_eq!(why(&settings, InputField::PollingRate), Some(NOT_A_MOUSE));
}

#[test]
fn resolution_steps_and_rate_are_stored_in_the_profile() {
    let mut mouse = Mouse::default();
    let settings = settings_of(&mut mouse);
    assert_eq!(settings.stored, Some(1));
    assert_eq!(settings.not_tried, []);
    // Nobody was seen to change the rate on this one.
    let mut other = Mouse {
        name: "G502 X PLUS",
        ..Mouse::default()
    };
    assert_eq!(settings_of(&mut other).not_tried, [InputField::PollingRate]);
    let steps = DpiStages {
        stages: [800, 1200, 1600, 2400, 3200].map(dpi).to_vec(),
        active: 3,
    };
    assert_eq!(
        value(&settings, InputField::Dpi),
        InputSetting::Dpi(dpi(2400))
    );
    assert_eq!(
        value(&settings, InputField::DpiStages),
        InputSetting::DpiStages(steps)
    );
    let mut copy = copy_of(&mut mouse);
    // The step in use changes, the others stay.
    let to = InputSetting::Dpi(dpi(2450));
    let said = set(&mut mouse, &mut copy, &to);
    assert_eq!(value(&said, InputField::Dpi), to);
    assert_eq!(
        shape().resolutions(mouse.profile()),
        Some(vec![800, 1200, 1600, 2450, 3200])
    );
    let to = InputSetting::PollingRate(125);
    assert_eq!(
        value(&set(&mut mouse, &mut copy, &to), InputField::PollingRate),
        to
    );
    assert_eq!(mouse.profile()[0], 8);
    let to = InputSetting::DpiStages(DpiStages {
        stages: vec![dpi(400), dpi(1600)],
        active: 1,
    });
    assert_eq!(
        value(&set(&mut mouse, &mut copy, &to), InputField::DpiStages),
        to
    );
    assert_eq!((mouse.step, mouse.profile()[1]), (1, 1));
    assert!(sector::is_whole(mouse.profile()));
    let end = restore(&mut mouse, &mut copy);
    assert!(matches!(end, KeyOutcome::Confirmed(_)));
    assert_eq!(mouse.profile(), profile());
}

#[test]
fn a_step_the_mouse_is_not_at_is_not_guessed() {
    let mut mouse = Mouse {
        step: 5,
        ..Mouse::default()
    };
    let settings = settings_of(&mut mouse);
    assert!(why(&settings, InputField::Dpi).is_some());
    assert_eq!(why(&settings, InputField::PollingRate), None);
}

#[test]
fn another_profile_that_is_switched_on_can_be_chosen() {
    let mut mouse = Mouse::default();
    let known = settings_of(&mut mouse);
    let offer = known.offers.iter().find(|o| o.field == InputField::Profile);
    assert_eq!(offer.unwrap().limits, Limits::Choices(vec![0, 1]));
    assert_eq!(value(&known, InputField::Profile), InputSetting::Profile(0));
    let to = InputSetting::Profile(1);
    let talk = settings::change(model(), 1, &known, &to).unwrap();
    let said = run!(talk, mouse).settings();
    assert_eq!(value(&said, InputField::Profile), to);
    assert_eq!((mouse.used, mouse.did()), ([0, 2], vec![3]));
}

/// A mouse that never had a profile of its own.
fn blank() -> Mouse {
    let mut mouse = Mouse {
        used: [1, 1],
        ..Mouse::default()
    };
    mouse.memory[0] = vec![0xFF; 255];
    mouse
}

#[test]
fn a_mouse_without_profiles_of_its_own_can_leave_it_to_the_computer() {
    let mut mouse = blank();
    let known = settings_of(&mut mouse);
    assert_eq!(why(&known, InputField::Dpi), Some(BLANK));
    assert_eq!(
        value(&known, InputField::OnboardProfiles),
        InputSetting::OnboardProfiles(true)
    );
    assert!(known.not_tried.contains(&InputField::OnboardProfiles));
    let off = InputSetting::OnboardProfiles(false);
    let talk = settings::change(model(), 1, &known, &off).unwrap();
    let said = run!(talk, mouse).settings();
    assert_eq!(value(&said, InputField::OnboardProfiles), off);
    assert_eq!((mouse.mode, mouse.did()), (2, vec![1]));
    // Now both can be changed, and nothing is stored.
    let known = settings_of(&mut mouse);
    assert_eq!(known.stored, None);
    let to = InputSetting::Dpi(dpi(3000));
    let talk = settings::change(model(), 1, &known, &to).unwrap();
    assert_eq!(value(&run!(talk, mouse).settings(), InputField::Dpi), to);
    let on = InputSetting::OnboardProfiles(true);
    let talk = settings::change(model(), 1, &known, &on).unwrap();
    assert_eq!(
        value(&run!(talk, mouse).settings(), InputField::OnboardProfiles),
        on
    );
    assert_eq!((mouse.mode, mouse.stored), (1, 0));
}

// One with profiles of its own can lose what is in them: it is neither switched off nor on.
#[test]
fn a_mouse_with_profiles_of_its_own_is_not_switched() {
    for mode in [1, 2] {
        let mut mouse = Mouse {
            mode,
            ..Mouse::default()
        };
        let settings = settings_of(&mut mouse);
        let offered = settings
            .offers
            .iter()
            .any(|o| o.field == InputField::OnboardProfiles);
        assert!(!offered, "mode {mode}");
    }
}

#[test]
fn a_copy_that_does_not_fit_itself_is_not_taken() {
    let copy = copy_of(&mut Mouse::default());
    let text = serde_json::to_value(&copy).unwrap();
    assert!(serde_json::from_value::<KeyBackup>(text.clone()).is_ok());
    for (part, at) in [("profile_bytes", 40), ("profile_bytes", 254)] {
        let mut wrong = text.clone();
        wrong[part][at] = 0x77.into();
        assert!(serde_json::from_value::<KeyBackup>(wrong).is_err());
    }
    let mut wrong = text;
    wrong["profile_bytes"] = serde_json::json!([]);
    assert!(serde_json::from_value::<KeyBackup>(wrong).is_err());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    // Whatever is asked for, and whatever the profile held: the left button stays, and the copy comes back.
    #[test]
    fn any_changes_keep_the_left_button_and_go_back(
        bytes in prop::collection::vec(any::<u8>(), 253),
        changes in prop::collection::vec((0_u16..14, 0_usize..5), 1..6),
    ) {
        let mut mouse = Mouse::default();
        mouse.put(|s| {
            s[..253].copy_from_slice(&bytes);
            shape().set_binding(s, 0, 1, [0x80, 1, 0, 1]);
        });
        let before = mouse.profile().to_vec();
        let mut copy = copy_of(&mut mouse);
        let kinds = [KeyChange::Off, key_a(), KeyChange::Mouse(MouseButton::Left),
            KeyChange::Media(MediaKey::Mute), KeyChange::Original];
        for (button, kind) in changes {
            let to = kinds[kind];
            if let Ok(talk) = keys::change(model(), 1, &mut copy, KeyPosition(button), to, rested()) {
                let _ = run!(talk, mouse).outcome();
            }
            prop_assert!(sector::is_whole(mouse.profile()));
            prop_assert_eq!(shape().binding(mouse.profile(), 0, 1), Some([0x80, 1, 0, 1]));
        }
        let _ = restore(&mut mouse, &mut copy);
        prop_assert_eq!(mouse.profile(), before.as_slice());
    }

    #[test]
    fn any_answers_end_the_conversation(
        answers in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..16), 1..24),
    ) {
        let mut talk = keys::read(model(), 1, IDS).unwrap();
        let mut last = Vec::new();
        for n in 0_usize..1000 {
            let Some(next) = talk.next() else { break };
            if let Some(frame) = next.frame {
                last = frame.bytes().to_vec();
            }
            let mut p = answers.iter().cycle().nth(n).cloned().unwrap_or_default();
            p.resize(16, 0);
            if last[2] == ROOT && last[3] >> 4 == 1 {
                (p[0], p[2]) = (4, last[6]);
            }
            talk.answer(&[&[0x11, last[1], last[2], last[3]], p.as_slice()].concat());
            prop_assert!(n < 999, "never ends");
        }
    }
}

mod captured;
mod more;

#[test]
fn a_game_chooses_a_step_or_a_profile_and_the_memory_is_never_written() {
    let mut mouse = Mouse::default();
    let known = settings_of(&mut mouse);
    let open = unstored::of(model(), &known);
    let steps = (InputField::Dpi, Unstored::Steps);
    assert_eq!(open, [steps]);
    // One of the steps: function 12 alone.
    let before = mouse.memory.clone();
    let to = InputSetting::Dpi(dpi(800));
    let talk = unstored::change(model(), 1, &known, &to).unwrap();
    let said = run!(talk, mouse).settings();
    assert_eq!(value(&said, InputField::Dpi), to);
    assert_eq!((mouse.step, mouse.did()), (0, vec![0xC]));
    assert_eq!(mouse.memory, before);
    // Any other would have to be stored, and so would the rate and the steps.
    for stored in [
        InputSetting::Dpi(dpi(850)),
        InputSetting::PollingRate(500),
        InputSetting::DpiStages(DpiStages {
            stages: vec![dpi(400)],
            active: 0,
        }),
    ] {
        assert!(!unstored::takes(model(), &known, &stored));
        assert!(unstored::change(model(), 1, &known, &stored).is_none());
    }
}

#[test]
fn what_stores_a_profile_ends_a_change_that_must_not_be_stored() {
    let mut mouse = Mouse::default();
    let mut copy = copy_of(&mut mouse);
    let known = settings_of(&mut mouse);
    let to = InputSetting::Dpi(dpi(850));
    let stores = settings::change_stored(model(), 1, &known, &to, &mut copy, rested()).unwrap();
    let before = mouse.memory.clone();
    let end = run!(unstored::checked(stores), mouse).settings();
    assert_eq!(mouse.did(), [0_u8; 0]);
    assert_eq!(mouse.memory, before);
    assert!(end.values.iter().all(|(_, value)| value.is_err()));
}

#[test]
fn the_only_right_click_stays_wherever_it_sits() {
    // Another program gave the right click to the third button only.
    let mut mouse = Mouse::default();
    let shape = mouse.shape();
    mouse.put(|sector| {
        shape.set_binding(sector, 0, 2, [0x80, 1, 0, 4]);
        shape.set_binding(sector, 0, 3, [0x80, 1, 0, 2]);
    });
    let mut copy = copy_of(&mut mouse);
    let outcome = change(&mut mouse, &mut copy, 3, KeyChange::Off);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.stored, 0);
}

#[test]
fn what_a_button_refuses_has_no_chip() {
    let reading = read_of(&mut Mouse::default());
    let refused = crate::input::clicks::refused::of(model(), &reading, 4);
    assert_eq!(refused, Vec::<String>::new());
}

#[test]
fn a_right_click_on_a_button_behind_the_fifth_does_not_count() {
    let mut mouse = Mouse::default();
    let shape = mouse.shape();
    mouse.put(|sector| {
        shape.set_binding(sector, 0, 2, [0x80, 1, 0, 4]);
        shape.set_binding(sector, 0, 3, [0x80, 1, 0, 2]);
        shape.set_binding(sector, 0, 6, [0x80, 1, 0, 2]);
    });
    let mut copy = copy_of(&mut mouse);
    let outcome = change(&mut mouse, &mut copy, 3, KeyChange::Off);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.stored, 0);
}
