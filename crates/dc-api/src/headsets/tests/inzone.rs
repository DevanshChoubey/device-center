//! Sony INZONE. The packets are typed from the sources in `docs/headset-id-audit.md`, "Sony INZONE" (derived-upstream:
//! `slauzinho/inzone-settings` 3806a2a `PROTOCOL.md` L53-L139, L164-L175; `penguinwokrs/openinzone` 4dccfde `docs/PROTOCOL.md`
//! L82-L170, L314-L488); no real capture. The number of each question goes up by one from the clock's.

use std::fmt::Write as _;

use super::*;

const H9: &str = "dongle 054c 0fa8\n";
const BUDS: &str = "dongle 054c 0ec2\n";

/// Builds a recording whose questions have the right numbers.
struct Script {
    text: String,
    tid: u16,
}

fn hex(bytes: &[u8]) -> String {
    let all: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
    all.join(" ")
}

fn total(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |s, b| s.wrapping_add(*b))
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

    fn out(mut self, address: u8, id: u8, kind: u8, values: &[u8]) -> Self {
        self.tid = self.tid.wrapping_add(1);
        let [low, high] = self.tid.to_le_bytes();
        let mut packet = vec![0x96, 0xC3, address, id, kind, low, high];
        packet.extend_from_slice(values);
        packet.push(total(&packet));
        let n = u8::try_from(packet.len()).unwrap();
        let head = [2, n.saturating_add(4), 1, 0, 0xFC, n];
        writeln!(self.text, "out {}", hex(&[&head[..], &packet].concat())).unwrap();
        self
    }

    /// A packet of the device with the number of the last question.
    fn back(mut self, address: u8, id: u8, kind: u8, values: &[u8]) -> Self {
        let [low, high] = self.tid.to_le_bytes();
        let mut body = vec![0, 0x96, 0xC3, address, id, kind, low, high];
        body.extend_from_slice(values);
        body.push(total(&body));
        let n = u8::try_from(body.len()).unwrap();
        let head = [2, n.saturating_add(3), 4, 0xFF, n];
        writeln!(self.text, "in {}", hex(&[&head[..], &body].concat())).unwrap();
        self
    }

    fn says(self, id: u8, values: &[u8]) -> Self {
        self.out(0x41, id, 1, &[]).back(0x14, id, 0x10, values)
    }

    fn linked(self, state: u8) -> Self {
        self.out(0x21, 1, 1, &[]).back(0x12, 1, 0x10, &[state])
    }

    /// A change and its echo, which only repeats it.
    fn takes(self, id: u8, values: &[u8]) -> Self {
        self.out(0x41, id, 2, values).back(0x14, id, 0x20, values)
    }

    fn h9(self) -> Self {
        self.linked(1).says(4, &[1, 74]).settings()
    }

    /// What an H9 II is asked for after its battery.
    fn settings(self) -> Self {
        self.says(0x23, &[3, 0xFF])
            // After "never" the second byte keeps the last time.
            .says(0x81, &[0, 30])
            .says(0x41, &[1, 10, 0xFF, 0])
            .says(0x22, &[50])
            .says(0x43, &[3])
            .says(0x63, &[2])
            .says(0x84, &[1])
            .says(0x83, &[1])
    }

    fn on(self, model: &str) -> String {
        format!("{model}{}", self.text)
    }
}

fn extra(s: &HeadsetSnapshot, what: Extra) -> &Reading<WriteState<u8>> {
    &s.extras
        .iter()
        .find(|e| e.offer.what == what)
        .unwrap()
        .reading
}

#[test]
fn an_h9_is_read_in_full() {
    let rig = Rig::new(&Script::at(0).h9().on(H9));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.peripheral.name.as_deref(), Some("Sony INZONE H9 II"));
    assert_eq!(s.battery(), Some(&battery(percent(74), Some(true), 0)));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(3), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(0), 0));
    for (what, value) in [
        (Extra::NoiseControl, 1),
        (Extra::AmbientLevel, 10),
        (Extra::VoiceFocus, 0),
        (Extra::Balance, 50),
        (Extra::StartNoise, 3),
        (Extra::StartBluetooth, 2),
        (Extra::VoicePrompts, 1),
        (Extra::VoiceLanguage, 1),
    ] {
        assert_eq!(extra(&s, what), &read(WriteState::Confirmed(value), 0));
    }
    let said = s.settings_not_tried().unwrap();
    assert!(said.starts_with("Others have changed"), "{said}");
    assert!(rig.recorded.finished());
}

