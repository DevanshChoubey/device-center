use std::collections::BTreeMap;

use dc_core::ReadError;
use dc_core::input::{
    Colour, Dpi, DpiStages, InputField, InputSetting, Light, LightEffect, LightZone, Limits, Offer,
    WheelMode,
};
use proptest::prelude::*;

use super::offers::Polling;
use super::settings::{self as wire, Command, command_of as setting_command_of};
use super::*;
use crate::input::find;
use crate::input::settings::{Dialog, InUse, Settings, change, glance, read as read_settings};

pub(super) const V3_PRO: u16 = 0x00AB;

pub(super) fn model(product: u16) -> &'static Model {
    find(VENDOR, product).unwrap()
}

/// The commands that set `setting` on a mouse with the classic polling rates.
fn set_on(setting: &InputSetting, first: u8) -> Option<Vec<Command>> {
    wire::set(Polling::Classic, setting, 1, first)
}

/// The same, for a setting that takes one command.
fn one(setting: &InputSetting) -> Command {
    let mut all = set_on(setting, 1).unwrap();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

fn heard(field: InputField, answer: &[u8]) -> Result<InputSetting, ReadError> {
    wire::value(Polling::Classic, field, answer)
}

fn answer_to(command: &Command, status: u8, arguments: &[u8]) -> Vec<u8> {
    let mut said = command.clone();
    said.arguments = arguments.to_vec();
    let mut bytes = report(0x1F, &said);
    bytes[STATUS] = status;
    bytes
}

/// How the made-up mouse behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mood {
    Well,
    /// Its receiver answers for it.
    Asleep,
    /// It accepts a change and does not keep it.
    Forgetful,
    /// It keeps a change, and the first time it is asked it still says the old value.
    Slow,
    /// It refuses a change.
    Stubborn,
    /// Someone presses its profile button right after a change: it uses profile 1 then.
    Pressed,
    /// Nothing comes.
    Silent,
    /// What it is told to do now it also stores in the profile it uses.
    Stores,
}

/// A made-up mouse. What it says is synthetic; the layouts are those of the audit.
pub(super) struct Mouse {
    mood: Mood,
    /// The profile it uses.
    pub(super) used: u8,
    /// The profiles it has.
    pub(super) has: Vec<u8>,
    /// The arguments of the answer to each question, by command, profile and light.
    pub(super) says: BTreeMap<(u16, u8, u8), Vec<u8>>,
    old: Option<((u16, u8, u8), Vec<u8>)>,
    /// The commands it got.
    pub(super) got: Vec<u16>,
}

fn key(id: u16, a: &[u8]) -> (u16, u8, u8) {
    let profile = match id {
        wire::POLLING
        | wire::HIGH_POLLING
        | wire::SLEEP
        | wire::SLEEPS
        | wire::PROFILE
        | plain::LAMP
        | plain::LAMPS
        | plain::SCREEN
        | wire::FIRMWARE => 0,
        _ => a[0],
    };
    let led = match id {
        wire::BRIGHTNESS | wire::LIGHT => a[1],
        _ => 0,
    };
    (id, profile, led)
}

/// Five stages, numbered from `first`.
fn table(profile: u8, active: u8, first: u8, values: &[u16]) -> Vec<u8> {
    let mut a = vec![profile, active, u8::try_from(values.len()).unwrap()];
    for (number, dpi) in (first..).zip(values) {
        let [high, low] = dpi.to_be_bytes();
        a.extend([number, high, low, high, low, 0, 0]);
    }
    a
}

impl Mouse {
    pub(super) fn new(mood: Mood, used: u8) -> Self {
        let mut says = BTreeMap::new();
        says.insert((wire::FIRMWARE, 0, 0), vec![2, 0x53]);
        says.insert((wire::POLLING, 0, 0), vec![1]);
        says.insert((wire::HIGH_POLLING, 0, 0), vec![0, 8]);
        says.insert((wire::SLEEP, 0, 0), vec![0x01, 0x2C]);
        says.insert((wire::SLEEPS, 0, 0), vec![0, 1]);
        says.insert((wire::RAPID_ALL, 0, 0), vec![0, 0]);
        says.insert((plain::LAMP, 0, 0), vec![1]);
        says.insert((plain::LAMPS, 0, 0), vec![1, 2, 0]);
        says.insert((plain::SCREEN, 0, 0), vec![100]);
        says.insert((plain::DIM, 0, 0), vec![0, 1, 1, 0x2C, 20]);
        says.insert((plain::PRESSES, 0, 0), vec![0, 0, 0, 0]);
        for profile in 0..=5 {
            let mut put = |id, led, a: Vec<u8>| says.insert((id, profile, led), a);
            put(wire::DPI, 0, vec![profile, 0x06, 0x40, 0x06, 0x40]);
            let values = [400, 800, 1600, 3200, 6400];
            put(wire::STAGES, 0, table(profile, 3, 1, &values));
            put(wire::PROFILE_POLLING, 0, vec![profile, 1]);
            put(wire::WHEEL, 0, vec![profile, 0]);
            put(wire::ACCELERATION, 0, vec![profile, 0]);
            put(wire::SMART_REEL, 0, vec![profile, 1]);
            put(wire::WHEEL_STAGE, 0, vec![profile, 2]);
            put(plain::WHEEL_OF_THREE, 0, vec![profile, 0]);
            put(plain::DIAL, 0, vec![profile, 0, 0, 0]);
            put(plain::ROTATION, 0, vec![profile, 0, 0xF6]);
            put(plain::DYNAMIC, 0, vec![profile, 0]);
            put(plain::CURVE, 0, vec![profile, 0]);
            for led in [1, 4, 5, 0x0A] {
                put(wire::BRIGHTNESS, led, vec![profile, led, 84]);
                put(wire::LIGHT, led, vec![0, led, 3]);
            }
        }
        Self {
            mood,
            used,
            has: vec![1, 2, 3, 4, 5],
            says,
            old: None,
            got: Vec::new(),
        }
    }

    fn switch_to(&mut self, profile: u8) {
        self.used = profile;
        let of_it: Vec<_> = self.says.iter().filter(|s| s.0.1 == profile).collect();
        let live: Vec<_> = of_it
            .into_iter()
            .map(|((id, _, led), said)| {
                let mut said = said.clone();
                said[0] = 0;
                ((*id, 0, *led), said)
            })
            .collect();
        self.says.extend(live);
    }

