//! The further settings of the Arctis and Logitech headsets.
//!
//! derived-upstream: the layouts and the real answers are those of `dc-protocol`, `headsets/guard/nova/tests.rs`, `guard/nine/tests.rs`,
//! `guard/logitech/tests.rs` and `guard/pro_x_2/tests.rs`, each with its source there. What is put around them is made up.

use std::fmt::Write as _;

use super::*;

const NOVA_ON: &str = "out 00 b0\nin b0 03 50 03 64 3c 00 01 02 01\n";
/// The equalizer "Flat" of a real Nova 7P Gen 2, without its head and with another gain in the first band.
pub(super) fn seven(first: &str) -> String {
    format!(
        "20 00 01 {first} 86 05 40 00 01 00 86 05 7d 00 01 00 86 05 fa 00 01 00 86 05 f4 01 01 00 86 05 \
         e8 03 01 00 86 05 d0 07 01 00 86 05 a0 0f 01 00 86 05 40 1f 01 00 86 05 80 3e 01 00 86 05"
    )
}

pub(super) fn extra(s: &HeadsetSnapshot, what: Extra) -> &ExtraReading {
    s.extras.iter().find(|e| e.offer.what == what).unwrap()
}

/// What a setting is, in words.
pub(super) fn words(s: &HeadsetSnapshot, what: Extra) -> String {
    let e = extra(s, what);
    match e.reading.value() {
        Some(WriteState::Confirmed(v)) => e.offer.words(*v),
        other => format!("{other:?} {:?}", e.reading),
    }
}

fn change(rig: &Rig, recording: &str, what: Extra, value: u8) -> Result<WriteOutcome, ApiError> {
    rig.set(recording, HeadsetSetting::Extra(what, value))
}

fn nova_seven() -> Rig {
    let flat = seven("00");
    Rig::new(&format!(
        "{NOVA}{NOVA_ON}out 00 20\nin 20 05 01 00\nout 00 a0\nin a0 1e 03 00\nout 00 32 00\nin 32 00 {flat} 00 00\n\
         out 00 32 01\nin 32 01 {flat} 00 00\nout 00 32 02\nin 32 02 {flat} 00 00\n"
    ))
}

#[test]
fn a_nova_7_says_everything_it_has_and_its_equalizers_once() {
    let rig = nova_seven();
    let s = rig.one();
    assert_eq!(words(&s, Extra::MicrophoneLevel), "5 of 7");
    assert_eq!(words(&s, Extra::MuteLight), "High");
    assert_eq!(words(&s, Extra::StartBluetooth), "On");
    assert_eq!(words(&s, Extra::CallSound), "Muted");
    for what in [
        Extra::Band(5),
        Extra::BluetoothBand(5),
        Extra::MicrophoneBand(5),
    ] {
        assert_eq!(words(&s, what), "0 dB");
        assert_eq!(
            (extra(&s, what).hertz, extra(&s, what).once),
            (Some(1000), true)
        );
    }
    assert!(!extra(&s, Extra::MuteLight).once);
    assert_eq!(s.told[0].what, Told::Microphone);
    assert_eq!(s.told[0].reading, read(1, 0));
    assert!(rig.recorded.finished());
    // A minute later it is asked the three questions that it was always asked, and no more.
    let s = rig.again(&format!(
        "{NOVA}{NOVA_ON}out 00 20\nin 20 06 01 00\nout 00 a0\nin a0 1e 00 00\n"
    ));
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(words(&s, Extra::MicrophoneLevel), "6 of 7");
    assert_eq!(words(&s, Extra::MuteLight), "Off");
    assert_eq!(
        extra(&s, Extra::Band(5)).reading,
        read(WriteState::Confirmed(120), 0)
    );
    assert!(rig.recorded.finished());
}

