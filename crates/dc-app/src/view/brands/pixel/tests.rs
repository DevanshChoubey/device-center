//! The Pixel Buds page by what the buds report. Every expected line is the mock's
//! (design/mock/brands/pixel.js and `pageKit`, approved 2026-12-21 by the coordinator, under the
//! owner's delegation), unless a test says otherwise. The values are made up.

use dc_api::pixel::{HoldActions, PixelReadings};
use dc_core::{Brand, Freshness, LinkState, ReadError, Timestamp};

use super::*;
use crate::view::fixtures::{at, live_at, now, studio_cans};
use crate::view::galaxy::WriteLine;
use crate::view::kit::{Choice, Group, ModeStrip, Row, Skeleton, Slider, Switch};
use crate::view::labels::ModeStatus;

fn live<T>(value: T) -> Reading<T> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn held<T>(value: T) -> Reading<WriteState<T>> {
    live(WriteState::Confirmed(value))
}

fn pending<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    live(WriteState::Pending {
        requested,
        last_confirmed,
        since: Timestamp::from_millis(0),
    })
}

fn failed<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    live(WriteState::NotConfirmed {
        requested,
        last_confirmed,
    })
}

fn bands(gains: [i8; 5]) -> EqBands {
    EqBands::new(gains).unwrap()
}

/// Buds with every reading: noise cancelling, Adaptive offered, Bass boost.
fn readings() -> PixelReadings {
    PixelReadings {
        noise_control: held(AncState::Known(NoiseMode::NoiseCancelling)),
        noise_modes: live(vec![
            NoiseMode::Off,
            NoiseMode::Transparency,
            NoiseMode::NoiseCancelling,
            NoiseMode::Adaptive,
        ]),
        volume_eq: held(true),
        eq: held(bands([5, 3, 0, 0, 0])),
        eq_preset: live(PixelEqPreset::BassBoost),
        last_saved_eq: live(bands([2, 1, 0, 1, 0])),
        hold_modes: held(GestureLoop {
            active: true,
            off: false,
            aware: true,
            adaptive: true,
        }),
        hold_actions: held(HoldActions {
            left: HoldAction::NoiseControl,
            right: HoldAction::VoiceAssistant,
        }),
        balance: held(0),
        in_ear_detection: held(true),
        touch_controls: held(true),
        multipoint: held(true),
        mono: held(false),
        volume_notifications: held(true),
        conversation_detection: held(true),
        case_alerts: held(true),
        case_return_sound: held(true),
        head_gestures: held(false),
    }
}

fn buds(p: PixelReadings) -> DeviceSnapshot {
    model("Pixel Buds Pro 2", p)
}

fn model(name: &'static str, p: PixelReadings) -> DeviceSnapshot {
    let mut s = studio_cans(72);
    s.name = Some("Pocket Buds".to_owned());
    s.model = Some(name);
    s.brand = Some(Brand::Google);
    s.class = Some(dc_core::DeviceClass::Earbuds);
    s.pixel = Some(p);
    s
}

fn groups_with(s: &DeviceSnapshot, writes: &Writes) -> (Vec<Group>, Option<String>) {
    match page(s, writes, &now()) {
        Some(Page::Groups { groups, footnote }) => (groups, footnote),
        other => panic!("not groups: {other:?}"),
    }
}

fn rows(p: PixelReadings) -> Vec<Row> {
    groups_with(&buds(p), &Writes::new())
        .0
        .into_iter()
        .flat_map(|g| g.rows)
        .collect()
}

fn strip(rows: &[Row]) -> &ModeStrip {
    rows.iter()
        .find_map(|r| {
            if let Row::ModeStrip(m) = r {
                Some(m)
            } else {
                None
            }
        })
        .expect("the strip")
}

fn presets(rows: &[Row]) -> &Choice {
    rows.iter()
        .find_map(|r| {
            if let Row::Choice(c) = r
                && c.title == "EQ preset"
            {
                Some(c)
            } else {
                None
            }
        })
        .expect("the presets")
}