    fn keep(&mut self, id: u16, a: &[u8]) {
        let question = id | 0x80;
        let mut says = a.to_vec();
        // derived-doc: gh123man/OpenSnek 9fc182b, docs/research/BASILISK_V4_HYPERSPEED_USB.md L29-L30 and L70-L73: a
        // change of light 00 is what the answers for light 0A say afterwards.
        if [wire::BRIGHTNESS, wire::LIGHT].contains(&question) && says[1] == 0 {
            says[1] = 0x0A;
        }
        let a = &says.clone();
        if question == wire::LIGHT {
            says[0] = 0;
        }
        let at = key(question, a);
        if self.mood == Mood::Stores && at.1 == 0 {
            let mut stored = says.clone();
            stored[0] = self.used;
            self.says.insert((at.0, self.used, at.2), stored);
        }
        let old = self.says.insert(at, says.clone()).unwrap();
        self.old = (self.mood == Mood::Slow).then_some((at, old));
        // What the used profile gets is also what the mouse does.
        if at.1 == self.used {
            if question != wire::LIGHT {
                says[0] = 0;
            }
            let live = (at.0, 0, at.2);
            let old = self.says.insert(live, says).unwrap();
            self.old = (self.mood == Mood::Slow).then_some((live, old));
        }
    }

    /// Its answer, with the transaction id of the question.
    pub(super) fn reply(&mut self, frame: &[u8]) -> Vec<u8> {
        let mut said = self.say(frame);
        if let Some(id) = said.get_mut(TRANSACTION) {
            *id = frame[TRANSACTION];
        }
        said
    }

    fn say(&mut self, frame: &[u8]) -> Vec<u8> {
        let id = u16::from_be_bytes([frame[CLASS], frame[ID]]);
        let a = frame[ARGUMENTS].to_vec();
        self.got.push(id);
        let command = Command::new(id, frame[LENGTH], a.clone());
        let ask = id & 0x80 != 0;
        match (self.mood, ask) {
            (Mood::Silent, _) => return Vec::new(),
            (Mood::Asleep, _) => return answer_to(&command, 4, &a),
            (Mood::Stubborn, false) => return answer_to(&command, 3, &a),
            (Mood::Forgetful, false) => return answer_to(&command, 2, &a),
            _ => {}
        }
        if id == wire::SET_PROFILE {
            if !self.has.contains(&a[0]) {
                return answer_to(&command, 3, &a);
            }
            self.switch_to(a[0]);
            return answer_to(&command, 2, &a);
        }
        if !ask {
            self.keep(id, &a);
            if self.mood == Mood::Pressed {
                self.switch_to(1);
            }
            return answer_to(&command, 2, &a);
        }
        if id == wire::PROFILE {
            return answer_to(&command, 2, &[self.used]);
        }
        if id == wire::PROFILES {
            let mut all = vec![5];
            all.extend(&self.has);
            return answer_to(&command, 2, &all);
        }
        let at = key(id, &a);
        if let Some((_, old)) = self.old.take_if(|o| o.0 == at) {
            return answer_to(&command, 2, &old);
        }
        answer_to(&command, 2, &self.says[&at])
    }
}

/// Lets a dialog and the mouse talk until it is over.
pub(super) fn talk(mut dialog: Box<dyn Dialog>, mouse: &mut Mouse) -> Settings {
    let mut last = Vec::new();
    for _ in 0..500 {
        let Some(next) = dialog.next() else {
            return dialog.settings();
        };
        if let Some(frame) = next.frame {
            last = mouse.reply(frame.bytes());
        }
        dialog.answer(&last);
    }
    panic!("the dialog does not end");
}

pub(super) fn read_from(product: u16, mouse: &mut Mouse) -> Settings {
    talk(read_settings(model(product), 0).unwrap(), mouse)
}

pub(super) fn known(product: u16) -> Settings {
    read_from(product, &mut Mouse::new(Mood::Well, 1))
}

/// Changes a setting; the value the mouse then says, and its offer.
pub(super) fn set(
    product: u16,
    setting: &InputSetting,
    mouse: &mut Mouse,
) -> (Result<InputSetting, ReadError>, Offer) {
    let dialog = change(model(product), 0, &known(product), setting).unwrap();
    let mut said = talk(dialog, mouse);
    assert_eq!((said.offers.len(), said.values.len()), (1, 1));
    let (field, value) = said.values.remove(0);
    assert_eq!(field, setting.field());
    (value, said.offers.remove(0))
}

pub(super) fn light(effect: LightEffect, colour: Option<Colour>) -> Light {
    Light {
        effect,
        colour,
        second: None,
        speed: None,
    }
}

const RED: Colour = Colour { r: 255, g: 0, b: 0 };

fn stages(values: &[u16], active: u8) -> InputSetting {
    let stages = values.iter().map(|v| Dpi { x: *v, y: *v }).collect();
    InputSetting::DpiStages(DpiStages { stages, active })
}

/// One change of every kind of setting of the Basilisk V3 Pro.
fn changes() -> Vec<InputSetting> {
    let mut all = vec![
        InputSetting::Dpi(Dpi { x: 1200, y: 800 }),
        stages(&[400, 900, 1600, 3200, 6400], 1),
        stages(&[3000, 6000], 0),
        InputSetting::PollingRate(500),
        InputSetting::SleepAfter(360),
        InputSetting::Wheel(WheelMode::Free),
        InputSetting::WheelAcceleration(true),
        InputSetting::SmartReel(false),
    ];
    for zone in [LightZone::Wheel, LightZone::Logo, LightZone::Strip] {
        all.push(InputSetting::Brightness(zone, 50));
        all.push(InputSetting::Light(zone, light(LightEffect::Off, None)));
        for effect in [LightEffect::Static, LightEffect::Breathing] {
            all.push(InputSetting::Light(zone, light(effect, Some(RED))));
        }
    }
    all
}

#[test]
fn everything_a_basilisk_v3_pro_has_is_read() {
    for product in [0x00AA, V3_PRO] {
        let mut mouse = Mouse::new(Mood::Well, 1);
        let said = read_from(product, &mut mouse);
        assert_eq!(said.offers.len(), 14);
        assert!(said.offers.iter().all(|o| o.read_only.is_none()));
        let value = |f| said.values.iter().find(|v| v.0 == f).unwrap().1.clone();
        let dpi = Dpi { x: 1600, y: 1600 };
        assert_eq!(value(InputField::Dpi), Ok(InputSetting::Dpi(dpi)));
        let table = stages(&[400, 800, 1600, 3200, 6400], 2);
        assert_eq!(value(InputField::DpiStages), Ok(table));
        let sleep = InputSetting::SleepAfter(300);
        assert_eq!(value(InputField::SleepAfter), Ok(sleep));
        let zone = LightZone::Strip;
        let bright = InputSetting::Brightness(zone, 33);
        assert_eq!(value(InputField::Brightness(zone)), Ok(bright));
        assert_eq!(mouse.got.len(), 15, "each question once");
    }
}