/// A change of the first band to +1.5 dB, after which the headset says `after`.
fn first_band(after: &str) -> String {
    let (flat, louder) = (seven("00"), seven("0f"));
    format!(
        "{NOVA}{NOVA_ON}out 00 32 00\nin 32 00 {flat} 00 00\nout 00 a7 00 01 43 75 73 74 6f 6d\nout 00 33 00 {louder}\nout 00 27\n\
         {NOVA_ON}out 00 32 00\nin 32 00 {after} 00 00\n"
    )
}

#[test]
fn a_band_of_a_nova_7_is_changed_alone_and_kept_later() {
    let rig = nova_seven();
    let done = change(&rig, &first_band(&seven("0f")), Extra::Band(0), 135);
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    let s = rig.one();
    assert_eq!(words(&s, Extra::Band(0)), "+1.5 dB");
    assert_eq!(words(&s, Extra::Band(1)), "0 dB");
    // No 09 went out with it: a slider would write its memory at each step. It goes out once, and before the app closes.
    assert!(rig.recorded.finished());
    rig.recorded.then(&format!("{NOVA}out 00 09\n")).unwrap();
    drop(rig.headsets);
    assert!(rig.recorded.finished());
}

/// Ends the service with a recording in which `09` waits, and says whether it was sent.
fn is_told_to_keep(rig: Rig) -> bool {
    rig.recorded.then(&format!("{NOVA}out 00 09\n")).unwrap();
    drop(rig.headsets);
    rig.recorded.finished()
}

/// The equalizer goes back once, and the headset then says `after`.
fn put_back(after: &str) -> String {
    let flat = seven("00");
    format!(
        "out 00 a7 00 01 43 75 73 74 6f 6d\nout 00 33 00 {flat}\nout 00 27\n{NOVA_ON}out 00 32 00\nin 32 00 {after} 00 00\n"
    )
}

/// +1.5 dB at 32 Hz, and at 64 Hz 1 dB that nobody asked for.
fn moved() -> String {
    seven("0f").replace("40 00 01 00", "40 00 01 0a")
}

#[test]
fn a_change_that_moved_something_else_is_put_back_and_not_kept() {
    let rig = nova_seven();
    let recording = first_band(&moved()) + &put_back(&seven("00"));
    let end = change(&rig, &recording, Extra::Band(0), 135);
    assert_eq!(end, Err(ApiError::ChangedMore { put_back: true }));
    assert_eq!(
        end.unwrap_err().to_string(),
        "the headset changed more than was asked. The old equalizer was put back"
    );
    let s = rig.one();
    assert_eq!(words(&s, Extra::Band(0)), "0 dB");
    assert_eq!(words(&s, Extra::Band(1)), "0 dB");
    assert!(rig.recorded.finished());
    assert!(!is_told_to_keep(rig));
}

#[test]
fn what_cannot_be_put_back_is_shown_as_it_is() {
    let rig = nova_seven();
    let recording = first_band(&moved()) + &put_back(&moved());
    let end = change(&rig, &recording, Extra::Band(0), 135);
    assert_eq!(end, Err(ApiError::ChangedMore { put_back: false }));
    let s = rig.one();
    assert_eq!(words(&s, Extra::Band(0)), "+1.5 dB");
    assert_eq!(words(&s, Extra::Band(1)), "+1 dB");
    assert!(rig.recorded.finished());
    assert!(!is_told_to_keep(rig));

    // Silent afterwards: the old bands are none that it has now, so none is shown, and the next round asks for them.
    let rig = nova_seven();
    let silent = first_band(&moved()) + &put_back("").replace("in 32 00  00 00\n", "");
    let end = change(&rig, &silent, Extra::Band(0), 135);
    assert_eq!(end, Err(ApiError::ChangedMore { put_back: false }));
    let s = rig.one();
    for n in [0, 1, 9] {
        assert_eq!(
            extra(&s, Extra::Band(n)).reading,
            Reading::Error(ReadError::NotReadYet)
        );
    }
    assert_eq!(words(&s, Extra::BluetoothBand(1)), "0 dB");
    assert!(rig.recorded.finished());
}