/// The equalizer's sliders.
fn sliders(rows: &[Row]) -> Vec<&Slider> {
    rows.iter()
        .filter_map(|r| {
            if let Row::Slider(s) = r
                && s.title != "Balance"
            {
                Some(s)
            } else {
                None
            }
        })
        .collect()
}

fn switch<'a>(rows: &'a [Row], title: &str) -> &'a Switch {
    rows.iter()
        .find_map(|r| {
            if let Row::Switch(s) = r
                && s.title == title
            {
                Some(s)
            } else {
                None
            }
        })
        .expect("the switch")
}

fn named<'a>(rows: &'a [Row], title: &str) -> Option<(&'a str, Option<&'a str>, Option<&'a str>)> {
    values(rows).into_iter().find(|v| v.0 == title)
}

fn values(rows: &[Row]) -> Vec<(&str, Option<&str>, Option<&str>)> {
    rows.iter()
        .filter_map(|r| {
            if let Row::Value(v) = r {
                Some((v.title.as_str(), v.sub.as_deref(), v.value.as_deref()))
            } else {
                None
            }
        })
        .collect()
}

fn set(setting: PixelSetting) -> Setting {
    Setting::Pixel(setting)
}

#[expect(clippy::too_many_lines, reason = "one expected row per reading")]
#[test]
fn every_reading_has_its_row() {
    let (groups, footnote) = groups_with(&buds(readings()), &Writes::new());
    let titles: Vec<&str> = groups.iter().map(|g| g.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Noise control",
            "Sound",
            "Equalizer",
            "Controls",
            "Press-and-hold modes",
            "Connection"
        ]
    );
    assert_eq!(
        footnote.as_deref(),
        Some("Every setting shows what the earbuds last confirmed.")
    );
    assert_eq!(groups[0].note, None);

    let rows = rows(readings());
    let strip = strip(&rows);
    let labels: Vec<&str> = strip.block.buttons.iter().map(|b| b.label).collect();
    assert_eq!(
        labels,
        ["Off", "Transparency", "Noise Cancelling", "Adaptive"]
    );
    assert_eq!(
        strip.write(3),
        Some(set(PixelSetting::NoiseControl(NoiseMode::Adaptive)))
    );
    let choice = presets(&rows);
    let labels: Vec<&str> = choice.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Default",
            "Bass boost",
            "Bass reducer",
            "Balanced",
            "Vocal boost",
            "Clarity",
            "Last saved"
        ]
    );
    assert!(choice.options[1].on);
    assert_eq!(
        choice.write(6),
        Some(set(PixelSetting::EqPreset(PixelEqPreset::LastSaved)))
    );
    let curve: Vec<(&str, &str)> = sliders(&rows)
        .iter()
        .map(|s| (s.title.as_str(), s.words.as_str()))
        .collect();
    assert_eq!(
        curve,
        [
            ("Low bass", "+5 dB"),
            ("Bass", "+3 dB"),
            ("Mid", "0 dB"),
            ("Treble", "0 dB"),
            ("Upper treble", "0 dB")
        ]
    );
    assert_eq!(
        values(&rows),
        [
            (
                "Volume notifications",
                Some("This notice protects your hearing, so Device Center only shows it."),
                Some("On")
            ),
            ("Last saved equalizer", None, Some("+2 +1 0 +1 0 dB")),
        ]
    );
    let switches: Vec<&str> = rows
        .iter()
        .filter_map(|r| {
            if let Row::Switch(s) = r {
                Some(s.title.as_str())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        switches,
        [
            "Volume EQ",
            "Mono audio",
            "Conversation detection",
            "Case alerts",
            "Case return sound",
            "In-ear detection",
            "Touch controls",
            "Head gestures",
            "Noise control off",
            "Transparency",
            "Noise cancelling",
            "Adaptive",
            "Multipoint"
        ]
    );
    assert_eq!(
        switch(&rows, "Head gestures").write(),
        Some(set(PixelSetting::Switch(PixelSwitch::HeadGestures, true)))
    );
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "one flag per mode, in the order of the chips"
)]
fn hold(active: bool, off: bool, aware: bool, adaptive: bool) -> GestureLoop {
    GestureLoop {
        active,
        off,
        aware,
        adaptive,
    }
}