#[test]
fn every_change_is_written_once_and_asked_for_again() {
    for setting in changes() {
        let mut mouse = Mouse::new(Mood::Well, 1);
        let (value, offer) = set(V3_PRO, &setting, &mut mouse);
        assert_eq!(value, Ok(setting.clone()));
        assert_eq!(offer.read_only, None);
        let writes = mouse.got.iter().filter(|id| *id & 0x80 == 0).count();
        assert_eq!(writes, 1, "{setting:?}");
        assert_eq!(mouse.got.last().unwrap() & 0x80, 0x80);
    }
}

#[test]
fn a_change_that_is_accepted_and_not_kept_shows_the_old_value() {
    for mood in [Mood::Forgetful, Mood::Stubborn] {
        for setting in changes() {
            let mut mouse = Mouse::new(mood, 1);
            let (value, _) = set(V3_PRO, &setting, &mut mouse);
            assert_ne!(value.unwrap(), setting);
            let writes = mouse.got.iter().filter(|id| *id & 0x80 == 0).count();
            assert_eq!(writes, 1, "a change is not sent again");
        }
    }
}

#[test]
fn a_mouse_that_needs_a_moment_is_asked_once_more() {
    for setting in changes() {
        let mut mouse = Mouse::new(Mood::Slow, 1);
        assert_eq!(set(V3_PRO, &setting, &mut mouse).0, Ok(setting));
    }
}

#[test]
fn nothing_is_written_to_a_profile_the_mouse_does_not_use() {
    for setting in changes() {
        let mut mouse = Mouse::new(Mood::Well, 3);
        let (value, offer) = set(V3_PRO, &setting, &mut mouse);
        let wrote = mouse.got.iter().any(|id| id & 0x80 == 0);
        if has::of(V3_PRO).unwrap().per_profile(setting.field()) {
            assert!(!wrote, "{setting:?}");
            assert_ne!(value.unwrap(), setting);
            assert!(offer.read_only.unwrap().contains("profile 3"));
        } else {
            assert_eq!(value, Ok(setting));
        }
    }
}

#[test]
fn with_another_profile_in_use_its_values_are_read() {
    let mut mouse = Mouse::new(Mood::Well, 2);
    mouse.says.insert((wire::WHEEL, 2, 0), vec![2, 1]);
    let said = read_from(V3_PRO, &mut mouse);
    let free = Ok(InputSetting::Wheel(WheelMode::Free));
    assert!(said.values.contains(&(InputField::Wheel, free)));
    assert!(said.offers.iter().all(|o| o.read_only.is_none()));
    // The Phantom Green Edition was not seen to keep a change of another profile, so there they are only shown.
    for offer in read_from(0x00D6, &mut mouse).offers {
        let per_profile = has::of(0x00D6).unwrap().per_profile(offer.field);
        let phantom_reads = offer.field == InputField::DpiStages;
        let locked = per_profile || phantom_reads;
        assert_eq!(offer.read_only.is_some(), locked, "{:?}", offer.field);
    }
}

#[test]
fn a_mouse_that_does_not_say_its_profile_is_not_written_to() {
    for says in [0, 6, 0xFF] {
        let mut mouse = Mouse::new(Mood::Well, says);
        let said = read_from(V3_PRO, &mut mouse);
        let wheel = |s: &Settings| s.values.iter().find(|v| v.0 == InputField::Wheel).cloned();
        assert!(wheel(&said).unwrap().1.is_err());
        let (_, offer) = set(V3_PRO, &InputSetting::SmartReel(false), &mut mouse);
        assert!(offer.read_only.is_some());
        assert!(mouse.got.iter().all(|id| id & 0x80 != 0));
    }
}

#[test]
fn a_sleeping_mouse_has_no_values_and_is_left_alone() {
    let mut mouse = Mouse::new(Mood::Asleep, 1);
    let said = read_from(V3_PRO, &mut mouse);
    assert_eq!(said.values.len(), 14);
    let none = |v: &(InputField, _)| v.1 == Err(ReadError::NoReply);
    assert!(said.values.iter().all(none));
    assert_eq!(mouse.got, [wire::PROFILE; 2]);
    for setting in changes() {
        let mut mouse = Mouse::new(Mood::Asleep, 1);
        let (value, _) = set(V3_PRO, &setting, &mut mouse);
        assert_eq!(value, Err(ReadError::NoReply));
        let writes = mouse.got.iter().filter(|id| *id & 0x80 == 0).count();
        assert!(writes <= 1, "{setting:?}");
    }
}

#[test]
fn a_mouse_that_falls_asleep_keeps_only_what_it_said() {
    let mut mouse = Mouse::new(Mood::Well, 1);
    let mut dialog = read_settings(model(V3_PRO), 0).unwrap();
    let mut last = Vec::new();
    while let Some(next) = dialog.next() {
        if let Some(frame) = next.frame {
            if mouse.got.len() == 3 {
                mouse.mood = Mood::Asleep;
            }
            last = mouse.reply(frame.bytes());
        }
        dialog.answer(&last);
    }
    let values = dialog.settings().values;
    assert_eq!(values.iter().filter(|v| v.1.is_ok()).count(), 2);
    assert_eq!(values.len(), 14);
    assert_eq!(mouse.got.len(), 5);
}

#[test]
fn a_mouse_that_says_nothing_is_not_asked_everything() {
    let mut mouse = Mouse::new(Mood::Silent, 1);
    let said = read_from(V3_PRO, &mut mouse);
    assert!(said.values.iter().all(|v| v.1 == Err(ReadError::NoReply)));
    assert!(mouse.got.len() <= 4);
    let setting = InputSetting::PollingRate(125);
    let (value, _) = set(V3_PRO, &setting, &mut Mouse::new(Mood::Silent, 1));
    assert_eq!(value, Err(ReadError::NoReply));
}

#[test]
fn a_setting_the_mouse_does_not_know_is_not_offered() {
    let mut mouse = Mouse::new(Mood::Well, 1);
    let mut dialog = read_settings(model(V3_PRO), 0).unwrap();
    while let Some(next) = dialog.next() {
        let frame = next.frame.unwrap();
        let mut said = mouse.reply(frame.bytes());
        if frame.bytes()[ID] == 0x94 {
            said[STATUS] = 5;
        }
        dialog.answer(&said);
    }
    let said = dialog.settings();
    assert_eq!((said.offers.len(), said.values.len()), (13, 13));
    assert!(said.offers.iter().all(|o| o.field != InputField::Wheel));
}

