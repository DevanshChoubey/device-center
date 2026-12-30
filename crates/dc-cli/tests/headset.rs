//! `dcx headset` on recordings, run as a process.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::process::{Command, Output, Stdio};

/// Runs `dcx --replay <recording> headset <args>`, with the id key in a temporary directory.
fn dcx(recording: &str, args: &[&str]) -> (i32, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("headset.txt");
    std::fs::write(&path, recording).unwrap();
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .env("XDG_DATA_HOME", dir.path().join("data"))
        .env("HOME", dir.path())
        .env("APPDATA", dir.path().join("data"))
        .env("TZ", "UTC")
        .arg("--replay")
        .arg(&path)
        .arg("headset")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        status.code().unwrap(),
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

// derived-upstream: the layout of docs/headset-id-audit.md, "Frames": a Nova 7 Gen 2 at 80 %, sidetone 1,
// 30 minutes.
const NOVA: &str = "dongle 1038 227e
out 00 b0
in b0 03 50 03 64 3c 00 00 00 00
out 00 20
in 20 07 01 00
out 00 a0
in a0 1e 03 00
out 00 32 00
in 32 00 20 00 01 0f 86 05 40 00 01 00 86 05 7d 00 01 00 86 05 fa 00 01 00 86 05 f4 01 01 00 86 05 e8 03 01 00 86 05 d0 07 01 00 86 05 a0 0f 01 00 86 05 40 1f 01 00 86 05 80 3e 01 00 86 05 00 00
out 00 32 01
out 00 32 02
";
const NAME: &str = "SteelSeries Arctis Nova 7 Gen 2";
const ON: &str = "out 00 b0\nin b0 03 50 03 64 3c\n";

#[test]
fn list_and_status_show_what_the_headset_said() {
    let (code, out, _) = dcx(NOVA, &["list"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(NAME) && out.contains("  on  80%  read "),
        "{out}"
    );
    let (code, out, _) = dcx(NOVA, &["status", NAME]);
    assert_eq!(code, 0);
    for text in [
        "80%  read ",
        "1 of 3  read ",
        "off or 1 to 3",
        "after 30 minutes  read ",
        "minutes: never, 1, 5, 10, 15, 30, 45, 60, 75, 90",
        "game 100%, chat 60%  read ",
        "7 of 7  read ",
        "decibels: -12, -11.5 and so on to 12",
        "set on the headset itself",
        "nobody has tried the microphone level, the light, Bluetooth and the equalizers on this model yet.",
    ] {
        assert!(out.contains(text), "{text}: {out}");
    }
}

#[test]
fn set_waits_for_the_headset() {
    let set = |says: &str, kept: &str| {
        let recording =
            format!("{NOVA}{ON}out 00 39 03\n{ON}out 00 20\nin 20 07 {says} 00\n{kept}");
        dcx(&recording, &["set", NAME, "sidetone", "3"])
    };
    let (code, out, _) = set("03", "out 00 09\n");
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"));
    let (code, out, _) = set("01", "");
    assert_eq!(code, 3);
    assert!(
        out.starts_with(
            "Not confirmed by the headset. Its sidetone: 1 of 3 (change to 3 of 3 not confirmed)"
        ),
        "{out}"
    );
}

// The layout of the equalizer: dc-protocol, `headsets/guard/nova/tests.rs`.
#[test]
fn a_band_is_shown_with_its_frequency_and_set_in_decibels() {
    let (_, out, _) = dcx(NOVA, &["status", NAME]);
    let band = |n: &str| {
        out.lines()
            .map(str::trim_start)
            .find(|l| l.starts_with(n))
            .unwrap()
            .to_owned()
    };
    assert!(band("Equalizer band 1 ").contains("+1.5 dB"), "{out}");
    assert!(band("Equalizer band 1 ").ends_with(" at 32 Hz"), "{out}");
    assert!(band("Equalizer band 10").ends_with(" at 16000 Hz"), "{out}");
    let read = NOVA.lines().nth(8).unwrap();
    let louder = read.replace("80 3e 01 00", "80 3e 01 e2");
    let bands = louder
        .trim_start_matches("in 32 00 ")
        .trim_end_matches(" 00 00");
    let recording = format!(
        "{NOVA}{ON}out 00 32 00\n{read}\nout 00 a7 00 01 43 75 73 74 6f 6d\nout 00 33 00 {bands}\nout 00 27\n{ON}out 00 32 00\n\
         {louder}\nout 00 09\n"
    );
    let (code, out, err) = dcx(&recording, &["set", NAME, "band", "10", "-3"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");
    let (code, _, err) = dcx(NOVA, &["set", NAME, "band", "1", "13"]);
    assert_eq!(code, 2);
    assert!(err.contains("Give decibels: -12, -11.5"), "{err}");
    let (code, _, _) = dcx(NOVA, &["set", NAME, "band", "11", "1"]);
    assert_eq!(code, 2);
}

// The headset moves 8 kHz, too, and gets its old bands back.
#[test]
fn a_change_that_moved_more_says_so_and_what_became_of_the_old_bands() {
    let read = NOVA.lines().nth(8).unwrap();
    let send = |answer: &str| {
        let bands = answer
            .trim_start_matches("in 32 00 ")
            .trim_end_matches(" 00 00");
        format!(
            "out 00 a7 00 01 43 75 73 74 6f 6d\nout 00 33 00 {bands}\nout 00 27\n{ON}out 00 32 00\n"
        )
    };
    let wanted = read.replace("80 3e 01 00", "80 3e 01 e2");
    let moved = wanted.replace("40 1f 01 00", "40 1f 01 0a");
    let recording = |after: &str| {
        format!(
            "{NOVA}{ON}out 00 32 00\n{read}\n{}{moved}\n{}{after}\n",
            send(&wanted),
            send(read)
        )
    };
    for (after, end) in [
        (read, "The old equalizer was put back."),
        (moved.as_str(), "The old equalizer could not be put back."),
    ] {
        let (code, out, err) = dcx(&recording(after), &["set", NAME, "band", "10", "-3"]);
        assert_eq!((code, out.as_str()), (1, ""));
        assert_eq!(
            err,
            format!("The headset changed more than was asked. {end}\n")
        );
    }
}

// observed: the bands are dc-protocol's `FIVE_FOCUS`, of a real Nova 5; the same are made up for Bluetooth.
#[test]
fn the_bluetooth_equalizer_of_a_nova_5_is_shown_and_not_set() {
    let bands = "0a 86 05 40 00 01 0d 86 05 7d 00 01 12 86 05 fa 00 01 0d 86 05 f4 01 01 0f 86 05 e8 03 01 1c 86 05 d0 07 01 20 86 05 \
                 a0 0f 01 0d 86 05 40 1f 01 14 86 05 80 3e 01 14 86 05";
    let five = format!(
        "dongle 1038 2232\nout 00 b0\nin b0 03 00 4c 03 64 64 00\nout 00 20\nin 20 20 00 04 {bands} 0f 00 01\nout 00 a0\n\
         in a0 1e 04 00 00\nout 00 22\nin 22 20 00 04 {bands} 00\n"
    );
    let name = "SteelSeries Arctis Nova 5 or 5X";
    let why = "is only shown on this headset, because one source alone says how it is changed";
    let (_, out, err) = dcx(&five, &["status", name]);
    assert!(
        out.contains("Bluetooth equalizer band 1") && out.contains(why),
        "{out}{err}"
    );
    for decibels in ["-3", "loud"] {
        let (code, _, err) = dcx(&five, &["set", name, "bluetooth-band", "1", decibels]);
        assert_eq!(code, 1);
        assert_eq!(err, format!("It {why}.\n"));
    }
    // It can be tried, by a person at a terminal only.
    let (code, out, _) = dcx(&five, &["try", name]);
    assert_eq!(code, 0);
    assert!(
        out.contains("not confirmed by a second source") && out.contains("start` tries it"),
        "{out}"
    );
    let (code, _, err) = dcx(&five, &["try", name, "start"]);
    assert_eq!(code, 2);
    assert!(err.contains("nothing was sent"), "{err}");
    for step in ["put-back", "leave", "close"] {
        assert_eq!(dcx(&five, &["try", name, step]).0, 1, "{step}");
    }
}

#[test]
fn a_wrong_value_or_name_or_model_is_said_and_nothing_is_sent() {
    // Nothing is in the recording after the first reading, so a write would fail.
    let (code, _, err) = dcx(NOVA, &["set", NAME, "power-off", "17"]);
    assert_eq!(code, 2);
    assert!(err.contains("Give never, 1, 5, 10"), "{err}");
    let (code, _, err) = dcx(NOVA, &["set", NAME, "sidetone", "4"]);
    assert_eq!(code, 2);
    assert!(err.contains("Give off or 1 to 3."), "{err}");
    let (code, _, err) = dcx(NOVA, &["set", NAME, "sidetone", "loud"]);
    assert_eq!(code, 2);
    assert!(err.contains("give \"off\" or a number"), "{err}");
    let (code, _, err) = dcx(NOVA, &["status", "Other"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("No headset matches \"Other\""), "{err}");

    let old = "dongle 1038 2202\nout 00 b0\nin b0 03 02 03 64 64\n";
    let name = "SteelSeries Arctis Nova 7 or 7X";
    let (code, _, err) = dcx(old, &["set", name, "sidetone", "off"]);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "This headset does not say what it is set to, so a change could not be checked.\n"
    );
    let (_, out, _) = dcx(old, &["list"]);
    assert!(
        out.contains("  on  normal  read ") && !out.contains("50%"),
        "{out}"
    );
}

#[test]
fn a_headset_that_is_off_has_no_battery_and_no_access_says_what_to_do() {
    let (code, out, _) = dcx("dongle 1038 227e\nout 00 b0\nin b0 01 00 00\n", &["list"]);
    assert_eq!(code, 0);
    assert!(out.contains("off or out of reach  —"), "{out}");
    assert!(!out.contains('%'), "{out}");
    let (code, out, err) = dcx("dongle 1038 227e\ndenied\n", &["list"]);
    assert_eq!(code, 1);
    assert!(out.contains("no access"), "{out}");
    assert!(
        err.contains("Unplug the dongle and plug it in again."),
        "{err}"
    );
}

#[test]
fn what_is_no_recording_is_refused() {
    let (code, _, err) = dcx("hello\n", &["list"]);
    assert_eq!(
        (code, err.as_str()),
        (2, "This is not a headset recording.\n")
    );
}

// derived-upstream: the frames of docs/headset-id-audit.md, "Audeze Maxwell": 83 %, sidetone on at 5, 15
// minutes, preset 3, the limiter on.
const MAXWELL: &str = "dongle 3329 4b19
out 06 07 80 05 5a 03 00 d6 0c 00
in 07 09 80 05 5d 05 00 d6 0c 00 00 53
out 06 08 80 05 5a 04 00 83 2c 07 00
in 07 0a 80 05 5b 06 00 83 2c 00 07 00 01
out 06 08 80 05 5a 04 00 01 09 2c 00
in 07 0a 80 05 5b 06 00 01 09 2c 00 00 05
out 06 08 80 05 5a 04 00 83 2c 01 00
in 07 11 80 05 5b 0d 00 83 2c 00 01 00 01 00 84 03 01 00 84 03
out 06 08 80 05 5a 04 00 01 09 00 00
in 07 0a 80 05 5b 06 00 01 09 00 00 00 03
out 06 08 80 05 5a 04 00 01 09 28 00
in 07 0a 80 05 5b 06 00 01 09 28 00 00 88
out 06 08 80 05 5a 04 00 01 09 24 00
in 07 0a 80 05 5b 06 00 01 09 24 00 00 02
out 06 08 80 05 5a 04 00 01 09 20 00
in 07 0a 80 05 5b 06 00 01 09 20 00 00 07
";

#[test]
fn a_maxwell_shows_its_presets_and_selects_one() {
    let (code, out, _) = dcx(MAXWELL, &["status", "Audeze Maxwell"]);
    assert_eq!(code, 0, "{out}");
    for text in [
        "83%  read ",
        "5 of 31  read ",
        "after 15 minutes  read ",
        "3 Bass Boost  read ",
        "1 Audeze, 2 Treble Boost, 3 Bass Boost",
        "on  read ",
        "high  read ",
        "off, low, high",
        "7 of 15  read ",
    ] {
        assert!(out.contains(text), "{text}: {out}");
    }
    let select = |says: &str| {
        let recording = format!(
            "{MAXWELL}out 06 07 80 05 5a 03 00 d6 0c 00
in 07 09 80 05 5d 05 00 d6 0c 00 00 53
out 06 09 80 05 5a 05 00 00 09 00 00 05
in 07 09 80 05 5b 05 00 00 09 00 00 00
out 06 08 80 05 5a 04 00 01 09 00 00
in 07 0a 80 05 5b 06 00 01 09 00 00 00 {says}
"
        );
        dcx(&recording, &["set", "Audeze Maxwell", "equalizer", "5"])
    };
    assert_eq!(select("05").0, 0);
    let (code, out, _) = select("03");
    assert_ne!(code, 0);
    assert!(out.contains("Its equalizer preset: 3 Bass Boost"), "{out}");
    let (code, _, err) = dcx(MAXWELL, &["set", "Audeze Maxwell", "noise-filter", "loud"]);
    assert_ne!(code, 0);
    assert!(err.contains("Give off, low, high."), "{err}");
    let (code, _, err) = dcx(NOVA, &["set", NAME, "noise-filter", "low"]);
    assert_ne!(code, 0);
    assert!(err.contains("does not have this setting"), "{err}");
    // Eleven is no preset, and nothing is sent.
    let (code, _, err) = dcx(MAXWELL, &["set", "Audeze Maxwell", "equalizer", "11"]);
    assert_ne!(code, 0);
    assert!(err.contains("Give 1 to 10."), "{err}");
}

#[test]
fn a_setting_of_another_headset_is_refused_in_words() {
    for (name, value) in [
        ("balance", "even"),
        ("noise-control", "off"),
        ("voice-prompts", "on"),
        ("power-saving", "on"),
    ] {
        let (code, _, err) = dcx(NOVA, &["set", NAME, name, value]);
        assert_ne!(code, 0);
        assert!(err.contains("does not have this setting"), "{name}: {err}");
    }
}

#[test]
fn send_never_says_that_the_headset_has_it() {
    let is_on = "out 00 b0\nin b0 03 02 03 64 64\n";
    let old = format!("dongle 1038 220e\n{is_on}{is_on}out 00 a3 1e\n{is_on}out 00 09\n");
    let name = "SteelSeries Arctis 7+";
    let (code, out, _) = dcx(&old, &["send", name]);
    assert_eq!(code, 0);
    assert!(
        out.contains("sidetone: off, low, medium, high\npower-off: never, 10, 30, 60, 90"),
        "{out}"
    );
    let (code, out, err) = dcx(&old, &["send", name, "power-off", "30", "--keep"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.contains(
            "Sent: switch off after 30 minutes. The headset does not say whether it took it."
        ),
        "{out}"
    );
    assert!(out.contains("Sent: keep what it has now."), "{out}");
    let (code, _, err) = dcx(&old, &["send", name, "sidetone", "loud"]);
    assert_eq!(code, 2);
    assert!(err.contains("Give off, low, medium, high."), "{err}");
    let (code, _, err) = dcx(NOVA, &["send", NAME, "power-off", "30"]);
    assert_eq!(code, 1);
    assert!(err.contains("status"), "{err}");
}

// derived-doc: `33` and 24 plus two for each decibel, the sources in the audit.
#[test]
fn ten_bands_are_sent_together_and_never_called_what_the_headset_has() {
    let is_on = "out 00 b0\nin b0 03 02 03 64 64\n";
    let plus = format!("dongle 1038 220e\n{is_on}{is_on}out 00 33 12 1c 18 18 18 18 15 18 1a 30\n");
    let name = "SteelSeries Arctis 7+";
    let (_, out, _) = dcx(&plus, &["send", name]);
    assert!(
        out.contains("equalizer: ten gains from -12 to 12 dB in steps of 0.5"),
        "{out}"
    );
    let gains = "-3,+2,0,0,0,0,-1.5,0,1,12";
    let (code, out, err) = dcx(&plus, &["send", name, "equalizer", gains]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        out,
        "Sent: -3, +2, 0, 0, 0, 0, -1.5, 0, +1, +12 dB. The headset does not say whether it took it.\n"
    );
    // Not ten of them, too loud, between two steps, and no number.
    let nine = "0,0,0,0,0,0,0,0,0";
    for wrong in [
        nine.to_owned(),
        format!("{nine},12.5"),
        format!("{nine},0.2"),
        format!("{nine},loud"),
        format!("{nine},0,0"),
    ] {
        let (code, _, err) = dcx(&plus, &["send", name, "equalizer", &wrong]);
        assert_eq!(code, 2, "{wrong}");
        assert!(err.contains("Give ten gains from -12 to 12 dB"), "{err}");
    }
    // The sources differ on the first Nova 7.
    let old = "dongle 1038 2202\nout 00 b0\nin b0 03 02 03 64 64\n";
    let seven = "SteelSeries Arctis Nova 7 or 7X";
    let (_, out, _) = dcx(old, &["send", seven]);
    assert!(!out.contains("equalizer"), "{out}");
    let (code, _, err) = dcx(old, &["send", seven, "equalizer", gains]);
    assert_eq!(
        (code, err.as_str()),
        (2, "This cannot be sent to this headset.\n")
    );
}

// The layout of its answers: `dc-api`, `headsets/tests/latest.rs`.
#[test]
fn a_nova_pro_omni_is_read_and_the_rest_is_sent() {
    let status = "out 01 b0\nin 01 b0 01 02 01 02 57 40 05 01 02 0a 03 00 08 08 02 00\n";
    let screen = "out 01 80\nin 01 80 05 0a 00 01 00 00 00 00 01 02\n";
    let name = "SteelSeries Arctis Nova Pro Omni";
    let read = format!("dongle 1038 2290\n{status}{screen}");
    let (code, out, _) = dcx(&read, &["status", name]);
    assert_eq!(code, 0);
    let words = out.split_whitespace().collect::<Vec<_>>().join(" ");
    for line in [
        "Noise cancelling level medium",
        "Battery in the base 64 %",
        "Screen goes dark 30 minutes",
    ] {
        assert!(words.contains(line), "{line}: {out}");
    }
    let (code, out, _) = dcx(&read, &["send", name]);
    assert_eq!(code, 0);
    assert!(
        out.contains(
            "sidetone: off, low, medium, high\nmicrophone-level: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10\nnoise-filter: off, low, medium, high\n\
             line-out: speakers, stream"
        ),
        "{out}"
    );
    let sent = format!("{read}{status}out 01 3c 01 03\n");
    let (code, out, err) = dcx(&sent, &["send", name, "noise-filter", "high"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("Sent: noise filter: high."), "{out}");
    let changed = format!(
        "{read}{status}out 01 b8 03\n{}out 01 09\n",
        status.replace("08 08 02", "08 08 03")
    );
    let (code, out, err) = dcx(&changed, &["set", name, "cancelling-level", "high"]);
    assert_eq!((code, out.trim(), err.as_str()), (0, "Confirmed", ""));
}

// derived-upstream: `Sapd/HeadsetControl` 580e62d, `logitech_astro_a50.hpp`: 88 %, and the balance even. Its base answers the
// same while the headset is off.
#[test]
fn a_base_that_cannot_tell_is_never_said_to_be_on() {
    let zeros = " 00".repeat(58);
    let five = format!(
        "dongle 046d 0b1c\nout 02 0c 03 00 06 0c{zeros}\nin 02 0c 06 00 06 00 58 58 00\n\
         out 02 0c 03 00 0a 0c{zeros}\nin 02 0c 04 00 0a 0c 06\n"
    );
    let (code, out, _) = dcx(&five, &["status", "Astro A50 (generation 5)"]);
    assert_eq!(code, 0, "{out}");
    for text in [
        "its base answers",
        "88%",
        "may be off",
        "does not say whether the headset is on",
    ] {
        assert!(out.contains(text), "{text}: {out}");
    }
}

// derived-upstream: Sapd/HeadsetControl 17fc34f, corsair_virtuoso_xt.hpp, battery and asleep status.
#[test]
fn virtuoso_prints_the_pop_warning_before_it_can_change_a_setting() {
    let xt = "dongle 1b1c 0a64\nout 02 09 02 0f\nin 01 00 02 05 00 00\n";
    let name = "Corsair Virtuoso RGB Wireless XT";
    let (code, out, err) = dcx(xt, &["set", name, "sidetone", "35"]);
    assert_eq!(code, 2, "{err}");
    assert!(out.contains("short pop"), "{out}");
    assert!(err.contains("--allow-pop"), "{err}");
    assert!(!out.contains("Confirmed"), "{out}");
}

#[test]
fn virtuoso_status_reports_missing_settings_without_a_default() {
    let xt = "dongle 1b1c 0a64\nout 02 09 02 0f\nin 01 00 02 05 00 00\n";
    let (code, out, err) = dcx(xt, &["status", "Corsair Virtuoso RGB Wireless XT"]);
    assert_eq!(code, 0, "{err}");
    for label in ["Sidetone level", "Power-off timer", "Light brightness"] {
        assert!(
            out.lines()
                .any(|line| line.contains(label) && line.contains("not confirmed")),
            "{out}"
        );
    }
    assert!(out.contains("HeadsetControl"), "{out}");
}

// derived-doc: Windows GG 123, packets 84 and 527. The source and synthetic readback are in the fixture.
const BUTTONS: &str =
    include_str!("../../dc-api/src/headsets/tests/fixtures/gamebuds_buttons_derived.txt");
const BUDS: &str = "SteelSeries Arctis GameBuds";

#[test]
fn gamebuds_buttons_use_the_named_actions_and_confirm_the_full_table() {
    let (code, out, err) = dcx(BUTTONS, &["status", BUDS]);
    assert_eq!(code, 0, "{err}");
    for (title, value) in [
        ("Left single press", "noise control"),
        ("Left double press", "previous track"),
        ("Right single press", "play / pause"),
        ("Right double press", "next track"),
    ] {
        assert!(
            out.lines().any(|l| l.contains(title) && l.contains(value)),
            "{out}"
        );
    }
    let actions = "unassigned, noise-control, voice-assistant, quick-switch, next-track, previous-track, play-pause, mute-microphone, volume-up, volume-down";
    assert_eq!(out.matches(actions).count(), 4, "{out}");
    let note = "Each change applies to both 2.4 GHz and Bluetooth. Call controls, holds and triple presses stay the same. Device Center has not tested button changes on this model.";
    assert!(out.contains(note), "{out}");
    let set = ["set", BUDS, "button", "left", "single", "voice-assistant"];
    let (code, out, err) = dcx(BUTTONS, &set);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, format!("{note}\nConfirmed\n"));
    // A missing readback can never claim the pre-write assignment as the current one.
    let (first, rest) = BUTTONS.split_once("out 00 c9").unwrap();
    let (write, _) = rest.split_once("out 00 b0").unwrap();
    let (code, out, err) = dcx(&format!("{first}out 00 c9{write}out 00 b0\n"), &set);
    assert_eq!(code, 3, "{err}");
    assert!(
        out.contains("did not confirm the full button table"),
        "{out}"
    );
    assert!(!out.contains("noise control") && !out.contains("Confirmed"));
}

#[test]
fn gamebuds_each_press_accepts_its_own_assignment_without_a_write() {
    let reads = BUTTONS.split_once("out 00 c9").unwrap().0;
    for (ear, gesture, action) in [
        ("left", "single", "noise-control"),
        ("left", "double", "previous-track"),
        ("right", "single", "play-pause"),
        ("right", "double", "next-track"),
    ] {
        let (code, out, err) = dcx(reads, &["set", BUDS, "button", ear, gesture, action]);
        assert_eq!(code, 0, "{out} {err}");
        assert!(out.ends_with("Confirmed\n"), "{out}");
    }
}

#[test]
fn gamebuds_buttons_reject_unsafe_gestures_and_unrestorable_actions() {
    for (ear, gesture, action) in [
        ("left", "triple", "play-pause"),
        ("right", "hold", "play-pause"),
        ("case", "single", "voice-assistant"),
        ("right", "double", "205"),
        ("left", "single", "answer-call"),
    ] {
        let (code, out, err) = dcx(BUTTONS, &["set", BUDS, "button", ear, gesture, action]);
        assert_eq!(code, 2, "{out} {err}");
        assert!(!out.contains("Confirmed"));
    }
    for pair in ["49 51", "fe fe"] {
        let split = BUTTONS.replace("49 49", pair);
        let (_, status, _) = dcx(&split, &["status", BUDS]);
        let lock = "This button’s current action cannot be restored here.";
        assert!(status.contains(lock), "{status}");
        let (code, _, err) = dcx(
            &split,
            &["set", BUDS, "button", "left", "single", "next-track"],
        );
        assert_eq!(code, 1);
        assert!(err.contains(lock), "{err}");
    }
}

// GG marks an all-zero first six bytes as unavailable. Only one action remains here.
#[test]
fn gamebuds_buttons_never_offer_an_action_that_makes_the_table_unreadable() {
    let last = BUTTONS.replace("cd cd 50 b5 b5 52", "cd cd 00 00 00 00");
    let (code, out, err) = dcx(
        &last,
        &["set", BUDS, "button", "right", "single", "unassigned"],
    );
    assert_eq!(code, 2, "{out} {err}");
    assert!(
        err.contains("play-pause") && !err.contains("unassigned"),
        "{err}"
    );
    let (code, out, _) = dcx(
        NOVA,
        &["set", NAME, "button", "left", "single", "play-pause"],
    );
    assert_eq!(code, 1);
    assert!(!out.contains("Confirmed"));
}

#[test]
fn a_nova_elite_is_sent_the_sidetone_of_its_other_microphone() {
    let status = "out 01 b0\nin 01 b0 01 02 01 02 57 40 05 01 02 0a 03 00 08 08 02 00\n";
    let screen = "out 01 80\nin 01 80 05 0a 00 01 00 00 00 00 01 02\n";
    let name = "SteelSeries Arctis Nova Elite";
    let sent = format!("dongle 1038 2244\n{status}{screen}{status}out 01 39 01 06\n");
    let (code, out, err) = dcx(&sent, &["send", name, "ear-cup-sidetone", "medium"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let omni = format!("dongle 1038 2290\n{status}{screen}");
    let omni = dcx(
        &omni,
        &[
            "send",
            "SteelSeries Arctis Nova Pro Omni",
            "ear-cup-sidetone",
            "medium",
        ],
    );
    assert_eq!(omni.0, 2);
}
