//! The Arctis Nova Elite, Nova Pro Omni and `GameBuds`, the newer Nova 7P and the Arctis Pro Wireless.
//!
//! derived-upstream: the layouts and the few real bytes are those of `dc-protocol`, `headsets/nova_pro.rs`, `headsets/arctis.rs` and
//! `guard/nova.rs`, each with its source there. The rest of each answer is made up in them.

use dc_core::Part;

use super::more::{extra, seven, words};
use super::*;

/// The status of a Nova Elite: 87 %, noise cancelling, ambient 5, medium, 10 minutes; `mode`, `ambient` and `timer` can be others.
fn elite(mode: &str, ambient: &str, timer: &str) -> String {
    format!("out 01 b0\nin 01 b0 01 02 01 02 57 40 {ambient} 01 {mode} 0a {timer} 00 08 08 02 00\n")
}
const SCREEN: &str = "out 01 80\nin 01 80 05 0a 00 01 00 00 00 00 01 02\n";

#[test]
fn a_nova_elite_says_what_it_can_and_the_rest_is_sent() {
    for product in ["2244", "2290"] {
        let rig = Rig::new(&format!(
            "dongle 1038 {product}\n{}{SCREEN}",
            elite("02", "05", "03")
        ));
        let s = rig.one();
        assert_eq!(s.battery(), Some(&battery(percent(87), Some(false), 0)));
        assert_eq!(s.power_off, read(WriteState::Confirmed(10), 0));
        assert!(matches!(s.sidetone, Reading::Unsupported { .. }));
        for (what, expected) in [
            (Extra::NoiseControl, "Noise cancelling"),
            (Extra::CancellingLevel, "Medium"),
            (Extra::AmbientLevel, "5 of 10"),
            (Extra::StartBluetooth, "On"),
            (Extra::CallSound, "Muted"),
            (Extra::MuteLight, "10 of 10"),
            (Extra::ScreenOff, "30 minutes"),
            (Extra::ScreenBrightness, "10 of 10"),
            (Extra::HomeScreen, "Simple"),
        ] {
            assert_eq!(words(&s, what), expected);
        }
        assert!(extra(&s, Extra::HomeScreen).once);
        let told: Vec<_> = s.told.iter().map(|t| (t.what, t.reading.value())).collect();
        assert_eq!(
            told,
            [(Told::Microphone, Some(&1)), (Told::SpareLevel, Some(&64))]
        );
        assert_eq!(Told::SpareLevel.words(64), "64 %");
        assert!(s.sends.is_some_and(|o| o.says_others));
        assert!(rig.recorded.finished());
    }
}