#[test]
fn late_torn_and_foreign_answers_are_not_taken() {
    let mut mouse = Mouse::new(Mood::Well, 1);
    let setting = InputSetting::Brightness(LightZone::Logo, 50);
    let mut dialog = change(model(V3_PRO), 0, &known(V3_PRO), &setting).unwrap();
    while let Some(next) = dialog.next() {
        let Some(frame) = next.frame else {
            panic!("every answer below is followed by the right one");
        };
        let right = mouse.reply(frame.bytes());
        let mut torn = right.clone();
        torn[CHECKSUM] ^= 1;
        let mut foreign = right.clone();
        foreign[TRANSACTION] = 0x3F;
        // The answer of another command, and that of another light.
        let sleep = answer_to(&Command::new(wire::SLEEP, 2, vec![]), 2, &[1, 44]);
        let wheel = Command::new(wire::BRIGHTNESS, 3, vec![]);
        let wheel = answer_to(&wheel, 2, &[0, 1, 255]);
        let mut busy = right.clone();
        busy[STATUS] = 1;
        for wrong in [&right[..40], &torn, &foreign, &sleep, &wheel] {
            dialog.answer(wrong);
            assert_eq!(dialog.next().unwrap().frame, None, "it is only read again");
        }
        dialog.answer(&right);
    }
    assert_eq!(dialog.settings().values[0].1, Ok(setting));
}

// derived-doc: bhattyash32/razer-basilisk-v3-pro 67d6a782, probe/PHASE2.md L9-L19, and for the scroll wheel
// justinthevoid/uncoil 18c6b69f, docs/PROTOCOL.md L125, read 2026-12-23: what was sent to a Basilisk V3 Pro.
#[test]
fn the_reports_are_the_ones_a_real_mouse_took() {
    let red = InputSetting::Light(LightZone::Wheel, light(LightEffect::Static, Some(RED)));
    let spectrum = InputSetting::Light(LightZone::Wheel, light(LightEffect::Spectrum, None));
    let cases: [(InputSetting, u16, u8, &[u8]); 8] = [
        (
            InputSetting::Dpi(Dpi { x: 3200, y: 3200 }),
            0x0405,
            7,
            &[1, 0x0C, 0x80, 0x0C, 0x80],
        ),
        (InputSetting::PollingRate(500), 0x0005, 1, &[2]),
        (InputSetting::SleepAfter(360), 0x0703, 2, &[0x01, 0x68]),
        (
            InputSetting::Brightness(LightZone::Wheel, 100),
            0x0F04,
            3,
            &[1, 1, 255],
        ),
        (red, 0x0F02, 9, &[1, 1, 1, 0, 0, 1, 255, 0, 0]),
        (spectrum, 0x0F02, 6, &[1, 1, 3]),
        (InputSetting::SmartReel(false), 0x0217, 2, &[1, 0]),
        (InputSetting::Wheel(WheelMode::Free), 0x0214, 2, &[1, 1]),
    ];
    for (setting, id, length, arguments) in cases {
        let expected = Command::new(id, length, arguments.to_vec());
        assert_eq!(one(&setting), expected);
    }
}

// derived-doc: gh123man/OpenSnek 9fc182bc, captures/usb/2026-12-07-naga-v2-hyperspeed/settings.txt, read 2026-12-23:
// a table written to a real mouse, and its answer to the question for it.
#[test]
fn stages_are_written_with_the_numbers_the_mouse_gave_them() {
    let real = table(1, 2, 1, &[400, 800, 1600, 3200, 6400]);
    let setting = stages(&[400, 800, 1600, 3200, 6400], 1);
    assert_eq!(one(&setting).arguments, real);
    assert_eq!(heard(InputField::DpiStages, &real), Ok(setting));

    // Synthetic: a mouse that counts from 0.
    let mut mouse = Mouse::new(Mood::Well, 1);
    for profile in [0, 1] {
        let from_0 = table(profile, 1, 0, &[400, 800, 1600]);
        mouse.says.insert((wire::STAGES, profile, 0), from_0);
    }
    let setting = stages(&[500, 800, 1600], 2);
    assert_eq!(set(V3_PRO, &setting, &mut mouse).0, Ok(setting));
    let kept = &mouse.says[&(wire::STAGES, 1, 0)];
    assert_eq!((kept[1], kept[3], kept[10]), (2, 0, 1));
}

#[test]
fn a_stage_table_that_is_not_understood_is_not_overwritten() {
    let mut mouse = Mouse::new(Mood::Well, 1);
    for profile in [0, 1] {
        let odd = table(profile, 9, 1, &[400, 800]);
        mouse.says.insert((wire::STAGES, profile, 0), odd);
    }
    let (value, _) = set(V3_PRO, &stages(&[400, 800], 0), &mut mouse);
    assert!(matches!(value, Err(ReadError::InvalidValue { .. })));
    assert!(mouse.got.iter().all(|id| id & 0x80 != 0));
}

// derived-doc: gh123man/OpenSnek 9fc182bc, captures/usb/2026-11-08-basilisk-v4-hyperspeed/changed-write-restore.txt,
// read 2026-12-23: a whole answer, and an effect with bytes left over from an earlier one. The static effect is from
// bhattyash32/razer-basilisk-v3-pro 67d6a782, probe/PHASE2.md L45.
#[test]
fn real_answers_are_understood() {
    let mut whole = vec![0x02, 0x1F, 0, 0, 0, 0x02, 0x07, 0x83, 0x01, 0x2C];
    whole.resize(88, 0);
    whole.extend([0xAB, 0]);
    let ask = wire::ask(Polling::Classic, InputField::SleepAfter, 0).unwrap();
    let Answer::Said(said) = read(&whole, 0x1F, &ask) else {
        panic!("not taken");
    };
    let sleep = heard(InputField::SleepAfter, &said);
    assert_eq!(sleep, Ok(InputSetting::SleepAfter(300)));

    let spectrum = [0, 0x0A, 3, 1, 0x28, 1, 0, 255, 0, 0, 255, 0];
    let shown = light(LightEffect::Spectrum, None);
    assert_eq!(lighting::light(lighting::Glow::PLAIN, &spectrum), Ok(shown));
    let red = [0, 1, 1, 0, 0, 1, 255, 0, 0];
    let shown = light(LightEffect::Static, Some(RED));
    assert_eq!(lighting::light(lighting::Glow::PLAIN, &red), Ok(shown));
}

// The effect numbers are those of the audit; the arguments are synthetic.
#[test]
fn an_effect_that_cannot_be_told_in_full_is_an_error() {
    let of = |a: [u8; 6]| {
        let mut all = a.to_vec();
        all.extend([1, 2, 3, 4, 5, 6]);
        lighting::light(lighting::Glow::PLAIN, &all)
    };
    // The last two: which byte stands for colours of its own choice is not known of this model.
    for unknown in [
        [0, 1, 8, 0, 0, 0],
        [0, 1, 7, 0, 2, 1],
        [0, 1, 2, 0, 0, 0],
        [0, 1, 7, 0, 2, 0],
    ] {
        assert!(of(unknown).is_err(), "{unknown:?}");
    }
    assert_eq!(of([0, 1, 4, 1, 40, 0]), Ok(light(LightEffect::Wave, None)));
    let two = Light {
        second: Some(Colour { r: 4, g: 5, b: 6 }),
        ..light(LightEffect::BreathingTwo, Some(Colour { r: 1, g: 2, b: 3 }))
    };
    assert_eq!(of([0, 1, 2, 2, 0, 2]), Ok(two));
}

