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
