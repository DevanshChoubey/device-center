//! The settings, against keyboards made up here. What they answer is synthetic, laid out as the sources of each
//! command say; no real keyboard was read.

use std::collections::BTreeMap;

use dc_core::ReadError;
use dc_core::input::{
    Colour, InputField, InputSetting, Light, LightEffect, LightZone, Limits, SleepTimer,
};
use proptest::prelude::*;

use super::boards::{self, Commands, board};
use super::wire::{
    self, FETCH, GET_LIGHT, GET_OPTIONS, GET_PROFILE, GET_RATE, GET_SLEEP, GET_SLEEP_OLD, INFO,
    SELECT, SET_LIGHT, SET_PROFILE, SET_SLEEP, STATUS, command_of, packet,
};
use super::{BOOTLOADERS, NEVER_SENT, REPORT, parse};
use crate::input::settings::{Settings, change, read};
use crate::input::{Model, Plug, find, models};

const ULTRA: u32 = 2307;
const X86: u32 = 1967;
const KEYS: LightZone = LightZone::Keys;

fn full(start: &[u8]) -> Vec<u8> {
    let mut report = start.to_vec();
    report.resize(REPORT, 0);
    report
}

/// A keyboard that keeps what it is told, or does not.
struct Fake {
    model: &'static Model,
    id: u32,
    /// What it answers to a command; the question itself to one that is not here.
    answers: BTreeMap<u8, Vec<u8>>,
    /// How many more questions it sends back because it is busy.
    busy: usize,
    /// Whether it ignores changes.
    deaf: bool,
    /// Whether its receiver reaches it.
    near: bool,
    waiting: Vec<u8>,
    sent: Vec<Vec<u8>>,
}

impl Fake {
    fn new(vendor: u16, product: u16, id: u32) -> Self {
        Self {
            model: find(vendor, product).unwrap(),
            id,
            answers: BTreeMap::new(),
            busy: 0,
            deaf: false,
            near: true,
            waiting: vec![0; REPORT],
            sent: Vec::new(),
        }
    }

    /// A FUN60 Ultra on its cable, on its second profile, with a fixed colour.
    fn ultra() -> Self {
        let mut fake = Self::new(0x3151, 0x5030, ULTRA);
        fake.put(GET_PROFILE, &[1]);
        fake.put(GET_LIGHT, &[4, 1, 2, 0x28, 10, 20, 30]);
        fake.put(GET_OPTIONS, &[0, 0, 0, 0, 1]);
        fake.put(0x86, &[5]);
        // 120, 120, 1680 and 1680 seconds.
        fake.put(
            GET_SLEEP,
            &[0, 0, 0, 0, 0, 0, 0, 120, 0, 120, 0, 0x90, 6, 0x90, 6],
        );
        fake
    }

    /// An X86 of the older set.
    fn x86(product: u16) -> Self {
        let mut fake = Self::new(0x3151, product, X86);
        fake.put(0x85, &[2]);
        fake.put(GET_LIGHT, &[1, 5, 4, 7, 1, 2, 3]);
        fake.put(GET_SLEEP, &[0, 3]);
        fake.put(GET_SLEEP_OLD, &[120, 0, 120, 0, 0x58, 2, 0x58, 2]);
        fake
    }

    fn put(&mut self, command: u8, bytes: &[u8]) {
        let mut answer = vec![command];
        answer.extend_from_slice(bytes);
        self.answers.insert(command, full(&answer));
    }

    fn keep(&mut self, frame: &[u8]) {
        if self.deaf {
            return;
        }
        let mut answer = frame.to_vec();
        answer[0] |= 0x80;
        if frame[0] == SET_LIGHT {
            answer[8] = 0;
        }
        self.answers.insert(answer[0], answer);
    }

    fn reply(&mut self, frame: &[u8]) -> Vec<u8> {
        if self.busy > 0 {
            self.busy = self.busy.saturating_sub(1);
            return frame.to_vec();
        }
        if frame[0] == INFO {
            let mut answer = vec![INFO];
            answer.extend(self.id.to_le_bytes());
            return full(&answer);
        }
        let kept = self.answers.get(&frame[0]).cloned();
        kept.unwrap_or_else(|| frame.to_vec())
    }

    fn receive(&mut self, frame: &[u8]) {
        self.sent.push(frame.to_vec());
        match frame[0] {
            STATUS => {
                let off = u8::from(!self.near);
                let waiting = u8::from(self.waiting[0] != 0);
                let status = full(&[waiting, 50, 0, off, 1, 1, 1]);
                self.answers.insert(STATUS, status);
            }
            SELECT | FETCH => {}
            command if command & 0x80 == 0 => self.keep(frame),
            _ => self.waiting = self.reply(frame),
        }
    }