// derived-upstream: openrazer d2ef6275, driver/razerchromacommon.c L531-L544 and L639-L652, with the storage 1 and the light 5 that
// razerkbd_driver.c L2565 and L2930 give; rztray 6518c4db, docs/protocol.md L437-L438, has the same bytes but for the light, which
// is 0 there.
#[test]
fn a_wave_and_light_when_pressed_are_for_keys_alone() {
    let wave = light(LightEffect::Wave, None);
    let pressed = light(LightEffect::Reactive, Some(RED));
    let sent = one(&InputSetting::Light(LightZone::Keys, wave));
    assert_eq!(
        (sent.length, &sent.arguments[..]),
        (6, &[1, 5, 4, 1, 0x28][..])
    );
    let sent = one(&InputSetting::Light(LightZone::Keys, pressed));
    assert_eq!(
        (sent.length, &sent.arguments[..]),
        (9, &[1, 5, 5, 0, 2, 1, 255, 0, 0][..])
    );
    for zone in [LightZone::Logo, LightZone::Wheel, LightZone::Strip] {
        assert_eq!(set_on(&InputSetting::Light(zone, wave), 1), None);
        assert_eq!(set_on(&InputSetting::Light(zone, pressed), 1), None);
    }
    refused(0x0F02, 6, &[1, 4, 4, 1, 0x28]);
    refused(0x0F02, 6, &[1, 5, 4, 0, 0x28]);
    refused(0x0F02, 6, &[1, 5, 4, 3, 0x28]);
    refused(0x0F02, 6, &[1, 5, 4, 1, 0x10]);
    refused(0x0F02, 9, &[1, 4, 5, 0, 2, 1, 255, 0, 0]);
    refused(0x0F02, 9, &[1, 5, 5, 0, 4, 1, 255, 0, 0]);
}

/// The keyboards for which both sources list the two effects, by the lines named in `has.rs`.
#[test]
fn a_wave_is_offered_where_both_sources_have_it() {
    let effects = |product: u16| {
        let offers = known(product).offers;
        let mut lights = offers
            .into_iter()
            .filter(|o| o.field == InputField::Light(LightZone::Keys));
        let Some(Limits::Light { effects, .. }) = lights.next().map(|o| o.limits) else {
            return Vec::new();
        };
        effects
    };
    for product in [
        0x0257, 0x0244, 0x0290, 0x0292, 0x0296, 0x0298, 0x025A, 0x025C, 0x0258, 0x0271, 0x02BA,
        0x02B9, 0x02CD, 0x02D2, 0x02D4, 0x02D5, 0x02D7, 0x026B, 0x0287, 0x028D, 0x02A5, 0x0226,
        0x0241, 0x025E, 0x0266, 0x02A6, 0x02A7, 0x02EA, 0x02E3, 0x0228, 0x025D, 0x0282, 0x0293,
        0x021E, 0x0227, 0x0243, 0x024E, 0x0295, 0x0A24, 0x022B, 0x022A, 0x026C,
    ] {
        let has = effects(product);
        assert!(
            has.contains(&LightEffect::Wave) && has.contains(&LightEffect::Reactive),
            "{product:04X}"
        );
    }
    // The others: the sources have another direction or command, or one has no such effect.
    for product in [
        0x023F, 0x028F, 0x02A1, 0x02A2, 0x02A3, 0x02C9, 0x02CC, 0x02B3, 0x0294, 0x00A7, 0x00AA,
    ] {
        assert!(
            !effects(product).contains(&LightEffect::Wave),
            "{product:04X}"
        );
    }
}

// derived-doc: freddirty/basilisk-profiler 3257c3ef, docs/basilisk-v3-pro-protocol.md, table of commands: the maker's
// app writes 84 for 33 percent.
#[test]
fn brightness_is_in_whole_percent() {
    let zone = LightZone::Logo;
    let sent = one(&InputSetting::Brightness(zone, 33));
    assert_eq!(sent.arguments, [1, 4, 84]);
    assert_eq!(lighting::percent(84), 33);
    for percent in 0..=100 {
        let sent = one(&InputSetting::Brightness(zone, percent));
        assert_eq!(lighting::percent(sent.arguments[2]), percent);
    }
    assert_eq!(lighting::percent(1), 1, "a light that is on is not at 0");
    assert_eq!(set_on(&InputSetting::Brightness(zone, 101), 1), None);
}

pub(super) fn refused(id: u16, length: u8, arguments: &[u8]) {
    let command = Command::new(id, length, arguments.to_vec());
    let bytes = report(0x1F, &command);
    assert!(Frame::new(Family::Razer, bytes).is_err(), "{command:?}");
}

#[test]
fn a_value_outside_its_limits_never_becomes_a_frame() {
    // Resolution: too low, too high, a profile that is not used, a byte too many.
    refused(0x0405, 7, &[1, 0, 99, 6, 64]);
    refused(0x0405, 7, &[1, 6, 64, 0xC3, 0x51]);
    refused(0x0405, 7, &[0, 6, 64, 6, 64]);
    refused(0x0405, 7, &[6, 6, 64, 6, 64]);
    refused(0x0405, 7, &[1, 6, 64, 6, 64, 1]);
    // Stages: none, six, an active one that is missing, numbers with a hole, a row behind the last.
    refused(0x0406, 0x26, &table(1, 1, 1, &[]));
    refused(0x0406, 0x26, &table(1, 1, 1, &[800; 6]));
    refused(0x0406, 0x26, &table(1, 3, 1, &[800; 2]));
    refused(0x0406, 0x26, &table(1, 7, 7, &[800; 2]));
    refused(0x0406, 0x26, &table(1, 1, 1, &[800, 50]));
    let mut hole = table(1, 1, 1, &[800; 3]);
    hole[10] = 3;
    refused(0x0406, 0x26, &hole);
    let mut more = table(1, 1, 1, &[800; 3]);
    more[2] = 2;
    refused(0x0406, 0x26, &more);
    let mut reserved = table(1, 1, 1, &[800; 2]);
    reserved[8] = 1;
    refused(0x0406, 0x26, &reserved);
    // Polling rate, sleep time, wheel.
    for code in [0, 3, 4, 0x10, 0x40] {
        refused(0x0005, 1, &[code]);
    }
    for seconds in [0_u16, 59, 61, 960, 0xFFFF] {
        refused(0x0703, 2, &seconds.to_be_bytes());
    }
    for id in [0x0214, 0x0216, 0x0217] {
        refused(id, 2, &[1, 2]);
        refused(id, 2, &[0, 1]);
        refused(id, 3, &[1, 1]);
    }
    // Lights that do not exist, effects that are not offered, a brightness between two percentages.
    // One mouse alone is lit by 0, through `Frame::razer_light`.
    refused(0x0F82, 0x0C, &[1, 0]);
    for led in [0, 2, 0x0F, 0x10] {
        refused(0x0F04, 3, &[1, led, 255]);
        refused(0x0F84, 3, &[1, led]);
        refused(0x0F02, 6, &[1, led, 3]);
    }
    refused(0x0F04, 3, &[1, 1, 1]);
    refused(0x0F02, 6, &[1, 1, 4, 1, 0x28]);
    refused(0x0F02, 9, &[1, 1, 5, 0, 1, 1, 255]);
    refused(0x0F02, 6, &[1, 1, 8]);
    refused(0x0F02, 6, &[1, 1, 1, 0, 0, 1, 255]);
    refused(0x0584, 1, &[1]);
}

