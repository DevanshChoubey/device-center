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

/// CRC-16 with polynomial 1021 from 0.
fn xmodem(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0u16, |mut crc, b| {
        crc ^= u16::from(*b) << 8;
        for _ in 0..8 {
            let carry = crc >> 15 == 1;
            crc <<= 1;
            crc ^= if carry { 0x1021 } else { 0 };
        }
        crc
    })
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
            let sum = xmodem(&all);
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

    /// The question that finds the mode off: nothing answers.
    fn silent(self) -> Self {
        let once = self.out(8, &[3, 0x21, 0, 0]);
        if once.kind == Kind::Pro {
            once.out(8, &[3, 0x21, 0, 0])
        } else {
            once
        }
    }

    /// The same, and then the mode is switched on.
    fn starts(self) -> Self {
        self.silent().remote(1)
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
            .starts()
            .says(0x21, 73)
            .says(0x2A, 0)
            .says(0x2C, 15)
            .says(0x13, 7)
            .says(0x27, 1)
            .off()
    }

    fn pro(self) -> Self {
        self.starts()
            .says(0x21, 73)
            .says(0x2A, 1)
            .says(0x18, 1)
            .says(0x19, 4)
            .says(0x2C, 30)
            .says(0x13, 7)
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
            Script::at(0, Kind::Barracuda).starts().asks(0x21).off(),
            HeadsetState::NoAnswer,
        ),
        (
            Script::at(0, Kind::X).linked(1).starts().asks(0x21).off(),
            HeadsetState::NoAnswer,
        ),
        (
            Script::at(0, Kind::Pro)
                .starts()
                .asks(0x21)
                .asks(0x21)
                .asks(0x21)
                .off(),
            HeadsetState::NoAnswer,
        ),
        (
            Script::at(0, Kind::Barracuda)
                .starts()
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
        .starts()
        .asks(0x21)
        .says(0x21, 73)
        .says(0x2A, 1)
        .says(0x18, 0)
        .says(0x19, 4)
        .says(0x2C, 30)
        .says(0x13, 0xFA)
        .says(0x27, 0)
        .off();
    let rig = Rig::new(&script.of());
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(73), Some(true), 0)));
    // One for esports, which another program set.
    let preset = &s.extras[0];
    assert_eq!(preset.offer.words(0xFA), "Esports preset");
    assert_eq!(preset.reading, read(WriteState::Confirmed(0xFA), 0));
    assert!(!preset.offer.takes(0xFA));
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
            .starts()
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
        .starts()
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

// It can end on the last preset of the family; then all of it is sent again, four times at most.
#[test]
fn a_preset_of_a_v2_pro_goes_out_in_the_order_of_synapse() {
    let set = |script: Script| {
        script
            .remote(1)
            .out(8, &[3, 0x1E, 0, 0])
            .remote(1)
            .out(8, &[4, 0x9D, 0, 1, 1])
            .remote(1)
            .out(8, &[4, 0x93, 0, 1, 8])
    };
    for (tries, last, outcome) in [
        (1, 8, WriteOutcome::Confirmed),
        (2, 8, WriteOutcome::Confirmed),
        (4, 9, WriteOutcome::NotConfirmed),
    ] {
        let rig = Rig::new(&Script::at(0, Kind::Pro).pro().of());
        let mut change = Script::at(0, Kind::Pro).starts().says(0x13, 0xFA);
        for n in 1..=tries {
            change = set(change).says(0x13, if n == tries { last } else { 9 });
        }
        let change = change.says(0x13, last).off();
        assert_eq!(
            rig.set(&change.of(), HeadsetSetting::Extra(Extra::Preset, 8)),
            Ok(outcome)
        );
        assert!(rig.recorded.finished());
    }
}

/// A Barracuda that answers without remote mode having been switched on by us.
fn answers_already(ms: i64) -> Script {
    Script::at(ms, Kind::Barracuda).says(0x21, 50)
}

#[test]
fn remote_mode_that_another_program_uses_is_left_alone() {
    // Its answers are heard, too.
    let mut script = Script::at(0, Kind::Barracuda).out(8, &[3, 0x21, 0, 0]);
    script = script
        .back(8, &[0x13, 1, 1, 7])
        .back(8, &[0x21, 1, 1, 50])
        .says(0x21, 50)
        .says(0x2A, 0);
    let rig = Rig::new(&script.of());
    let level = |ms| battery(percent(50), Some(false), ms);
    assert_eq!(rig.one().battery(), Some(&level(0)));
    assert!(rig.recorded.finished());
}