/// The page's rows while press and hold goes through `modes`.
fn hold_rows(modes: Reading<WriteState<GestureLoop>>) -> Vec<Row> {
    let mut p = readings();
    p.hold_modes = modes;
    rows(p)
}

const HOLD_TITLES: [&str; 4] = [
    "Noise control off",
    "Transparency",
    "Noise cancelling",
    "Adaptive",
];

// Scenes `pixel`, `pixel-modes-two`. provenance: derived-doc: at least two flags are on
// (docs/pixel-id-audit.md, setting 12). The buds take the whole set, so each switch sends the three
// others as the buds hold them.
#[test]
fn a_press_and_hold_mode_changes_alone_and_two_stay_on() {
    let three = hold_rows(held(hold(true, false, true, true)));
    for (title, on, next) in [
        ("Noise control off", false, hold(true, true, true, true)),
        ("Transparency", true, hold(true, false, false, true)),
        ("Noise cancelling", true, hold(false, false, true, true)),
        ("Adaptive", true, hold(true, false, true, false)),
    ] {
        let row = switch(&three, title);
        assert_eq!((row.on, row.enabled), (on, true), "{title}");
        assert_eq!(row.write(), Some(set(PixelSetting::HoldModes(next))));
    }
    assert_eq!(
        switch(&three, "Adaptive").sub.as_deref(),
        Some("When this is off, Noise control offers Adaptive only while it is in use.")
    );

    let two = hold_rows(held(hold(true, false, true, false)));
    for title in HOLD_TITLES {
        let row = switch(&two, title);
        assert_eq!(row.enabled, !row.on, "{title}");
        assert_eq!(row.write().is_some(), !row.on, "{title}");
        if row.on {
            assert_eq!(row.sub.as_deref(), Some("At least two modes must stay on."));
        }
    }
}

// Scenes `pixel-modes-wait`, `pixel-modes-failed` (rule A5): the write speaks on its own mode's row.
#[test]
fn a_press_and_hold_mode_waits_for_the_buds() {
    let (want, was) = (hold(true, true, true, true), hold(true, false, true, true));
    let waiting = hold_rows(pending(want, was));
    for title in HOLD_TITLES {
        let row = switch(&waiting, title);
        let own = title == "Noise control off";
        assert!(!row.enabled, "{title}: one write at a time");
        assert_eq!(row.pending, own, "{title}");
        assert_eq!(row.on, !own, "{title}: as confirmed");
        assert_eq!(row.line != WriteLine::None, own, "{title}");
    }

    let not_confirmed = hold_rows(failed(want, was));
    let row = switch(&not_confirmed, "Noise control off");
    assert_eq!(
        row.line,
        WriteLine::NotConfirmed {
            text: "Pocket Buds did not confirm the change. Still off.".to_owned()
        }
    );
    assert_eq!(row.retry, Some(set(PixelSetting::HoldModes(want))));
    assert!(!row.on);
}

