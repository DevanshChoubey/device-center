//! Razer's newer headsets. The frames are typed from the sources in `docs/headset-id-audit.md`, "Razer" (derived-upstream:
//! `bbesli/Synapse-for-Linux` 89fac49 `docs/PROTOCOL.md` L39-L115); no real capture. The counter goes up by one from the
//! clock's.

use std::fmt::Write as _;

use super::*;

const V2: &str = "dongle 1532 0565\n";

struct Script {
    text: String,
    tid: u16,
}

fn xor(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum, b| sum ^ b)
}

impl Script {
    fn at(ms: i64) -> Self {
        let tid = u16::try_from(at(ms).as_millis().rem_euclid(0x1_0000)).unwrap();
        Self {
            text: String::new(),
            tid,
        }
    }

    fn line(&mut self, word: &str, mut bytes: Vec<u8>, from: usize) {
        bytes.resize(62, 0);
        bytes.push(xor(&bytes[from..]));
        bytes.push(0);
        let all: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
        writeln!(self.text, "{word} {}", all.join(" ")).unwrap();
    }

    fn counter(&self) -> u8 {
        0x60 | (self.tid.to_le_bytes()[0] & 0x1F)
    }

    fn out(mut self, target: u8, number: u8, values: &[u8]) -> Self {
        self.tid = self.tid.wrapping_add(1);
        let n = u8::try_from(values.len()).unwrap();
        let length = n.saturating_add(4);
        let head = [
            2,
            0,
            self.counter(),
            0,
            0,
            0,
            length,
            0,
            0,
            target,
            number,
            0,
            n,
        ];
        self.line("out", [&head[..], values].concat(), 0);
        self
    }

    fn back(mut self, state: u8, number: u8, kind: u8, values: &[u8]) -> Self {
        let n = u8::try_from(values.len()).unwrap();
        let head = [
            2,
            state,
            self.counter(),
            0,
            0,
            0,
            0,
            0,
            0x80,
            0,
            number,
            kind,
            n,
        ];
        self.line("in", [&head[..], values].concat(), 1);
        self
    }

    fn says(self, target: u8, number: u8, value: u8) -> Self {
        self.out(target, number, &[]).back(2, number, 1, &[value])
    }

    fn takes(self, target: u8, number: u8, value: u8) -> Self {
        self.out(target, number, &[value])
            .back(2, number, 1, &[value])
    }

    fn there(self) -> Self {
        self.says(0, 0x20, 1)
            .says(0x80, 0x21, 68)
            .says(0x80, 0x2A, 0)
    }

    fn sidetone(self, on: u8, level: u8) -> Self {
        self.says(0x80, 0x18, on).says(0x80, 0x19, level)
    }

    fn v2(self) -> Self {
        self.there()
            .sidetone(1, 6)
            .says(0x80, 0x2C, 15)
            .says(0x80, 0x13, 7)
            .says(0x80, 0x27, 0)
            .says(0, 0x66, 1)
    }

    fn on(self, model: &str) -> String {
        format!("{model}{}", self.text)
    }
}

fn values(s: &HeadsetSnapshot) -> Vec<Option<u8>> {
    let shown = |r: &Reading<WriteState<u8>>| r.value().map(|v| *v.shown());
    s.extras.iter().map(|e| shown(&e.reading)).collect()
}

#[test]
fn a_blackshark_is_read_in_full() {
    let rig = Rig::new(&Script::at(0).v2().on(V2));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(
        s.peripheral.name.as_deref(),
        Some("Razer BlackShark V2 HyperSpeed")
    );
    assert_eq!(s.battery(), Some(&battery(percent(68), Some(false), 0)));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(6), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(15), 0));
    assert_eq!(values(&s), [Some(7), Some(0), Some(1)]);
    assert!(rig.recorded.finished());
}

#[test]
fn a_receiver_without_its_headset_is_off_and_is_asked_nothing_more() {
    let rig = Rig::new(&Script::at(0).v2().on(V2));
    let s = rig.again(&Script::at(1000).says(0, 0x20, 0).on(V2));
    assert_eq!(s.state, HeadsetState::Off);
    assert_eq!(
        s.sidetone,
        read(WriteState::Confirmed(6), 0).make_stale(at(1000))
    );
    assert!(rig.recorded.finished());
}