// Nobody else is heard: it can be left over from us. It is switched off once, and if it is on again it is not ours.
#[test]
fn remote_mode_that_is_left_over_is_switched_off_once() {
    let read = |s: Script| s.says(0x21, 50).says(0x2A, 0);
    let rig = Rig::new(&read(answers_already(0).remote(1)).off().of());
    assert!(rig.recorded.finished());
    rig.again(&read(answers_already(1000)).of());
    assert!(rig.recorded.finished());
    // Once it was off, it is ours again.
    let own = read(Script::at(2000, Kind::Barracuda).starts()).off();
    let s = rig.again(&own.of());
    assert_eq!(s.state, HeadsetState::On);
    assert!(rig.recorded.finished());
}

const PS: &str = "dongle 1532 1014\n";

/// The question for the link with `number`, its receipts, and the answer.
fn asks_link(ms: i64, receipts: &[&[u8]], state: Option<u8>) -> String {
    let tid = u16::try_from(at(ms).as_millis().rem_euclid(0x1_0000)).unwrap();
    let number = u8::try_from(tid.wrapping_add(1) % 127)
        .unwrap()
        .saturating_add(1);
    let mut script = Script {
        text: String::new(),
        tid: u16::from(number).wrapping_sub(1),
        kind: Kind::X,
    };
    let mut frame = vec![2, 0x80, 6, 0, 0, 0x50, 0x41, 0x0E, number, 1, 0xE6];
    frame.resize(64, 0);
    let sum = xmodem(&frame).to_le_bytes();
    frame[3..5].copy_from_slice(&sum);
    for receipt in receipts {
        script.line("out", &frame);
        script.line("in", receipt);
    }
    if let Some(state) = state {
        let mut answer = vec![0; 64];
        answer[..5].copy_from_slice(&[2, 25, 0x50, 0x49, 1]);
        answer[12..17].copy_from_slice(&[0x0E, 0x80 | number, 0, 0x50, 0x49]);
        answer[25..27].copy_from_slice(&[0xE6, state]);
        script.line("in", &answer);
    }
    script.text
}

fn news(id: u8, value: u8) -> String {
    format!("in 02 0e 50 49 08 00 00 00 00 00 04 00 {id:02x} 02 01 {value:02x}\n")
}

// derived-upstream: `Sapd/HeadsetControl` 580e62d, `razer_blackshark_v2_pro_ps.hpp`: it tells its battery by itself.
#[test]
fn a_v2_pro_for_playstation_is_only_asked_for_its_link() {
    let taken: &[u8] = b"\x02O";
    let rig = Rig::new(&format!("{PS}{}", asks_link(0, &[taken], Some(8))));
    let s = rig.one();
    assert_eq!((&s.state, s.asked), (&HeadsetState::On, Asked::Never));
    assert_eq!(s.battery(), Some(&Reading::Error(ReadError::NotReported)));
    assert!(s.about_its_battery().is_some());
    let s = rig.again(&format!("{PS}{}{}", news(0x21, 64), news(0x2A, 1)));
    assert_eq!(s.battery(), Some(&battery(percent(64), Some(true), 1000)));
    assert!(rig.recorded.finished());
    // A minute later its headset is gone, and then back: the old level is not the one it has now.
    rig.clock.advance(60_000);
    let s = rig.again(&format!("{PS}{}", asks_link(62_000, &[taken], Some(0))));
    assert_eq!(s.state, HeadsetState::Off);
    rig.clock.advance(60_000);
    let s = rig.again(&format!("{PS}{}", asks_link(123_000, &[taken], Some(8))));
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.battery(), Some(&Reading::Error(ReadError::NotReported)));
    assert!(rig.recorded.finished());
}

#[test]
fn a_question_that_was_not_taken_is_sent_twice_more_and_no_more() {
    let busy: &[u8] = b"\x02F";
    let mut script = asks_link(0, &[busy, busy], None);
    // The third time, without a look at its receipt.
    let frame = script.lines().next().unwrap().to_owned();
    script.push_str(&frame);
    script.push('\n');
    let rig = Rig::new(&format!("{PS}{script}"));
    assert_eq!(rig.one().state, HeadsetState::NoAnswer);
    assert!(rig.recorded.finished());
}