// provenance: docs/pixel-id-audit.md, "Settings beyond BudsLink": setting 12 is written on a Pro 2
// only. Without a value there is no switch either.
#[test]
fn press_and_hold_modes_have_switches_only_where_they_change() {
    for name in ["Pixel Buds Pro", "Pixel Buds 2a", "Pixel Buds"] {
        let (groups, _) = groups_with(&model(name, readings()), &Writes::new());
        let rows: Vec<Row> = groups.into_iter().flat_map(|g| g.rows).collect();
        assert_eq!(
            named(&rows, "Press-and-hold modes").and_then(|v| v.2),
            Some("Transparency, Noise cancelling, Adaptive"),
            "{name}"
        );
        assert!(
            !rows
                .iter()
                .any(|r| matches!(r, Row::Switch(s) if HOLD_TITLES.contains(&s.title.as_str()))),
            "{name}"
        );
    }
    let unread = hold_rows(Reading::Error(ReadError::NoReply));
    assert_eq!(
        named(&unread, "Press-and-hold modes").map(|v| v.2),
        Some(None)
    );
}

// our rule: Adaptive only where dc-api would send it, with its own reason where it would not
#[test]
fn adaptive_is_offered_only_where_the_buds_have_shown_it() {
    let three = vec![
        NoiseMode::Off,
        NoiseMode::Transparency,
        NoiseMode::NoiseCancelling,
    ];
    for (modes, note) in [
        (
            live(three),
            "These buds have not shown Adaptive, neither as their mode nor in their press-and-hold modes.",
        ),
        (
            Reading::Error(ReadError::NoReply),
            "Adaptive is offered once the buds report their noise control modes.",
        ),
    ] {
        let mut p = readings();
        p.noise_modes = modes;
        let (groups, _) = groups_with(&buds(p.clone()), &Writes::new());
        assert_eq!(groups[0].note.as_deref(), Some(note));
        assert_eq!(strip(&rows(p)).block.buttons.len(), 3);
    }
}

// observed (docs/pixel-id-audit.md): state 0 while nobody wears the buds
#[test]
fn a_state_that_is_no_mode_selects_none() {
    for (state, line) in [
        (
            AncState::Unavailable,
            "Noise control: not available right now. No option is selected.",
        ),
        (
            AncState::Unknown(7),
            "Noise control: unrecognised value (0x07). No option is selected.",
        ),
    ] {
        let mut p = readings();
        p.noise_control = held(state);
        let rows = rows(p);
        let strip = strip(&rows);
        assert!(strip.block.buttons.iter().all(|b| !b.on));
        assert_eq!(strip.block.status, ModeStatus::Note(line.to_owned()));
    }
}

// rule A5: a refusal is an answer, so the page does not say the buds left the change unanswered.
// The reason is dc-api's (session/pixel/write.rs `refusal`).
#[test]
fn a_refused_change_says_the_reason_of_the_buds() {
    const WHY: &str = "noise control is not available right now; the buds may have to be worn";
    let mut p = readings();
    p.noise_control = failed(
        AncState::Known(NoiseMode::Transparency),
        AncState::Unavailable,
    );
    let s = buds(p);
    let mut writes = Writes::new();
    writes.refuse(
        s.id,
        Setting::Pixel(PixelSetting::NoiseControl(NoiseMode::Transparency)),
        ApiError::Refused { reason: WHY },
    );
    let (groups, _) = groups_with(&s, &writes);
    assert_eq!(
        strip(&groups[0].rows).block.status,
        ModeStatus::Refused(sentence(WHY))
    );
    // without the refusal it was left unanswered
    let (groups, _) = groups_with(&s, &Writes::new());
    assert!(matches!(
        strip(&groups[0].rows).block.status,
        ModeStatus::Line { failed: true, .. }
    ));
}