    fn give(&mut self) -> Vec<u8> {
        let last = self.sent.last().unwrap()[0];
        if self.model.plug == Plug::Receiver && last == STATUS {
            return self.answers[&STATUS].clone();
        }
        std::mem::replace(&mut self.waiting, vec![0; REPORT])
    }

    fn run(&mut self, mut talk: Box<dyn crate::input::settings::Dialog>) -> Settings {
        for _ in 0..500 {
            let Some(next) = talk.next() else {
                return talk.settings();
            };
            if let Some(frame) = next.frame {
                assert!(command_of(frame.bytes()).is_some());
                self.receive(frame.bytes());
            }
            if next.read {
                let answer = self.give();
                talk.answer(&answer);
            }
        }
        panic!("it never ends");
    }

    fn read(&mut self) -> Settings {
        let talk = read(self.model, 0).unwrap();
        self.run(talk)
    }

    /// Reads, then changes.
    fn change(&mut self, setting: &InputSetting) -> Option<Settings> {
        let known = self.read();
        self.sent.clear();
        let talk = change(self.model, 0, &known, setting)?;
        Some(self.run(talk))
    }

    fn writes(&self) -> Vec<&Vec<u8>> {
        self.sent.iter().filter(|f| f[0] & 0x80 == 0).collect()
    }
}

fn value(settings: &Settings, field: InputField) -> Result<InputSetting, ReadError> {
    let found = settings.values.iter().find(|v| v.0 == field);
    found.unwrap().1.clone()
}

fn light(effect: LightEffect, colour: Option<Colour>, speed: Option<u8>) -> InputSetting {
    let light = Light {
        effect,
        colour,
        second: None,
        speed,
    };
    InputSetting::Light(KEYS, light)
}

const RED: Colour = Colour { r: 255, g: 0, b: 0 };

#[test]
fn a_newer_keyboard_by_its_cable_is_read() {
    let settings = Fake::ultra().read();
    let teal = Colour {
        r: 10,
        g: 20,
        b: 30,
    };
    for expected in [
        InputSetting::Profile(1),
        light(LightEffect::Wave, Some(teal), Some(3)),
        InputSetting::Brightness(KEYS, 50),
        InputSetting::ArrowSwap(true),
        InputSetting::Debounce(5),
        InputSetting::Sleep(SleepTimer::LightsReceiver, 120),
        InputSetting::Sleep(SleepTimer::DeepBluetooth, 1680),
    ] {
        assert_eq!(value(&settings, expected.field()), Ok(expected));
    }
    // It stores a rate it does not use.
    let fields: Vec<_> = settings.offers.iter().map(|o| o.field).collect();
    assert!(!fields.contains(&InputField::PollingRate));
    assert_eq!(
        fields,
        settings.values.iter().map(|v| v.0).collect::<Vec<_>>()
    );
}

#[test]
fn an_older_keyboard_is_read_by_cable_and_by_receiver_and_changed_only_by_cable() {
    let red = light(LightEffect::Static, Some(RED), None);
    for (product, by_cable) in [(0x4015, true), (0x4011, false)] {
        let mut fake = Fake::x86(product);
        let settings = fake.read();
        for expected in [
            InputSetting::Profile(2),
            InputSetting::Debounce(3),
            InputSetting::Sleep(SleepTimer::DeepReceiver, 600),
            InputSetting::Brightness(KEYS, 100),
        ] {
            assert_eq!(value(&settings, expected.field()), Ok(expected));
        }
        let Some(changed) = fake.change(&red) else {
            assert!(!by_cable);
            continue;
        };
        assert!(by_cable);
        assert_eq!(changed.values, [(InputField::Light(KEYS), Ok(red.clone()))]);
    }
}

// The bytes one keyboard set takes for a setting mean another in the other set.
#[test]
fn each_set_gets_only_its_own_commands() {
    let old = [0x83, 0x84, 0x86, 0x89];
    let mut fake = Fake::x86(0x4015);
    fake.read();
    assert!(fake.sent.iter().all(|f| !old.contains(&f[0])));
    let mut fake = Fake::ultra();
    fake.read();
    assert!(fake.sent.iter().all(|f| ![0x85, 0x92].contains(&f[0])));
}

#[test]
fn the_model_id_is_asked_first_and_an_uncertain_model_nothing_else() {
    // Not listed; a set the sources disagree on; and a question answered with one byte changed, which is no id
    // (sharkfin 5402ec28, docs/PROTOCOL.md lines 38 to 42).
    for id in [1, 3263, 4311, 0x00FF_0000] {
        let mut fake = Fake::new(0x3151, 0x5030, id);
        assert_eq!(fake.read(), Settings::default());
        assert_eq!(fake.sent, [packet(INFO, 0)], "{id}");
    }
}

