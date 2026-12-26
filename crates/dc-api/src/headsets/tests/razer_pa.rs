//! Razer headsets with remote mode. The frames are typed from `docs/headset-id-audit.md`, "Razer with remote mode"
//! (derived-upstream: `leag/razer-barracuda` ba3c537, `nightdevx/barracuda-x-battery` 0511a01,
//! `TarikTopalovic/razer-barracuda-2.4-linux` cc57a8c, openrazer pull request 2862, 846cc49); no real capture.

use std::fmt::Write as _;

use super::*;

/// How a receiver packs its frames, and the number each has there.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    X,
    XChecked,
    Barracuda,
    Pro,
}

struct Script {
    text: String,
    tid: u16,
    kind: Kind,
}

impl Script {
    /// A session that begins `ms` after the first.
    fn at(ms: i64, kind: Kind) -> Self {
        let tid = u16::try_from(at(ms).as_millis().rem_euclid(0x1_0000)).unwrap();
        Self {
            text: String::new(),
            tid,
            kind,
        }
    }

    fn line(&mut self, word: &str, bytes: &[u8]) {
        let all: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
        writeln!(self.text, "{word} {}", all.join(" ")).unwrap();
    }

    fn out(mut self, group: u8, body: &[u8]) -> Self {
        self.tid = self.tid.wrapping_add(1);
        let number = match self.kind {
            Kind::X | Kind::XChecked => self.tid.to_le_bytes()[0],
            Kind::Barracuda => 8,
            Kind::Pro => 0,
        };
        let n = u8::try_from(body.len()).unwrap().saturating_add(4);
        let mut all = match self.kind {
            Kind::X | Kind::Barracuda => vec![1, 0x80, n],
            Kind::XChecked | Kind::Pro => vec![2, 0x80, n, 0, 0],
        };
        all.extend([0x50, 0x41, group, number]);
        all.extend(body);
        all.resize(64, 0);
        if self.kind == Kind::XChecked {
            let sum = all.iter().fold(0u16, |mut crc, b| {
                crc ^= u16::from(*b) << 8;
                for _ in 0..8 {
                    let carry = crc >> 15 == 1;
                    crc <<= 1;
                    crc ^= if carry { 0x1021 } else { 0 };
                }
                crc
            });
            all[3..5].copy_from_slice(&sum.to_le_bytes());
        }
        self.line("out", &all);
        if self.kind == Kind::XChecked {
            self.line("in", b"\x02O");
        }
        self
    }

    fn back(mut self, group: u8, data: &[u8]) -> Self {
        let n = u8::try_from(data.len()).unwrap();
        let mut all = vec![2; if self.kind == Kind::Pro { 2 } else { 3 }];
        all.extend([0x50, 0x49, group, 0, 0, 0, 0, 0, n, 0]);
        all.extend(data);
        self.line("in", &all);
        self
    }

    fn linked(self, state: u8) -> Self {
        self.out(0x0E, &[1, 0xE3]).back(0x0E, &[2, 0, 0xE3, state])
    }

    fn remote(self, on: u8) -> Self {
        self.out(0x0E, &[2, 0xE1, on])
    }

    /// A question; a `BlackShark` V2 Pro gets remote mode before each.
    fn asks(self, id: u8) -> Self {
        let on = if self.kind == Kind::Pro {
            self.remote(1)
        } else {
            self
        };
        on.out(8, &[3, id, 0, 0])
    }

    fn says(self, id: u8, value: u8) -> Self {
        self.asks(id).back(8, &[id, 1, 1, value])
    }

    fn off(self) -> Self {
        let again = self.kind == Kind::Pro;
        let off = self.remote(0);
        if again { off.remote(0) } else { off }
    }

    fn x(self) -> Self {
        self.linked(1)
            .remote(1)
            .says(0x21, 73)
            .says(0x2A, 0)
            .says(0x2C, 15)
            .says(0x13, 7)
            .says(0x27, 1)
            .off()
    }

    fn pro(self) -> Self {
        self.remote(1)
            .says(0x21, 73)
            .says(0x2A, 1)
            .says(0x18, 1)
            .says(0x19, 4)
            .says(0x2C, 30)
            .says(0x27, 0)
            .off()
    }

    fn of(self) -> String {
        let product = match self.kind {
            Kind::X => "0552",
            Kind::XChecked => "0550",
            Kind::Barracuda => "053c",
            Kind::Pro => "0555",
        };
        format!("dongle 1532 {product}\n{}", self.text)
    }
}