// Every open program gets every answer.
#[test]
fn answers_to_others_and_unasked_ones_are_not_taken() {
    let mut script = Script::at(0).says(0, 0x20, 1).out(0x80, 0x21, &[]);
    let own = script.tid;
    script.tid = own.wrapping_add(3);
    script = script.back(2, 0x21, 1, &[12]);
    script.tid = own;
    let script = script
        .back(2, 0x21, 2, &[13])
        .back(2, 0x21, 1, &[68])
        .says(0x80, 0x2A, 1)
        .sidetone(0, 6)
        .says(0x80, 0x2C, 0)
        .says(0x80, 0x13, 0xFF)
        .says(0x80, 0x27, 1)
        .says(0, 0x66, 0);
    let s = Rig::new(&script.on(V2)).one();
    assert_eq!(s.battery(), Some(&battery(percent(68), Some(true), 0)));
    // It is switched off, whatever level is kept.
    assert_eq!(s.sidetone, read(WriteState::Confirmed(0), 0));
}

#[test]
fn sidetone_gets_its_level_before_it_is_switched_on() {
    let rig = Rig::new(&Script::at(0).v2().on(V2));
    let change = Script::at(0)
        .there()
        .says(0x80, 0x18, 0)
        .takes(0x80, 0x99, 4)
        .says(0x80, 0x19, 4)
        .takes(0x80, 0x98, 1)
        .sidetone(1, 4);
    assert_eq!(
        rig.set(&change.on(V2), HeadsetSetting::Sidetone(4)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
    // A level that was not taken: it stays off.
    let change = Script::at(0)
        .there()
        .says(0x80, 0x18, 0)
        .takes(0x80, 0x99, 2)
        .says(0x80, 0x19, 15)
        .sidetone(0, 15);
    assert_eq!(
        rig.set(&change.on(V2), HeadsetSetting::Sidetone(2)),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert!(rig.recorded.finished());
}

// Razer's app offers 10 at most, the headset can have 15.
#[test]
fn a_sidetone_above_that_of_razers_app_is_shown_and_not_offered() {
    let loud = Script::at(0).there().sidetone(1, 13);
    let loud = loud.says(0x80, 0x2C, 15).says(0x80, 0x13, 7);
    let loud = loud.says(0x80, 0x27, 0).says(0, 0x66, 1);
    let rig = Rig::new(&loud.on(V2));
    let s = rig.one();
    assert_eq!(s.sidetone, read(WriteState::Confirmed(13), 0));
    assert_eq!(s.sidetone_max, 10);
    // Nor is it put in a scene, which could not set it again.
    let found = |s: &HeadsetSnapshot| {
        let mut places = crate::scenes::places(&[], std::slice::from_ref(s), &[]);
        places.remove(0).found.len()
    };
    assert_eq!(found(&s), 4);
    let mut usual = s.clone();
    usual.sidetone = read(WriteState::Confirmed(10), 0);
    assert_eq!(found(&usual), 5);
    // Nothing was sent for it, and 11 is not taken.
    assert!(rig.recorded.finished());
    for level in [11, 13, 15] {
        assert!(matches!(
            rig.set(V2, HeadsetSetting::Sidetone(level)),
            Err(ApiError::InvalidValue { .. })
        ));
    }
    let change = Script::at(0).there().says(0x80, 0x18, 1);
    let change = change.takes(0x80, 0x99, 10).sidetone(1, 10);
    assert_eq!(
        rig.set(&change.on(V2), HeadsetSetting::Sidetone(10)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
}

// Rule A5: only what is read afterwards counts, whether or not the change itself was answered.
#[test]
fn a_change_counts_when_it_is_read_again() {
    for (answered, says, outcome) in [
        (true, 9, WriteOutcome::Confirmed),
        (true, 7, WriteOutcome::NotConfirmed),
        (false, 9, WriteOutcome::Confirmed),
    ] {
        let rig = Rig::new(&Script::at(0).v2().on(V2));
        let script = Script::at(0).there();
        let script = if answered {
            script.takes(0x80, 0x93, 9)
        } else {
            script.out(0x80, 0x93, &[9])
        };
        let setting = HeadsetSetting::Extra(Extra::Preset, 9);
        assert_eq!(
            rig.set(&script.says(0x80, 0x13, says).on(V2), setting),
            Ok(outcome)
        );
        assert!(rig.recorded.finished());
    }
}

#[test]
fn a_refused_change_is_said_to_be_refused() {
    let rig = Rig::new(&Script::at(0).v2().on(V2));
    let script = Script::at(0)
        .there()
        .out(0x80, 0xAC, &[30])
        .back(5, 0xAC, 1, &[]);
    assert!(matches!(
        rig.set(&script.on(V2), HeadsetSetting::PowerOff(30)),
        Err(ApiError::Refused { .. })
    ));
}

// `Sebax95/Razer-Kraken-V4-Pro-Battery-Detector-Linux` 02a9c8c `README.md` L61-L82.
#[test]
fn a_kraken_has_a_battery_and_presets_and_says_ff_without_a_headset() {
    let kraken = "dongle 1532 0568\n";
    let script = Script::at(0)
        .says(0x80, 0x21, 90)
        .says(0x80, 0x2A, 1)
        .says(0x80, 0x13, 8);
    let rig = Rig::new(&script.on(kraken));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(90), Some(true), 0)));
    assert!(matches!(s.sidetone, Reading::Unsupported { .. }));
    assert_eq!(values(&s), [Some(8)]);
    let s = rig.again(&Script::at(1000).says(0x80, 0x21, 0xFF).on(kraken));
    assert_eq!(s.state, HeadsetState::Off);
    assert!(rig.recorded.finished());
}

const V3: &str = "dongle 1532 057a\n";

impl Script {
    /// The frames that wake a V3: not a question, so they have no number.
    fn wake(mut self) -> Self {
        for (target, number) in [(0, 2), (0, 0x2A), (0x80, 0x2A)] {
            self.line("out", vec![2, 0, 0x60, 0, 0, 0, 4, 0, 0, target, number], 0);
        }
        self
    }

    /// What a V3 has, asked once.
    fn v3(self, level: u8) -> Self {
        self.says(0x80, 0x21, level)
            .says(0x80, 0x2A, 0)
            .v3_settings()
    }

    fn v3_settings(self) -> Self {
        self.says(0x80, 0x19, 6)
            .says(0x80, 0x2C, 15)
            .says(0x80, 0x5D, 1)
            .says(0x80, 0x6A, 0)
    }
}

// openrazer pull request 2794, 3d48ab3, `driver/razerkraken_driver.c` L1642-L1688, L1749-L1752, L1857-L1870, L2448-L2470
// (derived-upstream): asking for the battery often broke the radio link of a real one.
#[test]
fn a_v3_is_asked_once_and_then_only_listened_to() {
    let rig = Rig::new(&Script::at(0).wake().v3(68).on(V3));
    let s = rig.one();
    assert_eq!(s.asked, Asked::Once);
    assert_eq!(s.battery(), Some(&battery(percent(68), Some(false), 0)));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(6), 0));
    assert_eq!(values(&s), [Some(1), Some(0)]);
    assert!(rig.recorded.finished());
    // Any question would be an error of the recording, also when the person asks for a refresh.
    let s = rig.again(V3);
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.battery(), Some(&battery(percent(68), Some(false), 0)));
    let s = rig.again(
        &Script::at(0)
            .back(2, 0x21, 2, &[66])
            .back(2, 0x2A, 2, &[1])
            .on(V3),
    );
    assert_eq!(s.battery(), Some(&battery(percent(66), Some(true), 2000)));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(6), 0));
    assert!(rig.recorded.finished());
}