#[test]
fn a_keyboard_that_answers_like_the_other_set_is_asked_no_more() {
    // Listed as newer, but 89 gives keys, as on an older one.
    let mut fake = Fake::ultra();
    fake.answers.insert(GET_OPTIONS, full(&[0, 0, 0x29, 0]));
    assert_eq!(fake.read(), Settings::default());
    assert!(
        fake.sent
            .iter()
            .all(|f| [INFO, GET_OPTIONS].contains(&f[0]))
    );
    // Listed as older, but 92 holds nothing, as on a newer one.
    let mut fake = Fake::x86(0x4015);
    fake.put(GET_SLEEP_OLD, &[]);
    assert_eq!(fake.read(), Settings::default());
    assert!(
        fake.sent
            .iter()
            .all(|f| [INFO, GET_SLEEP_OLD].contains(&f[0]))
    );
}

#[test]
fn nothing_is_written_when_another_keyboard_took_its_place() {
    let mut fake = Fake::ultra();
    let known = fake.read();
    for id in [4208, X86, 2739] {
        fake.id = id;
        fake.sent.clear();
        let talk = change(fake.model, 0, &known, &InputSetting::Profile(3)).unwrap();
        fake.run(talk);
        assert!(fake.writes().is_empty(), "{id}");
    }
}

#[test]
fn a_bootloader_is_never_a_model() {
    for (vendor, product) in BOOTLOADERS {
        assert_eq!(find(vendor, product), None);
    }
}

#[test]
fn a_value_of_nothing_counts_only_when_the_keyboard_is_not_busy() {
    // A real 0: the question comes back every time.
    let mut fake = Fake::ultra();
    fake.answers.remove(&GET_PROFILE);
    assert_eq!(
        value(&fake.read(), InputField::Profile),
        Ok(InputSetting::Profile(0))
    );
    // Busy: whichever question it falls on, no value but the true one is shown.
    let truth = Fake::ultra().read();
    for busy in 1..12 {
        let mut fake = Fake::ultra();
        fake.busy = busy;
        let settings = fake.read();
        for (field, read) in &settings.values {
            assert!(*read == value(&truth, *field) || read.is_err(), "{busy}");
        }
    }
}

#[test]
fn a_busy_spell_in_the_middle_never_gives_a_wrong_value() {
    let truth = Fake::ultra().read();
    for from in 0..20 {
        for spell in 1..6 {
            let mut fake = Fake::ultra();
            let mut talk = read(fake.model, 0).unwrap();
            let mut asked = 0;
            while let Some(next) = talk.next() {
                if asked == from {
                    fake.busy = spell;
                }
                asked += 1;
                fake.receive(next.frame.unwrap().bytes());
                talk.answer(&fake.give());
            }
            for (field, read) in &talk.settings().values {
                let same = *read == value(&truth, *field);
                assert!(same || read.is_err(), "{from} {spell} {field:?}");
            }
        }
    }
}

#[test]
fn the_answer_of_another_command_is_no_value() {
    let mut fake = Fake::ultra();
    fake.answers.insert(GET_PROFILE, full(&[GET_LIGHT, 2]));
    let settings = fake.read();
    assert_eq!(
        value(&settings, InputField::Profile),
        Err(ReadError::NoReply)
    );
    assert_eq!(
        value(&settings, InputField::Debounce),
        Ok(InputSetting::Debounce(5))
    );
}

#[test]
fn values_outside_the_limits_are_not_shown() {
    let mut fake = Fake::ultra();
    fake.put(GET_PROFILE, &[4]);
    fake.put(0x86, &[51]);
    fake.put(GET_OPTIONS, &[0, 0, 0, 0, 2]);
    fake.put(GET_LIGHT, &[21, 9, 5, 0, 0, 0, 0]);
    let settings = fake.read();
    for field in [
        InputField::Profile,
        InputField::Debounce,
        InputField::ArrowSwap,
        InputField::Brightness(KEYS),
    ] {
        let read = value(&settings, field);
        assert!(
            matches!(read, Err(ReadError::InvalidValue { .. })),
            "{field:?}"
        );
    }
    assert_eq!(
        value(&settings, InputField::Light(KEYS)),
        Ok(light(LightEffect::Other, None, None))
    );
}

#[test]
fn a_receiver_without_its_keyboard_gives_no_settings() {
    let mut fake = Fake::x86(0x4011);
    fake.near = false;
    assert_eq!(fake.read(), Settings::default());
    assert_eq!(fake.sent, [packet(STATUS, 0)]);
    // The place of its mouse, and the receiver of a mouse.
    assert!(read(fake.model, 1).is_none());
    assert!(read(find(0x3151, 0x402D).unwrap(), 0).is_none());
}

