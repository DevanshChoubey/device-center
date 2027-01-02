//! The Soundcore page, from states that users recorded (`dc-protocol/src/soundcore/captures`, whose
//! headers say what each is). An expected value is the capture's, with the meaning dc-protocol's
//! tests give it; an expected reason is the one the session refuses with (`guard.rs`, `write.rs`);
//! an expected line is the mock's (design/mock/brands/soundcore.js, G131).

use dc_api::soundcore::{Button, Immersive, Press, Side};
use dc_api::testing::soundcore_state;
use dc_core::Freshness;

use super::*;
use crate::view::fixtures::{at, live_at, now};
use crate::view::kit::{Choice, Group, Row, Slider};

const LIBERTY_4_NC: (&str, &str) = (
    "Liberty 4 NC",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/liberty_4_nc_08.61.txt"),
);
const A40: (&str, &str) = (
    "Space A40",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_06.43.txt"),
);
/// A Space A40 whose owner did the hearing test.
const A40_HEARING: (&str, &str) = (
    "Space A40",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_05.33.txt"),
);
pub(super) const P30I: (&str, &str) = (
    "P30i / R50i NC",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3959_01.65.txt"),
);
const Q20I: (&str, &str) = (
    "Q20i",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08.txt"),
);
const LIBERTY_4: (&str, &str) = (
    "Liberty 4",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3953_03.23.txt"),
);
const SPACE_ONE_PRO: (&str, &str) = (
    "Space One Pro",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3062_03.37.txt"),
);
const SPACE_2: (&str, &str) = (
    "Space 2",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/d1402_02.59.txt"),
);
const LIBERTY_4_PRO: (&str, &str) = (
    "Liberty 4 Pro",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3954_04.29.txt"),
);
const LIFE_Q30: (&str, &str) = (
    "Life Q30 / Q30",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3028_04.33.txt"),
);
const AEROCLIP: (&str, &str) = (
    "AeroClip",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3388_01.49.txt"),
);
const P40I: (&str, &str) = (
    "P40i",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3955_01.61.txt"),
);

// derived: both earbuds. The observed state of a pair has one earbud alone (dc-protocol captures/a3969_18.46_one_earbud.txt);
// `device` puts the 3948 it has on the serial number of an R50i's.
const R50I_VI: (&str, &str) = (
    "R50i VI",
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3949_19.43.txt"),
);

/// The body of the first state in a capture.
pub(super) fn body(capture: &str) -> Vec<u8> {
    let line = capture
        .lines()
        .find_map(|l| l.strip_prefix("< 0101 "))
        .expect("a state");
    line.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("hex"))
        .collect()
}

fn device((model, capture): (&str, &str)) -> DeviceSnapshot {
    // a minute ago: the replies that have not come by now are late, not on their way
    let when = at("2026-11-25T14:31:00Z");
    let mut state = body(capture);
    if model == R50I_VI.0 {
        state[18] = b'4';
        state[19] = b'8';
    }
    soundcore_state(model, "Harbour Buds", Some(&state), when).expect("a state")
}

pub(super) fn readings(s: &mut DeviceSnapshot) -> &mut SoundcoreReadings {
    s.soundcore.as_mut().expect("Soundcore readings")
}

fn value<T>(value: WriteState<T>) -> Reading<WriteState<T>> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn with_equalizer(state: WriteState<EqState>) -> DeviceSnapshot {
    let mut s = device(LIBERTY_4_NC);
    readings(&mut s).equalizer = value(state);
    s
}

pub(super) fn drawn(s: &DeviceSnapshot) -> (Vec<Group>, Option<String>) {
    match page(s, &Writes::new(), &now()) {
        Some(Page::Groups { groups, footnote }) => (groups, footnote),
        other => panic!("not groups: {other:?}"),
    }
}

fn group<'a>(groups: &'a [Group], title: &str) -> &'a Group {
    groups.iter().find(|g| g.title == title).expect("a group")
}

fn title(row: &Row) -> &str {
    match row {
        Row::ModeStrip(_) => "Noise control",
        Row::Choice(c) => &c.title,
        Row::Switch(s) => &s.title,
        Row::Slider(s) => &s.title,
        Row::Value(v) => &v.title,
        Row::Reason(text) => text,
    }
}

fn titles(group: &Group) -> Vec<&str> {
    group.rows.iter().map(title).collect()
}