#[test]
fn a_receiver_without_its_headset_is_off_and_is_asked_nothing_more() {
    for state in [0, 2] {
        let rig = Rig::new(&Script::at(0).h9().on(H9));
        let s = rig.again(&Script::at(1000).linked(state).on(H9));
        assert_eq!(s.state, HeadsetState::Off);
        assert_eq!(
            s.battery(),
            Some(&battery(percent(74), Some(true), 0).make_stale(at(1000)))
        );
        assert!(rig.recorded.finished());
    }
    // `FF` in place of a percentage says the same.
    let rig = Rig::new(&Script::at(0).linked(1).says(4, &[0, 0xFF]).on(H9));
    assert_eq!(rig.one().state, HeadsetState::Off);
}

// The channel is shared: INZONE Hub's answers and the headset's own notices come, too.
#[test]
fn answers_to_others_are_not_taken() {
    let mut script = Script::at(0).out(0x21, 1, 1, &[]);
    let own = script.tid;
    script.tid = own.wrapping_add(500);
    script = script
        .back(0x12, 1, 0x10, &[0])
        .back(0x14, 4, 0xA0, &[0, 12]);
    script.tid = own;
    let script = script
        .back(0x12, 1, 0x10, &[1])
        .out(0x41, 4, 1, &[])
        .back(0x14, 4, 0x20, &[0, 99])
        .back(0x14, 4, 0x10, &[0, 74])
        .settings();
    let rig = Rig::new(&script.on(H9));
    assert_eq!(
        rig.one().battery(),
        Some(&battery(percent(74), Some(false), 0))
    );
}

// Rule A5: the echo of a change only repeats it. What the headset then says counts.
#[test]
fn the_echo_of_a_change_confirms_nothing() {
    for (says, outcome) in [
        (70, WriteOutcome::Confirmed),
        (50, WriteOutcome::NotConfirmed),
    ] {
        let rig = Rig::new(&Script::at(0).h9().on(H9));
        let change = Script::at(0)
            .linked(1)
            .says(4, &[0, 74])
            .takes(0x22, &[70])
            .says(0x22, &[says]);
        let setting = HeadsetSetting::Extra(Extra::Balance, 70);
        assert_eq!(rig.set(&change.on(H9), setting), Ok(outcome));
        let s = rig.one();
        assert_eq!(
            extra(&s, Extra::Balance).value().map(|v| *v.shown()),
            Some(says)
        );
        assert!(rig.recorded.finished());
    }
}

// Noise control is one block of four bytes. It is read first and only one thing in it changes.
#[test]
fn a_change_of_noise_control_keeps_the_rest_of_it() {
    for (what, value, sent) in [
        (Extra::NoiseControl, 2, [2, 14, 0xFF, 1]),
        (Extra::AmbientLevel, 5, [1, 5, 0xFF, 1]),
        (Extra::VoiceFocus, 0, [1, 14, 0xFF, 0]),
    ] {
        let rig = Rig::new(&Script::at(0).h9().on(H9));
        let change = Script::at(0)
            .linked(1)
            .says(4, &[0, 74])
            .says(0x41, &[1, 14, 0xFF, 1])
            .takes(0x41, &sent)
            .says(0x41, &sent);
        assert_eq!(
            rig.set(&change.on(H9), HeadsetSetting::Extra(what, value)),
            Ok(WriteOutcome::Confirmed)
        );
        assert!(rig.recorded.finished());
    }
}