#[test]
fn a_change_is_written_once_and_read_back() {
    let mut fake = Fake::ultra();
    let changed = fake.change(&InputSetting::Profile(3)).unwrap();
    assert_eq!(
        changed.values,
        [(InputField::Profile, Ok(InputSetting::Profile(3)))]
    );
    assert_eq!(fake.writes(), [&packet(SET_PROFILE, 3)]);
    assert_eq!(fake.sent.first(), Some(&packet(INFO, 0)));
    assert_eq!(fake.sent.last(), Some(&packet(GET_PROFILE, 0)));
}

#[test]
fn a_change_that_was_not_taken_is_not_repeated_and_shows_the_old_value() {
    let mut fake = Fake::ultra();
    fake.deaf = true;
    let changed = fake.change(&InputSetting::Profile(3)).unwrap();
    assert_eq!(
        changed.values,
        [(InputField::Profile, Ok(InputSetting::Profile(1)))]
    );
    assert_eq!(fake.writes().len(), 1);
}

#[test]
fn what_is_so_already_is_not_written() {
    let mut fake = Fake::ultra();
    for same in [
        InputSetting::Profile(1),
        InputSetting::Brightness(KEYS, 50),
        InputSetting::Sleep(SleepTimer::LightsBluetooth, 120),
    ] {
        let changed = fake.change(&same).unwrap();
        assert_eq!(changed.values, [(same.field(), Ok(same.clone()))]);
        assert_eq!(fake.writes().len(), 0);
    }
}

#[test]
fn a_change_leaves_everything_beside_it_as_it_was() {
    let mut fake = Fake::ultra();
    fake.change(&InputSetting::Brightness(KEYS, 100)).unwrap();
    let start = [SET_LIGHT, 4, 1, 4, 0x28, 10, 20, 30];
    assert_eq!(fake.writes()[0][..8], start);
    let lights = InputSetting::Sleep(SleepTimer::LightsReceiver, 600);
    fake.change(&lights).unwrap();
    let write = fake.writes()[0];
    assert_eq!(write[0], SET_SLEEP);
    assert_eq!(wire::timers(write, 8), Some([120, 600, 1680, 1680]));
}

#[test]
fn each_board_gets_its_own_colour_and_speed_bytes() {
    let wanted = light(LightEffect::Breathing, Some(RED), Some(4));
    for (mut fake, speed, kind) in [(Fake::ultra(), 0, 8), (Fake::x86(0x4015), 1, 7)] {
        let changed = fake.change(&wanted).unwrap();
        assert_eq!(changed.values[0].1, Ok(wanted.clone()));
        let write = fake.writes()[0];
        assert_eq!((write[1], write[2], write[4]), (2, speed, kind));
    }
    // All colours: no colour of its own.
    let all = light(LightEffect::Wave, None, Some(0));
    let mut fake = Fake::ultra();
    assert_eq!(fake.change(&all).unwrap().values[0].1, Ok(all));
    // The direction of the wave stays with the wave.
    assert_eq!(fake.writes()[0][4], 0x27);
}

/// What the app asks for when a person picks an effect: every part that can be chosen, and no other.
#[test]
fn every_effect_a_keyboard_offers_is_sent_and_confirmed() {
    let ids = boards::all().filter(|b| !b.may.lights.effects.is_empty());
    let mut seen = 0;
    for board in ids {
        let mut fake = Fake::new(0x3151, 0x5030, board.id);
        fake.put(GET_LIGHT, &[3, 2, 4, 7, 10, 20, 30]);
        fake.put(GET_OPTIONS, &[0, 0, 0, 0, 1]);
        fake.put(GET_SLEEP_OLD, &[120, 0, 120, 0, 0x58, 2, 0x58, 2]);
        let known = fake.read();
        let offer = known
            .offers
            .iter()
            .find(|o| o.field == InputField::Light(KEYS));
        let Limits::Light {
            effects,
            speeds,
            colours,
            ..
        } = offer.unwrap().limits.clone()
        else {
            panic!("the limits of a light are of another kind");
        };
        for effect in effects {
            use LightEffect::{Breathing, Reactive, Static};
            let still = effect == Static;
            let coloured = colours && matches!(effect, Static | Breathing | Reactive);
            let speed = (speeds > 0 && !still).then_some(2);
            let wanted = light(effect, coloured.then_some(RED), speed);
            let changed = fake.change(&wanted);
            let id = board.id;
            let changed = changed.unwrap_or_else(|| panic!("{id} {effect:?} is not sent"));
            assert_eq!(
                changed.values,
                [(InputField::Light(KEYS), Ok(wanted))],
                "{id}"
            );
            seen += 1;
        }
        if !colours {
            let red = light(LightEffect::Static, Some(RED), None);
            assert!(!offer.unwrap().takes(&red), "{}", board.id);
        }
    }
    assert!(seen > 30, "{seen}");
}

