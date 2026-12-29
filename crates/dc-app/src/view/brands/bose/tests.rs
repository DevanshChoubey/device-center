//! Every expected text is the mock's (design/mock/brands/bose.js, drawn by `pageKit`; approved
//! 2026-12-21 by the coordinator, under the owner's delegation), and each test names its scene.
//! Which rows a model has is `BudsLink`'s table (deviceConfigs/QC35.js, QC35SE.js,
//! QCUltraEarbuds.js, c7d169b), and for the other models docs/bose-id-audit.md "Models", less what
//! its "Off" turns off. The states every row
//! shares are the kit's own tests.

use std::collections::BTreeMap;

use dc_api::SettingsSupport;
use dc_api::bose::{BoseShortcut, Cnc};
use dc_core::{Brand, DeviceClass, DeviceId, LinkState, PartReading, ReadError, Timestamp};

use super::*;
use crate::view::fixtures::{live_at, lost, now};
use crate::view::galaxy::WriteLine;
use crate::view::kit::{Choice, Group, Row, Slider, Switch, Value};

const NAME: &str = "Harbour Buds";

/// The mock's `SHOWN` and `ONLY` lines.
const NOT_CONFIRMED_IN_MOCK: &str =
    "Not confirmed on this model yet, so Device Center only shows it.";
const ONLY_SHOWN_IN_MOCK: &str = "Device Center only shows the settings without a control on this \
    model. Change them in the Bose app.";

fn reading<T>(value: T) -> Reading<T> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn live<T>(value: T) -> Reading<WriteState<T>> {
    reading(WriteState::Confirmed(value))
}

fn pending<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    reading(WriteState::Pending {
        requested,
        last_confirmed,
        since: Timestamp::from_millis(0),
    })
}

fn not_confirmed<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    reading(WriteState::NotConfirmed {
        requested,
        last_confirmed,
    })
}

fn absent<T>() -> Reading<T> {
    Reading::Unsupported {
        reason: "not available on this model".to_owned(),
    }
}

fn bands(gains: [i8; 3]) -> Vec<EqBand> {
    gains
        .into_iter()
        .map(|gain| EqBand {
            min: -8,
            max: 8,
            gain,
        })
        .collect()
}

fn prompts(battery_announce: Option<bool>) -> VoicePrompts {
    VoicePrompts {
        enabled: true,
        language: Language::EnglishUs,
        supported: 0x7F,
        may_switch: true,
        battery_announce,
    }
}

fn part(part: Part, inside: bool) -> PartReading<bool> {
    PartReading {
        part,
        reading: reading(inside),
    }
}

fn nothing() -> BoseReadings {
    BoseReadings {
        in_ear: Vec::new(),
        anr: absent(),
        noise_cancelling: absent(),
        audio_mode: absent(),
        eq: absent(),
        spatial: absent(),
        multipoint: absent(),
        auto_answer: absent(),
        auto_pause: absent(),
        auto_transparency: absent(),
        sidetone: absent(),
        voice_prompts: absent(),
        auto_power_off: absent(),
        own: BTreeMap::new(),
        shortcuts: Vec::new(),
    }
}

fn device(
    name: &str,
    model: &'static str,
    class: DeviceClass,
    settings: SettingsSupport,
    readings: BoseReadings,
) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        Some(name.to_owned()),
        Some(model),
        Some(class),
    );
    s.brand = Some(Brand::Bose);
    s.settings = settings;
    s.link = LinkState::Connected {
        since: Timestamp::from_millis(0),
    };
    s.firmware = reading("1.2.3".to_owned());
    s.bose = Some(Box::new(readings));
    s
}

const QUIET: AudioMode = AudioMode {
    index: 0,
    name: Some("Quiet"),
};
const AWARE: AudioMode = AudioMode {
    index: 1,
    name: Some("Aware"),
};

/// The mock's Harbour Buds: a `QuietComfort` Ultra Earbuds.
fn ultra() -> DeviceSnapshot {
    device(
        NAME,
        "QuietComfort Ultra Earbuds",
        DeviceClass::Earbuds,
        SettingsSupport::CliOnly,
        BoseReadings {
            in_ear: vec![part(Part::Left, true), part(Part::Right, false)],
            noise_cancelling: live(Cnc {
                level: 10,
                enabled: true,
            }),
            audio_mode: live(QUIET),
            eq: live(bands([0, 0, 0])),
            spatial: live(SpatialMode::Off),
            multipoint: live(true),
            auto_answer: live(false),
            auto_pause: live(true),
            auto_transparency: live(true),
            sidetone: live(Sidetone::Medium),
            voice_prompts: live(prompts(Some(false))),
            ..nothing()
        },
    )
}

