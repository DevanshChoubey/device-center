//! `dcx input` on recordings, run as a process.
//!
//! The settings are made up: the recording's first line says so, its answers about settings are synthetic, and
//! what is sent stands for the real questions. Only the battery exchange is Razer's (derived-doc,
//! whisperers26/BatteryInfo a79bf2d).
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::fmt::Write as _;
use std::process::{Command, Output, Stdio};

use dc_api::input_devices::{
    Colour, Dpi, InputField, InputSetting, LiftOff, Light, LightEffect, LightZone, Limits, Offer,
    SensorMode, rotation_number,
};
use dc_core::ReadError;

const NAME: &str = "Razer Basilisk V3 Pro";
const ASK: &str = "out 00 1f 00 00 00 02 07 80 00*80 85 00\n";
const ASLEEP: &str = "in 04 1f 00 00 00 02 07 80 00*80 85 00\n";
const START: &str = "made-up settings
device 1532 00ab
out 00 1f 00 00 00 02 07 80 00*80 85 00
in 02 1f 00 00 00 02 07 80 00 d9 00*78 5c 00
out 00 1f 00 00 00 02 07 84 00*80 81 00
in 02 1f 00 00 00 02 07 84 00 01 00*78 80 00
";

fn dcx(recording: &str, args: &[&str]) -> (i32, String, String) {
    run(recording, &[&["input"], args].concat())
}

fn run(recording: &str, args: &[&str]) -> (i32, String, String) {
    run_in(tempfile::tempdir().unwrap().path(), recording, args)
}

/// With what an earlier one left in `dir`.
fn run_in(dir: &std::path::Path, recording: &str, args: &[&str]) -> (i32, String, String) {
    let path = dir.join("mouse.txt");
    std::fs::write(&path, recording).unwrap();
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("HOME", dir)
        .env("APPDATA", dir.join("data"))
        .env("TZ", "UTC")
        .arg("--replay")
        .arg(&path)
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

type Value = (InputField, Result<InputSetting, ReadError>);

fn answer(values: &[Value]) -> String {
    answer_untried(values, None)
}

/// The same, with the settings nobody has tried to change on this model.
fn answer_untried(values: &[Value], not_tried: Option<&[InputField]>) -> String {
    let offer = |field, limits| Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    };
    let mut debounce = offer(InputField::Debounce, Limits::Choices(vec![5]));
    debounce.read_only = Some("its sources disagree".to_owned());
    let offers = [
        offer(
            InputField::Dpi,
            Limits::Dpi {
                fewest: 1,
                min: 100,
                max: 30_000,
                step: 50,
                stages: 1,
            },
        ),
        offer(
            InputField::PollingRate,
            Limits::Choices(vec![125, 500, 1000]),
        ),
        offer(
            InputField::SleepAfter,
            Limits::Range {
                min: 60,
                max: 900,
                step: 60,
            },
        ),
        debounce,
        offer(InputField::Profile, Limits::Choices(vec![0, 1, 2])),
        offer(
            InputField::Light(LightZone::Logo),
            Limits::Light {
                effects: vec![LightEffect::Off, LightEffect::Static],
                speeds: 0,
                timed: Vec::new(),
                colours: true,
            },
        ),
    ];
    let said = match not_tried {
        Some(not_tried) => {
            // No effect of a light is named by itself.
            let effects: [LightEffect; 0] = [];
            serde_json::to_vec(&(offers, values, not_tried, effects))
        }
        None => serde_json::to_vec(&(offers, values)),
    };
    line(&said.unwrap())
}

fn line(said: &[u8]) -> String {
    let mut line = "in".to_owned();
    for byte in said {
        write!(line, " {byte:02x}").unwrap();
    }
    line + "\n"
}

fn is(setting: InputSetting) -> Value {
    (setting.field(), Ok(setting))
}