#[test]
fn white_is_sent_as_the_maker_does_and_shown_as_white() {
    let white = Colour {
        r: 255,
        g: 255,
        b: 255,
    };
    let wanted = light(LightEffect::Static, Some(white), None);
    let mut fake = Fake::ultra();
    assert_eq!(fake.change(&wanted).unwrap().values[0].1, Ok(wanted));
    assert_eq!(fake.writes()[0][5..8], [0xFA, 0xFF, 0xFA]);
}

#[test]
fn values_that_were_not_seen_to_work_are_refused() {
    let mut fake = Fake::ultra();
    for wrong in [
        InputSetting::Profile(4),
        InputSetting::Sleep(SleepTimer::LightsReceiver, 0),
        InputSetting::Sleep(SleepTimer::DeepReceiver, 121),
        InputSetting::Brightness(KEYS, 60),
        InputSetting::Debounce(11),
        light(LightEffect::Off, None, None),
        light(LightEffect::Other, None, None),
        light(LightEffect::Wave, None, Some(5)),
        InputSetting::Light(
            LightZone::Sides,
            Light {
                effect: LightEffect::Static,
                colour: None,
                second: None,
                speed: None,
            },
        ),
    ] {
        assert!(fake.change(&wrong).is_none(), "{wrong:?}");
    }
}

/// A board of the family that answers what every one of its set does.
fn any_board(id: u32) -> Fake {
    let mut fake = Fake::new(0x3151, 0x5030, id);
    fake.put(GET_LIGHT, &[3, 2, 4, 7, 10, 20, 30]);
    fake.put(GET_OPTIONS, &[0, 0, 0, 0, 0]);
    match board(id).unwrap().commands {
        Commands::New => fake.put(
            GET_SLEEP,
            &[0, 0, 0, 0, 0, 0, 0, 120, 0, 120, 0, 0x90, 6, 0x90, 6],
        ),
        Commands::Old => fake.put(GET_SLEEP, &[0, 3]),
    }
    fake.put(GET_SLEEP_OLD, &[120, 0, 120, 0, 0x58, 2, 0x58, 2]);
    fake
}

// Two separate sources say how each of these is changed on the command set, and the keyboard proves its set first.
#[test]
fn every_model_with_a_certain_command_set_is_changed() {
    let mut counts = BTreeMap::new();
    for board in boards::all() {
        let id = board.id;
        let mut fake = any_board(id);
        let settings = fake.read();
        let open = |field| {
            let offer = settings.offers.iter().find(|o| o.field == field);
            offer.is_some_and(|o| o.read_only.is_none())
        };
        let new = board.commands == Commands::New;
        assert_eq!(open(InputField::Debounce), board.may.debounce, "{id}");
        assert_eq!(open(InputField::ArrowSwap), new, "{id}");
        assert!(!open(InputField::PollingRate), "{id}");
        let deep = SleepTimer::DeepReceiver;
        assert_eq!(open(InputField::Sleep(deep)), new && board.wireless, "{id}");
        let light = ![1151, 2299].contains(&id);
        assert_eq!(open(InputField::Light(KEYS)), light, "{id}");
        assert_eq!(open(InputField::Brightness(KEYS)), light, "{id}");
        for wanted in [
            InputSetting::Debounce(7),
            InputSetting::ArrowSwap(true),
            InputSetting::Profile(1),
            InputSetting::Sleep(deep, 600),
            InputSetting::Brightness(KEYS, 25),
        ] {
            let field = wanted.field();
            if !open(field) {
                continue;
            }
            *counts.entry(format!("{field:?} {new}")).or_insert(0) += 1;
            let changed = fake.change(&wanted).unwrap();
            assert_eq!(changed.values, [(field, Ok(wanted))], "{id}");
            assert_eq!(fake.writes().len(), 1, "{id}");
            let sent = fake.writes()[0][0];
            let ours: &[u8] = if new {
                &[
                    SET_PROFILE,
                    wire::SET_DEBOUNCE,
                    SET_LIGHT,
                    wire::SET_OPTIONS,
                    SET_SLEEP,
                ]
            } else {
                &[wire::SET_PROFILE_OLD, SET_LIGHT, SET_SLEEP]
            };
            assert!(ours.contains(&sent), "{id} {sent:02X}");
        }
    }
    let count = |field: &str| counts.get(field).copied().unwrap_or(0);
    // 15 more since 2026-12-24, with a YC3123 chip: `boards.rs`.
    assert_eq!(count("Debounce true"), 161);
    assert_eq!(count("Debounce false"), 49);
    assert_eq!(count("ArrowSwap true"), 161);
    assert_eq!(count("Brightness(Keys) true"), 160);
    assert_eq!(count("Brightness(Keys) false"), 72);
}