#[test]
fn a_preset_write_speaks_on_the_preset_row_only() {
    let clarity = bands([-2, 0, 2, 3, 5]);
    let mut p = readings();
    p.eq = pending(clarity, bands([5, 3, 0, 0, 0]));
    let waiting = rows(p.clone());
    let choice = presets(&waiting);
    assert!(choice.options[5].pending);
    assert_eq!(
        choice.line,
        WriteLine::Waiting("Waiting for Pocket Buds to confirm\u{2026}".to_owned())
    );
    for band in sliders(&waiting) {
        assert_eq!(band.line, WriteLine::None, "{}", band.title);
        assert!(!band.enabled, "one write at a time");
    }
    assert!(!strip(&waiting).block.buttons[0].enabled);

    p.eq = failed(clarity, bands([5, 3, 0, 0, 0]));
    let rows = rows(p);
    let choice = presets(&rows);
    assert_eq!(
        choice.line,
        WriteLine::NotConfirmed {
            text: "Pocket Buds did not confirm the change. Still Bass boost.".to_owned()
        }
    );
    assert_eq!(
        choice.retry,
        Some(set(PixelSetting::EqPreset(PixelEqPreset::Clarity)))
    );
    assert!(sliders(&rows).iter().all(|b| b.line == WriteLine::None));
}

#[test]
fn a_band_write_speaks_on_its_own_row_only() {
    let want = bands([5, 3, 0, 2, 0]);
    let mut p = readings();
    p.eq = pending(want, bands([5, 3, 0, 0, 0]));
    let waiting = rows(p.clone());
    assert_eq!(presets(&waiting).line, WriteLine::None);
    let lines: Vec<&WriteLine> = sliders(&waiting).iter().map(|b| &b.line).collect();
    assert_eq!(
        *lines[3],
        WriteLine::Waiting("Waiting for Pocket Buds to confirm +2 dB\u{2026}".to_owned())
    );
    assert_eq!(lines.iter().filter(|l| ***l == WriteLine::None).count(), 4);

    p.eq = failed(want, bands([5, 3, 0, 0, 0]));
    let rows = rows(p);
    assert_eq!(presets(&rows).line, WriteLine::None);
    assert_eq!(
        sliders(&rows)[3].retry,
        Some(set(PixelSetting::EqBands(want)))
    );
}

// observed: Pixel Buds Pro 2, release_5.203: the phone set 0.1, 0.0, 0.3, 0.2, 0.2 dB (dc-protocol,
// pixel/captures/pro2_android.txt)
#[test]
fn tenths_are_shown_and_only_the_moved_band_changes() {
    let phone = EqBands::from_bits([0.1_f32, 0.0, 0.3, 0.2, 0.2].map(f32::to_bits)).unwrap();
    let mut p = readings();
    p.eq = held(phone);
    let rows = rows(p);
    let choice = presets(&rows);
    assert!(choice.options.iter().all(|o| !o.on));
    assert_eq!(choice.notes, ["EQ preset: Custom. No option is selected."]);
    let sliders = sliders(&rows);
    assert_eq!(sliders[2].words, "+0.3 dB");
    // the slider's second stop is -5 dB
    let Some(Setting::Pixel(PixelSetting::EqBands(moved))) = sliders[2].write(1) else {
        panic!("no write");
    };
    assert_eq!(moved.tenths(), [1, 0, -50, 2, 2]);
    assert_eq!(moved.bits()[0], phone.bits()[0]);
}

// Last saved bands that are a preset's have that preset's chip; bands never reported have none.
#[test]
fn last_saved_has_a_chip_only_when_it_is_its_own_curve() {
    let mut p = readings();
    p.last_saved_eq = live(bands([-1, 0, 4, 2, 0]));
    let same = rows(p.clone());
    assert_eq!(presets(&same).options.len(), 6);
    assert_eq!(
        named(&same, "Last saved equalizer").and_then(|v| v.2),
        Some("Vocal boost (-1 0 +4 +2 0 dB)")
    );
    p.last_saved_eq = Reading::Error(ReadError::NoReply);
    p.eq = held(bands([1, 0, 0, 0, 0]));
    let unread = rows(p);
    assert_eq!(presets(&unread).options.len(), 6);
    assert_eq!(
        presets(&unread).notes,
        ["EQ preset: custom or last saved bands. No option is selected."]
    );
}

fn no<T>(what: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: format!("these earbuds do not report {what}"),
    }
}