#[test]
fn a_band_that_waits_is_not_kept_after_a_change_that_failed() {
    let microphone = format!("{NOVA}{NOVA_ON}out 00 37 02\n{NOVA_ON}out 00 20\nin 20 05 01 00\n");
    let sidetone = format!("{NOVA}{NOVA_ON}out 00 39 02\n{NOVA_ON}out 00 20\nin 20 05 01 00\n");
    for (recording, setting) in [
        (microphone, HeadsetSetting::Extra(Extra::MicrophoneLevel, 2)),
        (sidetone, HeadsetSetting::Sidetone(2)),
    ] {
        let rig = nova_seven();
        let done = change(&rig, &first_band(&seven("0f")), Extra::Band(0), 135);
        assert_eq!(done, Ok(WriteOutcome::Confirmed));
        assert_eq!(
            rig.set(&recording, setting),
            Ok(WriteOutcome::NotConfirmed),
            "{setting:?}"
        );
        assert!(rig.recorded.finished(), "{setting:?}");
        assert!(rig.one().about_an_earlier_change().is_some(), "{setting:?}");
        assert!(!is_told_to_keep(rig), "{setting:?}");
    }
}

#[test]
fn an_earlier_change_is_spoken_of_only_while_it_may_be_lost() {
    let read = "out 00 20\nin 20 05 01 00\n";
    let failed = format!("{NOVA}{NOVA_ON}out 00 37 02\n{NOVA_ON}{read}");
    let level = |rig: &Rig, recording: &str| change(rig, recording, Extra::MicrophoneLevel, 2);
    // Nothing waited.
    let rig = nova_seven();
    assert_eq!(level(&rig, &failed), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(rig.one().about_an_earlier_change(), None);
    let waited = || {
        let rig = nova_seven();
        let done = change(&rig, &first_band(&seven("0f")), Extra::Band(0), 135);
        assert_eq!(done, Ok(WriteOutcome::Confirmed));
        assert_eq!(rig.one().about_an_earlier_change(), None);
        assert_eq!(level(&rig, &failed), Ok(WriteOutcome::NotConfirmed));
        assert!(rig.one().may_lose);
        rig
    };
    // A later change that is confirmed has everything stored.
    let rig = waited();
    let stored = failed.replace("in 20 05", "in 20 02") + "out 00 09\n";
    assert_eq!(level(&rig, &stored), Ok(WriteOutcome::Confirmed));
    assert!(!rig.one().may_lose);
    // Once it was off, it has what it kept.
    let rig = waited();
    let off = rig.again(&format!("{NOVA}out 00 b0\nin b0 02 50 03 64 3c\n"));
    assert_eq!(off.state, HeadsetState::Off);
    assert!(off.may_lose);
    let flat = seven("00");
    let s = rig.again(&format!(
        "{NOVA}{NOVA_ON}{read}out 00 a0\nin a0 1e 03 00\nout 00 32 00\nin 32 00 {flat} 00 00\n\
         out 00 32 01\nin 32 01 {flat} 00 00\nout 00 32 02\nin 32 02 {flat} 00 00\n"
    ));
    assert_eq!(s.state, HeadsetState::On);
    assert!(!s.may_lose);
    assert_eq!(words(&s, Extra::Band(0)), "0 dB");
}

#[test]
fn nothing_goes_to_a_nova_7_that_is_off_and_no_value_between_two_steps() {
    let rig = nova_seven();
    let off = format!("{NOVA}out 00 b0\nin b0 02 50 03 64 3c\n");
    assert_eq!(
        change(&rig, &off, Extra::Band(0), 130),
        Err(ApiError::NotConnected)
    );
    assert!(matches!(
        change(&rig, NOVA, Extra::Band(0), 131),
        Err(ApiError::InvalidValue { .. })
    ));
}

#[test]
fn the_microphone_of_a_nova_7_is_changed_and_kept_at_once() {
    let rig = nova_seven();
    let recording =
        format!("{NOVA}{NOVA_ON}out 00 37 02\n{NOVA_ON}out 00 20\nin 20 02 01 00\nout 00 09\n");
    let done = change(&rig, &recording, Extra::MicrophoneLevel, 2);
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    assert!(rig.recorded.finished());
    // Silence is not offered.
    assert!(change(&rig, NOVA, Extra::MicrophoneLevel, 0).is_err());
}

const PRO: &str = "dongle 1038 12e0\n";
const PRO_ON: &str = "out 06 b0\nin 06 b0 01 02 01 02 08 06 05 01 02 0a 05 00 08 08\n";

/// observed: the answer of a real Nova Pro Wireless (12E0) to `20`, firmware not recorded, Linux, 2026: loteran/Arctis-Sound-Manager cf5ece8
/// `tests/test_settings_readback.py` L138-L141; the preset (0 there) and the first band can be others here.
fn pro_audio(preset: &str, first: &str, aux: &str) -> String {
    format!(
        "out 06 20\nin 06 20 00 15 02 00 {preset} {first} 14 14 00 00 00 00 00 00 00 08 00 01 4b 64 64 00 {aux} 00\n"
    )
}

fn nova_pro() -> Rig {
    Rig::new(&format!(
        "{PRO}{PRO_ON}{}{PRO_ON}out 06 80\nin 06 80 05 0a 03 01 00 00\n",
        pro_audio("00", "14", "64")
    ))
}

#[test]
fn a_nova_pro_wireless_says_everything_it_has() {
    let rig = nova_pro();
    let s = rig.one();
    for (what, expected) in [
        (Extra::MicrophoneLevel, "8 of 10"),
        (Extra::Preset, "Flat"),
        (Extra::Band(0), "0 dB"),
        (Extra::Band(9), "-10 dB"),
        (Extra::LineOut, "Speakers"),
        (Extra::StreamMain, "100 of 100"),
        (Extra::StreamAux, "100 of 100"),
        (Extra::StreamMicrophone, "0 of 100"),
        (Extra::StartBluetooth, "On"),
        (Extra::CallSound, "Muted"),
        (Extra::MuteLight, "10 of 10"),
        (Extra::ScreenOff, "30 minutes"),
        (Extra::ScreenBrightness, "10 of 10"),
        (Extra::HomeScreen, "Simple"),
    ] {
        assert_eq!(words(&s, what), expected, "{what:?}");
    }
    let told: Vec<String> = s
        .told
        .iter()
        .map(|t| t.what.words(*t.reading.value().unwrap()))
        .collect();
    assert_eq!(told, ["Noise cancelling", "5 of 10", "Muted", "High"]);
    assert!(rig.recorded.finished());
}

#[test]
fn a_nova_pro_wireless_changes_a_preset_a_band_and_a_share() {
    let rig = nova_pro();
    let preset = format!(
        "{PRO}{PRO_ON}out 06 2e 04\n{PRO_ON}{}out 06 09\n",
        pro_audio("04", "14", "64")
    );
    assert_eq!(
        change(&rig, &preset, Extra::Preset, 4),
        Ok(WriteOutcome::Confirmed)
    );
    let band = format!(
        "{PRO}{PRO_ON}{}out 06 33 1a 14 14 00 00 00 00 00 00 00\n{PRO_ON}{}",
        pro_audio("04", "14", "64"),
        pro_audio("04", "1a", "64")
    );
    assert_eq!(
        change(&rig, &band, Extra::Band(0), 26),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(words(&rig.one(), Extra::Band(0)), "+3 dB");
    // The other shares go back as they were read. The base keeps its old one here.
    let share = format!(
        "{PRO}{PRO_ON}{0}out 06 47 64 64 28 00\n{PRO_ON}{0}",
        pro_audio("04", "1a", "64")
    );
    assert_eq!(
        change(&rig, &share, Extra::StreamAux, 40),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert!(rig.recorded.finished());
}

/// observed: the equalizer "Focus" of a real Nova 5 (dc-protocol, `FIVE_FOCUS`), its microphone and the rest.
fn five_audio(microphone: &str) -> String {
    format!(
        "out 00 20\nin 20 20 00 04 0a 86 05 40 00 01 0d 86 05 7d 00 01 12 86 05 fa 00 01 0d 86 05 f4 01 01 0f 86 05 e8 03 01 1c 86 05 \
         d0 07 01 20 86 05 a0 0f 01 0d 86 05 40 1f 01 14 86 05 80 3e 01 14 86 05 {microphone} 00 01\n"
    )
}

#[test]
fn a_nova_5_has_its_own_gains_and_needs_no_command_to_keep_them() {
    let five = "dongle 1038 2232\n";
    let on = "out 00 b0\nin b0 03 00 4c 03 64 64 00\n";
    let rig = Rig::new(&format!(
        "{five}{on}{}out 00 a0\nin a0 1e 04 00 00\nout 00 22\n",
        five_audio("0f")
    ));
    let s = rig.one();
    assert_eq!(words(&s, Extra::Band(0)), "-5 dB");
    assert_eq!(words(&s, Extra::Band(6)), "+6 dB");
    assert_eq!(words(&s, Extra::MuteLight), "Medium");
    // No answer for the other equalizer, and no second question for it.
    assert_eq!(
        extra(&s, Extra::BluetoothBand(9)).reading,
        Reading::Error(ReadError::NoReply)
    );
    assert!(rig.recorded.finished());
    let recording = format!("{five}{on}out 00 37 03\n{on}{}", five_audio("03"));
    assert_eq!(
        change(&rig, &recording, Extra::MicrophoneLevel, 3),
        Ok(WriteOutcome::Confirmed)
    );
    // A minute later only its battery and the balance: asking often made a real one crackle.
    let s = rig.again(&format!("{five}{on}"));
    assert_eq!(s.asked, Asked::SettingsOnce);
    assert_eq!(words(&s, Extra::Band(6)), "+6 dB");
    assert_eq!(s.state, HeadsetState::On);
    assert!(rig.recorded.finished());
    // The equalizer for Bluetooth is only shown: one source alone says how it is changed.
    assert!(extra(&s, Extra::BluetoothBand(0)).only_shown.is_some());
    assert_eq!(extra(&s, Extra::Band(0)).only_shown, None);
    let refused = change(&rig, five, Extra::BluetoothBand(0), 20);
    assert!(
        matches!(refused, Err(ApiError::Refused { reason }) if reason.contains("only shown")),
        "{refused:?}"
    );
    drop(rig.headsets);
    assert!(rig.recorded.finished());
}

#[test]
fn an_arctis_9_is_read_once_and_changed() {
    let nine = "dongle 1038 12c2\n";
    let on = "out 00 20\nin aa 01 0f 20 03 00 f8 01 ee 64 64 01\n";
    let known = "out 00 10\nin 01 01 02 00\n";
    let level = "out 00 16\nin ee 00 00 00\n";
    let timer = "out 00 14\nin 07 08 00 00\n";
    let round = format!("{nine}{on}{known}{level}{known}{timer}");
    let rig = Rig::new(&format!("{round}{NINE_MORE}"));
    let s = rig.one();
    for (what, expected) in [
        (Extra::MicrophoneLevel, "-6 dB"),
        (Extra::Surround, "On"),
        (Extra::Preset, "Smiley"),
        (Extra::Band(0), "+3 dB"),
        (Extra::Band(1), "0 dB"),
    ] {
        assert_eq!(words(&s, what), expected, "{what:?}");
    }
    assert_eq!(extra(&s, Extra::Band(0)).hertz, Some(31));
    assert!(
        s.about_its_base()
            .unwrap()
            .contains("until the base loses power")
    );
    rig.again(&round);
    assert!(rig.recorded.finished());

    let gains = |first: &str| format!("{first} {}", "00 ".repeat(36));
    let recording = format!(
        "{nine}{known}{on}out 00 13\nin {} 00 00\nout 00 03 00 {}\n{on}out 00 13\nin {} 00 00\n",
        gains("00 00 80 01"),
        gains("00 00 c0 ff"),
        gains("00 00 c0 ff")
    );
    // Half a decibel below 0.
    assert_eq!(
        change(&rig, &recording, Extra::Band(0), 19),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(words(&rig.one(), Extra::Band(0)), "-0.5 dB");
    assert!(rig.recorded.finished());
}

const G933_FIND: &str = "
out 11 ff 00 0d 83 10
in 11 ff 00 0d 06 00 01 00
out 11 ff 06 0d
in 11 ff 06 0d 0a 0c 01 00 00 00
out 11 ff 06 1d 00
in 11 ff 06 1d 00 00 20 00 40 00 7d 00 fa 01 f4 03 e8 07 d0 00
out 11 ff 06 1d 07
in 11 ff 06 1d 07 0f a0 1f 40 3e 80 00 00 00 00 00 00 00 00 00
out 11 ff 06 2d 00
in 11 ff 06 2d 00 00 01 02 04 05 04 04 02 01 00
out 11 ff 00 0d 80 70
in 11 ff 00 0d 04 00 03 00
out 11 ff 04 0d
in 11 ff 04 0d 02 00 01 00 03 00
out 11 ff 04 1d 00
in 11 ff 04 1d 00 00 02 02 00 00
out 11 ff 04 2d 00 00
in 11 ff 04 2d 00 00 00 00 00 00 00 00
out 11 ff 04 2d 00 01
in 11 ff 04 2d 00 01 00 01 00 00 00 00
out 11 ff 04 1d 01
in 11 ff 04 1d 01 00 01 01 00 00
out 11 ff 04 2d 01 00
in 11 ff 04 2d 01 00 00 03 c0 05 00 06
out 11 ff 04 ed 01 00
in 11 ff 04 ed 01 00 00 00 00 00 00 13 88 64
out 11 ff 04 ed 00 00
in 11 ff 04 ed 00 01 ff 00 00 00 00 00 00 00
";

#[test]
fn a_g933_has_its_equalizer_and_its_lights() {
    let rig = Rig::new(&format!("{G933}{G933_FEATURES}{G933_READ}{G933_FIND}"));
    let s = rig.one();
    assert_eq!(words(&s, Extra::Band(5)), "+5 dB");
    assert_eq!(extra(&s, Extra::Band(9)).hertz, Some(16_000));
    assert_eq!(words(&s, Extra::SideLight), "All colours in turn");
    assert_eq!(words(&s, Extra::LogoLight), "Red");
    rig.again(&format!("{G933}{G933_READ}"));
    assert!(rig.recorded.finished());
    let on = "out 11 ff 08 0d\nin 11 ff 08 0d 0e 72 01 00\n";
    let gains = "00 00 01 02 04 fd 04 04 02 01";
    let recording = format!(
        "{G933}{on}out 11 ff 06 2d 00\nin 11 ff 06 2d 00 00 01 02 04 05 04 04 02 01 00\nout 11 ff 06 3d 02 {gains}\n\
         in 11 ff 06 3d 02 {gains}\nout 11 ff 06 2d 00\nin 11 ff 06 2d {gains} 00\n"
    );
    assert_eq!(
        change(&rig, &recording, Extra::Band(5), 9),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(words(&rig.one(), Extra::Band(5)), "-3 dB");
    let dark = format!(
        "{G933}{on}out 11 ff 04 3d 00 00 00 00 00 00 00 00 00 00 00 00 01\nin 11 ff 04 3d 00\n\
         out 11 ff 04 ed 00 00\nin 11 ff 04 ed 00 00 00 00 00\n"
    );
    assert_eq!(
        change(&rig, &dark, Extra::LogoLight, 0),
        Ok(WriteOutcome::Confirmed)
    );
    // The strips of this one have no single colour.
    let none = format!("{G933}{on}");
    assert!(matches!(
        change(&rig, &none, Extra::SideLight, 1),
        Err(ApiError::Refused { .. })
    ));
    assert!(rig.recorded.finished());
}

/// An answer of the headset behind the dongle, to function `f` of the equalizer.
fn from_pro_x_2(f: &str, about: &str) -> String {
    let n = about.split_whitespace().count().saturating_add(3);
    format!(
        "in 51 {:02x} 00 03 10 00 {n:02x} 00 09 {f} {about}\n",
        n.saturating_add(5)
    )
}

#[test]
fn a_pro_x_2_gets_five_frames_for_one_band() {
    let bands = |first: &str| {
        format!("80 05 00 50 {first} 02 00 f0 ff 02 02 ee 04 02 08 98 03 02 19 c8 02 02")
    };
    let ask = "out 51 09 00 03 1d 00 04 00 09 1d 00\n";
    let settings = "out 51 08 00 03 1d 00 03 00 07 0d
in 51 0b 00 03 10 00 06 00 07 0d 01 01 00
out 51 08 00 03 1d 00 03 00 06 0d
in 51 09 00 03 10 00 04 00 06 0d 0a
";
    let rig = Rig::new(&format!(
        "{PRO_X_2}{settings}out 51 0a 00 03 1d 00 05 00 00 0d 06 36\nin 51 0b 00 03 10 00 06 00 00 0d 09 00 01\n{ask}{}",
        from_pro_x_2("1d", &bands("00"))
    ));
    let s = rig.one();
    assert_eq!(words(&s, Extra::Band(0)), "0 dB");
    assert_eq!(words(&s, Extra::Band(2)), "+4 dB");
    assert_eq!(extra(&s, Extra::Band(4)).hertz, Some(6600));
    assert!(rig.recorded.finished());
    // -1 -1 4 3 2, for now and for after it was switched off.
    let model = dc_protocol::headsets::models::find(0x046D, 0x0AF7).unwrap();
    let place = dc_protocol::headsets::guard::Feature {
        id: 0x0636,
        index: 9,
        version: 1,
    };
    let sent = |ask| {
        let frames =
            dc_protocol::headsets::guard::pro_x_2::encode(model, ask, Some(place)).unwrap();
        assert_eq!(frames.len(), 5);
        let mut out = String::new();
        for frame in &frames {
            out.push_str("out");
            for byte in frame.bytes() {
                write!(out, " {byte:02x}").unwrap();
            }
            out.push('\n');
        }
        out
    };
    let gains = [-1, -1, 4, 3, 2];
    let recording = format!(
        "dongle 046d 0af7\nout 51 03 00 03 0d\nin 51 08 00 03 0d 03 7a 00 01 01\nout 51 08 00 03 1d 00 03 00 04 0d\n\
         in 51 0b 00 03 10 00 06 00 04 0d 3b 3b 00\n{ask}{}{}{}{}{}{ask}{}",
        from_pro_x_2("1d", &bands("00")),
        sent(dc_protocol::headsets::guard::pro_x_2::Ask::Use(gains)),
        from_pro_x_2("2d", ""),
        sent(dc_protocol::headsets::guard::pro_x_2::Ask::Keep(gains)),
        from_pro_x_2("2d", ""),
        from_pro_x_2("1d", &bands("ff"))
    );
    assert_eq!(
        change(&rig, &recording, Extra::Band(0), 11),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
}