#[test]
fn what_no_two_sources_agree_on_stays_as_it_is_and_says_why() {
    let why = |id: u32, field| {
        let settings = any_board(id).read();
        let offer = settings.offers.iter().find(|o| o.field == field);
        offer.unwrap().read_only.clone()
    };
    // The timers of the older set; a debounce the maker's list does not name; how many profiles there are.
    let timer = InputField::Sleep(SleepTimer::LightsReceiver);
    for (id, field) in [
        (X86, timer),
        (1042, InputField::Debounce),
        (3098, InputField::Profile),
        (1025, InputField::Profile),
    ] {
        assert!(why(id, field).unwrap().contains("not known well enough"));
    }
    let limits = |id: u32| {
        let settings = any_board(id).read();
        let offers = settings.offers.into_iter();
        offers.map(|o| (o.field, o.limits)).collect::<Vec<_>>()
    };
    let light = |id| {
        let (_, light) = limits(id).swap_remove(0);
        let Limits::Light {
            effects,
            speeds,
            colours,
            ..
        } = light
        else {
            panic!("the limits of a light are of another kind");
        };
        (effects.len(), speeds, colours)
    };
    // The sources differ on the speed of the older set and on the byte for a fixed colour. For 2755 the firmware and
    // the maker's app say the same byte, for 2268 not.
    assert_eq!(light(1200), (4, 0, false));
    assert_eq!(light(2247), (5, 4, false));
    assert_eq!(light(2268), (5, 4, false));
    assert_eq!(light(2755), (5, 4, true));
    // The two lists differ on the number of profiles of 2811: the smaller one counts.
    assert!(limits(2811).contains(&(InputField::Profile, Limits::Choices(vec![0, 1]))));
}

// derived-upstream: dniminenn/sharkfin 5402ec28, docs/PROTOCOL.md lines 429 to 439, and alkaiyali/keydous-nj81-linux
// 9853de72, keydous/protocol.py lines 144 to 152: 11, a zero, the milliseconds.
#[test]
fn the_debounce_of_the_older_set_has_its_own_place() {
    let mut fake = any_board(X86);
    let wanted = InputSetting::Debounce(5);
    assert_eq!(fake.change(&wanted).unwrap().values[0].1, Ok(wanted));
    assert_eq!(fake.writes().len(), 1);
    assert_eq!(fake.writes()[0][..8], [0x11, 0, 5, 0, 0, 0, 0, 0xE9]);
    assert!(fake.writes()[0][8..].iter().all(|b| *b == 0));
    assert_eq!(fake.sent.last(), Some(&packet(GET_SLEEP, 0)));
    assert!(fake.change(&InputSetting::Debounce(0)).is_none());
    assert!(fake.change(&InputSetting::Debounce(11)).is_none());
}

#[test]
fn the_commands_of_other_parts_are_not_sent() {
    // Keys, macros, magnetic switches and their readers; the older set's changes; the report rate.
    for command in [
        0x01, 0x02, 0x03, 0x08, 0x0A, 0x0B, 0x0C, 0x10, 0x12, 0x13, 0x15, 0x16, 0x65, 0x7F, 0x8A,
        0x8B, 0x90, 0xAC, 0xE5,
    ] {
        assert_eq!(command_of(&packet(command, 0)), None, "{command:02X}");
    }
    assert!(NEVER_SENT.iter().all(|n| n.command != u16::from(GET_RATE)));
}

#[test]
fn every_cable_is_of_a_keyboard_and_has_no_battery() {
    let cables = models().filter(|m| m.family == crate::input::Family::RongYuan);
    for model in cables {
        let none = crate::input::no_battery(model).is_some();
        assert_eq!(none, model.plug == Plug::Cable, "{}", model.product);
    }
}