// dc-api's words for a refused read (session/pixel/values.rs `refused`), as a sentence
#[test]
fn buds_that_report_less_say_so_once_per_reading() {
    let mut p = readings();
    p.noise_control = no("noise control");
    p.eq = no("the equalizer");
    p.last_saved_eq = no("the last saved equalizer");
    p.hold_actions = no("press and hold");
    p.head_gestures = no("head gestures");
    let rows = rows(p);
    for (title, line) in [
        (
            "Noise control",
            "These earbuds do not report noise control.",
        ),
        ("Equalizer", "These earbuds do not report the equalizer."),
        (
            "Last saved equalizer",
            "These earbuds do not report the last saved equalizer.",
        ),
        (
            "Press and hold",
            "These earbuds do not report press and hold.",
        ),
        (
            "Head gestures",
            "These earbuds do not report head gestures.",
        ),
    ] {
        assert_eq!(named(&rows, title), Some((title, Some(line), None)));
    }
    assert_eq!(sliders(&rows), [] as [&Slider; 0]);
}

// provenance: docs/pixel-id-audit.md, "Settings beyond BudsLink": nothing beyond the first three
// settings is written on a 2a, and the press-and-hold modes are not written on a Pro
#[test]
fn a_setting_never_changed_on_a_model_is_a_value_with_the_reason() {
    const WHY: &str = "Not confirmed on this model yet, so Device Center only shows it.";
    let rows_of = |name| -> Vec<Row> {
        groups_with(&model(name, readings()), &Writes::new())
            .0
            .into_iter()
            .flat_map(|g| g.rows)
            .collect()
    };
    // most settings of a 2a have that reason, so the footnote says it and the rows do not
    let (_, footnote) = groups_with(&model("Pixel Buds 2a", readings()), &Writes::new());
    assert_eq!(
        footnote.as_deref(),
        Some(
            "Device Center only shows the settings without a control on this model. Change them in the Pixel Buds app."
        )
    );
    let shown = rows_of("Pixel Buds 2a");
    for (title, value) in [
        ("Balance", "Middle"),
        ("Mono audio", "Off"),
        ("In-ear detection", "On"),
        ("Press and hold, left", "Noise control"),
        ("Press and hold, right", "Voice assistant"),
        (
            "Press-and-hold modes",
            "Transparency, Noise cancelling, Adaptive",
        ),
        ("Multipoint", "On"),
    ] {
        assert_eq!(named(&shown, title), Some((title, None, Some(value))));
    }
    assert_eq!(
        named(&shown, "Volume notifications").and_then(|v| v.1),
        Some("This notice protects your hearing, so Device Center only shows it.")
    );
    assert!(switch(&shown, "Volume EQ").enabled);

    // off the link the footnote is another one, so the rows keep the reason
    let mut off = model("Pixel Buds 2a", readings());
    off.link = LinkState::Lost {
        at: at("2026-11-25T14:32:00Z"),
    };
    let (groups, footnote) = groups_with(&off, &Writes::new());
    assert!(!footnote.unwrap().contains("Pixel Buds app"));
    let rows: Vec<Row> = groups.into_iter().flat_map(|g| g.rows).collect();
    assert_eq!(named(&rows, "Mono audio").and_then(|v| v.1), Some(WHY));

    let pro = rows_of("Pixel Buds Pro");
    assert!(switch(&pro, "Multipoint").enabled);
    assert_eq!(
        named(&pro, "Press-and-hold modes").and_then(|v| v.1),
        Some(WHY)
    );
}