/// The mock's Old Cans: a `QuietComfort` 35 II.
fn qc35_ii() -> DeviceSnapshot {
    device(
        "Old Cans",
        "QuietComfort 35 II",
        DeviceClass::Headphones,
        SettingsSupport::CliOnly,
        BoseReadings {
            anr: live(AnrMode::High),
            sidetone: live(Sidetone::Low),
            voice_prompts: live(prompts(None)),
            auto_power_off: live(20),
            ..nothing()
        },
    )
}

fn with(change: impl FnOnce(&mut BoseReadings)) -> DeviceSnapshot {
    let mut s = ultra();
    change(s.bose.as_mut().unwrap());
    s
}

fn groups(s: &DeviceSnapshot) -> (Vec<Group>, Option<String>) {
    match page(s, &Writes::new(), &now()) {
        Some(Page::Groups { groups, footnote }) => (groups, footnote),
        other => panic!("not groups: {other:?}"),
    }
}

fn rows(s: &DeviceSnapshot) -> Vec<Row> {
    groups(s).0.into_iter().flat_map(|g| g.rows).collect()
}

fn title(r: &Row) -> &str {
    match r {
        Row::Choice(c) => &c.title,
        Row::Switch(s) => &s.title,
        Row::Slider(s) => &s.title,
        Row::Value(v) => &v.title,
        Row::ModeStrip(_) | Row::Reason(_) => "",
    }
}

fn layout(s: &DeviceSnapshot) -> Vec<(String, Vec<String>)> {
    groups(s)
        .0
        .iter()
        .map(|g| {
            (
                g.title.clone(),
                g.rows.iter().map(|r| title(r).to_owned()).collect(),
            )
        })
        .collect()
}

fn choice(s: &DeviceSnapshot, name: &str) -> Choice {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::Choice(c) if c.title == name => Some(c),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("a choice")
}

fn slider(s: &DeviceSnapshot, name: &str) -> Slider {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::Slider(c) if c.title == name => Some(c),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("a slider")
}

fn switch(s: &DeviceSnapshot, name: &str) -> Switch {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::Switch(c) if c.title == name => Some(c),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("a switch")
}

