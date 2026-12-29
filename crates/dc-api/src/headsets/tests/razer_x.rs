//! A Razer `BlackShark` V3 X. The frames are those of `docs/headset-id-audit.md`, "Razer" (derived-upstream: the captures and
//! `PROTOCOL.md` of `evyrx/blackshark-linux` a5bb564, and openrazer pull request 2899, 4afe386).

use std::fmt::Write as _;

use super::*;

const X: &str = "dongle 1532 057d\n";

/// 31 Hz is 1 dB stronger, 63 Hz 3 dB weaker.
const BANDS: [u8; 12] = [0, 1, 1, 0x83, 0, 0, 0, 0, 0, 0, 0, 6];

struct Script {
    text: String,
    tid: u16,
}

impl Script {
    fn at(ms: i64) -> Self {
        let tid = u16::try_from(at(ms).as_millis().rem_euclid(0x1_0000)).unwrap();
        Self {
            text: String::new(),
            tid,
        }
    }

    fn line(mut self, word: &str, state: u8, class: u8, number: u8, values: &[u8]) -> Self {
        let n = u8::try_from(values.len()).unwrap();
        let counter = self.tid.to_le_bytes()[0];
        let mut bytes = vec![7, state, counter, 0, 0, 0, n, class, number];
        bytes.extend_from_slice(values);
        bytes.resize(62, 0);
        bytes.push(bytes[3..61].iter().fold(0, |sum, b| sum ^ b));
        bytes.push(0);
        let all: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
        writeln!(self.text, "{word} {}", all.join(" ")).unwrap();
        self
    }

    fn out(mut self, class: u8, number: u8, values: &[u8]) -> Self {
        self.tid = self.tid.wrapping_add(1);
        self.line("out", 0, class, number, values)
    }

    fn says(self, class: u8, number: u8, values: &[u8]) -> Self {
        self.out(class, number, &[0, 0])
            .line("in", 2, class, number, values)
    }

    fn there(self) -> Self {
        self.says(7, 0x80, &[0, 92]).says(7, 0x84, &[0, 0])
    }

    fn all(self) -> Self {
        self.there()
            .says(0x18, 0x83, &[0, 3, 5])
            .says(7, 0x83, &[0x0E, 0x10])
            .says(0x18, 0x8F, &[0, 1])
            .says(7, 0x88, &[0, 0])
            .says(0x18, 0x81, &BANDS)
    }

    fn on(self) -> String {
        format!("{X}{}", self.text)
    }
}

#[test]
fn a_v3_x_is_read_in_full() {
    let rig = Rig::new(&Script::at(0).all().on());
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.battery(), Some(&battery(percent(92), Some(false), 0)));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(5), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(60), 0));
    let shown: Vec<_> = s.extras.iter().map(|e| e.reading.clone()).collect();
    let expected = [1, 0, 7, 3, 6, 6, 6, 6, 6, 6, 6, 12].map(|v| read(WriteState::Confirmed(v), 0));
    assert_eq!(shown, expected);
    let words = s.extras[3].reading.value().map(|v| *v.shown()).unwrap();
    assert_eq!(s.extras[3].offer.words(words), "-3 dB");
    assert_eq!(s.extras[3].hertz, Some(63));
    assert!(rig.recorded.finished());
}

// The equalizer is asked for once, and not again with the battery. A change sends all bands, the others as they are at that moment.
#[test]
fn one_band_is_changed_and_the_others_stay() {
    let rig = Rig::new(&Script::at(0).all().on());
    let (mut now, mut after) = (BANDS, BANDS);
    now[5] = 0x82;
    after[5] = 0x82;
    after[2] = 0x86;
    let change = Script::at(0)
        .there()
        .says(0x18, 0x81, &now)
        .out(0x18, 0x01, &after)
        .line("in", 2, 0x18, 0x01, &[0; 12])
        .says(0x18, 0x81, &after);
    assert_eq!(
        rig.set(&change.on(), HeadsetSetting::Extra(Extra::Band(0), 0)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
}

// All bands are compared, not the changed one alone.
#[test]
fn a_v3_x_that_changes_another_band_too_gets_the_old_ones_back() {
    let (mut wanted, mut moved) = (BANDS, BANDS);
    wanted[2] = 0x86;
    moved[2] = 0x86;
    moved[11] = 0;
    let change = |after: &[u8; 12]| {
        let script = Script::at(0).there().says(0x18, 0x81, &BANDS);
        script
            .out(0x18, 0x01, &wanted)
            .line("in", 2, 0x18, 0x01, &[0; 12])
            .says(0x18, 0x81, after)
    };
    let set =
        |rig: &Rig, script: Script| rig.set(&script.on(), HeadsetSetting::Extra(Extra::Band(0), 0));
    for (after, put_back, last) in [(BANDS, true, 12), (moved, false, 6)] {
        let rig = Rig::new(&Script::at(0).all().on());
        let back = change(&moved).out(0x18, 0x01, &BANDS);
        let back = back.line("in", 2, 0x18, 0x01, &[0; 12]);
        let end = set(&rig, back.says(0x18, 0x81, &after));
        assert_eq!(end, Err(ApiError::ChangedMore { put_back }));
        let s = rig.one();
        assert_eq!(s.extras[11].reading, read(WriteState::Confirmed(last), 0));
        assert!(rig.recorded.finished());
    }
    // A band that stays as it was is only not confirmed, and nothing goes back.
    let rig = Rig::new(&Script::at(0).all().on());
    assert_eq!(set(&rig, change(&BANDS)), Ok(WriteOutcome::NotConfirmed));
    assert!(rig.recorded.finished());
}

// A headset that is off answers in the right form, with `FF` for everything.
#[test]
fn a_v3_x_that_is_off_is_off_and_not_at_255_percent() {
    let rig = Rig::new(&Script::at(0).all().on());
    let s = rig.again(&Script::at(1000).says(7, 0x80, &[0xFF, 0xFF]).on());
    assert_eq!(s.state, HeadsetState::Off);
    assert!(rig.recorded.finished());
}

#[test]
fn a_question_that_never_ran_is_asked_again_and_a_busy_one_is_waited_for() {
    let script = Script::at(0)
        .out(7, 0x80, &[0, 0])
        .line("in", 1, 7, 0x80, &[0, 0])
        .line("in", 0, 7, 0x80, &[0, 0])
        .all();
    let rig = Rig::new(&script.on());
    assert_eq!(
        rig.one().battery(),
        Some(&battery(percent(92), Some(false), 0))
    );
    assert!(rig.recorded.finished());
}

// The answer to a change of the timer has zeros, so only the value read afterwards counts.
#[test]
fn a_change_is_sent_once_and_read_again() {
    for (says, outcome) in [
        ([0x07, 0x08], WriteOutcome::Confirmed),
        ([0x0E, 0x10], WriteOutcome::NotConfirmed),
    ] {
        let rig = Rig::new(&Script::at(0).all().on());
        let change = Script::at(0)
            .there()
            .out(7, 0x03, &[0x07, 0x08])
            .line("in", 2, 7, 0x03, &[0, 0])
            .says(7, 0x83, &says);
        assert_eq!(
            rig.set(&change.on(), HeadsetSetting::PowerOff(30)),
            Ok(outcome)
        );
        assert!(rig.recorded.finished());
    }
}