// A model that is not known: none of the settings that differ was read, and that is said once.
#[test]
fn an_unknown_model_says_once_why_the_rest_is_not_read() {
    fn unread<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not read: the model is not known".to_owned(),
        }
    }
    let mut p = readings();
    p.hold_actions = unread();
    p.balance = unread();
    p.in_ear_detection = unread();
    p.touch_controls = unread();
    p.multipoint = unread();
    p.mono = unread();
    p.volume_notifications = unread();
    p.conversation_detection = unread();
    p.case_alerts = unread();
    p.case_return_sound = unread();
    p.head_gestures = unread();
    let (groups, _) = groups_with(&model("Pixel Buds", p), &Writes::new());
    let titles: Vec<&str> = groups.iter().map(|g| g.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Noise control",
            "Sound",
            "Equalizer",
            "Controls",
            "Other settings"
        ]
    );
    assert_eq!(groups[1].rows.len(), 1, "Volume EQ");
    assert_eq!(
        named(&groups[3].rows, "Press-and-hold modes"),
        Some((
            "Press-and-hold modes",
            Some("This app could not tell which Pixel Buds model this is, and models differ here."),
            Some("Transparency, Noise cancelling, Adaptive")
        ))
    );
    assert_eq!(
        groups[4].rows,
        [Row::Reason("Not read: the model is not known.".to_owned())]
    );
}

// The words of the Nothing page (view/brands/nothing.rs)
#[test]
fn multipoint_says_what_turning_it_off_does() {
    let mut p = readings();
    let on = rows(p.clone());
    let row = switch(&on, "Multipoint");
    assert_eq!(
        row.sub.as_deref(),
        Some("Turning it off disconnects the other device.")
    );
    assert_eq!(
        row.write(),
        Some(set(PixelSetting::Switch(PixelSwitch::Multipoint, false)))
    );
    p.multipoint = held(false);
    assert_eq!(
        switch(&rows(p), "Multipoint").sub.as_deref(),
        Some("The earbuds keep one connection at a time.")
    );
}

