//! Astro A50. The frames are typed from `docs/headset-id-audit.md`, "Astro" (derived-upstream: `tdryer/eh-fifty` 57066cc,
//! `demoriaan/astro-a50-control` 97312e5, `BenStein1/OpenAstroCC` 0d5857f, `Sapd/HeadsetControl` 580e62d); no real capture.

use std::fmt::Write as _;

use super::*;

const FOUR: &str = "dongle 9886 002c\n";
const THREE: &str = "dongle 9886 0015\n";
const FIVE: &str = "dongle 046d 0b1c\n";

struct Script {
    text: String,
    tid: u16,
}

impl Script {
    /// A session that begins `ms` after the first.
    fn at(ms: i64) -> Self {
        let tid = u16::try_from(at(ms).as_millis().rem_euclid(0x1_0000)).unwrap();
        Self {
            text: String::new(),
            tid,
        }
    }

    fn line(mut self, word: &str, bytes: &[u8]) -> Self {
        let mut all = bytes.to_vec();
        all.resize(64, 0);
        let all: Vec<String> = all.iter().map(|b| format!("{b:02x}")).collect();
        writeln!(self.text, "{word} {}", all.join(" ")).unwrap();
        self
    }

    fn counter(&self) -> u8 {
        let n = u8::try_from(self.tid % 3).unwrap();
        if n == 0 { 3 } else { n }
    }

    fn out(mut self, id: u8, values: &[u8]) -> Self {
        self.tid = self.tid.wrapping_add(1);
        let n = u8::try_from(values.len()).unwrap();
        let head = [2, id, (self.counter() << 6) | n];
        self.line("out", &[&head[..], values].concat())
    }

    fn back(self, status: u8, data: &[u8]) -> Self {
        let n = u8::try_from(data.len()).unwrap();
        let head = [2, status, (self.counter() << 6) | n];
        self.line("in", &[&head[..], data].concat())
    }

    fn says(self, id: u8, values: &[u8], data: &[u8]) -> Self {
        self.out(id, values).back(2, data)
    }

    fn level(self, slider: u8, live: u8) -> Self {
        self.says(0x68, &[slider], &[0x68, slider, live, 50])
    }

    fn on(self) -> Self {
        self.says(0x54, &[], &[2])
    }

    fn four(self) -> Self {
        self.on().says(0x7C, &[], &[0x80 | 64]).settings()
    }

    /// What a generation 4 is asked for after its battery.
    fn settings(self) -> Self {
        self.says(0x72, &[], &[255])
            .level(5, 30)
            .level(4, 80)
            .says(0x6A, &[], &[0x6A, 2, 0])
            .says(0x6C, &[], &[3])
            .level(0, 10)
            .level(1, 20)
            .level(2, 90)
            .level(3, 0)
    }

    fn three(self, battery: [u8; 4]) -> Self {
        let mut data = vec![2, 1, 0, 0, 2, 2, 1, 0, 2, 3, 0, 0];
        data.extend(battery);
        self.says(0x72, &[1], &data)
            .level(5, 30)
            .level(4, 80)
            .level(0, 10)
            .level(1, 20)
            .level(2, 90)
            .level(3, 0)
    }

    fn of(self, model: &str) -> String {
        format!("{model}{}", self.text)
    }
}

fn extra(s: &HeadsetSnapshot, what: Extra) -> &Reading<WriteState<u8>> {
    let of = |e: &&ExtraReading| e.offer.what == what;
    &s.extras.iter().find(of).unwrap().reading
}

#[test]
fn a_generation_4_is_read_in_full() {
    let rig = Rig::new(&Script::at(0).four().of(FOUR));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.battery(), Some(&battery(percent(64), Some(true), 0)));
    assert_eq!(s.balance, read(Balance { game: 100, chat: 0 }, 0));
    // The value in use, not the saved one.
    assert_eq!(s.sidetone, read(WriteState::Confirmed(30), 0));
    for (what, value) in [
        (Extra::MicrophoneLevel, 80),
        (Extra::NoiseGate, 2),
        (Extra::Preset, 3),
        (Extra::StreamMicrophone, 10),
        (Extra::StreamChat, 20),
        (Extra::StreamGame, 90),
        (Extra::StreamAux, 0),
    ] {
        assert_eq!(extra(&s, what), &read(WriteState::Confirmed(value), 0));
    }
    assert!(!s.may_be_off());
    assert!(s.about_its_base().unwrap().contains("loses power"));
    assert!(rig.recorded.finished());
}

// The base keeps the last level of a headset that is off, so it is not even asked for it.
#[test]
fn a_generation_4_that_is_off_keeps_no_level_as_current() {
    let rig = Rig::new(&Script::at(0).four().of(FOUR));
    let s = rig.again(&Script::at(1000).says(0x54, &[], &[1]).of(FOUR));
    assert_eq!(s.state, HeadsetState::Off);
    assert!(rig.recorded.finished());
    let mut said = vec![0, 0, 0, 7];
    said.extend(b"HID_ERROR_SLAVE_TIMEOUT");
    let gone = Script::at(0).on().out(0x7C, &[]).back(1, &said);
    let rig = Rig::new(&gone.of(FOUR));
    assert_eq!(rig.one().state, HeadsetState::Off);
}