#[test]
fn what_must_never_be_sent_is_refused_whatever_it_carries() {
    for never in NEVER_SENT {
        for length in [0, 1, 2, 3, 7] {
            refused(never.command, length, &[]);
            refused(never.command, length, &[1, 1]);
        }
    }
    assert!(NEVER_SENT.iter().any(|n| n.command == 0x0004));
}

#[test]
fn a_change_the_model_does_not_take_is_not_started() {
    let seen = known(V3_PRO);
    let zone = LightZone::Logo;
    for wrong in [
        InputSetting::Dpi(Dpi { x: 30_001, y: 800 }),
        InputSetting::PollingRate(8000),
        InputSetting::SleepAfter(90),
        InputSetting::Debounce(5),
        InputSetting::Profile(5),
        InputSetting::Brightness(LightZone::Keys, 50),
        InputSetting::Light(zone, light(LightEffect::Static, None)),
        InputSetting::Light(zone, light(LightEffect::Off, Some(RED))),
        InputSetting::Light(zone, light(LightEffect::Wave, None)),
        InputSetting::Light(
            zone,
            Light {
                effect: LightEffect::Off,
                colour: None,
                second: None,
                speed: Some(0),
            },
        ),
    ] {
        let started = change(model(V3_PRO), 0, &seen, &wrong).is_some();
        assert!(!started, "{wrong:?}");
    }
    // What another model was seen to have does not count: this one cannot change its wheel.
    let wheel = InputSetting::Wheel(WheelMode::Free);
    assert!(change(model(0x00B4), 0, &seen, &wheel).is_none());
    // 35000 is for the 35K only.
    let high = InputSetting::Dpi(Dpi { x: 35_000, y: 800 });
    let seen = known(0x00CC);
    assert!(change(model(0x00CC), 0, &seen, &high).is_some());
    assert!(change(model(V3_PRO), 0, &seen, &high).is_none());
}

fn any_setting() -> impl Strategy<Value = InputSetting> {
    let dpi = || (any::<u16>(), any::<u16>()).prop_map(|(x, y)| Dpi { x, y });
    let zone = || {
        prop::sample::select(vec![
            LightZone::Whole,
            LightZone::Logo,
            LightZone::Wheel,
            LightZone::Strip,
            LightZone::Keys,
            LightZone::Sides,
        ])
    };
    let effect = prop::sample::select(vec![
        LightEffect::Off,
        LightEffect::Static,
        LightEffect::Breathing,
        LightEffect::Spectrum,
        LightEffect::Wave,
        LightEffect::Reactive,
    ]);
    let colour = any::<(u8, u8, u8)>().prop_map(|(r, g, b)| Colour { r, g, b });
    let shine = (effect, prop::option::of(colour), prop::option::of(0..5_u8));
    prop_oneof![
        dpi().prop_map(InputSetting::Dpi),
        (prop::collection::vec(dpi(), 0..8), any::<u8>())
            .prop_map(|(stages, active)| InputSetting::DpiStages(DpiStages { stages, active })),
        any::<u16>().prop_map(InputSetting::PollingRate),
        any::<u16>().prop_map(InputSetting::SleepAfter),
        any::<u8>().prop_map(InputSetting::Debounce),
        any::<bool>().prop_map(InputSetting::SmartReel),
        (zone(), any::<u8>()).prop_map(|(z, b)| InputSetting::Brightness(z, b)),
        (zone(), shine).prop_map(|(z, (effect, colour, speed))| {
            let light = Light {
                effect,
                colour,
                second: None,
                speed,
            };
            InputSetting::Light(z, light)
        }),
    ]
}

proptest! {
    #[test]
    fn what_is_built_passes_the_guard_and_reads_back(setting in any_setting(), first in 0..3_u8) {
        for command in set_on(&setting, first).unwrap_or_default() {
            let bytes = report(0x1F, &command);
            prop_assert!(Frame::new(Family::Razer, bytes).is_ok());
            let mut said = command.arguments;
            said.resize(80, 0);
            prop_assert_eq!(heard(setting.field(), &said), Ok(setting.clone()));
        }
    }

    #[test]
    fn no_answer_breaks_a_parser(answer in prop::collection::vec(any::<u8>(), 0..100)) {
        let has = has::of(V3_PRO).unwrap();
        for field in has.fields() {
            let _ = heard(field, &answer);
            let ask = wire::ask(Polling::Classic, field, 1).unwrap();
            let _ = read(&answer, 0x1F, &ask);
        }
        let _ = wire::profile(&answer);
        let _ = command_of(&answer);
    }

    #[test]
    fn one_changed_byte_of_a_change_is_refused_or_is_another_change_or_our_question(
        setting in any_setting(), at in 0..REPORT, to in any::<u8>()
    ) {
        for command in set_on(&setting, 1).unwrap_or_default() {
            let mut bytes = report(0x1F, &command);
            bytes[at] = to;
            // Without a new checksum nothing but the transaction id may differ.
            let same = bytes == report(bytes[TRANSACTION], &command);
            prop_assert_eq!(setting_command_of(&bytes).is_some(), same);
            bytes[CHECKSUM] = checksum(&bytes);
            if let Some(id) = setting_command_of(&bytes) {
                prop_assert!(SENT.iter().any(|s| s.command == id));
                // One changed byte makes a question of a change. Then it is, whole, one we ask ourselves, of this or
                // another model (`02 17` becomes `02 B0`, the wheel of three modes).
                let questions = has::all().flat_map(|m| m.fields().into_iter().map(|f| (m.ways(), f)));
                let ours = questions
                    .filter_map(|(ways, f)| wire::ask(ways, f, 1))
                    .any(|ask| bytes == report(bytes[TRANSACTION], &ask));
                prop_assert_eq!(id & 0x80 != 0, ours);
            }
        }
    }

    #[test]
    fn a_dialog_ends_whatever_it_hears(
        answers in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..91), 1..6),
        statuses in prop::collection::vec(0..7_u8, 1..6),
        setting in any_setting(),
    ) {
        let seen = known(V3_PRO);
        let dialogs = [read_settings(model(V3_PRO), 0), change(model(V3_PRO), 0, &seen, &setting)];
        for mut dialog in dialogs.into_iter().flatten() {
            let mut writes = Vec::new();
            let heard = answers.iter().cycle().zip(statuses.iter().cycle()).zip([true, false].iter().cycle());
            // It must end before the answers do.
            let mut heard = heard.take(400);
            while let Some(next) = dialog.next() {
                let Some(((said, status), fits)) = heard.next() else {
                    panic!("it does not end");
                };
                let mut said = said.clone();
                if let Some(frame) = next.frame {
                    writes.extend(Some(frame.bytes()[ID]).filter(|id| id & 0x80 == 0));
                    // Half of them look like an answer to the question.
                    if *fits {
                        said.resize(REPORT, 0);
                        said[..8].copy_from_slice(&frame.bytes()[..8]);
                        said[STATUS] = *status;
                        said[CHECKSUM] = checksum(&said);
                    }
                }
                dialog.answer(&said);
            }
            prop_assert!(writes.len() <= 1);
        }
    }
}