#[test]
fn noise_control_that_is_not_understood_is_not_written() {
    let rig = Rig::new(&Script::at(0).h9().on(H9));
    let change = Script::at(0)
        .linked(1)
        .says(4, &[0, 74])
        .says(0x41, &[1, 0, 7, 1]);
    let setting = HeadsetSetting::Extra(Extra::NoiseControl, 2);
    assert_eq!(
        rig.set(&change.on(H9), setting),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert!(rig.recorded.finished());
}

#[test]
fn the_time_goes_twice_to_an_h9_and_once_to_the_buds() {
    let rig = Rig::new(&Script::at(0).h9().on(H9));
    let change = Script::at(0)
        .linked(1)
        .says(4, &[0, 74])
        .takes(0x81, &[60, 60])
        .says(0x81, &[60, 60]);
    assert_eq!(
        rig.set(&change.on(H9), HeadsetSetting::PowerOff(60)),
        Ok(WriteOutcome::Confirmed)
    );
    let rig = Rig::new(&buds(&[0, 82, 0, 79, 0, 55]).on(BUDS));
    let change = Script::at(0)
        .linked(1)
        .says(4, &[0, 82, 0, 79, 0, 55])
        .takes(0x81, &[0])
        .says(0x81, &[0]);
    assert_eq!(
        rig.set(&change.on(BUDS), HeadsetSetting::PowerOff(0)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
}

fn buds(levels: &[u8]) -> Script {
    Script::at(0)
        .linked(1)
        .says(4, levels)
        .says(0x23, &[3, 0xFF])
        .says(0x81, &[15])
        .says(0x41, &[1, 10, 0xFF, 0])
        .says(0x22, &[50])
        .says(0x84, &[1])
        .says(0x83, &[1])
}

#[test]
fn the_buds_have_three_batteries_and_never_say_that_they_charge() {
    let rig = Rig::new(&buds(&[1, 82, 0, 79, 1, 9]).on(BUDS));
    let s = rig.one();
    let parts: Vec<_> = s.peripheral.batteries.iter().map(|b| b.part).collect();
    assert_eq!(parts, [Part::Left, Part::Right, Part::Case]);
    for (at, level) in [(0, 82), (1, 79), (2, 9)] {
        assert_eq!(
            s.peripheral.batteries[at].reading,
            battery(percent(level), None, 0)
        );
    }
    // The one number is the lower earbud, never the case.
    assert_eq!(s.battery(), Some(&battery(percent(79), None, 0)));
    assert!(rig.recorded.finished());
}

// Rule A1: a bud in the case says nothing, which is not 0 %.
#[test]
fn a_bud_in_the_case_has_no_level_and_the_other_is_the_number() {
    let s = Rig::new(&buds(&[0, 0xFF, 0, 79, 0, 55]).on(BUDS)).one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(
        s.peripheral.batteries[0].reading,
        Reading::Error(ReadError::NotReported)
    );
    assert_eq!(s.battery(), Some(&battery(percent(79), None, 0)));
}

#[test]
fn the_level_of_the_case_warns_of_nothing() {
    let low = |levels: &[u8]| {
        let s = Rig::new(&buds(levels).on(BUDS)).one();
        let mut alerts = crate::alerts::BatteryAlerts::default();
        alerts.check_peripherals(&[s.peripheral]).len()
    };
    assert_eq!(low(&[0, 82, 0, 79, 0, 5]), 0);
    assert_eq!(low(&[0, 5, 0, 79, 0, 55]), 1);
}

#[test]
fn an_h5_is_asked_for_its_battery_only() {
    let script = Script::at(0).linked(1).says(4, &[1, 61]);
    let rig = Rig::new(&script.on("dongle 054c 0ebf\n"));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(61), Some(true), 0)));
    assert!(matches!(s.sidetone, Reading::Unsupported { .. }));
    assert_eq!(s.extras, []);
    assert!(rig.recorded.finished());
}

#[test]
fn a_silent_receiver_is_no_answer() {
    let rig = Rig::new(&Script::at(0).out(0x21, 1, 1, &[]).on(H9));
    assert_eq!(rig.one().state, HeadsetState::NoAnswer);
}