// Another program asked with counter 0, and an answer to an older question of ours comes late.
#[test]
fn the_answers_of_others_are_not_taken() {
    let mut script = Script::at(0).on().out(0x7C, &[]);
    let late = (script.counter() % 3 + 1) << 6;
    script = script
        .line("in", &[2, 2, 1, 0x8B])
        .line("in", &[2, 2, late | 1, 22])
        .back(2, &[64])
        .settings();
    let rig = Rig::new(&script.of(FOUR));
    assert_eq!(
        rig.one().battery(),
        Some(&battery(percent(64), Some(false), 0))
    );
}

#[test]
fn a_change_is_read_before_and_after() {
    for (now, outcome) in [
        (55, WriteOutcome::Confirmed),
        (30, WriteOutcome::NotConfirmed),
    ] {
        let rig = Rig::new(&Script::at(0).four().of(FOUR));
        let change = Script::at(0)
            .on()
            .level(5, 30)
            .says(0x62, &[5, 55], &[0x62, 5])
            .level(5, now);
        let got = rig.set(&change.of(FOUR), HeadsetSetting::Sidetone(55));
        assert_eq!(got, Ok(outcome));
        assert!(rig.recorded.finished());
    }
}

// The base says the old preset for a while after a change.
#[test]
fn a_preset_is_asked_until_the_base_has_it() {
    let rig = Rig::new(&Script::at(0).four().of(FOUR));
    let change = Script::at(0)
        .on()
        .says(0x6C, &[], &[3])
        .says(0x67, &[1], &[0x67, 1])
        .says(0x6C, &[], &[3])
        .says(0x6C, &[], &[3])
        .says(0x6C, &[], &[1]);
    let set = HeadsetSetting::Extra(Extra::Preset, 1);
    assert_eq!(rig.set(&change.of(FOUR), set), Ok(WriteOutcome::Confirmed));
    assert!(rig.recorded.finished());
}

#[test]
fn nothing_is_changed_that_was_not_read_before() {
    let rig = Rig::new(&Script::at(0).four().of(FOUR));
    let off = Script::at(0).says(0x54, &[], &[0]);
    assert!(rig.set(&off.of(FOUR), HeadsetSetting::Sidetone(1)).is_err());
    assert!(rig.recorded.finished());
    let rig = Rig::new(&Script::at(0).four().of(FOUR));
    let refused = Script::at(0).on().out(0x68, &[5]).back(1, &[0, 0, 0, 1]);
    assert!(
        rig.set(&refused.of(FOUR), HeadsetSetting::Sidetone(1))
            .is_err()
    );
    assert!(rig.recorded.finished());
}

#[test]
fn a_generation_3_has_one_answer_for_battery_and_balance() {
    let rig = Rig::new(&Script::at(0).three([2, 4, 70, 0]).of(THREE));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(70), Some(false), 0)));
    assert_eq!(s.balance, read(Balance { game: 0, chat: 100 }, 0));
    // It has no noise gate here: the form of a generation 4 must never be sent to it.
    assert!(s.extras.iter().all(|e| e.offer.what != Extra::NoiseGate));
    assert!(s.may_be_off());
    assert!(rig.recorded.finished());
    // Another group than the battery's is no battery.
    let rig = Rig::new(&Script::at(0).three([2, 5, 70, 0]).of(THREE));
    assert_eq!(rig.one().battery().unwrap().value(), None);
}

#[test]
fn a_generation_5_has_its_battery_and_balance_and_no_changes() {
    let script = Script::at(0)
        .line("out", &[2, 0x0C, 3, 0, 6, 0x0C])
        .line("in", &[2, 0x0C, 4, 0, 8, 0, 9])
        .line("in", &[2, 0x0C, 6, 0, 6, 0, 88, 90, 0])
        .line("out", &[2, 0x0C, 3, 0, 0x0A, 0x0C])
        .line("in", &[2, 0x0C, 4, 0, 0x0A, 0x0C, 6]);
    let rig = Rig::new(&script.of(FIVE));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(88), Some(false), 0)));
    assert_eq!(s.balance, read(Balance { game: 50, chat: 50 }, 0));
    assert!(matches!(s.sidetone, Reading::Unsupported { .. }));
    assert!(s.may_be_off());
    assert!(
        s.about_its_base()
            .unwrap()
            .contains("whether the headset is on")
    );
    assert_eq!(s.settings_not_tried(), None);
    assert!(rig.recorded.finished());
}

// Only a level that went down since it was first read shows that the headset is in use.
#[test]
fn a_generation_5_is_in_use_once_its_level_goes_down() {
    use crate::peripherals::Presence;
    let five = |ms, level| {
        let mut script = Script::at(ms)
            .line("out", &[2, 0x0C, 3, 0, 6, 0x0C])
            .line("in", &[2, 0x0C, 6, 0, 6, 0, level, level, 0])
            .line("out", &[2, 0x0C, 3, 0, 0x0A, 0x0C])
            .line("in", &[2, 0x0C, 4, 0, 0x0A, 0x0C, 6]);
        script.tid = 0;
        script.of(FIVE)
    };
    let rig = Rig::new(&five(0, 9));
    assert_eq!(rig.one().peripheral.presence, Presence::MayBeOff);
    let same = rig.again(&five(1000, 9));
    assert_eq!(same.peripheral.presence, Presence::MayBeOff);
    let lower = rig.again(&five(2000, 8));
    assert_eq!(lower.peripheral.presence, Presence::MayBeOffButUsed);
}