fn value(s: &DeviceSnapshot, name: &str) -> Value {
    rows(s)
        .into_iter()
        .find_map(|r| match r {
            Row::Value(c) if c.title == name => Some(c),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("a value")
}

fn on(c: &Choice) -> Vec<&str> {
    c.options
        .iter()
        .filter(|o| o.on)
        .map(|o| o.label.as_str())
        .collect()
}

fn owned(want: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    want.iter()
        .map(|(g, rows)| {
            (
                (*g).to_owned(),
                rows.iter().map(|r| (*r).to_owned()).collect(),
            )
        })
        .collect()
}

// provenance: derived-doc: scene `bose`.
#[test]
fn the_ultra_earbuds_have_every_group_of_the_mock() {
    assert_eq!(
        layout(&ultra()),
        owned(&[
            ("Noise control", &["Mode", "Noise cancelling level"]),
            (
                "Sound",
                &["EQ preset", "Bass", "Mid", "Treble", "Spatial audio"]
            ),
            ("On calls", &["Sidetone", "Auto answer"]),
            (
                "Wearing",
                &[
                    "Left earbud",
                    "Right earbud",
                    "Auto pause",
                    "Auto transparency"
                ]
            ),
            (
                "Voice prompts",
                &["Voice prompts", "Prompt language", "Announce battery level"]
            ),
            ("Connected devices", &["Connect to two devices"]),
        ])
    );
    assert_eq!(
        groups(&ultra()).1.as_deref(),
        Some(
            "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on \
             this model yet: sidetone, voice prompts. A change counts only when the earbuds confirm it."
        )
    );
}

// provenance: derived-doc: scenes `bose-qc35ii` and `bose-qc35`. The QC35 family has no multipoint
// row though its table once had one, and only the II has sidetone.
#[test]
fn the_qc35_family_has_its_own_rows() {
    let prompts: &[&str] = &["Voice prompts", "Prompt language"];
    assert_eq!(
        layout(&qc35_ii()),
        owned(&[
            ("Noise control", &["Noise cancelling"]),
            ("On calls", &["Sidetone"]),
            ("Voice prompts", prompts),
            ("Power", &["Auto power off"]),
        ])
    );
    let mut old = qc35_ii();
    old.model = Some("QuietComfort 35");
    assert_eq!(
        layout(&old),
        owned(&[
            ("Noise control", &["Noise cancelling"]),
            ("Voice prompts", prompts),
            ("Power", &["Auto power off"]),
        ])
    );
    let off = choice(&qc35_ii(), "Auto power off");
    let labels: Vec<_> = off.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(
        labels,
        ["Never", "5 min", "20 min", "40 min", "1 hour", "3 hours"]
    );
    assert_eq!(on(&off), ["20 min"]);
    assert_eq!(
        off.write(5),
        Some(Setting::Bose(BoseSetting::AutoPowerOff(180)))
    );
    assert_eq!(
        choice(&qc35_ii(), "Noise cancelling").write(1),
        Some(Setting::Bose(BoseSetting::Anr(AnrMode::Low)))
    );
}

// provenance: derived-doc: scenes `bose-reads` and `bose-reads-headphones`; docs/bose-id-audit.md
// "Models" and "Off": the `QuietComfort` Earbuds II were only read until 2026-12-28; their mode still is, and they do not say
// whether an earbud is in the ear. The Sport Open Earbuds give battery and firmware.
#[test]
fn a_model_with_nothing_to_change_shows_what_it_reports() {
    let mut buds = device(
        "Pier Buds",
        "QuietComfort Earbuds II",
        DeviceClass::Earbuds,
        SettingsSupport::CliOnly,
        BoseReadings {
            in_ear: vec![
                PartReading {
                    part: Part::Left,
                    reading: absent(),
                },
                PartReading {
                    part: Part::Right,
                    reading: absent(),
                },
            ],
            multipoint: absent(),
            auto_transparency: live(true),
            ..ultra_headphones_readings()
        },
    );
    assert_eq!(
        layout(&buds),
        owned(&[
            ("Noise control", &["Mode", "Noise cancelling level"]),
            ("Sound", &["EQ preset", "Bass", "Mid", "Treble"]),
            ("On calls", &["Sidetone", "Auto answer"]),
            ("Wearing", &["Auto pause", "Auto transparency"]),
            (
                "Voice prompts",
                &["Voice prompts", "Prompt language", "Announce battery level"]
            ),
        ])
    );
    let mode = value(&buds, "Mode");
    assert_eq!(
        (mode.value.as_deref(), mode.sub.as_deref()),
        (Some("Quiet"), Some(NOT_CONFIRMED_IN_MOCK))
    );
    assert!(choice(&buds, "EQ preset").enabled && choice(&buds, "Sidetone").enabled);
    assert!(switch(&buds, "Voice prompts").write().is_some());
    assert_ne!(groups(&buds).1.as_deref(), Some(ONLY_SHOWN_IN_MOCK));
    assert_eq!(
        value(&buds, "Noise cancelling level").sub.as_deref(),
        Some("The mode sets the noise cancelling level on this model."),
        "no mode can be chosen here"
    );
    let sentence = "Settings for this model aren't supported yet; what it reports is shown.";
    buds.model = Some("Sport Open Earbuds");
    buds.settings = SettingsSupport::ReadingsOnly;
    buds.bose = Some(Box::new(nothing()));
    assert_eq!(layout(&buds), owned(&[("Readings", &["Firmware"])]));
    assert_eq!(groups(&buds).1.as_deref(), Some(sentence));
}

// provenance: derived-doc: docs/bose-id-audit.md "Models" (four models are sent nothing): the page
// says so (`view::device::settings_notice`) and has no settings to draw.
#[test]
fn a_model_that_is_only_recognised_has_no_page() {
    let s = device(
        "Old Buds",
        "SoundSport",
        DeviceClass::Earbuds,
        SettingsSupport::NotSupported,
        nothing(),
    );
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}

fn ultra_headphones_readings() -> BoseReadings {
    BoseReadings {
        noise_cancelling: live(Cnc {
            level: 10,
            enabled: true,
        }),
        audio_mode: live(QUIET),
        eq: live(bands([0, 0, 0])),
        spatial: live(SpatialMode::Off),
        multipoint: live(true),
        auto_answer: live(false),
        auto_pause: live(true),
        sidetone: live(Sidetone::Medium),
        voice_prompts: live(prompts(Some(false))),
        auto_power_off: live(60),
        ..nothing()
    }
}

/// The mock's Harbour Cans: a `QuietComfort` Ultra Headphones.
fn ultra_headphones() -> DeviceSnapshot {
    device(
        "Harbour Cans",
        "QuietComfort Ultra Headphones",
        DeviceClass::Headphones,
        SettingsSupport::CliOnly,
        ultra_headphones_readings(),
    )
}

/// The mock's Desk Cans: a Noise Cancelling Headphones 700.
fn nc700(enabled: bool) -> DeviceSnapshot {
    device(
        "Desk Cans",
        "Noise Cancelling Headphones 700",
        DeviceClass::Headphones,
        SettingsSupport::CliOnly,
        BoseReadings {
            noise_cancelling: live(Cnc { level: 6, enabled }),
            eq: live(bands([0, 0, 0])),
            multipoint: live(true),
            sidetone: live(Sidetone::Medium),
            auto_power_off: live(180),
            ..nothing()
        },
    )
}

// provenance: derived-doc: scene `bose-ultra-headphones`; docs/bose-id-audit.md "Models" (4066): the
// vendor's app changes everything here but the level and spatial audio.
#[test]
fn the_ultra_headphones_have_every_group_of_the_mock() {
    let s = ultra_headphones();
    assert_eq!(
        layout(&s),
        owned(&[
            ("Noise control", &["Mode", "Noise cancelling level"]),
            (
                "Sound",
                &["EQ preset", "Bass", "Mid", "Treble", "Spatial audio"]
            ),
            ("On calls", &["Sidetone", "Auto answer"]),
            ("Wearing", &["Auto pause"]),
            (
                "Voice prompts",
                &["Voice prompts", "Prompt language", "Announce battery level"]
            ),
            ("Connected devices", &["Connect to two devices"]),
            ("Power", &["Auto power off"]),
        ])
    );
    let values: Vec<_> = rows(&s)
        .iter()
        .filter(|r| matches!(r, Row::Value(_)))
        .map(|r| title(r).to_owned())
        .collect();
    // Spatial audio can be changed since 2026-12-25 (dc-protocol `bose::guard::tests`).
    assert_eq!(values, ["Noise cancelling level"]);
    assert_eq!(
        switch(&s, "Auto answer").sub.as_deref(),
        Some("Answers calls while you wear the headphones")
    );
    assert_eq!(
        switch(&s, "Auto pause").sub.as_deref(),
        Some("The headphones pause music when you take them off")
    );
    let off = choice(&s, "Auto power off");
    let labels: Vec<_> = off.options.iter().map(|o| o.label.as_str()).collect();
    // Every time the vendor's app has, since 2026-12-25 (docs/bose-id-audit.md, "Opened on 2026-12-25").
    assert_eq!(
        labels,
        ["Never", "5 min", "20 min", "40 min", "1 hour", "3 hours"]
    );
}

// provenance: derived-doc: scenes `bose-nc700` and `bose-nc700-off`; bosectl NOTES.md :53-125
// (67386bf): a switch and a level of 0 to 10, which changes only while noise cancelling is on.
#[test]
fn the_nc700_takes_a_level_and_a_switch() {
    let s = nc700(true);
    assert_eq!(
        layout(&s),
        owned(&[
            (
                "Noise control",
                &["Noise cancelling", "Noise cancelling level"]
            ),
            ("Sound", &["EQ preset", "Bass", "Mid", "Treble"]),
            ("On calls", &["Sidetone"]),
            ("Connected devices", &["Connect to two devices"]),
            ("Power", &["Auto power off"]),
        ])
    );
    let asked = |level, enabled| Setting::Bose(BoseSetting::NoiseCancelling { level, enabled });
    assert_eq!(
        switch(&s, "Noise cancelling").write(),
        Some(asked(None, Some(false)))
    );
    let level = slider(&s, "Noise cancelling level");
    assert_eq!((level.range.min, level.range.max), (0, 10));
    assert_eq!((level.value, level.enabled), (6, true));
    assert_eq!(level.write(10), Some(asked(Some(10), None)));
    let two = value(&s, "Connect to two devices");
    assert_eq!(two.value.as_deref(), Some("On"));
    assert_eq!(
        two.sub.as_deref(),
        Some("This model does not let multipoint be switched.")
    );

    let s = nc700(false);
    assert_eq!(
        switch(&s, "Noise cancelling").write(),
        Some(asked(None, Some(true)))
    );
    let level = slider(&s, "Noise cancelling level");
    assert!(!level.enabled);
    assert_eq!(
        level.sub.as_deref(),
        Some("The level changes only while noise cancelling is on.")
    );
}

// provenance: derived-doc: docs/bose-id-audit.md "Models" (402F: level and mode) and "Off" (no
// source shows its switch). Its equalizer goes by the vendor's app since 2026-12-28.
#[test]
fn the_2020_earbuds_take_a_level_and_show_the_switch() {
    let mut s = nc700(true);
    s.model = Some("QuietComfort Earbuds");
    s.class = Some(DeviceClass::Earbuds);
    s.bose.as_mut().unwrap().audio_mode = live(AudioMode {
        index: AudioMode::NONE_ACTIVE,
        name: None,
    });
    assert!(slider(&s, "Noise cancelling level").enabled);
    let row = value(&s, "Noise cancelling");
    assert_eq!(
        (row.value.as_deref(), row.sub.as_deref()),
        (Some("On"), Some(NOT_CONFIRMED_IN_MOCK))
    );
    assert!(slider(&s, "Bass").enabled);
    let mode = choice(&s, "Mode");
    assert_eq!(on(&mode), [""; 0]);
    assert_eq!(
        mode.notes,
        ["Mode: no saved mode active. No option is selected."]
    );
}

// provenance: derived-doc: docs/bose-id-audit.md "Models" (4068): two modes, whose names are in no
// source, so they are offered by number.
#[test]
fn modes_without_a_name_are_offered_by_number() {
    let mut s = ultra_headphones();
    s.model = Some("Ultra Open Earbuds");
    s.class = Some(DeviceClass::Earbuds);
    s.bose.as_mut().unwrap().audio_mode = live(AudioMode {
        index: 1,
        name: None,
    });
    let mode = choice(&s, "Mode");
    let labels: Vec<_> = mode.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["Mode 0", "Mode 1"]);
    assert_eq!(on(&mode), ["Mode 1"]);
    assert!(mode.sub.is_some());
    assert_eq!(
        mode.write(0),
        Some(Setting::Bose(BoseSetting::AudioMode(0)))
    );
}

// provenance: derived-doc: `BudsLink` issue 163 (a 4075 does not push a change made in the vendor's
// app); rule A1: its equalizer is dated, and no other model's is.
#[test]
fn an_equalizer_that_is_not_pushed_is_dated() {
    let mut s = ultra_headphones();
    let note = |s: &DeviceSnapshot| {
        groups(s)
            .0
            .into_iter()
            .find(|g| g.title == "Sound")
            .and_then(|g| g.note)
    };
    assert_eq!(note(&s), None);
    s.model = Some("QuietComfort Headphones");
    assert!(
        note(&s)
            .is_some_and(|n| n.starts_with("Equalizer read at 14:32. A change made in another"))
    );
}

// provenance: derived-doc: scene `bose-left-out`; docs/bose-id-audit.md "Found": a clear left bit
// says nothing, so the page never says "Not in ear" for it.
#[test]
fn a_left_earbud_that_is_not_reported_is_not_called_out() {
    let s = with(|r| {
        r.in_ear = vec![
            PartReading {
                part: Part::Left,
                reading: Reading::Error(ReadError::NotReported),
            },
            part(Part::Right, false),
        ];
    });
    let left = value(&s, "Left earbud");
    assert_eq!(left.value, None);
    assert_eq!(
        left.sub.as_deref(),
        Some("The earbuds do not reliably report when this one is out.")
    );
    assert_eq!(
        value(&s, "Right earbud").value.as_deref(),
        Some("Not in ear")
    );
}

// provenance: derived-doc: scenes `bose`, `bose-mode-wait` and `bose-mode-own`; rule A5.
#[test]
fn a_mode_is_on_only_when_the_device_confirmed_it() {
    let mode = choice(&ultra(), "Mode");
    assert_eq!(on(&mode), ["Quiet"]);
    assert_eq!(
        mode.write(2),
        Some(Setting::Bose(BoseSetting::AudioMode(2)))
    );

    let s = with(|r| r.audio_mode = pending(AWARE, QUIET));
    let mode = choice(&s, "Mode");
    assert_eq!(on(&mode), ["Quiet"]);
    assert!(mode.options[1].pending && !mode.enabled);
    assert_eq!(
        mode.line,
        WriteLine::Waiting(format!("Waiting for {NAME} to confirm\u{2026}"))
    );
    assert!(!switch(&s, "Auto pause").enabled, "one write at a time");

    let s = with(|r| {
        r.audio_mode = live(AudioMode {
            index: 4,
            name: None,
        });
    });
    let mode = choice(&s, "Mode");
    assert_eq!(on(&mode), [""; 0]);
    assert_eq!(
        mode.notes,
        ["Mode: mode 4 (name not read). No option is selected."]
    );
}

// provenance: derived-doc: scene `bose`; docs/bose-id-audit.md "Off" (0x0105 is only read).
#[test]
fn the_noise_cancelling_level_is_a_value_with_its_reason() {
    let level = value(&ultra(), "Noise cancelling level");
    assert_eq!(level.value.as_deref(), Some("10"));
    assert_eq!(
        level.sub.as_deref(),
        Some("The mode sets the noise cancelling level on this model; choose a mode instead.")
    );
    let s = with(|r| {
        r.noise_cancelling = live(Cnc {
            level: 3,
            enabled: false,
        });
    });
    assert_eq!(
        value(&s, "Noise cancelling level").value.as_deref(),
        Some("Off (level 3)")
    );
}

// provenance: derived-upstream: QCUltraEarbuds.js eq.presets (bassBoost is 8, 0, 0), c7d169b;
// scenes `bose-eq-wait`, `bose-eq-custom` and `bose-band-failed`.
#[test]
fn a_preset_is_three_gains_and_its_write_is_told_once() {
    let preset = choice(&ultra(), "EQ preset");
    assert_eq!(on(&preset), ["Flat"]);
    assert_eq!(
        preset.write(1),
        Some(Setting::Bose(BoseSetting::Eq([Some(8), Some(0), Some(0)])))
    );
    assert_eq!(
        slider(&ultra(), "Mid").write(0),
        Some(Setting::Bose(BoseSetting::Eq([None, Some(-8), None])))
    );

    let s = with(|r| r.eq = pending(bands([8, 0, 0]), bands([0, 0, 0])));
    let preset = choice(&s, "EQ preset");
    assert!(preset.options[1].pending);
    assert!(matches!(preset.line, WriteLine::Waiting(_)));
    let bass = slider(&s, "Bass");
    assert_eq!((bass.value, &bass.line), (0, &WriteLine::None));
    assert!(!bass.enabled);

    let s = with(|r| r.eq = live(bands([3, 0, -2])));
    let preset = choice(&s, "EQ preset");
    assert_eq!(on(&preset), [""; 0]);
    assert_eq!(preset.notes, ["EQ preset: Custom. No option is selected."]);
    assert_eq!(slider(&s, "Treble").words, "-2");

    let s = with(|r| r.eq = not_confirmed(bands([4, 0, 0]), bands([0, 0, 0])));
    assert_eq!(choice(&s, "EQ preset").line, WriteLine::None);
    let bass = slider(&s, "Bass");
    assert_eq!(
        bass.line,
        WriteLine::NotConfirmed {
            text: format!("{NAME} did not confirm the change. Still 0.")
        }
    );
    assert_eq!(
        bass.retry,
        Some(Setting::Bose(BoseSetting::Eq([Some(4), None, None])))
    );
    assert_eq!(slider(&s, "Treble").line, WriteLine::None);
}

// provenance: derived-doc: rule A1: a report this page has no bands for is said, not guessed at.
#[test]
fn an_equalizer_of_another_size_has_no_control() {
    let s = with(|r| r.eq = live(bands([0, 0, 0]).into_iter().take(2).collect()));
    assert_eq!(
        value(&s, "Equalizer").value.as_deref(),
        Some("2 bands, not the expected three")
    );
}

// provenance: derived-upstream: boseBudsConfig.js VoicePrompt :103-127 (bits 0 to 6 of the list),
// c7d169b; scene `bose-ultra-headphones`.
#[test]
fn voice_prompts_offer_the_languages_the_device_lists() {
    let languages = choice(&ultra_headphones(), "Prompt language");
    let labels: Vec<_> = languages.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "English (UK)",
            "English (US)",
            "French",
            "Italian",
            "German",
            "Spanish (Spain)",
            "Spanish (Mexico)"
        ]
    );
    assert_eq!(on(&languages), ["English (US)"]);
    assert_eq!(
        languages.write(4),
        Some(Setting::Bose(BoseSetting::VoicePrompts {
            enabled: None,
            language: Some(Language::German),
            battery_announce: None,
        }))
    );
    assert_eq!(
        switch(&ultra_headphones(), "Announce battery level").write(),
        Some(Setting::Bose(BoseSetting::VoicePrompts {
            enabled: None,
            language: None,
            battery_announce: Some(true),
        }))
    );
}