#[test]
fn a_nova_elite_takes_a_change_and_keeps_it() {
    let rig = Rig::new(&format!(
        "dongle 1038 2244\n{}{SCREEN}",
        elite("02", "05", "03")
    ));
    let recording = format!(
        "dongle 1038 2244\n{}out 01 bd 01\n{}out 01 09\n",
        elite("02", "05", "03"),
        elite("01", "05", "03")
    );
    assert_eq!(
        rig.set(&recording, HeadsetSetting::Extra(Extra::NoiseControl, 1)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
    // It has another time: that is not stored.
    let recording = format!(
        "dongle 1038 2244\n{}out 01 c1 06\n{}",
        elite("01", "05", "03"),
        elite("01", "05", "03")
    );
    assert_eq!(
        rig.set(&recording, HeadsetSetting::PowerOff(60)),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert!(rig.recorded.finished());
    // The sidetone cannot be read, so it is sent, and never a reading.
    let id = rig.one().peripheral.id;
    let recording = format!(
        "dongle 1038 2244\n{}out 01 38 01 06\n",
        elite("01", "05", "03")
    );
    rig.recorded.then(&recording).unwrap();
    let sent = rig.headsets.send_unread(&id, HeadsetUnread::Sidetone(6));
    assert!(sent.wait().is_ok());
    let s = rig.one();
    assert!(matches!(s.sidetone, Reading::Unsupported { .. }));
    assert_eq!(
        s.last_sent.map(|l| l.what),
        Some(HeadsetUnread::Sidetone(6))
    );
    assert!(rig.recorded.finished());
}

/// The one answer of the `GameBuds`; `links` are those of the left and the right one.
fn buds(links: &str, mode: &str, wear: &str) -> String {
    format!("out 00 b0\nin b0 01 01 {links} 50 00 06 03 {mode} 00 1e {wear} 01 00 00\n")
}

#[test]
fn the_game_buds_have_two_batteries_and_noise_control() {
    let rig = Rig::new(&format!("dongle 1038 230a\n{}", buds("03 02", "02", "02")));
    let s = rig.one();
    let of = |part| {
        let all = s.peripheral.batteries.iter();
        all.clone().find(|b| b.part == part).map(|b| &b.reading)
    };
    assert_eq!(of(Part::Left), Some(&battery(percent(80), None, 0)));
    // It is in the case, where its level of 0 means nothing.
    assert_eq!(
        of(Part::Right),
        Some(&Reading::Error(ReadError::NotReported))
    );
    assert_eq!(s.power_off, read(WriteState::Confirmed(30), 0));
    assert_eq!(words(&s, Extra::NoiseControl), "Noise cancelling");
    assert_eq!(words(&s, Extra::AmbientLevel), "Medium");
    // For one earbud alone: the maker's app shows that as on, too.
    assert_eq!(words(&s, Extra::WearSensor), "On");
    assert!(rig.recorded.finished());
    let recording = format!(
        "dongle 1038 230a\n{}out 00 c5 00\n{}out 00 09\n",
        buds("03 02", "02", "02"),
        buds("03 02", "02", "00")
    );
    assert_eq!(
        rig.set(&recording, HeadsetSetting::Extra(Extra::WearSensor, 0)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
    let away = Rig::new(&format!("dongle 1038 2317\n{}", buds("02 02", "02", "01")));
    assert_eq!(away.one().state, HeadsetState::Off);
    assert!(away.recorded.finished());
}

/// The same answer with all gestures; `left` is one tap on the left earbud, over the dongle and over Bluetooth.
fn buds_with_taps(left: &str) -> String {
    let on = "in b0 01 01 03 03 50 4e 06 03 02 00 1e 01 01";
    let right = "cd cd 50 b5 b5 52 31 32 33";
    let rest = "51 b6 b6 53 34 35 36 37 38 39 3a 3b 3c 01 02";
    format!("out 00 b0\n{on} {right} {left} {rest} 00 01\n")
}

#[test]
fn a_tap_on_the_game_buds_is_read_and_changed_with_all_others_as_they_were() {
    let tap = Extra::Tap(Tap::LeftSingle);
    let before = buds_with_taps("49 49");
    let rig = Rig::new(&format!("dongle 1038 230a\n{before}"));
    let s = rig.one();
    assert_eq!(words(&s, tap), "Noise control");
    assert_eq!(words(&s, Extra::Tap(Tap::RightDouble)), "Next track");
    let sent =
        "out 00 c9 cd cd 50 b5 b5 52 31 32 33 e2 e2 51 b6 b6 53 34 35 36 37 38 39 3a 3b 3c 01 02";
    let change = |after: &str, end: &str| {
        let after = buds_with_taps(after);
        format!("dongle 1038 230a\n{before}{sent}\n{after}{end}")
    };
    let to_mute = HeadsetSetting::Extra(tap, 0xE2);
    let done = rig.set(&change("e2 e2", "out 00 09\n"), to_mute);
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    assert!(rig.recorded.finished());
    // It took it for the dongle alone: that is not what was asked for, and is not stored.
    let rig = Rig::new(&format!("dongle 1038 230a\n{before}"));
    let half = rig.set(&change("e2 49", ""), to_mute);
    assert_eq!(half, Ok(WriteOutcome::NotConfirmed));
    let s = rig.one();
    let e = s.extras.iter().find(|e| e.offer.what == tap).unwrap();
    let shown = *e.reading.value().unwrap().shown();
    assert_eq!(e.offer.words(shown), "Another one over Bluetooth");
    assert!(rig.recorded.finished());
}

#[test]
fn a_tap_that_could_not_be_put_back_is_locked_and_nothing_is_sent() {
    let tap = Extra::Tap(Tap::LeftSingle);
    for left in ["49 ea", "77 77"] {
        let recording = format!("dongle 1038 230a\n{}", buds_with_taps(left));
        let rig = Rig::new(&recording);
        let s = rig.one();
        let e = s.extras.iter().find(|e| e.offer.what == tap).unwrap();
        assert!(e.why_only_shown().unwrap().contains("SteelSeries GG first"));
        let Err(ApiError::Refused { reason }) =
            rig.set("dongle 1038 230a\n", HeadsetSetting::Extra(tap, 0xE2))
        else {
            panic!("{left}");
        };
        assert!(reason.contains("SteelSeries GG first"), "{reason}");
        assert!(rig.recorded.finished());
    }
    // It was changed on another way since it was read: the look before the change finds that.
    let before = buds_with_taps("49 49");
    let now = buds_with_taps("49 ea");
    let rig = Rig::new(&format!("dongle 1038 230a\n{before}"));
    let done = rig.set(
        &format!("dongle 1038 230a\n{now}"),
        HeadsetSetting::Extra(tap, 0xE2),
    );
    let Err(ApiError::Refused { reason }) = done else {
        panic!("{done:?}");
    };
    assert!(reason.contains("SteelSeries GG first"), "{reason}");
}

#[test]
fn an_empty_table_of_gestures_is_no_reading_and_is_never_sent_back() {
    let none = buds_with_taps("00 00").replace("cd cd 50 b5 b5 52", "00 00 00 00 00 00");
    let rig = Rig::new(&format!("dongle 1038 2317\n{none}"));
    let tap = Extra::Tap(Tap::LeftSingle);
    let s = rig.one();
    let read = s.extras.iter().find(|e| e.offer.what == tap).unwrap();
    assert_eq!(read.reading, Reading::Error(ReadError::NoReply));
    let recording = format!("dongle 1038 2317\n{none}");
    let done = rig.set(&recording, HeadsetSetting::Extra(tap, 0xE2));
    assert_ne!(done, Ok(WriteOutcome::Confirmed));
    assert!(rig.recorded.finished());
}

#[test]
fn an_arctis_pro_wireless_says_its_settings_and_takes_changes() {
    let rig = Rig::new(&format!("{PRO_ON}out 00 12 aa\n{PRO_SAYS}"));
    let s = rig.one();
    assert_eq!(s.sidetone, read(WriteState::Confirmed(6), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(120), 0));
    assert_eq!(words(&s, Extra::MuteLight), "2 of 10");
    assert_eq!(words(&s, Extra::ScreenBrightness), "10 of 10");
    assert_eq!(words(&s, Extra::ScreenOff), "5 minutes");
    assert_eq!(words(&s, Extra::StartBluetooth), "On");
    assert_eq!(words(&s, Extra::CallSound), "Lower");
    assert!(s.sends.is_none());
    assert!(rig.recorded.finished());
    let on = PRO_ON.trim_start_matches("dongle 1038 1290\n");
    let changed = |from: &str, to: &str| PRO_SAYS.replacen(from, to, 1);
    let recording = format!(
        "{PRO_ON}out 00 39 aa 03\n{on}out 00 12 aa\n{}",
        changed("in 06", "in 03")
    );
    assert_eq!(
        rig.set(&recording, HeadsetSetting::Sidetone(3)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
    let recording = format!(
        "{PRO_ON}out 00 3c aa 03\n{on}out 00 12 aa\n{}",
        changed("01 0c", "01 03")
    );
    assert_eq!(
        rig.set(&recording, HeadsetSetting::PowerOff(30)),
        Ok(WriteOutcome::Confirmed)
    );
    let recording = format!("{PRO_ON}out 00 62 aa 00\n{on}out 00 12 aa\n{PRO_SAYS}");
    assert_eq!(
        rig.set(&recording, HeadsetSetting::Extra(Extra::StartBluetooth, 0)),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert!(rig.recorded.finished());
}

// Its microphone level is in the answer that has the sidetone of its sisters.
#[test]
fn a_newer_nova_7p_has_no_sidetone_and_the_rest() {
    let flat = seven("00");
    let bands = [0, 1, 2].map(|n| format!("out 00 32 0{n}\nin 32 0{n} {flat} 00 00\n"));
    let rig = Rig::new(&format!(
        "dongle 1038 2298\nout 00 b0\nin b0 03 64 03 40 40 00 01 02 00\nout 00 a0\nin a0 1e 03 00\nout 00 20\nin 20 05 00 00\n{}",
        bands.concat()
    ));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(100), Some(false), 0)));
    assert!(matches!(s.sidetone, Reading::Unsupported { .. }));
    assert!(matches!(s.balance, Reading::Unsupported { .. }));
    assert_eq!(s.power_off, read(WriteState::Confirmed(30), 0));
    assert_eq!(words(&s, Extra::MicrophoneLevel), "5 of 7");
    assert!(rig.recorded.finished());
}