#[test]
fn a_barracuda_x_is_read_in_one_go_and_remote_mode_is_off_again() {
    for kind in [Kind::X, Kind::XChecked] {
        let rig = Rig::new(&Script::at(0, kind).x().of());
        let s = rig.one();
        assert_eq!(s.battery(), Some(&battery(percent(73), Some(false), 0)));
        assert_eq!(s.power_off, read(WriteState::Confirmed(15), 0));
        let shown: Vec<_> = s.extras.iter().map(|e| e.reading.clone()).collect();
        let value = |v| read(WriteState::Confirmed(v), 0);
        assert_eq!(shown, [value(7), value(1)]);
        assert_eq!(s.asked, Asked::EveryFiveMinutes);
        assert!(rig.recorded.finished());
    }
}

#[test]
fn a_barracuda_x_that_is_off_never_sees_remote_mode() {
    let rig = Rig::new(&Script::at(0, Kind::X).linked(0).of());
    assert_eq!(rig.one().state, HeadsetState::Off);
    assert!(rig.recorded.finished());
}

// No answer, and what it says makes no sense: the mode is off again all the same.
#[test]
fn remote_mode_is_off_again_after_every_failure() {
    for (script, state) in [
        (
            Script::at(0, Kind::Barracuda).remote(1).asks(0x21).off(),
            HeadsetState::NoAnswer,
        ),
        (
            Script::at(0, Kind::X).linked(1).remote(1).asks(0x21).off(),
            HeadsetState::NoAnswer,
        ),
        (
            Script::at(0, Kind::Pro)
                .remote(1)
                .asks(0x21)
                .asks(0x21)
                .asks(0x21)
                .off(),
            HeadsetState::NoAnswer,
        ),
        (
            Script::at(0, Kind::Barracuda)
                .remote(1)
                .says(0x21, 200)
                .says(0x2A, 0)
                .off(),
            HeadsetState::On,
        ),
    ] {
        let rig = Rig::new(&script.of());
        let s = rig.one();
        assert_eq!(s.state, state);
        assert_eq!(s.battery().unwrap().value(), None);
        assert!(rig.recorded.finished());
    }
}

// Its first frame after a silence is lost.
#[test]
fn a_v2_pro_is_asked_again_and_wakes_up() {
    let script = Script::at(0, Kind::Pro)
        .remote(1)
        .asks(0x21)
        .says(0x21, 73)
        .says(0x2A, 1)
        .says(0x18, 0)
        .says(0x19, 4)
        .says(0x2C, 30)
        .says(0x27, 0)
        .off();
    let rig = Rig::new(&script.of());
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(73), Some(true), 0)));
    // It has a level, but is switched off.
    assert_eq!(s.sidetone, read(WriteState::Confirmed(0), 0));
    assert!(rig.recorded.finished());
}

#[test]
fn a_change_is_read_before_and_after_in_one_remote_mode() {
    for (now, outcome) in [
        (30, WriteOutcome::Confirmed),
        (15, WriteOutcome::NotConfirmed),
    ] {
        let rig = Rig::new(&Script::at(0, Kind::X).x().of());
        let change = Script::at(0, Kind::X)
            .linked(1)
            .remote(1)
            .says(0x2C, 15)
            .out(8, &[4, 0xAC, 0, 1, 30])
            .says(0x2C, now)
            .off();
        assert_eq!(
            rig.set(&change.of(), HeadsetSetting::PowerOff(30)),
            Ok(outcome)
        );
        assert!(rig.recorded.finished());
    }
}

#[test]
fn sidetone_gets_its_level_before_it_is_switched_on() {
    let rig = Rig::new(&Script::at(0, Kind::Pro).pro().of());
    let change = Script::at(0, Kind::Pro)
        .remote(1)
        .says(0x18, 0)
        .says(0x19, 10)
        .remote(1)
        .out(8, &[4, 0x99, 0, 1, 3])
        .says(0x19, 3)
        .says(0x18, 0)
        .remote(1)
        .out(8, &[4, 0x98, 0, 1, 1])
        .says(0x18, 1)
        .says(0x19, 3)
        .off();
    assert_eq!(
        rig.set(&change.of(), HeadsetSetting::Sidetone(3)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
}

// Opening its page reads it again, but not when it was read a moment ago.
#[test]
fn a_look_at_its_page_does_not_ask_it_twice_in_a_minute() {
    let rig = Rig::new(&Script::at(0, Kind::X).x().of());
    rig.headsets.look(&rig.one().peripheral.id);
    rig.headsets.listed().wait().unwrap();
    assert!(rig.recorded.finished());
    assert_eq!(rig.one().state, HeadsetState::On);
}