// provenance: derived-doc: scenes `bose` and `devices-single` (the approved Bose lines), and
// `bose-error`: a setting the device refused to report keeps its row and says why. The Ultra Earbuds
// only show it: no source shows them accepting a change (docs/bose-id-audit.md, "Off").
#[test]
fn multipoint_says_what_turning_it_off_does() {
    let shown = value(&ultra(), "Connect to two devices");
    assert_eq!(shown.value.as_deref(), Some("On"));
    assert_eq!(shown.sub.as_deref(), Some(NOT_CONFIRMED_IN_MOCK));
    let two = switch(&ultra_headphones(), "Connect to two devices");
    assert_eq!(
        two.sub.as_deref(),
        Some("Turning it off disconnects the other device.")
    );
    let mut s = ultra_headphones();
    s.bose.as_mut().unwrap().multipoint = live(false);
    assert_eq!(
        switch(&s, "Connect to two devices").sub.as_deref(),
        Some("The headphones keep one connection at a time.")
    );
    let why = "the device reported an error for this request";
    let s = with(|r| {
        r.multipoint = Reading::Unsupported {
            reason: why.to_owned(),
        };
    });
    let row = value(&s, "Connect to two devices");
    let line = "The device reported an error for this request.";
    assert_eq!((row.value, row.sub.as_deref()), (None, Some(line)));
}