#[test]
fn a_v3_that_comes_back_is_asked_again() {
    let rig = Rig::new(&Script::at(0).wake().v3(68).on(V3));
    let s = rig.again(&Script::at(0).back(2, 0x20, 2, &[0]).on(V3));
    assert_eq!(s.state, HeadsetState::Off);
    assert_eq!(
        s.battery(),
        Some(&battery(percent(68), Some(false), 0).make_stale(at(1000)))
    );
    rig.clock.advance(60_000);
    let s = rig.again(&Script::at(62_000).back(2, 0x20, 2, &[1]).v3(90).on(V3));
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(
        s.battery(),
        Some(&battery(percent(90), Some(false), 62_000))
    );
    assert!(rig.recorded.finished());
}

// The question for its battery can be what breaks the link, so a link that comes and goes does not bring it again.
#[test]
fn a_v3_whose_link_flaps_is_asked_for_its_battery_once_a_minute() {
    let rig = Rig::new(&Script::at(0).wake().v3(68).on(V3));
    let flap = |ms| Script::at(ms).back(2, 0x20, 2, &[0]).on(V3);
    rig.again(&flap(1000));
    let back = Script::at(2000).back(2, 0x20, 2, &[1]).v3_settings();
    let s = rig.again(&back.on(V3));
    assert_eq!(s.state, HeadsetState::On);
    // Not the old level as if it were live.
    assert_eq!(s.battery(), Some(&Reading::Error(ReadError::NotReported)));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(6), 2000));
    assert!(rig.recorded.finished());
    // A level it tells by itself is taken, and brings it back as well.
    rig.again(&flap(3000));
    let back = Script::at(4000).back(2, 0x21, 2, &[67]).v3_settings();
    let s = rig.again(&back.on(V3));
    assert_eq!(s.battery(), Some(&battery(percent(67), None, 4000)));
    assert!(rig.recorded.finished());
}