/// Has a short look at what the mouse uses, whose first `presses` answers come before its profile button is pressed.
fn look_at(mouse: &mut Mouse, before: &InUse, press_after: usize) -> Option<InUse> {
    let mut look = glance(model(V3_PRO), 0, before, &[]).unwrap();
    let mut last = Vec::new();
    for asked in 0..50 {
        let Some(next) = look.next() else {
            return look.in_use();
        };
        if asked == press_after {
            mouse.used = 2;
            let dpi = vec![0, 0x03, 0x20, 0x03, 0x20];
            mouse.says.insert((wire::DPI, 0, 0), dpi);
        }
        if let Some(frame) = next.frame {
            last = mouse.reply(frame.bytes());
        }
        look.answer(&last);
    }
    panic!("the look does not end");
}

#[test]
fn a_look_asks_two_questions_and_sees_a_button_that_was_pressed() {
    let dpi = |v| InputSetting::Dpi(Dpi { x: v, y: v });
    let before = InUse {
        profile: Some(0),
        values: vec![dpi(1600)],
    };
    let mut mouse = Mouse::new(Mood::Well, 1);
    assert_eq!(look_at(&mut mouse, &before, 99), Some(before.clone()));
    assert_eq!(mouse.got, [wire::PROFILE, wire::DPI]);
    // Before the look, and between its two questions: the resolution is then not taken for one of profile 1.
    for press_after in [0, 1] {
        let mut mouse = Mouse::new(Mood::Well, 1);
        let now = look_at(&mut mouse, &before, press_after).unwrap();
        assert_eq!(now.profile, Some(1), "{press_after}");
    }
    for mood in [Mood::Asleep, Mood::Silent] {
        assert_eq!(look_at(&mut Mouse::new(mood, 1), &before, 99), None);
    }
}

#[test]
fn a_look_sends_only_questions_to_every_model() {
    for m in crate::input::models() {
        let Some(mut look) = glance(m, 0, &InUse::default(), &[]) else {
            continue;
        };
        let mut asked = 0;
        while let Some(next) = look.next() {
            asked += 1;
            assert!(asked < 100, "{}", m.name);
            if let Some(frame) = next.frame {
                assert_eq!(frame.bytes()[ID] & 0x80, 0x80, "{}", m.name);
            }
            look.answer(&[]);
        }
        assert_eq!(look.in_use(), None);
    }
}

/// A `BlackWidow` V4 Low-profile `HyperSpeed`: it can be told not to sleep. What it says is synthetic, in the layout of
/// `07:88` in the audit.
const SLEEPY: u16 = 0x02C9;

fn sleepy(switch: u8, seconds: u16) -> Mouse {
    let mut keyboard = Mouse::new(Mood::Well, 1);
    keyboard.says.insert((wire::SLEEPS, 0, 0), vec![0, switch]);
    keyboard
        .says
        .insert((wire::SLEEP, 0, 0), seconds.to_be_bytes().to_vec());
    keyboard
}

fn sleep_of(said: &Settings) -> (Result<InputSetting, ReadError>, Offer) {
    let field = InputField::SleepAfter;
    let value = said.values.iter().find(|v| v.0 == field).unwrap();
    let offer = said.offers.iter().find(|o| o.field == field).unwrap();
    (value.1.clone(), offer.clone())
}

#[test]
fn a_keyboard_that_sleeps_takes_a_quarter_of_an_hour_to_an_hour() {
    let mut keyboard = sleepy(1, 1800);
    let said = read_from(SLEEPY, &mut keyboard);
    let (value, offer) = sleep_of(&said);
    assert_eq!(value, Ok(InputSetting::SleepAfter(1800)));
    assert_eq!(offer.read_only, None);
    let at = |id| keyboard.got.iter().position(|g| *g == id).unwrap();
    assert!(at(wire::SLEEPS) < at(wire::SLEEP));

    let (value, _) = talked(&said, 3600, &mut keyboard);
    assert_eq!(value, Ok(InputSetting::SleepAfter(3600)));
    assert!(keyboard.got.contains(&wire::SET_SLEEP));
    for wrong in [0, 60, 840, 930, 3660] {
        let wanted = InputSetting::SleepAfter(wrong);
        assert!(
            change(model(SLEEPY), 0, &said, &wanted).is_none(),
            "{wrong}"
        );
    }
    // A mouse keeps its own limits.
    let mouse = known(V3_PRO);
    let hour = InputSetting::SleepAfter(3600);
    assert!(change(model(V3_PRO), 0, &mouse, &hour).is_none());
}

fn talked(
    said: &Settings,
    seconds: u16,
    keyboard: &mut Mouse,
) -> (Result<InputSetting, ReadError>, Offer) {
    let wanted = InputSetting::SleepAfter(seconds);
    let dialog = change(model(SLEEPY), 0, said, &wanted).unwrap();
    sleep_of(&talk(dialog, keyboard))
}