// provenance: derived-doc: scene `bose-unrec`; rule A3 (an unknown code is named, never mapped).
#[test]
fn an_unknown_code_selects_nothing() {
    let mut s = ultra_headphones();
    s.bose.as_mut().unwrap().sidetone = live(Sidetone::Unknown(5));
    let c = choice(&s, "Sidetone");
    assert_eq!(on(&c), [""; 0]);
    assert_eq!(
        c.notes,
        ["Sidetone: unrecognised value (0x05). No option is selected."]
    );
}

// provenance: derived-doc: scene `bose`; docs/bose-id-audit.md "What Bose's app writes": both were only shown until 2026-12-28. The
// app has the switch of the prompts only where the device says that the user may use it; the language stays.
#[test]
fn the_ultra_earbuds_change_sidetone_and_voice_prompts() {
    let s = ultra();
    assert_eq!(
        choice(&s, "Sidetone").write(3),
        Some(Setting::Bose(BoseSetting::Sidetone(Sidetone::High)))
    );
    assert!(switch(&s, "Voice prompts").write().is_some());
    let s = with(|r| {
        let mut fixed = prompts(Some(false));
        fixed.may_switch = false;
        r.voice_prompts = live(fixed);
    });
    let row = value(&s, "Voice prompts");
    assert_eq!(
        (row.value.as_deref(), row.sub.as_deref()),
        (
            Some("On"),
            Some("This model does not let its voice prompts be switched on or off.")
        )
    );
    assert!(choice(&s, "Prompt language").enabled);
}

