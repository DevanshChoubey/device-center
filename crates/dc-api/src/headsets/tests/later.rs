//! The later Logitech headsets.
//!
//! derived-upstream: the frames and the answers are those of real ones in `HeadsetControl` 17fc34f, `tests/test_protocols.cpp` L1794-L2520,
//! and what G HUB sent (L2561-L2580); the layouts of the equalizer's answers are Solaar's e7304c4, `advanced_para_eq.py`.
//! Which place each feature has is made up where no source has it.

use super::more::{extra, words};
use super::*;

/// Something passed on to the headset, and its answer.
fn asks(index: &str, function: &str, about: &str, answer: &str) -> String {
    let count = |text: &str| text.split_whitespace().count().saturating_add(3);
    let (out, back) = (count(about), count(answer));
    format!(
        "out 50 23 {:02x} 00 03 1d 00 {out:02x} 00 {index} {function}d {about}\nin 50 23 03 00 03 1d\n\
         in 50 23 {:02x} 00 03 10 00 {back:02x} 00 {index} {function}d {answer}\n",
        out.saturating_add(5),
        back.saturating_add(5),
    )
}

const ON: &str = "out 50 23 03 00 03 0d\nin 50 23 08 00 03 0d 03 e8 00 01 01\n";

/// What finds the battery, the sidetone at 0d and the timer at 11.
fn found(product: &str) -> String {
    [
        &format!(
            "dongle 046d {product}\nout 50 23 05 00 00 0d 00 03\nin 50 23 06 00 00 0d 03 00 01\n"
        ),
        ON,
        &asks("00", "0", "01 04", "05 00 03"),
        &asks("00", "0", "06 04", "0d 00 02"),
        &asks("00", "0", "01 08", "11 00 04"),
        &asks("05", "0", "", "4e 50 00"),
    ]
    .concat()
}

/// Asked before a change.
fn is_on(product: &str) -> String {
    format!(
        "dongle 046d {product}\n{ON}{}",
        asks("05", "0", "", "4e 50 00")
    )
}

fn bands(at_1000: &str) -> String {
    format!(
        "00 14 16 00 78 00 32 16 00 78 00 7d 16 00 78 00 fa 16 00 78 01 f4 16 00 78 03 e8 16 00 {at_1000} 09 c4 16 00 78 \
         13 88 16 00 78 27 10 16 00 78 4e 20 16 00 78"
    )
}

/// The equalizer, at 0f.
fn equalizer() -> String {
    [
        asks("00", "0", "02 0d", "0f 10 02"),
        asks("0f", "0", "", "00 00 fa 06 00 f1 00 00 00 05 0b 00 00"),
        asks("0f", "3", "00", "00"),
        asks("0f", "1", "00 00", &format!("00 {} 00", bands("78"))),
    ]
    .concat()
}

fn pro_x_3() -> Rig {
    Rig::new(
        &[
            found("0b45"),
            asks("0d", "0", "", "01 01 39 04"),
            asks("11", "0", "", "0f 01 02"),
            asks("00", "0", "06 11", "18 10 01"),
            asks("18", "0", "", "f4 0f"),
            asks("18", "1", "", "08"),
            equalizer(),
        ]
        .concat(),
    )
}

#[test]
fn a_pro_x_3_says_everything_it_has() {
    let rig = pro_x_3();
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(78), Some(false), 0)));
    assert_eq!(
        (&s.sidetone, s.sidetone_max),
        (&read(WriteState::Confirmed(4), 0), 9)
    );
    assert_eq!(s.power_off, read(WriteState::Confirmed(15), 0));
    assert_eq!(words(&s, Extra::MicrophoneLevel), "+8 dB");
    assert_eq!(words(&s, Extra::Band(5)), "0 dB");
    assert_eq!(extra(&s, Extra::Band(5)).hertz, Some(1000));
    assert_eq!(extra(&s, Extra::Band(9)).hertz, Some(20_000));
    assert!(rig.recorded.finished());
}

#[test]
fn a_pro_x_3_takes_changes_and_the_rest_stays() {
    let rig = pro_x_3();
    let set = |recording: String, setting| {
        let done = rig.set(&[is_on("0b45"), recording].concat(), setting);
        assert!(rig.recorded.finished(), "{setting:?}");
        done
    };
    let confirmed = Ok(WriteOutcome::Confirmed);
    let sidetone = [
        asks("0d", "0", "", "01 01 39 04"),
        asks("0d", "1", "01 ff 09", ""),
        asks("0d", "0", "", "01 01 64 09"),
    ];
    assert_eq!(
        set(sidetone.concat(), HeadsetSetting::Sidetone(9)),
        confirmed
    );
    // Its lights keep their times.
    let timer = [
        asks("11", "0", "", "0f 01 02"),
        asks("11", "1", "1e 01 02", ""),
        asks("11", "0", "", "1e 01 02"),
    ];
    assert_eq!(set(timer.concat(), HeadsetSetting::PowerOff(30)), confirmed);
    let gain = [
        asks("18", "1", "", "08"),
        asks("18", "2", "f4", ""),
        asks("18", "1", "", "f4"),
    ];
    let level = HeadsetSetting::Extra(Extra::MicrophoneLevel, 0);
    assert_eq!(set(gain.concat(), level), confirmed);
    // Three decibels more at 1 kHz.
    let asked = |at_1000| {
        [
            asks("0f", "3", "00", "00"),
            asks("0f", "1", "00 00", &format!("00 {} 00", bands(at_1000))),
        ]
        .concat()
    };
    let louder = [
        asked("78"),
        asks("0f", "2", &format!("00 00 00 {}", bands("b4")), ""),
        asked("b4"),
    ];
    assert_eq!(
        set(louder.concat(), HeadsetSetting::Extra(Extra::Band(5), 180)),
        confirmed
    );
    // It is set already: the headset refuses that, so nothing is sent.
    assert_eq!(
        set(asked("b4"), HeadsetSetting::Extra(Extra::Band(5), 180)),
        confirmed
    );
}