#[test]
fn a_keyboard_told_not_to_sleep_says_never_and_gets_no_time() {
    let mut keyboard = sleepy(0, 1800);
    let (value, offer) = sleep_of(&read_from(SLEEPY, &mut keyboard));
    assert_eq!(value, Ok(InputSetting::SleepAfter(0)));
    assert!(offer.read_only.is_some());
    assert!(!keyboard.got.contains(&wire::SLEEP));

    // It was told so after it was read.
    let before = read_from(SLEEPY, &mut sleepy(1, 1800));
    let mut keyboard = sleepy(0, 1800);
    let (value, _) = talked(&before, 3600, &mut keyboard);
    assert_eq!(value, Ok(InputSetting::SleepAfter(0)));
    assert_eq!(keyboard.got, [wire::SLEEPS]);
}

#[test]
fn a_sleep_switch_that_makes_no_sense_is_not_a_time() {
    let mut keyboard = sleepy(2, 1800);
    let (value, _) = sleep_of(&read_from(SLEEPY, &mut keyboard));
    assert!(value.is_err());
    assert!(!keyboard.got.contains(&wire::SLEEP));
    let before = read_from(SLEEPY, &mut sleepy(1, 1800));
    let mut keyboard = sleepy(2, 1800);
    assert!(talked(&before, 3600, &mut keyboard).0.is_err());
    assert!(!keyboard.got.contains(&wire::SET_SLEEP));
}

#[test]
fn only_that_keyboard_takes_a_long_time() {
    let of = |seconds: u16| {
        let change = Command::new(wire::SET_SLEEP, 2, seconds.to_be_bytes().to_vec());
        report(0xFF, &change)
    };
    for seconds in [900, 960, 3600] {
        assert!(Frame::razer_sleep(SLEEPY, of(seconds)).is_ok(), "{seconds}");
        assert!(
            Frame::razer_sleep(V3_PRO, of(seconds)).is_err(),
            "{seconds}"
        );
    }
    for seconds in [0, 60, 840, 901, 3660, 0xFFFF] {
        assert!(
            Frame::razer_sleep(SLEEPY, of(seconds)).is_err(),
            "{seconds}"
        );
    }
    let question = report(0xFF, &Command::new(wire::SLEEP, 2, vec![3, 192]));
    assert!(Frame::razer_sleep(SLEEPY, question).is_err());
}

const NAGA_V2_PRO: u16 = 0x00A7;

// derived-upstream: anoraknophobia/RazerTux 552afae7 docs/hardware-notes.md L75-L79 (what the maker's app sent to a real one:
// class 15, 80 with 01 00, 00 with 01 and the stage, size 2) and jonasthim/razinux 795f88e8
// docs/research/naga-v2-pro-haptic-wire.md L22 (the maker's own code: 80 and 00, length 2, slot and stage from 1).
#[test]
fn the_stage_of_a_wheel_is_asked_for_and_changed() {
    let ask = wire::ask(Polling::Classic, InputField::WheelStage, 1).unwrap();
    assert_eq!(ask, Command::new(0x1580, 2, vec![1]));
    let to = |stage| set_on(&InputSetting::WheelStage(stage), 1);
    assert_eq!(to(3), Some(vec![Command::new(0x1500, 2, vec![1, 3])]));
    assert_eq!((to(0), to(7)), (None, None));
    let says = |stage| heard(InputField::WheelStage, &[1, stage]);
    assert_eq!(says(6), Ok(InputSetting::WheelStage(6)));
    assert!(says(0).is_err() && says(7).is_err());

    let mut mouse = Mouse::new(Mood::Well, 1);
    let (value, offer) = set(NAGA_V2_PRO, &InputSetting::WheelStage(5), &mut mouse);
    assert_eq!(value, Ok(InputSetting::WheelStage(5)));
    assert_eq!(offer.limits, Limits::Choices((1..=6).collect()));
    // It accepts it and stays where it was: a stage that is switched off in the maker's app.
    let mut mouse = Mouse::new(Mood::Forgetful, 1);
    let (value, _) = set(NAGA_V2_PRO, &InputSetting::WheelStage(5), &mut mouse);
    assert_eq!(value, Ok(InputSetting::WheelStage(2)));
}

#[test]
fn the_stage_of_a_wheel_is_written_in_profile_1_alone() {
    for (profile, stage) in [(0, 1), (2, 1), (5, 1), (1, 0), (1, 7)] {
        refused(0x1500, 2, &[profile, stage]);
    }
    refused(0x1500, 3, &[1, 1]);
    refused(0x1500, 2, &[1, 1, 1]);
    // Everything else of this class writes what a stage is.
    for id in [0x1503, 0x1504, 0x1507, 0x1508, 0x1509, 0x150B] {
        refused(id, 2, &[1, 1]);
    }
    let said = read_from(NAGA_V2_PRO, &mut Mouse::new(Mood::Well, 2));
    let field = InputField::WheelStage;
    let offer = said.offers.iter().find(|o| o.field == field).unwrap();
    assert!(offer.read_only.is_some());
}

// derived-doc: janeblower/easyrazer 695830eb, docs/en/devices/huntsman-v3-analog/protocol.md L76 (the module of Synapse 4 for the Huntsman V3 Pro,
// 678, and firmware 1.03.00: the profile and on or off), and Couiz/rztray 6518c4db, docs/protocol.md L508 (the same, size 2).
#[test]
fn rapid_trigger_all_the_way_is_asked_and_changed_for_now_alone() {
    let field = InputField::RapidAllTheWay;
    let ask = wire::ask(Polling::Classic, field, 3).unwrap();
    assert_eq!(ask, Command::new(0x02A0, 2, vec![0]));
    let on = InputSetting::RapidAllTheWay(true);
    let sent = vec![Command::new(0x0220, 2, vec![0, 1])];
    assert_eq!(set_on(&on, 1), Some(sent));
    assert_eq!(heard(field, &[0, 1]), Ok(on.clone()));
    assert!(heard(field, &[0, 2]).is_err());
    // A stored profile is not asked or written.
    for profile in 1..=6 {
        refused(0x02A0, 2, &[profile]);
        refused(0x0220, 2, &[profile, 1]);
    }
    refused(0x0220, 2, &[0, 2]);
    refused(0x0220, 3, &[0, 1, 1]);
    for product in [
        0x02A6, 0x02A7, 0x02B0, 0x02CF, 0x02D0, 0x02D8, 0x02E5, 0x02E6,
    ] {
        let mut keyboard = Mouse::new(Mood::Well, 2);
        let said = read_from(product, &mut keyboard);
        assert!(said.not_tried.contains(&field), "{product:#x}");
        let (value, offer) = set(product, &on, &mut keyboard);
        assert_eq!(value, Ok(on.clone()));
        assert!(offer.read_only.is_none() && !offer.kept);
    }
    // One that has no analog keys.
    let said = read_from(0x026C, &mut Mouse::new(Mood::Well, 1));
    assert!(said.offers.iter().all(|o| o.field != field));
}