pub(super) fn choice<'a>(groups: &'a [Group], name: &str) -> &'a Choice {
    groups
        .iter()
        .flat_map(|g| &g.rows)
        .find_map(|r| match r {
            Row::Choice(c) if c.title == name => Some(c),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .unwrap_or_else(|| panic!("no choice {name}"))
}

fn labels(c: &Choice) -> Vec<&str> {
    c.options.iter().map(|o| o.label.as_str()).collect()
}

fn on(c: &Choice) -> Option<&str> {
    c.options.iter().find(|o| o.on).map(|o| o.label.as_str())
}

fn sliders(group: &Group) -> Vec<&Slider> {
    group
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::Slider(s) => Some(s),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .collect()
}

/// The value and the line under the title of a row that is only shown.
fn shown<'a>(groups: &'a [Group], name: &str) -> (Option<&'a str>, Option<&'a str>) {
    groups
        .iter()
        .flat_map(|g| &g.rows)
        .find_map(|r| match r {
            Row::Value(v) if v.title == name => Some((v.value.as_deref(), v.sub.as_deref())),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .unwrap_or_else(|| panic!("no value {name}"))
}

/// Every setting a control on the page can send.
fn targets(groups: &[Group]) -> Vec<Setting> {
    groups
        .iter()
        .flat_map(|g| &g.rows)
        .flat_map(|r| match r {
            Row::ModeStrip(m) => m.targets.clone(),
            Row::Choice(c) => c.options.iter().map(|o| o.target).collect(),
            Row::Switch(s) => vec![s.target],
            Row::Slider(s) => s.targets.clone(),
            Row::Value(_) | Row::Reason(_) => Vec::new(),
        })
        .collect()
}

// Rules A1 and A5: a control is only drawn for what the session takes on this device.
#[test]
fn every_control_is_one_the_session_takes() {
    for (which, controls) in [
        (LIBERTY_4_NC, true),
        (A40, true),
        (A40_HEARING, true),
        (P30I, true),
        (Q20I, true),
        (LIBERTY_4, true),
        (LIFE_Q30, true),
        (SPACE_ONE_PRO, true),
        (SPACE_2, true),
        (LIBERTY_4_PRO, true),
        (R50I_VI, true),
        (P40I, true),
        (AEROCLIP, false),
    ] {
        let s = device(which);
        let offer = SoundcoreOffer::of(&s).expect("an offer");
        let sent = targets(&drawn(&s).0);
        assert_eq!(!sent.is_empty(), controls, "{}", which.0);
        for target in sent {
            let Setting::Soundcore(wanted) = target else {
                panic!("{}: another brand's setting {target:?}", which.0);
            };
            assert_eq!(offer.refusal(wanted), None, "{}: {wanted:?}", which.0);
        }
    }
}

// The mock's scene `soundcore`: the groups, and the rows of noise control. guard.rs OFF_PRESETS:
// the sources disagree on Rock.
#[test]
fn a_liberty_4_nc_takes_almost_every_setting() {
    let s = device(LIBERTY_4_NC);
    let (groups, _) = drawn(&s);
    assert_eq!(
        titles(group(&groups, "Noise control")),
        [
            "Noise control",
            "Noise cancelling type",
            "Noise cancelling level",
            "Adaptive level",
            "Transport",
            "Transparency type",
            "Wind noise reduction",
            "Environment detection",
        ]
    );
    assert_eq!(
        labels(choice(&groups, "Noise cancelling level")),
        ["1", "2", "3", "4", "5"]
    );
    assert_eq!(
        labels(choice(&groups, "Transport")),
        ["Plane", "Train", "Bus", "Car"]
    );
    let eq = choice(&groups, "Equalizer");
    assert!(!labels(eq).contains(&"Rock"));
    assert_eq!(labels(eq).last(), Some(&"Custom"));
    assert_eq!(
        group(&groups, "Equalizer").note.as_deref(),
        Some(
            "Not offered: Rock. Not confirmed on this model yet, so Device Center does not set it."
        )
    );
    let cycle = choice(&groups, "Noise control cycle");
    assert_eq!(cycle.options.len(), 4);
    // no source sends a cycle of one mode: the four sets have two modes or three
    assert!(labels(cycle).iter().all(|l| l.contains(", ")));
}

// Rule A5: the page asks for the setting and keeps the confirmed value; a chip that is on sends nothing.
#[test]
fn a_change_is_asked_for_and_the_confirmed_value_stays() {
    let s = with_equalizer(WriteState::Confirmed(EqState::Preset(EqPreset::Jazz)));
    let (groups, _) = drawn(&s);
    let eq = choice(&groups, "Equalizer");
    assert_eq!(on(eq), Some("Jazz"));
    let index = |name: &str| labels(eq).iter().position(|l| *l == name).expect(name);
    assert_eq!(eq.write(index("Jazz")), None);
    assert_eq!(
        eq.write(index("Pop")),
        Some(setting(SoundcoreSetting::EqPreset(EqPreset::Pop)))
    );

    let waiting = WriteState::Pending {
        requested: EqState::Preset(EqPreset::Pop),
        last_confirmed: EqState::Preset(EqPreset::Jazz),
        since: at("2026-11-25T14:32:00Z"),
    };
    let (groups, _) = drawn(&with_equalizer(waiting));
    let eq = choice(&groups, "Equalizer");
    assert_eq!(on(eq), Some("Jazz"));
    assert!(eq.options.iter().any(|o| o.label == "Pop" && o.pending));
    assert!(!eq.enabled);
}

// NOTES "Soundcore settings": Custom starts from the curve that plays, so choosing it changes no
// sound. derived-upstream: the Soundcore Signature curve is flat (dc-protocol eq/preset_frames.txt).
#[test]
fn custom_starts_from_the_preset_that_plays() {
    for (preset, start) in [
        (EqPreset::SoundcoreSignature, Some([0; 8])),
        (EqPreset::Jazz, preset_curve(EqPreset::Jazz)),
        // not offered on this model: its curve is disputed, so it is not a start either
        (EqPreset::Rock, Some([0; 8])),
    ] {
        let s = with_equalizer(WriteState::Confirmed(EqState::Preset(preset)));
        let (groups, _) = drawn(&s);
        let custom = choice(&groups, "Equalizer").options.last().expect("Custom");
        assert_eq!(
            custom.target,
            setting(SoundcoreSetting::EqCustom(start.expect("a curve"))),
            "{preset:?}"
        );
        assert!(!groups.iter().any(|g| g.title == "Custom curve"));
    }
}

// Block EQ writes all eight bands: one slider changes its own and sends the others as they are.
#[test]
fn a_band_is_written_with_the_other_seven() {
    let curve = [40, 20, 0, -10, 0, 10, 30, 20];
    let s = with_equalizer(WriteState::Confirmed(EqState::Custom(curve)));
    let (groups, _) = drawn(&s);
    let bands = sliders(group(&groups, "Custom curve"));
    assert_eq!(
        bands
            .iter()
            .map(|b| (b.title.as_str(), b.value, b.words.as_str()))
            .collect::<Vec<_>>(),
        [
            ("100 Hz", 4, "+4 dB"),
            ("200 Hz", 2, "+2 dB"),
            ("400 Hz", 0, "0 dB"),
            ("800 Hz", -1, "-1 dB"),
            ("1.6 kHz", 0, "0 dB"),
            ("3.2 kHz", 1, "+1 dB"),
            ("6.4 kHz", 3, "+3 dB"),
            ("12.8 kHz", 2, "+2 dB"),
        ]
    );
    // the last position of -6..+6
    assert_eq!(
        bands[1].write(12),
        Some(setting(SoundcoreSetting::EqCustom([
            4, 6, 0, -1, 0, 1, 3, 2
        ])))
    );
    assert_eq!(bands[1].write(8), None, "let go where it was");
}

// Rule A5: only the band that was asked for says it waits, and it stays where it was.
#[test]
fn only_the_band_that_was_asked_for_waits() {
    let was = [40, 20, 0, 0, 0, 0, 0, 0];
    let mut asked = was;
    asked[0] = 60;
    let s = with_equalizer(WriteState::Pending {
        requested: EqState::Custom(asked),
        last_confirmed: EqState::Custom(was),
        since: at("2026-11-25T14:32:00Z"),
    });
    let (groups, _) = drawn(&s);
    let bands = sliders(group(&groups, "Custom curve"));
    assert_eq!(bands[0].value, 4);
    assert_ne!(bands[0].line, bands[1].line);
    assert!(bands.iter().all(|b| !b.enabled));
}

// observed: captures/liberty_4_nc_08.61.txt, whose curve has gains between whole decibels (dc-protocol captures.rs).
// They are shown as they are, never rounded, and not changed: a write has whole decibels only.
#[test]
fn a_curve_with_parts_of_a_decibel_is_shown_and_not_changed() {
    let s = with_equalizer(WriteState::Confirmed(EqState::Custom([
        17, 18, 14, 6, -5, -9, -7, -1,
    ])));
    let (groups, _) = drawn(&s);
    let curve = group(&groups, "Custom curve");
    assert_eq!(sliders(curve), [] as [&Slider; 0]);
    assert_eq!(shown(&groups, "100 Hz").0, Some("+1.7 dB"));
    assert_eq!(shown(&groups, "1.6 kHz").0, Some("-0.5 dB"));
    assert!(curve.note.as_deref().is_some_and(|n| {
        n.starts_with("This curve has gains between whole decibels, which this app cannot send.")
    }));
}

// The write sends `ff` where the recorded Liberty 4 Pro has 0, so its equalizer is shown with the reason and not offered, as in the mock.
#[test]
fn the_equalizer_of_the_recorded_liberty_4_pro_is_only_shown() {
    let (groups, _) = drawn(&device(LIBERTY_4_PRO));
    let (now, why) = shown(&groups, "Equalizer");
    assert_eq!(now, Some("Custom"));
    let why = why.expect("a reason");
    assert!(why.starts_with("This device reports HearID data"), "{why}");
    assert!(!targets(&groups).iter().any(|t| matches!(
        t,
        Setting::Soundcore(SoundcoreSetting::EqPreset(_) | SoundcoreSetting::EqCustom(_))
    )));
}

// The task's case: the equalizer of a Space A40 with a hearing test is not changed, and the page
// says why. The reason is the session's (`HEARING_TEST` in write.rs).
#[test]
fn hearing_test_data_keeps_the_equalizer_of_a_space_a40() {
    let (groups, _) = drawn(&device(A40_HEARING));
    let (now, why) = shown(&groups, "Equalizer");
    assert!(now.is_some(), "what plays is still shown");
    let why = why.expect("a reason");
    assert!(why.starts_with("This device reports HearID data"), "{why}");
    assert!(!targets(&groups).iter().any(|t| matches!(
        t,
        Setting::Soundcore(SoundcoreSetting::EqPreset(_) | SoundcoreSetting::EqCustom(_))
    )));

    let (groups, _) = drawn(&device(A40));
    assert_eq!(
        labels(choice(&groups, "Equalizer")).last(),
        Some(&"Custom"),
        "without a hearing test it is offered"
    );
}

// guard.rs MODE_FIELDS: on the Space A40 only the mode has two sources. Five rows share the reason,
// so it is said once, under the group.
#[test]
fn a_reason_that_rows_share_is_said_once() {
    let (groups, _) = drawn(&device(A40));
    let noise = group(&groups, "Noise control");
    assert_eq!(shown(&groups, "Noise cancelling level"), (Some("3"), None));
    // The mode above them is changed, so the line names it.
    assert_eq!(
        noise.note.as_deref(),
        Some(
            "Only the noise control mode can be changed here. The rest is not confirmed on this model yet, so Device \
             Center only shows it."
        )
    );
}

// The recording has no command for a single tap's noise control on the Space A40 (guard.rs).
#[test]
fn a_touch_control_offers_what_its_press_takes() {
    let (groups, _) = drawn(&device(A40));
    let double = labels(choice(&groups, "Double press, left"));
    assert!(double.contains(&"Noise control"));
    assert!(!double.contains(&"Gaming mode") && !double.contains(&"Nothing"));
    let long = choice(&groups, "Long press, right");
    assert_eq!(on(long), Some("Noise control"));
    let play = long.write(0).expect("another action");
    let button = Button {
        press: Press::Long,
        side: Side::Right,
    };
    assert_eq!(
        play,
        setting(SoundcoreSetting::Gesture {
            button,
            action: GestureAction::PlayPause
        })
    );
}

// guard.rs: no recording shows 60 minutes on the P30i; its transport byte has kinds of place.
#[test]
fn a_p30i_has_scenes_and_no_hour() {
    let (groups, _) = drawn(&device(P30I));
    assert_eq!(
        labels(choice(&groups, "Scene")),
        ["Public transport", "Outdoor", "Indoor"]
    );
    assert_eq!(
        labels(choice(&groups, "Auto power off")),
        ["Off", "10 min", "20 min", "30 min"]
    );
    assert!(
        group(&groups, "Settings")
            .note
            .as_deref()
            .is_some_and(|n| n.contains("Not offered: Auto power off after 1 h."))
    );
}

// guard.rs: the Q20i's own recording confirms Rock.
#[test]
fn a_q20i_takes_rock() {
    let (groups, footnote) = drawn(&device(Q20I));
    assert!(labels(choice(&groups, "Equalizer")).contains(&"Rock"));
    assert_eq!(footnote.as_deref(), Some(CONFIRMED_NOTE_HEADPHONES));
    assert!(!groups.iter().any(|g| g.title == "Touch controls"));
}

// guard.rs MODE_ONLY: one control, the rest values, and the reason once, at the end of the page.
#[test]
fn a_model_that_takes_the_mode_only_says_so_once() {
    let (groups, footnote) = drawn(&device(SPACE_2));
    assert!(
        targets(&groups)
            .iter()
            .all(|t| matches!(t, Setting::Soundcore(SoundcoreSetting::Ambient(_))))
    );
    let reason =
        "The noise control mode is the only setting of this model that this app changes yet.";
    assert_eq!(
        footnote,
        Some(format!("{CONFIRMED_NOTE_HEADPHONES} {reason}"))
    );
    let again = groups.iter().any(|g| {
        g.note.as_deref().is_some_and(|n| n.contains(reason))
            || g.rows
                .iter()
                .any(|r| matches!(r, Row::Value(v) if v.sub.as_deref() == Some(reason)))
    });
    assert!(!again);
}

// guard.rs `MODEL_SENDS` and `NOT_TRIED`: what two separate sources have is a control, and the page says where neither saw a real one take it.
#[test]
fn a_model_with_two_sources_has_controls_and_says_if_nobody_tried() {
    macro_rules! capture {
        ($file:literal) => {
            include_str!(concat!(
                "../../../../../dc-protocol/src/soundcore/captures/",
                $file
            ))
        };
    }
    let flag = |f| SoundcoreSetting::Flag(f, true);
    for (which, setting, untried) in [
        (
            ("Liberty 5", capture!("a3957_03.90.txt")),
            flag(Flag::GamingMode),
            false,
        ),
        (
            ("Liberty 3 Pro", capture!("a3952_04.96.txt")),
            flag(Flag::WearingTone),
            true,
        ),
        (
            ("Sport X20", capture!("a3968_01.65.txt")),
            // it is on in the capture
            SoundcoreSetting::Flag(Flag::SurroundSound, false),
            true,
        ),
        (
            ("V20i", capture!("a3876_03.15.txt")),
            flag(Flag::GamingMode),
            true,
        ),
        (
            ("Life P3", capture!("a3939_12.14.txt")),
            SoundcoreSetting::EqPreset(EqPreset::BassBooster),
            false,
        ),
        (LIFE_Q30, SoundcoreSetting::EqPreset(EqPreset::Jazz), false),
        (
            SPACE_ONE_PRO,
            SoundcoreSetting::AutoPowerOff(SoundcoreAutoPowerOff::Minutes(120)),
            false,
        ),
        (LIBERTY_4_PRO, SoundcoreSetting::WindNoise(false), false),
    ] {
        let (groups, footnote) = drawn(&device(which));
        let targets = targets(&groups);
        assert!(
            targets.contains(&Setting::Soundcore(setting)),
            "{}: {setting:?} in {targets:?}",
            which.0
        );
        let note = footnote.unwrap();
        assert_eq!(
            note.contains("nobody has tried"),
            untried,
            "{}: {note}",
            which.0
        );
        assert!(note.starts_with("Every setting shows"), "{note}");
    }
}

// The mock's sentence (design/mock/brands/soundcore.js, `sc-l4pro`): only where the mode and its strength are one scale.
#[test]
fn a_mode_that_moves_the_strength_says_so() {
    for (which, said) in [(LIBERTY_4_PRO, true), (LIBERTY_4, false)] {
        let (groups, _) = drawn(&device(which));
        let note = group(&groups, "Noise control").note.clone();
        let has =
            note.is_some_and(|n| n.contains("Changing the mode also changes how strong it is"));
        assert_eq!(has, said, "{}", which.0);
    }
}

// guard.rs `read_only`.
#[test]
fn a_model_that_is_only_read_shows_values_and_the_reason() {
    let (groups, footnote) = drawn(&device(AEROCLIP));
    assert_eq!(
        footnote.as_deref(),
        Some(
            "Device Center only shows the settings of this model. Change them in the Soundcore app."
        )
    );
    assert!(
        groups
            .iter()
            .flat_map(|g| &g.rows)
            .all(|r| matches!(r, Row::Value(_)))
    );
}

// Rule A1: the model decides whether there is a page, not the link or what was read.
#[test]
fn only_the_model_decides_whether_there_is_a_page() {
    let when = at("2026-11-25T14:32:00Z");
    for name in ["Liberty 4 NC", "Liberty 4", "P40i"] {
        let unread = soundcore_state(name, "Harbour Buds", None, when).expect("a model");
        assert!(page(&unread, &Writes::new(), &now()).is_some(), "{name}");
    }
    // guard.rs OFF_MODELS: nothing is sent to a Liberty 5 Pro
    let off = soundcore_state("Liberty 5 Pro", "Harbour Buds", None, when).expect("a model");
    assert_eq!(page(&off, &Writes::new(), &now()), None);
}

// Rule A1: an old value is not a current one, so nothing is sent on the strength of it.
#[test]
fn a_stale_reading_takes_no_change() {
    let mut s = device(LIBERTY_4_NC);
    readings(&mut s).equalizer = Reading::Value {
        value: WriteState::Confirmed(EqState::Preset(EqPreset::Jazz)),
        freshness: Freshness::Stale {
            since: at("2026-11-25T14:29:00Z"),
        },
    };
    let (groups, _) = drawn(&s);
    assert!(!choice(&groups, "Equalizer").enabled);
}

// Arithmetic: tenths of a decibel, and the band names of `EQ_BAND_HZ`.
#[test]
fn gains_and_bands_are_worded() {
    let gains = [17, -5, 0, 60, -60].map(words::decibels);
    assert_eq!(gains, ["+1.7 dB", "-0.5 dB", "0 dB", "+6 dB", "-6 dB"]);
    assert_eq!(words::hertz(100), "100 Hz");
    assert_eq!(words::hertz(12_800), "12.8 kHz");
}

// design/mock/brands/soundcore.js, scene `soundcore-immersive`: the P40i's one change, and that nobody tried it.
#[test]
fn the_immersive_experience_of_the_p40i_is_a_row_of_chips() {
    let (groups, footnote) = drawn(&device(P40I));
    let row = choice(&groups, "Immersive experience");
    assert_eq!(labels(row), ["Off", "Game mode", "Movie mode"]);
    assert_eq!(on(row), Some("Off"));
    assert_eq!(
        row.write(1),
        Some(Setting::Soundcore(SoundcoreSetting::Immersive(
            Immersive::Game
        )))
    );
    let note = footnote.unwrap_or_default();
    assert!(note.contains("nobody has tried"), "{note}");
    // What is only shown says why, and nothing of what the row's absence would mean.
    let said = format!("{groups:?}");
    assert!(!said.contains("Not offered"), "{said}");
    assert!(!said.contains("not available on P40i"), "{said}");
}

const EVERY_DEVICE: [(&str, &str); 12] = [
    LIBERTY_4_NC,
    A40,
    A40_HEARING,
    Q20I,
    LIBERTY_4,
    SPACE_ONE_PRO,
    SPACE_2,
    LIBERTY_4_PRO,
    LIFE_Q30,
    AEROCLIP,
    P40I,
    R50I_VI,
];

// design/mock/brands/soundcore.js, `soundcore-immersive`: "only shows it" is never said of a group with a row that is changed.
#[test]
fn only_shows_it_stands_under_no_group_with_a_row_that_can_be_changed() {
    let old = "Not confirmed on this model yet, so Device Center only shows it.";
    for model in EVERY_DEVICE {
        let (groups, _) = drawn(&device(model));
        for group in &groups {
            let changeable = group
                .rows
                .iter()
                .any(|row| !matches!(row, Row::Value(_) | Row::Reason(_)));
            let said = group.note.as_deref().is_some_and(|n| n.contains(old));
            let alone = said
                && group
                    .note
                    .as_deref()
                    .is_some_and(|n| !n.contains("The rest"));
            assert!(!(changeable && alone), "{}: {}", model.0, group.title);
        }
    }
    let (groups, footnote) = drawn(&device(P40I));
    assert_eq!(
        group(&groups, "Settings").note.as_deref(),
        Some(
            "Only the immersive experience can be changed here. The rest is not confirmed on this model yet, so \
             Device Center only shows it."
        )
    );
    let footnote = footnote.expect("a footnote");
    assert!(
        footnote.contains("nobody has tried these changes on this model yet: immersive experience. A change counts"),
        "{footnote}"
    );
}