#[test]
fn a_press_and_hold_write_speaks_on_its_own_bud() {
    let now = HoldActions {
        left: HoldAction::NoiseControl,
        right: HoldAction::VoiceAssistant,
    };
    let mut p = readings();
    p.hold_actions = pending(
        HoldActions {
            left: HoldAction::VoiceAssistant,
            ..now
        },
        now,
    );
    let rows = rows(p);
    let lines: Vec<(&str, bool)> = rows
        .iter()
        .filter_map(|r| {
            if let Row::Choice(c) = r
                && c.title != "EQ preset"
            {
                Some((c.title.as_str(), c.line != WriteLine::None))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        lines,
        [
            ("Press and hold, left", true),
            ("Press and hold, right", false)
        ]
    );
}

#[test]
fn balance_names_its_side_and_stops_every_five() {
    let mut p = readings();
    p.balance = held(-4);
    let rows = rows(p);
    let slider = rows
        .iter()
        .find_map(|r| {
            if let Row::Slider(s) = r
                && s.title == "Balance"
            {
                Some(s)
            } else {
                None
            }
        })
        .expect("the balance");
    assert_eq!(slider.words, "4 to the left");
    assert_eq!(slider.write(0), Some(set(PixelSetting::Balance(-100))));
    assert_eq!(slider.write(20), Some(set(PixelSetting::Balance(0))));
    assert_eq!(slider.write(40), Some(set(PixelSetting::Balance(100))));
}

// dc-api's raw number of a reply that did not decode is its length, never a mode
#[test]
fn an_unreadable_reply_is_not_shown_as_a_code() {
    let mut p = readings();
    p.noise_control = Reading::Error(ReadError::InvalidValue {
        what: "noise control",
        raw: 28,
    });
    assert_eq!(
        values(&rows(p))[0],
        (
            "Noise control",
            Some("Pocket Buds sent a value Device Center could not read."),
            None
        )
    );
}

#[test]
fn reading_and_no_answer() {
    fn unread(error: &ReadError) -> PixelReadings {
        PixelReadings {
            noise_control: Reading::Error(error.clone()),
            noise_modes: Reading::Error(error.clone()),
            volume_eq: Reading::Error(error.clone()),
            eq: Reading::Error(error.clone()),
            eq_preset: Reading::Error(error.clone()),
            last_saved_eq: Reading::Error(error.clone()),
            hold_modes: Reading::Error(error.clone()),
            hold_actions: Reading::Error(error.clone()),
            balance: Reading::Error(error.clone()),
            in_ear_detection: Reading::Error(error.clone()),
            touch_controls: Reading::Error(error.clone()),
            multipoint: Reading::Error(error.clone()),
            mono: Reading::Error(error.clone()),
            volume_notifications: Reading::Error(error.clone()),
            conversation_detection: Reading::Error(error.clone()),
            case_alerts: Reading::Error(error.clone()),
            case_return_sound: Reading::Error(error.clone()),
            head_gestures: Reading::Error(error.clone()),
        }
    }
    let mut s = buds(unread(&ReadError::NotReadYet));
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:32:00Z"),
    };
    let Some(Page::Loading { groups, .. }) = page(&s, &Writes::new(), &now()) else {
        panic!("not loading");
    };
    assert_eq!(groups[2].1.len(), 7, "the preset, five bands, last saved");
    assert_eq!(groups[0].1, [Skeleton::Strip(3)]);

    let (groups, _) = groups_with(&buds(unread(&ReadError::NoReply)), &Writes::new());
    assert_eq!(groups.len(), 1);
    assert_eq!(
        values(&groups[0].rows),
        [
            "Noise control",
            "Volume EQ",
            "Balance",
            "Mono audio",
            "Conversation detection",
            "Case alerts",
            "Case return sound",
            "Volume notifications",
            "Equalizer",
            "Last saved equalizer",
            "In-ear detection",
            "Touch controls",
            "Press and hold",
            "Head gestures",
            "Press-and-hold modes",
            "Multipoint"
        ]
        .map(|title| (title, Some("Pocket Buds did not answer."), None))
    );
}

// rule A2: values of a lost link stay, dated and off
#[test]
fn an_old_link_keeps_its_values_dated_and_off() {
    let mut s = buds(readings());
    s.link = LinkState::Lost {
        at: at("2026-11-25T14:29:00Z"),
    };
    let since = at("2026-11-25T14:29:00Z");
    let p = s.pixel.as_mut().unwrap();
    for freshness in [
        reading_freshness(&mut p.hold_modes),
        reading_freshness(&mut p.hold_actions),
        reading_freshness(&mut p.balance),
        reading_freshness(&mut p.in_ear_detection),
        reading_freshness(&mut p.touch_controls),
        reading_freshness(&mut p.multipoint),
        reading_freshness(&mut p.mono),
        reading_freshness(&mut p.volume_notifications),
        reading_freshness(&mut p.conversation_detection),
        reading_freshness(&mut p.case_alerts),
        reading_freshness(&mut p.case_return_sound),
        reading_freshness(&mut p.head_gestures),
        reading_freshness(&mut p.noise_control),
        reading_freshness(&mut p.volume_eq),
        reading_freshness(&mut p.eq),
        reading_freshness(&mut p.last_saved_eq),
    ] {
        *freshness = Freshness::Stale { since };
    }
    let (groups, footnote) = groups_with(&s, &Writes::new());
    assert_eq!(
        footnote.as_deref(),
        Some("Values from 14:29. Changes are off while not connected.")
    );
    let rows: Vec<Row> = groups.into_iter().flat_map(|g| g.rows).collect();
    assert!(!presets(&rows).enabled);
    assert!(sliders(&rows).iter().all(|b| !b.enabled));
}

fn reading_freshness<T>(reading: &mut Reading<T>) -> &mut Freshness {
    match reading {
        Reading::Value { freshness, .. } => freshness,
        Reading::Unsupported { .. } | Reading::Error(_) => panic!("a value"),
    }
}

#[test]
fn another_brand_has_no_pixel_page() {
    assert_eq!(page(&studio_cans(72), &Writes::new(), &now()), None);
}