// provenance: derived-doc: scene `bose-reads`; docs/bose-id-audit.md "Off". Where most settings are
// not confirmed the footnote says it once; a lost link has a footnote of its own, and the rows keep the
// reason. No model has most of its settings so since 2026-12-28, so the page is made by hand.
#[test]
fn the_reason_most_rows_share_is_said_once() {
    let mut buds = ultra();
    buds.model = Some("QuietComfort Earbuds II");
    let (rows, _) = groups(&buds);
    let sub = |page: &Page| {
        let Page::Groups { groups, .. } = page else {
            panic!("groups")
        };
        let mut rows = groups.iter().flat_map(|g| &g.rows);
        rows.find_map(|r| match r {
            Row::Value(v) if v.title == "Mode" => Some(v.sub.clone()),
            Row::Value(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::ModeStrip(_)
            | Row::Reason(_) => None,
        })
        .unwrap()
    };
    let reason = Some(NOT_CONFIRMED_IN_MOCK.to_owned());
    let mut page = Page::Groups {
        groups: rows,
        footnote: Some("The link is lost.".to_owned()),
    };
    say_once(&mut page);
    assert_eq!(sub(&page), reason);
    if let Page::Groups { footnote, .. } = &mut page {
        *footnote = Some(ONLY_SHOWN_IN_MOCK.to_owned());
    }
    say_once(&mut page);
    assert_eq!(sub(&page), None);
}

// provenance: derived-doc: scenes `bose-nc700` and `bose-own`; what is offered is the device's own list
// (docs/bose-id-audit.md, "What the device answers for"), the words are dc-api's.
#[test]
fn what_the_device_answered_for_has_a_row_and_nothing_else_does() {
    assert!(
        !layout(&ultra())
            .iter()
            .any(|(title, _)| title == "Controls")
    );
    let s = with(|r| {
        for (own, on) in [
            (Own::AutoVolume, true),
            (Own::TouchControls, true),
            (Own::Wearing, true),
            // Said by "Auto pause" already.
            (Own::WearPause, true),
            (Own::FlipToOff, false),
        ] {
            r.own.insert(own, live(on));
        }
        r.shortcuts = [(4, vec![1, 14]), (3, vec![1])]
            .map(|(button, offered)| BoseShortcut {
                button,
                press: 9,
                offered,
                action: live(1),
            })
            .to_vec();
    });
    let page = layout(&s);
    let of = |title: &str| &page.iter().find(|(t, _)| t == title).unwrap().1;
    assert_eq!(
        *of("Controls"),
        ["Touch controls", "Left shortcut", "Right shortcut"]
    );
    assert_eq!(of("Sound").last().unwrap(), "Adaptive volume");
    assert_eq!(*of("Power"), ["Turn off when upside down"]);
    assert!(!of("Wearing").contains(&"Pause when taken off".to_owned()));
    assert_eq!(
        switch(&s, "Touch controls").write(),
        Some(Setting::Bose(BoseSetting::Own(Own::TouchControls, false)))
    );
    let left = choice(&s, "Left shortcut");
    assert_eq!(left.sub.as_deref(), Some("Press and hold"));
    assert_eq!(
        left.write(1),
        Some(Setting::Bose(BoseSetting::Shortcut(4, 14)))
    );
    // One thing to choose is nothing to choose.
    let right = value(&s, "Right shortcut");
    assert_eq!(right.value.as_deref(), Some("Voice assistant"));
    let note = groups(&s).1.unwrap();
    assert!(
        note.contains("adaptive volume") && note.contains("what the button does"),
        "{note}"
    );
}

// provenance: derived-doc: scenes `bose-lost` and `bose-noanswer`; rules A1 and A2.
#[test]
fn nothing_can_be_changed_without_a_current_value() {
    let gone = lost(ultra());
    assert!(!choice(&gone, "Mode").enabled);
    assert!(!slider(&gone, "Bass").enabled);
    assert!(switch(&gone, "Auto pause").write().is_none());

    let mut s = with(|r| {
        r.audio_mode = Reading::Error(ReadError::NoReply);
        r.eq = Reading::Error(ReadError::NoReply);
        r.voice_prompts = Reading::Error(ReadError::NoReply);
    });
    s.firmware = Reading::Error(ReadError::NoReply);
    let why = format!("{NAME} did not answer.");
    for name in ["Mode", "EQ preset", "Bass", "Prompt language"] {
        let row = value(&s, name);
        assert_eq!((row.value, row.sub), (None, Some(why.clone())), "{name}");
    }
    assert!(
        !rows(&s)
            .iter()
            .any(|r| title(r) == "Announce battery level"),
        "not known to be on this device"
    );
}

// provenance: derived-doc: `view::brands`: a brand answers by the model alone.
#[test]
fn another_brand_has_no_bose_page() {
    let mut s = ultra();
    s.bose = None;
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}