proptest! {
    #[test]
    fn no_answer_breaks_a_reader(
        id in proptest::sample::select(boards::all().map(|b| b.id).collect::<Vec<_>>()),
        command in any::<u8>(),
        report in proptest::collection::vec(any::<u8>(), 0..70),
    ) {
        let board = board(id).unwrap();
        for (field, read) in parse::read(board, command, &report) {
            if let Ok(setting) = read {
                prop_assert_eq!(setting.field(), field);
                if let InputSetting::Profile(p) = setting {
                    prop_assert!(p < 6);
                }
                if let InputSetting::Brightness(_, b) = setting {
                    prop_assert!(b <= 100);
                }
                if let InputSetting::Debounce(ms) = setting {
                    prop_assert!(ms <= 50);
                }
                if let InputSetting::Sleep(_, s) = setting {
                    prop_assert!(s <= 64_800);
                }
            }
        }
    }

    #[test]
    fn any_keyboard_ends_the_talk_and_is_sent_only_known_reports(
        id in any::<u32>(),
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 64), 1..8),
        product in proptest::sample::select(vec![0x5030_u16, 0x4015, 0x4011]),
    ) {
        let mut fake = Fake::new(0x3151, product, id);
        for (answer, command) in answers.into_iter().zip([0x84, 0x87, 0x89, 0x91, 0x92, 0x85]) {
            fake.answers.insert(command, answer);
        }
        fake.read();
        prop_assert!(fake.writes().is_empty());
    }

    #[test]
    fn the_guard_takes_a_change_only_within_its_limits(bytes in proptest::collection::vec(any::<u8>(), 9)) {
        for command in [SET_PROFILE, SET_LIGHT, SET_SLEEP] {
            let mut report = full(&bytes);
            report[0] = command;
            let end = if command == SET_LIGHT { 8 } else { 7 };
            let sum = report[..end].iter().fold(0_u8, |s, b| s.wrapping_add(*b));
            report[end] = !sum;
            if command_of(&report).is_some() {
                match command {
                    SET_PROFILE => prop_assert!(report[1] < 4),
                    SET_LIGHT => prop_assert!((1..=19).contains(&report[1]) && report[3] <= 4),
                    _ => prop_assert!(report[1..7].iter().all(|b| *b == 0)),
                }
            }
        }
    }

    #[test]
    fn a_light_that_is_set_reads_the_same(
        effect in 0_usize..5, r in any::<u8>(), g in any::<u8>(), b in any::<u8>(),
        speed in 0_u8..=4, rainbow in any::<bool>(),
    ) {
        for id in [ULTRA, X86] {
            let board = board(id).unwrap();
            let effects = board.may.lights.effects;
            let effect = *effects.iter().cycle().nth(effect).unwrap();
            let still = effect == LightEffect::Static;
            let colour = (!rainbow).then_some(Colour { r, g, b });
            let wanted = Light { effect, colour, second: None, speed: (!still).then_some(speed) };
            let now = wire::RawLight { effect: 5, speed: 2, brightness: 3, kind: 7, rgb: [1, 2, 3] };
            let raw = parse::with_light(board, now, wanted).unwrap();
            let report = wire::set_light(raw).unwrap();
            let is_maker_white = [r, g, b] == wire::WHITE;
            let read = parse::read(board, GET_LIGHT, &report);
            if !is_maker_white {
                prop_assert_eq!(&read[0].1, &Ok(InputSetting::Light(KEYS, wanted)));
            }
            prop_assert_eq!(&read[1].1, &Ok(InputSetting::Brightness(KEYS, 75)));
        }
    }
}

// Akko MU01, of the older set: its profile has another command, and its light takes a fixed colour or all of them.
#[test]
fn an_older_keyboard_is_changed_with_its_own_commands() {
    let mut fake = Fake::x86(0x4015);
    fake.id = 1798;
    let third = InputSetting::Profile(3);
    assert_eq!(fake.change(&third).unwrap().values[0].1, Ok(third));
    assert_eq!(fake.writes(), [&packet(wire::SET_PROFILE_OLD, 3)]);
    for colour in [Some(RED), None] {
        let still = light(LightEffect::Static, colour, None);
        assert_eq!(fake.change(&still).unwrap().values[0].1, Ok(still));
    }
    // Its speed is not chosen: the sources count it in two ways.
    let fast = light(LightEffect::Wave, None, Some(4));
    assert!(fake.change(&fast).is_none());
    // The byte of a lit key's colour is something else to one source.
    let pressed = light(LightEffect::Reactive, None, None);
    assert!(fake.change(&pressed).is_none());
}

/// An M1 V5 TMR on 38EE:0040. The two bytes before the timers are not known to anyone.
fn m1_v5(id: u32) -> Fake {
    let mut fake = Fake::ultra();
    fake.model = find(0x38EE, 0x0040).unwrap();
    fake.id = id;
    fake.put(GET_OPTIONS, &[1, 0, 1, 4, 0]);
    fake.put(
        GET_SLEEP,
        &[9, 7, 0, 0, 0, 0, 0, 120, 0, 120, 0, 0x90, 6, 0x90, 6],
    );
    fake
}