// All bands are compared, not the changed one alone.
#[test]
fn a_pro_x_3_that_changes_another_band_too_gets_the_old_ones_back() {
    let asked = |all: String| {
        [
            asks("0f", "3", "00", "00"),
            asks("0f", "1", "00 00", &format!("00 {all} 00")),
        ]
        .concat()
    };
    let told = |all: String| asks("0f", "2", &format!("00 00 00 {all}"), "");
    // 20 kHz went up, too.
    let moved = bands("b4").replace("4e 20 16 00 78", "4e 20 16 00 8c");
    for (after, put_back) in [(bands("78"), true), (moved.clone(), false)] {
        let rig = pro_x_3();
        let recording = [
            is_on("0b45"),
            asked(bands("78")),
            told(bands("b4")),
            asked(moved.clone()),
            told(bands("78")),
            asked(after),
        ];
        assert_eq!(
            rig.set(
                &recording.concat(),
                HeadsetSetting::Extra(Extra::Band(5), 180)
            ),
            Err(ApiError::ChangedMore { put_back })
        );
        let expected = if put_back {
            ["0 dB", "0 dB"]
        } else {
            ["+3 dB", "+1 dB"]
        };
        let s = rig.one();
        assert_eq!([5, 9].map(|n| words(&s, Extra::Band(n))), expected);
        assert!(rig.recorded.finished());
    }
}

// A G325 has its microphone as number 0, a timer alone, and a noise filter.
#[test]
fn a_g325_has_its_own_microphone_and_a_noise_filter() {
    let rig = Rig::new(
        &[
            found("0b21"),
            asks("0d", "0", "", "01 00 57 05"),
            asks("11", "0", "", "1e"),
            asks("00", "0", "06 02", "0e 00 01"),
            asks("0e", "0", "", "01"),
            equalizer(),
        ]
        .concat(),
    );
    let s = rig.one();
    assert_eq!(s.sidetone, read(WriteState::Confirmed(5), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(30), 0));
    assert_eq!(words(&s, Extra::NoiseFilter), "On");
    assert!(rig.recorded.finished());
    let sidetone = [
        is_on("0b21"),
        asks("0d", "0", "", "01 00 57 05"),
        asks("0d", "1", "00 ff 04", ""),
        asks("0d", "0", "", "01 00 4a 04"),
    ];
    assert_eq!(
        rig.set(&sidetone.concat(), HeadsetSetting::Sidetone(4)),
        Ok(WriteOutcome::Confirmed)
    );
    let filter = [
        is_on("0b21"),
        asks("0e", "0", "", "01"),
        asks("0e", "1", "00", ""),
        // It keeps it on.
        asks("0e", "0", "", "01"),
    ];
    assert_eq!(
        rig.set(
            &filter.concat(),
            HeadsetSetting::Extra(Extra::NoiseFilter, 0)
        ),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert!(rig.recorded.finished());
}

// Another layout, range or place is not guessed at.
#[test]
fn a_g522_with_something_unknown_has_the_rest() {
    let rig = Rig::new(
        &[
            found("0b18"),
            // Two microphones; two times.
            asks("0d", "0", "", "02 01 39 04"),
            asks("11", "0", "", "00 0f"),
            // Up to 10 dB only.
            asks("00", "0", "06 11", "18 10 01"),
            asks("18", "0", "", "f4 0a"),
            asks("00", "0", "02 0d", "0f 10 02"),
            asks("0f", "0", "", "00 00 f4 0c 00 f1 00 00 00 05 0b 00 00"),
        ]
        .concat(),
    );
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(78), Some(false), 0)));
    assert!(matches!(s.sidetone, Reading::Unsupported { .. }));
    assert!(matches!(s.power_off, Reading::Unsupported { .. }));
    for what in [Extra::MicrophoneLevel, Extra::Band(0), Extra::Band(9)] {
        let reading = &extra(&s, what).reading;
        assert!(matches!(reading, Reading::Unsupported { .. }), "{what:?}");
    }
    assert!(rig.recorded.finished());
}

#[test]
fn an_a20_x_has_a_battery_and_nothing_else() {
    let recording = [
        "dongle 046d 0b35\nout 50 23 05 00 00 0d 00 03\nin 50 23 06 00 00 0d 03 00 01\n",
        ON,
        &asks("00", "0", "01 04", "06 00 03"),
        &asks("06", "0", "", "4e 50 00"),
    ];
    let rig = Rig::new(&recording.concat());
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(78), Some(false), 0)));
    assert_eq!(s.extras.len(), 0);
    assert!(matches!(s.sidetone, Reading::Unsupported { .. }));
    assert!(rig.recorded.finished());
    let off = Rig::new(
        "dongle 046d 0b35\nout 50 23 05 00 00 0d 00 03\nin 50 23 06 00 00 0d 03 00 01\nout 50 23 03 00 03 0d\n\
         in 50 23 08 00 03 0d 03 e8 00 00 01\n",
    );
    assert_eq!(off.one().state, HeadsetState::Off);
}