// openrazer pull request 2794, 3d48ab3, `razer_blackshark_v3_prime_caches`: read before the link is up, a setting says `FF`.
#[test]
fn a_setting_of_a_v3_that_says_ff_is_not_known() {
    let script = Script::at(0)
        .wake()
        .says(0x80, 0x21, 68)
        .says(0x80, 0x2A, 0)
        .says(0x80, 0x19, 0xFF)
        .says(0x80, 0x2C, 0xFF)
        .says(0x80, 0x5D, 0xFF)
        .says(0x80, 0x6A, 0xFF);
    let s = Rig::new(&script.on(V3)).one();
    let missing = Reading::Error(ReadError::NotReported);
    assert_eq!((&s.sidetone, &s.power_off), (&missing, &missing));
    assert!(s.extras.iter().all(|e| e.reading == missing));
}

// One reader says that a V3 always answers `FF` and only tells its level by itself: then it is not known yet, never 0.
#[test]
fn a_v3_that_is_not_ready_has_no_level_until_it_tells_one() {
    let rig = Rig::new(&Script::at(0).wake().v3(0xFF).on(V3));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.battery(), Some(&Reading::Error(ReadError::NotReported)));
    let s = rig.again(&Script::at(0).back(2, 0x21, 2, &[41]).on(V3));
    assert_eq!(s.battery(), Some(&battery(percent(41), None, 1000)));
}

#[test]
fn a_change_of_a_v3_does_not_ask_for_its_battery() {
    let rig = Rig::new(&Script::at(0).wake().v3(68).on(V3));
    let change = Script::at(0)
        .says(0x80, 0x2C, 15)
        .takes(0x80, 0xAC, 30)
        .says(0x80, 0x2C, 30);
    assert_eq!(
        rig.set(&change.on(V3), HeadsetSetting::PowerOff(30)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
}

#[test]
fn an_unplugged_v3_is_said_to_be_so_and_asked_again_when_it_is_back() {
    let rig = Rig::new(&Script::at(0).wake().v3(68).on(V3));
    let s = rig.again(&format!("{V3}unplug\n"));
    assert_eq!(s.state, HeadsetState::Unplugged);
}

// Noise control of a V3 Pro is one block of two bytes.
#[test]
fn a_v3_pro_keeps_the_level_when_the_mode_changes() {
    let pro = "dongle 1532 0577\n";
    let first = Script::at(0)
        .wake()
        .out(0x80, 0x21, &[0])
        .back(2, 0x21, 1, &[70])
        .says(0x80, 0x2A, 0)
        .says(0x80, 0x19, 0)
        .says(0x80, 0x2C, 0)
        .out(0x80, 0x12, &[])
        .back(2, 0x12, 1, &[1, 3])
        .out(0x80, 0x12, &[])
        .back(2, 0x12, 1, &[1, 3])
        .says(0x80, 0x5C, 10)
        .says(0x80, 0x5D, 0)
        .says(0x80, 0x6A, 0);
    let rig = Rig::new(&first.on(pro));
    assert_eq!(
        values(&rig.one()),
        [Some(1), Some(3), Some(10), Some(0), Some(0)]
    );
    let noise = |s: Script, v: &[u8]| s.out(0x80, 0x12, &[]).back(2, 0x12, 1, v);
    let change = noise(noise(Script::at(0), &[1, 3]), &[1, 3])
        .out(0x80, 0x92, &[0x50, 3])
        .back(2, 0x92, 1, &[]);
    let change = noise(change, &[0x50, 3]);
    let setting = HeadsetSetting::Extra(Extra::NoiseControl, 0x50);
    assert_eq!(
        rig.set(&change.on(pro), setting),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
    // Nobody is known to have tried its function key: it is only shown.
    let place = crate::scenes::places(&[], &[rig.one()], &[]).remove(0);
    let titles: Vec<&str> = place.found.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(titles.len(), 6, "{titles:?}");
    assert!(!titles.contains(&"Function key"), "{titles:?}");
    let refused = rig.set(pro, HeadsetSetting::Extra(Extra::FunctionKey, 1));
    assert!(
        matches!(refused, Err(ApiError::Refused { reason }) if reason.contains("only shown")),
        "{refused:?}"
    );
}