#[test]
fn the_m1_v5_tmr_is_changed_and_keeps_what_was_not_asked() {
    for id in [4211, 4212] {
        for wanted in [
            InputSetting::Profile(3),
            InputSetting::Brightness(KEYS, 100),
            InputSetting::Debounce(1),
            InputSetting::ArrowSwap(true),
            InputSetting::Sleep(SleepTimer::DeepReceiver, 600),
            light(LightEffect::Reactive, None, Some(0)),
        ] {
            let mut fake = m1_v5(id);
            let changed = fake.change(&wanted).unwrap();
            assert_eq!(changed.values, [(wanted.field(), Ok(wanted.clone()))]);
            assert_eq!(fake.writes().len(), 1, "{wanted:?}");
        }
        let mut fake = m1_v5(id);
        fake.change(&InputSetting::ArrowSwap(true)).unwrap();
        assert_eq!(fake.writes()[0][..7], [wire::SET_OPTIONS, 1, 0, 1, 4, 1, 0]);
        fake.change(&InputSetting::Sleep(SleepTimer::DeepReceiver, 600))
            .unwrap();
        assert_eq!(fake.writes()[0][..7], [SET_SLEEP, 9, 7, 0, 0, 0, 0]);
        // Its colour stays as it is, and none can be chosen.
        fake.change(&light(LightEffect::Static, None, None))
            .unwrap();
        assert_eq!(fake.writes()[0][4..8], [8, 10, 20, 30]);
        let red = light(LightEffect::Static, Some(RED), None);
        // It is refused at once, so that nobody waits for a keyboard that was never asked.
        assert!(fake.change(&red).is_none());
        assert_eq!(fake.writes().len(), 0);
    }
}

#[test]
fn options_nobody_knows_are_not_written_over() {
    let mut fake = m1_v5(4211);
    fake.put(GET_OPTIONS, &[1, 0, 1, 4, 0, 1]);
    let swap = InputSetting::ArrowSwap(true);
    let kept = Ok(InputSetting::ArrowSwap(false));
    assert_eq!(fake.change(&swap).unwrap().values[0].1, kept);
    assert_eq!(fake.writes().len(), 0);
}

#[test]
fn both_sets_are_there() {
    for commands in [Commands::New, Commands::Old] {
        assert!(boards::all().any(|b| b.commands == commands));
    }
}

#[test]
fn a_look_at_the_profile_asks_little_and_changes_nothing() {
    use crate::input::settings::{InUse, glance};

    let mut keyboard = Fake::ultra();
    let offers = keyboard.read().offers;
    let Ok(InputSetting::Profile(profile)) = value(&keyboard.read(), InputField::Profile) else {
        panic!("no profile");
    };
    keyboard.sent.clear();
    let mut look = glance(keyboard.model, 0, &InUse::default(), &offers).unwrap();
    while let Some(next) = look.next() {
        if let Some(frame) = next.frame {
            keyboard.receive(frame.bytes());
        }
        if next.read {
            look.answer(&keyboard.give());
        }
    }
    assert_eq!(look.in_use().unwrap().profile, Some(profile));
    // Its model, the proof of its commands, and the profile.
    assert_eq!(keyboard.sent.len(), 3);
    assert_eq!(keyboard.writes(), Vec::<&Vec<u8>>::new());
    // Nothing is known of a keyboard whose settings were not read, or that does not answer.
    assert!(glance(keyboard.model, 0, &InUse::default(), &[]).is_none());
    let mut silent = glance(keyboard.model, 0, &InUse::default(), &offers).unwrap();
    while let Some(next) = silent.next() {
        if next.read {
            silent.answer(&[]);
        }
    }
    assert_eq!(silent.in_use(), None);
}

#[test]
fn what_nobody_was_seen_to_change_on_a_model_says_so() {
    use InputField::{ArrowSwap, Brightness, Debounce, Profile};
    let told = |id| any_board(id).read().not_tried;
    // OpenFun60 changed all but the options of a 2307.
    assert_eq!(told(ULTRA), [ArrowSwap]);
    assert!(!told(2949).contains(&ArrowSwap));
    let m1 = told(4211);
    assert_eq!(m1, []);
    let new = told(4208);
    for field in [
        InputField::Light(KEYS),
        Brightness(KEYS),
        Profile,
        Debounce,
        ArrowSwap,
    ] {
        assert!(new.contains(&field), "{field:?}");
    }
    // What cannot be changed is nothing to try.
    assert!(!new.contains(&InputField::PollingRate));
    // Of the light of an X86 only one effect was not seen.
    assert!(told(X86).contains(&InputField::Light(KEYS)));
    assert!(!told(X86).contains(&Brightness(KEYS)));
}