fn reads() -> String {
    let light = Light {
        effect: LightEffect::Static,
        colour: Some(Colour {
            r: 255,
            g: 128,
            b: 0,
        }),
        second: None,
        speed: None,
    };
    let values = [
        is(InputSetting::Dpi(Dpi { x: 1600, y: 800 })),
        is(InputSetting::PollingRate(500)),
        is(InputSetting::SleepAfter(300)),
        is(InputSetting::Debounce(5)),
        (InputField::Profile, Err(ReadError::NoReply)),
        is(InputSetting::Light(LightZone::Logo, light)),
    ];
    format!("{ASK}{}", answer(&values))
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn list_asks_for_no_settings() {
    // The recording has nothing after the battery, so any other question would fail.
    let (code, out, _) = dcx(START, &["list"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(NAME) && out.contains("  on  85%, charging  read "),
        "{out}"
    );
    let (code, out, _) = dcx(START, &["list", "--json"]);
    assert_eq!(code, 0);
    let device = &json(&out)["devices"][0];
    assert_eq!(
        (&device["state"], &device["by"]),
        (&"on".into(), &"receiver".into())
    );
    assert_eq!(device["parts"][0]["reading"]["value"]["percent"], 85);
    assert!(device.get("settings").is_none());
}

#[test]
fn status_shows_every_setting_and_what_it_takes() {
    let recording = format!("{START}{}", reads());
    let (code, out, err) = dcx(&recording, &["status", NAME]);
    assert_eq!((code, err.as_str()), (0, ""));
    for text in [
        "1600x800  read ",
        "100 to 30000, in steps of 50",
        "500 Hz  read ",
        "125 Hz, 500 Hz, 1000 Hz",
        "5 minutes  read ",
        "1 minute to 15 minutes, in steps of 1 minute",
        "5 ms  read ",
        "read only: its sources disagree",
        "—  the device did not reply",
        "1, 2, 3",
        "static, ff8000  read ",
        "off, static",
    ] {
        assert!(out.contains(text), "{text}: {out}");
    }
    let (code, out, _) = dcx(&recording, &["status", NAME, "--json"]);
    assert_eq!(code, 0);
    let settings = &json(&out)["device"]["settings"];
    assert_eq!(settings[0]["reading"]["value"]["y"], 800);
    assert_eq!(settings[4]["reading"]["error"], "no-reply");
    assert_eq!(settings[5]["zone"], "logo");
    assert_eq!(settings[5]["reading"]["value"]["colour"], "#ff8000");
}

#[test]
fn set_waits_for_the_device() {
    let set = |says: u16, args: &[&str]| {
        let back = answer(&[is(InputSetting::PollingRate(says))]);
        let recording = format!("{START}{}{ASK}{ASK}{back}", reads());
        dcx(
            &recording,
            &[&["set", NAME, "polling-rate", "1000"], args].concat(),
        )
    };
    let (code, out, err) = set(1000, &[]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "Confirmed\n", ""));
    let (code, out, _) = set(500, &[]);
    assert_eq!(code, 3);
    assert!(
        out.starts_with("Not confirmed by the device. Polling rate")
            && out.contains("500 Hz (change to 1000 Hz not confirmed)"),
        "{out}"
    );
    let (code, out, _) = set(1000, &["--json"]);
    assert_eq!((code, &json(&out)["outcome"]), (0, &"confirmed".into()));
    let (code, out, _) = set(500, &["--json"]);
    assert_eq!((code, &json(&out)["outcome"]), (3, &"not-confirmed".into()));
}

#[test]
fn lift_off_and_straight_lines_have_their_words() {
    let offer = |field, limits| Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    };
    let offers = [
        offer(
            InputField::LiftOff,
            Limits::Choices([LiftOff::Low, LiftOff::High].map(LiftOff::number).to_vec()),
        ),
        offer(InputField::StraightLines, Limits::Fixed),
        offer(
            InputField::Brightness(LightZone::Below),
            Limits::Range {
                min: 0,
                max: 100,
                step: 1,
            },
        ),
    ];
    let said = |height| {
        let values = [
            is(InputSetting::LiftOff(height)),
            is(InputSetting::StraightLines(true)),
            is(InputSetting::Brightness(LightZone::Below, 40)),
        ];
        line(&serde_json::to_vec(&(&offers, values)).unwrap())
    };
    let read = format!("{START}{ASK}{}", said(LiftOff::Low));
    let (code, out, _) = dcx(&read, &["status", NAME]);
    assert_eq!(code, 0);
    for text in ["low, high", "below", "40%"] {
        assert!(out.to_lowercase().contains(text), "{text}: {out}");
    }
    let (_, out, _) = dcx(&read, &["status", NAME, "--json"]);
    let all = &json(&out)["device"]["settings"];
    assert_eq!(all[0]["setting"], "lift-off");
    assert_eq!(all[0]["reading"]["value"], "low");
    assert_eq!(
        all[0]["takes"]["one_of"],
        serde_json::json!(["low", "high"])
    );
    assert_eq!(all[1]["setting"], "straight-lines");
    assert_eq!(all[2]["zone"], "below");
    let change = format!("{read}{ASK}{ASK}{}", said(LiftOff::High));
    let (code, out, _) = dcx(&change, &["set", NAME, "lift-off", "high"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"));
    // Two heights only: this one is never sent.
    let (code, _, err) = dcx(&read, &["set", NAME, "lift-off", "medium"]);
    assert_eq!(code, 2);
    assert!(err.contains("low, high"), "{err}");
}

// The two switches of the sensor of an MCHOSE mouse; the settings are made up, as above.
#[test]
fn the_switches_of_a_sensor_are_shown_and_changed() {
    let offer = |field| Offer {
        field,
        limits: Limits::Fixed,
        read_only: None,
        kept: true,
    };
    let offers = [InputField::MotionSync, InputField::RippleControl].map(offer);
    let said = |sync| {
        let values = [
            is(InputSetting::MotionSync(sync)),
            is(InputSetting::RippleControl(false)),
        ];
        line(&serde_json::to_vec(&(&offers, values)).unwrap())
    };
    let read = format!("{START}{ASK}{}", said(true));
    let (code, out, _) = dcx(&read, &["status", NAME]);
    assert_eq!(code, 0);
    assert!(
        out.contains("Motion sync") && out.contains("Ripple control"),
        "{out}"
    );
    let (_, out, _) = dcx(&read, &["status", NAME, "--json"]);
    let all = &json(&out)["device"]["settings"];
    for (i, word, on) in [(0, "motion-sync", true), (1, "ripple-control", false)] {
        assert_eq!(all[i]["setting"], word);
        assert_eq!(all[i]["reading"]["value"], on);
    }
    let change = format!("{read}{ASK}{ASK}{}", said(false));
    let (code, out, _) = dcx(&change, &["set", NAME, "motion-sync", "off"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"));
    // The mouse says the old value: it did not take it.
    let change = format!("{read}{ASK}{ASK}{}", said(true));
    let (code, _, _) = dcx(&change, &["set", NAME, "motion-sync", "off"]);
    assert_ne!(code, 0);
}

// How far the sensor of an MCHOSE mouse is turned and how hard it works; made up, as above.
#[test]
fn the_angle_and_the_mode_of_a_sensor_are_shown_and_changed() {
    let offer = |field, limits| Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    };
    let number = |degrees| rotation_number(degrees);
    let (min, max) = (number(-30), number(30));
    let turns = Limits::Range { min, max, step: 1 };
    let modes = SensorMode::OF_MCHOSE.map(SensorMode::number).to_vec();
    let offers = [
        offer(InputField::Rotation, turns),
        offer(InputField::SensorMode, Limits::Choices(modes)),
    ];
    let said = |degrees| {
        let values = [
            is(InputSetting::Rotation(degrees)),
            is(InputSetting::SensorMode(SensorMode::Esports)),
        ];
        line(&serde_json::to_vec(&(&offers, values)).unwrap())
    };
    let read = format!("{START}{ASK}{}", said(3));
    let (code, out, _) = dcx(&read, &["status", NAME]);
    assert_eq!(code, 0);
    assert!(
        out.contains("3 degrees") && out.contains("esports"),
        "{out}"
    );
    let (_, out, _) = dcx(&read, &["status", NAME, "--json"]);
    let all = &json(&out)["device"]["settings"];
    assert_eq!(all[0]["reading"]["value"], 3);
    assert_eq!(all[1]["reading"]["value"], "esports");
    let change = format!("{read}{ASK}{ASK}{}", said(-15));
    let (code, out, err) = dcx(&change, &["set", NAME, "rotation", "-15"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");
    let (code, _, err) = dcx(&read, &["set", NAME, "rotation", "31"]);
    assert_eq!(code, 2);
    assert!(err.contains("30 degrees"), "{err}");
}

#[test]
fn what_the_device_does_not_take_is_answered_with_what_it_takes() {
    // Nothing is in the recording after the settings, so a change would fail.
    let recording = format!("{START}{}", reads());
    for (args, code, says) in [
        (
            &["polling-rate", "250"][..],
            2,
            "It takes 125 Hz, 500 Hz, 1000 Hz.",
        ),
        (
            &["dpi", "1601"],
            2,
            "not a DPI this device takes. It takes 100 to 30000",
        ),
        (
            &["sleep-after", "never"],
            2,
            "It takes 1 minute to 15 minutes",
        ),
        (&["profile", "4"], 2, "It takes 1, 2, 3."),
        (&["profile", "0"], 2, "The first profile is 1."),
        (&["light", "wave"], 2, "It takes off, static."),
        (&["onboard-profiles", "off"], 2, "This device has:"),
        (
            &["smart-reel", "on"],
            2,
            "This device has:\n  dpi: 100 to 30000",
        ),
        (
            &["brightness", "50"],
            2,
            "\n  light --zone logo: off, static",
        ),
        (&[], 2, "Give a setting. This device has:\n  dpi: "),
        (&["debounce", "5"], 1, "Its sources disagree."),
        (&["dpi", "fast"], 2, "give a number such as 1600"),
    ] {
        let (got, out, err) = dcx(&recording, &[&["set", NAME], args].concat());
        assert_eq!((got, out.as_str()), (code, ""), "{args:?}: {err}");
        assert!(err.contains(says), "{args:?}: {err}");
    }
    let (code, _, err) = dcx(START, &["status", "Other"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("No mouse or keyboard matches"), "{err}");
}

#[test]
fn a_device_that_cannot_be_asked_says_why() {
    let asleep = format!("{ASK}{ASLEEP}").repeat(4);
    let recording = format!("device 1532 00ab\n{asleep}");
    let (code, out, err) = dcx(&recording, &["status", NAME]);
    assert_eq!(code, 1);
    assert!(out.contains("asleep, off or out of reach"), "{out}");
    assert!(!out.contains('%'), "{out}");
    assert_eq!(err, "The device is asleep, switched off or unplugged.\n");
    for args in [
        &["list"][..],
        &["status", NAME],
        &["set", NAME, "dpi", "800"],
    ] {
        let (code, _, err) = dcx("device 1532 00ab\ndenied\n", args);
        assert_eq!(code, 1);
        assert!(
            err.contains(dc_api::input_devices::NO_ACCESS_SETTINGS),
            "{err}"
        );
    }
    #[cfg(not(windows))]
    for args in [&["list"][..], &["status", "MCHOSE A7e"]] {
        let (code, _, err) = dcx("device 3837 4012\ndenied\n", args);
        assert_eq!(code, 1);
        let why = dc_api::input_devices::KEYS_NOT_KNOWN;
        assert!(err.contains(why) && !err.contains("rule file"), "{err}");
    }
    let (code, _, err) = dcx("hello\n", &["list"]);
    assert_eq!(
        (code, err.as_str()),
        (2, "This is not a recording of a mouse or keyboard.\n")
    );
}

#[test]
fn check_reports_a_mouse_on_usb_too() {
    let (code, report, said) = run(&format!("{START}{ASK}silent\n"), &["check", NAME]);
    assert_eq!(code, 1, "{report}");
    assert!(
        report.starts_with("The device answers, but its settings could not be read."),
        "{report}"
    );
    assert!(report.contains("4. Settings read: FAILED"));
    assert!(said.contains("Checking Razer Basilisk V3 Pro"));

    let (code, report, _) = run("device 1532 00ab\ndenied\n", &["check", NAME]);
    assert_eq!(code, 1);
    assert!(report.contains("does not let this app open it"), "{report}");
}

// An ATK, VXE or VGN mouse on Linux and macOS: no rule file would help, so none is named.
#[cfg(not(windows))]
#[test]
fn a_mouse_that_is_left_alone_says_why() {
    let why = dc_api::input_devices::SENDS_KEYS_TOO;
    for args in [
        &["list"][..],
        &["status", "VXE mouse receiver"],
        &["set", "VXE mouse receiver", "polling-rate", "500"],
    ] {
        let (code, _, err) = dcx("device 3554 f58a\ndenied\n", args);
        assert_eq!((code, err), (1, format!("{why}.\n")), "{args:?}");
    }
}

// The mouse behind it answers who it is and its battery; the settings are made up.
#[cfg(target_os = "linux")]
#[test]
fn status_says_what_happens_to_the_keys_of_such_a_mouse() {
    let start = "made-up settings
device 3554 f58a
out 08 03 00*14 4a
in 08 03 00*3 04 01 00*9 45
out 08 10 00*14 3d
in 08 10 00*3 03 02 08 00*8 30
out 08 04 00*14 49
in 08 04 00*3 04 50 00 0f a0 00*6 46
";
    let values = [is(InputSetting::PollingRate(500))];
    let ask = "out 08 03 00*14 4a\n";
    let recording = format!("{start}{ask}{}", answer(&values));
    let (code, out, err) = dcx(&recording, &["status", "VXE R1 PRO"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = dc_api::input_devices::THROUGH_HELPER;
    assert!(out.contains(text), "{out}");
    let (_, out, _) = dcx(
        &format!("{START}{ASK}{}", answer(&values)),
        &["status", NAME],
    );
    assert!(!out.contains("helper"), "{out}");
}

#[test]
fn status_says_what_nobody_has_tried_on_this_model() {
    let values = [is(InputSetting::PollingRate(500))];
    let untried = [
        InputField::PollingRate,
        InputField::Light(LightZone::Logo),
        InputField::Debounce,
    ];
    let recording = format!("{START}{ASK}{}", answer_untried(&values, Some(&untried)));
    let (code, out, _) = dcx(&recording, &["status", NAME]);
    assert_eq!(code, 0);
    let text = "nobody has tried these changes on this model yet: polling rate, lights.";
    assert!(out.contains(text), "{out}");
    let (_, out, _) = dcx(&recording, &["status", NAME, "--json"]);
    let settings = &json(&out)["device"]["settings"];
    let marked: Vec<_> = settings
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["not_tried"] == true)
        .map(|s| s["setting"].as_str().unwrap())
        .collect();
    assert_eq!(marked, ["polling-rate", "light"]);
}

#[test]
fn status_says_what_a_mouse_can_forget() {
    let offer = |field, kept| Offer {
        field,
        limits: Limits::Choices(vec![60, 120]),
        read_only: None,
        kept,
    };
    let offers = [
        offer(InputField::PollingRate, false),
        offer(InputField::SleepAfter, true),
    ];
    let values = [
        is(InputSetting::PollingRate(120)),
        is(InputSetting::SleepAfter(60)),
    ];
    let said = serde_json::to_vec(&(offers, values)).unwrap();
    let recording = format!("{START}{ASK}{}", line(&said));
    let (code, out, _) = dcx(&recording, &["status", NAME]);
    assert_eq!(code, 0);
    let forgets = "a change can be lost when it is switched off or unplugged";
    assert_eq!(out.matches(forgets).count(), 1, "{out}");
    let (_, out, _) = dcx(&recording, &["status", NAME, "--json"]);
    let settings = &json(&out)["device"]["settings"];
    assert_eq!(settings[0]["kept"], false);
    assert_eq!(settings[1].get("kept"), None);
}

const LIGHTS: [LightZone; 2] = [LightZone::Logo, LightZone::Wheel];
const BLUE: Colour = Colour {
    r: 0x2F,
    g: 0x6B,
    b: 0xFF,
};

fn lamp(zone: LightZone, effect: LightEffect, colour: Option<Colour>) -> Value {
    let light = Light {
        effect,
        colour,
        second: None,
        speed: None,
    };
    (
        InputField::Light(zone),
        Ok(InputSetting::Light(zone, light)),
    )
}

/// A mouse with two lights asked for its settings, and what it says.
fn lit(values: &[Value]) -> String {
    let limits = Limits::Light {
        effects: vec![LightEffect::Off, LightEffect::Static, LightEffect::Spectrum],
        speeds: 0,
        timed: Vec::new(),
        colours: true,
    };
    let offers = LIGHTS.map(|zone| Offer {
        field: InputField::Light(zone),
        limits: limits.clone(),
        read_only: None,
        kept: true,
    });
    let mut line = "in".to_owned();
    for byte in serde_json::to_vec(&(&offers, values)).unwrap() {
        write!(line, " {byte:02x}").unwrap();
    }
    format!("{ASK}{line}\n")
}

/// Its lights as they are: the first question and the one right before the change are the same.
fn lights(effects: [LightEffect; 2]) -> String {
    let of = |(zone, effect): (&LightZone, LightEffect)| {
        lamp(
            *zone,
            effect,
            (effect == LightEffect::Static).then_some(BLUE),
        )
    };
    let both: Vec<Value> = LIGHTS.iter().zip(effects).map(of).collect();
    lit(&both)
}

#[test]
fn one_colour_is_only_sent_with_a_yes() {
    use LightEffect::{Off, Spectrum, Static, Wave};
    let both = lights([Spectrum, Spectrum]);
    let (code, out, _) = dcx(&format!("{START}{both}"), &["lights-all", "2f6bff"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "Razer Basilisk V3 Pro: Gets this colour: logo and wheel.\nNothing was sent. Add --yes to send this.\n"
    );
    let dry = dcx(
        &format!("{START}{both}"),
        &["lights-all", "2f6bff", "--dry-run"],
    );
    assert_eq!((dry.0, dry.1), (0, out));

    // Read, read again at its turn, then each light: the change, its answer, and all of them again.
    let first = format!("{ASK}{}", lit(&[lamp(LightZone::Logo, Static, Some(BLUE))]));
    let second = format!(
        "{ASK}{}",
        lit(&[lamp(LightZone::Wheel, Static, Some(BLUE))])
    );
    let sent = format!(
        "{START}{both}{both}{first}{}{second}{}",
        lights([Static, Spectrum]),
        lights([Static, Static])
    );
    let (code, out, err) = dcx(&sent, &["lights-all", "2f6bff", "--yes"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.ends_with("Razer Basilisk V3 Pro: Confirmed: Logo and wheel.\n1 of 1 confirmed.\n"),
        "{out}"
    );

    // One that says something else did not get it.
    let deaf = format!(
        "{START}{both}{both}{first}{}{ASK}{}{}",
        lights([Static, Spectrum]),
        lit(&[lamp(LightZone::Wheel, Spectrum, None)]),
        lights([Static, Spectrum])
    );
    let (code, out, _) = dcx(&deaf, &["--json", "lights-all", "2f6bff", "--yes"]);
    let said: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(code, 3);
    assert_eq!(
        (&said["asked"], &said["sent"]),
        (&"#2f6bff".into(), &true.into())
    );
    let device = &said["devices"][0];
    assert_eq!(device["outcome"], "not-confirmed");
    let text = device["text"].as_str().unwrap();
    assert!(text.ends_with("Has it: logo. Not: wheel"), "{text}");

    // What cannot be put back needs its name.
    let wave = lights([Wave, Off]);
    let (_, out, _) = dcx(
        &format!("{START}{wave}"),
        &["lights-all", "2f6bff", "--yes"],
    );
    assert!(out.contains("Name it with --no-way-back"), "{out}");
    assert!(out.ends_with("there is nothing to change.\n"), "{out}");
    let named = ["lights-all", "2f6bff", "--no-way-back", NAME];
    let (_, out, _) = dcx(&format!("{START}{wave}"), &named);
    assert!(
        out.contains("Gets this colour: logo and wheel. What it shows now cannot be put back"),
        "{out}"
    );

    // A recording does not say the firmware of the USB device, so a keyboard that needs it gets nothing.
    let (code, out, _) = dcx("device 1038 1640\n", &["lights-all", "off", "--yes"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("Left out: The way this keyboard is changed"),
        "{out}"
    );
    let (code, _, err) = dcx(START, &["lights-all", "put-back"]);
    assert_eq!(code, 1);
    assert!(err.contains("nothing to put back"), "{err}");
    assert_eq!(dcx(START, &["lights-all", "bluish"]).0, 2);
}

/// The change of one light, and its answer.
fn set_light(zone: LightZone, effect: LightEffect, colour: Option<Colour>) -> String {
    format!("{ASK}{}", lit(&[lamp(zone, effect, colour)]))
}

/// V5, V9 and V13 of the review of 2026-12-25.
#[test]
fn put_back_warns_first_and_forgets_only_what_is_back() {
    use LightEffect::{Off, Spectrum, Static};
    let dir = tempfile::tempdir().unwrap();
    let lights_all = |recording: &str, args: &[&str]| {
        run_in(
            dir.path(),
            recording,
            &[&["input", "lights-all"], args].concat(),
        )
    };
    let was = lights([Spectrum, Spectrum]);
    let blue = lights([Static, Static]);
    let send = format!(
        "{START}{was}{was}{}{}{}{blue}",
        set_light(LightZone::Logo, Static, Some(BLUE)),
        lights([Static, Spectrum]),
        set_light(LightZone::Wheel, Static, Some(BLUE)),
    );
    let (code, out, _) = lights_all(&send, &["2f6bff", "--yes"]);
    assert_eq!(code, 0, "{out}");

    // Something else switched the wheel off. That is said, also with --yes, and nothing goes out.
    let foreign = lights([Static, Off]);
    for yes in [&["put-back"][..], &["put-back", "--yes"]] {
        let (_, out, _) = lights_all(&format!("{START}{foreign}"), yes);
        assert!(
            out.contains("Left out: Was changed elsewhere since: Off. Put back goes to what it had before that. Name it with --changed-elsewhere to put it back."),
            "{out}"
        );
        assert!(
            out.ends_with("Nothing was sent: there is nothing to change.\n"),
            "{out}"
        );
    }
    let (_, out, _) = lights_all(
        &format!("{START}{foreign}"),
        &["put-back", "--changed-elsewhere", NAME],
    );
    assert!(
        out.ends_with("Nothing was sent. Add --yes to send this.\n"),
        "{out}"
    );
    let back = format!(
        "{START}{foreign}{foreign}{}{}{}{was}",
        set_light(LightZone::Logo, Spectrum, None),
        lights([Spectrum, Off]),
        set_light(LightZone::Wheel, Spectrum, None),
    );
    let named = ["put-back", "--yes", "--changed-elsewhere", NAME];
    let (code, out, _) = lights_all(&back, &named);
    assert!(
        code == 0 && out.ends_with("Confirmed: All colours, as before.\n1 of 1 confirmed.\n"),
        "{out}"
    );
    assert_eq!(lights_all(START, &["put-back"]).0, 1, "nothing is left");

    // As before already: nothing is sent, and it is not kept any longer.
    assert_eq!(lights_all(&send, &["2f6bff", "--yes"]).0, 0);
    let (code, out, _) = lights_all(&format!("{START}{was}{was}"), &["put-back", "--yes"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("Sending"), "{out}");
    assert_eq!(lights_all(START, &["put-back"]).0, 1);

    // It is given up only with --yes, and each device is named first.
    assert_eq!(lights_all(&send, &["2f6bff", "--yes"]).0, 0);
    let (code, out, _) = lights_all(START, &["forget"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        format!(
            "{NAME}: All colours.\nNothing was forgotten. Add --yes to forget this: it can never be put back then.\n"
        )
    );
    let (_, out, _) = lights_all(START, &["forget", "--yes", "--json"]);
    // `--json` is of `dcx` itself, wherever it stands.
    let said = json(&out);
    assert_eq!(
        (&said["forgotten"], &said["devices"][0]["had"]),
        (&true.into(), &"All colours".into())
    );
    assert_eq!(lights_all(START, &["put-back"]).0, 1);
}

/// M2 of the second review of 2026-12-25: changed by its receiver, and then on its cable, which has another number.
#[test]
fn one_mouse_on_its_cable_and_its_receiver_is_asked_about() {
    use LightEffect::{Spectrum, Static};
    let dir = tempfile::tempdir().unwrap();
    let lights_all = |recording: &str, args: &[&str]| {
        run_in(
            dir.path(),
            recording,
            &[&["input", "lights-all"], args].concat(),
        )
    };
    let (was, blue) = (lights([Spectrum, Spectrum]), lights([Static, Static]));
    let send = format!(
        "{START}{was}{was}{}{}{}{blue}",
        set_light(LightZone::Logo, Static, Some(BLUE)),
        lights([Static, Spectrum]),
        set_light(LightZone::Wheel, Static, Some(BLUE)),
    );
    assert_eq!(lights_all(&send, &["2f6bff", "--yes"]).0, 0);

    let cable = START.replace("00ab", "00aa");
    assert_ne!(cable, START);
    let there = format!("{cable}{blue}");
    // Its colour is ours and not what it had.
    let (_, out, _) = lights_all(&there, &["off", "--yes"]);
    assert!(out.contains("Left out: Shows what was set here"), "{out}");
    let (code, out, _) = lights_all(&there, &["put-back"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("May be the same device that was changed at another port or by another connection. That one had: All colours. If it is the same, name it with --same-device"),
        "{out}"
    );
    assert!(
        out.ends_with("Nothing was sent: there is nothing to change.\n"),
        "{out}"
    );
    let back = format!(
        "{cable}{blue}{blue}{}{}{}{was}",
        set_light(LightZone::Logo, Spectrum, None),
        lights([Spectrum, Static]),
        set_light(LightZone::Wheel, Spectrum, None),
    );
    let (code, out, _) = lights_all(&back, &["put-back", "--yes", "--same-device", NAME]);
    assert!(
        code == 0 && out.ends_with("Confirmed: All colours, as before.\n1 of 1 confirmed.\n"),
        "{out}"
    );
    assert_eq!(lights_all(START, &["put-back"]).0, 1, "nothing is left");
}

#[test]
fn a_mouse_cannot_receive_a_keyboard_screen_picture_or_release() {
    for action in ["picture.png", "--restore"] {
        let (code, out, err) = dcx(START, &["screen", NAME, action]);
        assert_eq!(code, 1, "{err}");
        assert_eq!(out, "");
        assert!(err.contains("wired Apex Pro"), "{err}");
        assert!(err.contains("Nothing was sent"), "{err}");
    }
}

#[test]
fn screen_explains_how_to_use_a_non_png_file() {
    // derived-upstream: steelseriesgg-rs 15572915, docs/development/gg-keyboard-apis.md,
    // wired Apex Pro TKL (2023). No image write is present or expected.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("holiday.jpg");
    std::fs::write(&path, [0xff, 0xd8, 0xff, 0xd9]).unwrap();
    let (code, out, err) = dcx(
        "device 1038 1628\n",
        &[
            "screen",
            "SteelSeries Apex Pro TKL (2023)",
            path.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 2, "{err}");
    assert_eq!(out, "");
    assert!(err.contains("Save it as a PNG first"), "{err}");
}

/// While the app runs, what the buttons do is changed there: it holds what was chosen, and would write over a change.
#[cfg(target_os = "linux")]
#[test]
fn the_buttons_are_not_changed_beside_a_running_app() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data").join("device-center");
    std::fs::create_dir_all(&data).unwrap();
    // What the app holds while it runs.
    let lock = std::fs::File::create(data.join("buttons.lock")).unwrap();
    lock.try_lock().unwrap();
    for args in [
        vec!["input", "buttons", NAME, "clear"],
        vec!["input", "buttons", NAME, "set", "0x52", "press", "nothing"],
    ] {
        let (code, _, said) = run_in(dir.path(), START, &args);
        assert_eq!(code, 1, "{said}");
        assert!(said.contains("Device Center is running"), "{said}");
    }
    assert!(!data.join("mouse-buttons.json").exists());
}
