//! What a Sony protocol v2 device's page says and what its controls send. The words are the
//! approved WH-1000XM4 pages' (design/mock/index.html `modesBlock`, `pageSound`, `pageSub`) or the
//! new ones of G141 (design/mock/brands/sonyv2.js); which rows a model has is derived-upstream
//! (BudsLink deviceConfigs/*.js, c7d169b, through dc-protocol's model table). The states a row can
//! be in are the kit's own tests.

use dc_api::{DeviceSnapshot, NcAsmSetting, PowerOffTime, SettingsSupport};
use dc_core::{Reading, WriteState};

use super::*;
use crate::view::fixtures::{live_at, lost, now, studio_cans};
use crate::view::kit::{Choice, Group, ModeStrip, Row, Slider, Switch, sentence};

fn value<T>(value: WriteState<T>) -> Reading<WriteState<T>> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn live<T>(v: T) -> Reading<WriteState<T>> {
    value(WriteState::Confirmed(v))
}

fn none<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

const AMBIENT: NcAsmSetting = NcAsmSetting {
    mode: ListeningMode::Ambient,
    focus_on_voice: true,
    ambient_level: 12,
};
const BRIGHT: Equalizer = Equalizer {
    preset: dc_api::EqPreset::Bright,
    bands: [0, 2, 3, 0, -1, 1],
};
const HIGH_LONG: SpeakToChatConfig = SpeakToChatConfig {
    sensitivity: Speak2ChatSensitivity::High,
    timeout: Speak2ChatTimeout::Long,
};

/// `model` connected on protocol v2 with every reading in place: the inputs of the mock's Office
/// Cans.
fn device(model: &'static str, class: DeviceClass) -> DeviceSnapshot {
    let mut s = studio_cans(80);
    s.model = Some(model);
    s.class = Some(class);
    s.settings = SettingsSupport::CliOnly;
    s.listening_modes = &USUAL_MODES;
    s.listening = live(AMBIENT);
    s.equalizer = live(BRIGHT);
    s.dsee = live(true);
    s.speak_to_chat = live(false);
    s.speak_to_chat_config = live(HIGH_LONG);
    s.pause_when_taken_off = live(true);
    s.auto_power_off = live(AutoPowerOff::WhenTakenOff);
    s.voice_notifications = none("turned off for the test");
    s
}

fn xm5() -> DeviceSnapshot {
    device("WH-1000XM5", DeviceClass::Headphones)
}

const TEN: TenBandEqualizer = TenBandEqualizer {
    preset: TenBandPreset::Custom,
    bands: [4, 3, 1, 0, 0, -1, 0, 2, 3, 1],
};

/// The inputs of the mock's Desk Cans: a WH-1000XM6, whose noise control and ten bands are
/// written.
fn xm6() -> DeviceSnapshot {
    let mut s = device("WH-1000XM6", DeviceClass::Headphones);
    s.equalizer = none("no preset, for the test");
    s.ten_band_equalizer = Some(live(TEN));
    s
}

/// The inputs of the mock's Coast Buds: a WF-1000XM6, whose noise control and ten bands are only
/// read.
fn xm6_buds() -> DeviceSnapshot {
    let mut s = xm6();
    s.model = Some("WF-1000XM6");
    s.class = Some(DeviceClass::Earbuds);
    s
}

fn groups(s: &DeviceSnapshot) -> Vec<Group> {
    match page(s, &Writes::new(), &now()).expect("the device has a page") {
        Page::Groups { groups, .. } => groups,
        other @ (Page::Loading { .. } | Page::Notice(_)) => panic!("not groups: {other:?}"),
    }
}

fn rows(s: &DeviceSnapshot) -> Vec<Row> {
    groups(s).into_iter().flat_map(|g| g.rows).collect()
}

fn titles(s: &DeviceSnapshot) -> Vec<String> {
    groups(s).into_iter().map(|g| g.title).collect()
}

fn strip(rows: &[Row]) -> &ModeStrip {
    rows.iter()
        .find_map(|r| match r {
            Row::ModeStrip(m) => Some(m),
            Row::Choice(_) | Row::Switch(_) | Row::Slider(_) | Row::Value(_) | Row::Reason(_) => {
                None
            }
        })
        .expect("the strip")
}

fn choice<'a>(rows: &'a [Row], title: &str) -> &'a Choice {
    rows.iter()
        .find_map(|r| match r {
            Row::Choice(c) if c.title == title => Some(c),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("the choice")
}

fn switch<'a>(rows: &'a [Row], title: &str) -> &'a Switch {
    rows.iter()
        .find_map(|r| match r {
            Row::Switch(s) if s.title == title => Some(s),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("the switch")
}

fn slider<'a>(rows: &'a [Row], title: &str) -> &'a Slider {
    rows.iter()
        .find_map(|r| match r {
            Row::Slider(s) if s.title == title => Some(s),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("the slider")
}

/// The value and the line of a row without a control.
fn plain(rows: &[Row], title: &str) -> (Option<String>, Option<String>) {
    rows.iter()
        .find_map(|r| match r {
            Row::Value(v) if v.title == title => Some((v.value.clone(), v.sub.clone())),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("the value row")
}

fn labels(c: &Choice) -> Vec<&str> {
    c.options.iter().map(|o| o.label.as_str()).collect()
}

fn on(c: &Choice) -> Vec<&str> {
    let on = c.options.iter().filter(|o| o.on);
    on.map(|o| o.label.as_str()).collect()
}

// Which device the page is for is the model table's and the session's answer, never the link's.
#[test]
fn only_a_protocol_v2_sony_model_has_the_page() {
    assert!(has_page(&xm5()));
    let mut off = xm5();
    off.link = dc_core::LinkState::NotConnected { last_seen: None };
    assert!(has_page(&off), "whatever the link");
    let mut v1 = xm5();
    v1.settings = SettingsSupport::Full;
    assert!(!has_page(&v1), "a v1 device keeps its own pages");
    let mut unknown = xm5();
    unknown.model = None;
    assert!(!has_page(&unknown));
    let mut other = xm5();
    other.brand = Some(dc_core::Brand::Samsung);
    assert!(!has_page(&other));
}

// has_page answers for the kit's registry too.
#[test]
fn has_page_and_page_agree() {
    let mut v1 = xm5();
    v1.settings = SettingsSupport::Full;
    for s in [xm5(), v1] {
        let drawn = page(&s, &Writes::new(), &now()).is_some();
        assert_eq!(has_page(&s), drawn);
    }
}

// Scenes sonyv2, sonyv2-buds and sonyv2-timer: the groups are those of the model's table entry
// (derived-upstream: deviceConfigs/WH-1000XM5.js, WF-1000XM4.js without speakToChat and
// voiceNotifications, WF-C700N.js without pauseWhenTakeOff, Sony-ULT.js; c7d169b).
#[test]
fn a_model_has_the_groups_of_its_table_entry() {
    assert_eq!(
        titles(&xm5()),
        [
            "Listening mode",
            "Equalizer",
            "Enhancements",
            "Speak-to-Chat",
            "Wearing",
            "Battery",
            "Voice notifications",
        ]
    );
    assert_eq!(
        titles(&device("WF-1000XM4", DeviceClass::Earbuds)),
        [
            "Listening mode",
            "Equalizer",
            "Enhancements",
            "Wearing",
            "Battery",
        ]
    );
    assert_eq!(
        titles(&device("WF-C700N", DeviceClass::Earbuds)),
        [
            "Listening mode",
            "Equalizer",
            "Enhancements",
            "Battery",
            "Voice notifications", // ours: dc-protocol `sony::v2::opened_tests`
        ]
    );
    assert_eq!(
        titles(&device("Sony ULT", DeviceClass::Headphones)),
        ["Listening mode", "Wearing", "Voice notifications"]
    );
}

// One message carries the mode, the level and the voice switch: a change of one keeps the others
// as the device last confirmed them (rule A5).
#[test]
fn a_listening_change_keeps_the_other_two_values() {
    let rows = rows(&xm5());
    assert_eq!(
        strip(&rows).write(0),
        Some(Setting::Listening(NcAsmSetting {
            mode: ListeningMode::NoiseCancelling,
            ..AMBIENT
        }))
    );
    assert_eq!(strip(&rows).write(1), None, "the one that is on");
    let level = slider(&rows, "Ambient level");
    assert_eq!((level.value, level.range.min, level.range.max), (12, 1, 20));
    assert_eq!(
        level.write(14),
        Some(Setting::Listening(NcAsmSetting {
            ambient_level: 15,
            ..AMBIENT
        }))
    );
    assert_eq!(
        switch(&rows, "Focus on voice").write(),
        Some(Setting::Listening(NcAsmSetting {
            focus_on_voice: false,
            ..AMBIENT
        }))
    );
}

// As the approved page: the level and the voice switch are Ambient Sound's.
#[test]
fn the_level_is_there_in_ambient_sound_only() {
    let mut s = xm5();
    s.listening = live(NcAsmSetting {
        mode: ListeningMode::NoiseCancelling,
        ..AMBIENT
    });
    let group = &groups(&s)[0];
    assert_eq!(group.rows.len(), 1);
}

// Scene sonyv2-buds: four modes have the approved short labels; the full names stay.
#[test]
fn the_long_modes_have_short_labels() {
    let labels = [
        ListeningMode::NoiseCancelling,
        ListeningMode::Wind,
        ListeningMode::Ambient,
        ListeningMode::Off,
    ]
    .map(|mode| {
        let segment = segment(mode);
        (segment.label, segment.short)
    });
    assert_eq!(
        labels,
        [
            ("Noise Cancelling", None),
            ("Wind Noise Reduction", Some("Wind")),
            ("Ambient Sound", Some("Ambient")),
            ("Off", None),
        ]
    );
}

// A device can report 0 for the level; the slider then starts there instead of hiding it.
#[test]
fn a_level_below_the_slider_is_its_lowest_end() {
    let mut s = xm5();
    s.listening = live(NcAsmSetting {
        ambient_level: 0,
        ..AMBIENT
    });
    let rows = rows(&s);
    let level = slider(&rows, "Ambient level");
    assert_eq!((level.value, level.range.min, level.position()), (0, 0, 0));
    assert_eq!(level.words, "0");
}

// Scene sonyv2-xm6-buds: the session offers no mode for the adaptive type, so the values are
// shown, the reason is said once, and there is nothing to click.
#[test]
fn the_adaptive_type_shows_values_and_why_they_cannot_change() {
    let mut s = xm6_buds();
    s.listening_modes = &[];
    let reason = refuses_listening(&s).expect("dc-api refuses every mode");
    let group = groups(&s).remove(0);
    assert_eq!(group.rows.len(), 3);
    assert_eq!(
        plain(&group.rows, "Listening mode"),
        (Some("Ambient Sound".to_owned()), Some(sentence(reason)))
    );
    assert_eq!(
        plain(&group.rows, "Ambient level"),
        (Some("12".to_owned()), None)
    );
    assert_eq!(
        plain(&group.rows, "Focus on voice"),
        (Some("On".to_owned()), None)
    );
}

// provenance: derived-upstream, mos9527 docs/device-support/WF-C700N.md, 6d6296a (firmware 2.0.5
// confirms noise-control changes it does not make; 2.0.7 fixes it).
#[test]
fn a_firmware_that_does_not_change_the_mode_shows_it_and_says_which_one_does() {
    let mut s = device("WF-C700N", DeviceClass::Earbuds);
    s.listening_modes = &[];
    s.firmware = Reading::Value {
        value: "2.0.5".to_owned(),
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let group = groups(&s).remove(0);
    let (value, sub) = plain(&group.rows, "Listening mode");
    assert_eq!(value.as_deref(), Some("Ambient Sound"));
    let why = sub.expect("the reason");
    assert!(why.contains("2.0.5") && why.contains("2.0.7"), "{why}");
}

// Scene sonyv2: the five presets of the approved page, the bands with their frequencies, and
// Clear Bass, which is the first of the six gains on the wire (sonySocketV2.js _parseEqualizer).
#[test]
fn a_band_sends_all_six_gains() {
    let rows = rows(&xm5());
    let preset = choice(&rows, "Preset");
    assert_eq!(
        labels(preset),
        ["Off", "Bright", "Excited", "Mellow", "Custom"]
    );
    assert_eq!(on(preset), ["Bright"]);
    for (title, gain) in [
        ("400 Hz", 2),
        ("1 kHz", 3),
        ("2.5 kHz", 0),
        ("6.3 kHz", -1),
        ("16 kHz", 1),
        ("Clear Bass", 0),
    ] {
        assert_eq!(slider(&rows, title).value, gain, "{title}");
    }
    // Position 0 is -10.
    assert_eq!(
        slider(&rows, "1 kHz").write(15),
        Some(Setting::EqBands([0, 2, 5, 0, -1, 1]))
    );
    assert_eq!(
        slider(&rows, "Clear Bass").write(0),
        Some(Setting::EqBands([-10, 2, 3, 0, -1, 1]))
    );
}

// Scene sonyv2-xm6: the type 19 noise control is a strip like any other (docs/sony-id-audit.md:
// two sources on this model).
#[test]
fn the_xm6_headphones_have_a_strip_that_changes() {
    let rows = rows(&xm6());
    assert_eq!(
        strip(&rows).write(0),
        Some(Setting::Listening(NcAsmSetting {
            mode: ListeningMode::NoiseCancelling,
            ..AMBIENT
        }))
    );
    assert!(slider(&rows, "Ambient level").enabled);
}

// Values of an earlier link, before this one has said which modes it takes: the strip stays, off,
// and no reason is made up.
#[test]
fn the_xm6_strip_is_off_until_the_link_reports() {
    let mut s = lost(xm6());
    s.listening_modes = &[];
    assert_eq!(refuses_listening(&s), None);
    let rows = rows(&s);
    for i in 0..USUAL_MODES.len() {
        assert_eq!(strip(&rows).write(i), None);
    }
}

// Scene sonyv2-xm6: ten sliders from -6 to 6; one band sends all ten gains, the others as last
// confirmed (rule A5). The frequencies are
// derived-upstream (BudsLink configureWindow.js L234, a7fce99).
#[test]
fn a_band_of_ten_sends_all_ten_gains() {
    let group = groups(&xm6()).remove(1);
    assert_eq!(group.title, "Equalizer");
    assert_eq!(
        group.note.as_deref(),
        Some("A change to a band selects the Custom preset.")
    );
    // The presets of the maker, since 2026-12-25; the user's own is on, which is none of them.
    let preset = choice(&group.rows, "Preset");
    assert_eq!(labels(preset), ["Off", "Heavy", "Clear", "Hard", "Soft"]);
    assert_eq!(on(preset), [""; 0]);
    assert_eq!(
        preset.write(1),
        Some(Setting::TenBandEqPreset(TenBandPreset::Heavy))
    );
    let bands: Vec<(&str, i32, i32, i32)> = group
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::Slider(s) => Some((s.title.as_str(), s.value, s.range.min, s.range.max)),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .collect();
    assert_eq!(
        bands,
        [
            ("31 Hz", 4, -6, 6),
            ("63 Hz", 3, -6, 6),
            ("125 Hz", 1, -6, 6),
            ("250 Hz", 0, -6, 6),
            ("500 Hz", 0, -6, 6),
            ("1 kHz", -1, -6, 6),
            ("2 kHz", 0, -6, 6),
            ("4 kHz", 2, -6, 6),
            ("8 kHz", 3, -6, 6),
            ("16 kHz", 1, -6, 6),
        ]
    );
    // Position 12 is +6.
    assert_eq!(
        slider(&group.rows, "1 kHz").write(12),
        Some(Setting::TenBandEqBands([4, 3, 1, 0, 0, 6, 0, 2, 3, 1]))
    );
}

// Scene sonyv2-xm6-buds: where the bands cannot be changed they are one value with dc-api's
// reason, and there is nothing to move.
#[test]
fn ten_bands_that_are_only_read_are_one_row_with_the_reason() {
    // No model that takes other changes is left with this: the WF-1000XM6 was one until 2026-12-25. The
    // LinkBuds Clip is only read, so its footnote has the reason.
    let group = groups(&clip()).remove(0);
    assert_eq!(group.rows.len(), 2);
    assert_eq!(group.note, None);
    assert!(refuses_ten_bands("LinkBuds Clip").is_some());
    assert_eq!(
        plain(&group.rows, "Bands"),
        (Some("+4, +3, +1, 0, 0, -1, 0, +2, +3, +1".to_owned()), None)
    );
}

// Ten bands without a value: one row that says why.
#[test]
fn ten_bands_that_were_not_read_are_one_row() {
    let mut s = xm6();
    s.ten_band_equalizer = Some(none("a reason from dc-api"));
    let group = groups(&s).remove(1);
    assert_eq!(group.rows.len(), 1);
    assert_eq!(
        plain(&group.rows, "Equalizer"),
        (None, Some("A reason from dc-api.".to_owned()))
    );
}

// A write of one band is that band's: the others stay as confirmed, and none can be moved until
// it is settled (rule A5).
#[test]
fn a_waiting_band_marks_its_own_row_and_turns_the_page_off() {
    let mut s = xm5();
    let mut requested = BRIGHT;
    requested.bands[2] = 5;
    s.equalizer = value(WriteState::Pending {
        requested,
        last_confirmed: BRIGHT,
        since: dc_core::Timestamp::from_millis(0),
    });
    let rows = rows(&s);
    let band = slider(&rows, "1 kHz");
    assert_eq!(band.value, 3, "the confirmed gain stays");
    assert!(
        matches!(&band.line, crate::view::galaxy::WriteLine::Waiting(t)
        if t == "Waiting for Studio Cans to confirm +5\u{2026}")
    );
    assert_eq!(
        slider(&rows, "400 Hz").line,
        crate::view::galaxy::WriteLine::None
    );
    assert!(!slider(&rows, "400 Hz").enabled);
    assert!(!switch(&rows, "DSEE").enabled);
    assert_eq!(strip(&rows).write(0), None);
}

// An equalizer without a value: one row with dc-api's reason, no control and no empty bands.
#[test]
fn an_equalizer_that_is_not_ported_is_one_row_with_the_reason() {
    let mut s = xm5();
    s.equalizer = none("a reason from dc-api");
    let group = groups(&s).remove(1);
    assert_eq!(group.rows.len(), 1);
    assert_eq!(
        plain(&group.rows, "Equalizer"),
        (None, Some("A reason from dc-api.".to_owned()))
    );
    assert_eq!(
        plain(&rows(&s), "Voice notifications"),
        (None, Some("Turned off for the test.".to_owned()))
    );
}

#[test]
fn speak_to_chat_sends_the_sensitivity_and_the_duration_together() {
    let rows = rows(&xm5());
    let sensitivity = choice(&rows, "Sensitivity");
    assert_eq!(labels(sensitivity), ["Auto", "High", "Low"]);
    assert_eq!(on(sensitivity), ["High"]);
    assert_eq!(
        sensitivity.write(2),
        Some(Setting::SpeakToChatConfig(SpeakToChatConfig {
            sensitivity: Speak2ChatSensitivity::Low,
            ..HIGH_LONG
        }))
    );
    let duration = choice(&rows, "Duration");
    assert_eq!(labels(duration), ["Short", "Standard", "Long", "Off"]);
    assert_eq!(on(duration), ["Long"]);
    assert_eq!(
        duration.write(0),
        Some(Setting::SpeakToChatConfig(SpeakToChatConfig {
            timeout: Speak2ChatTimeout::Short,
            ..HIGH_LONG
        }))
    );
    assert_eq!(
        switch(&rows, "Speak-to-Chat").write(),
        Some(Setting::SpeakToChat(true))
    );
}

// Scene sonyv2-chat-unknown: no guessed value is sent beside the one that changes, so the other
// row is off and says why; the unknown one can still be set to a value this app knows.
#[test]
fn an_unknown_sensitivity_locks_the_duration() {
    let mut s = xm5();
    s.speak_to_chat_config = live(SpeakToChatConfig {
        sensitivity: Speak2ChatSensitivity::Unknown(5),
        ..HIGH_LONG
    });
    let rows = rows(&s);
    let sensitivity = choice(&rows, "Sensitivity");
    assert_eq!(on(sensitivity), [] as [&str; 0]);
    assert!(sensitivity.enabled);
    assert_eq!(
        sensitivity.notes,
        ["Sensitivity: unrecognised value (0x05). No option is selected."]
    );
    let duration = choice(&rows, "Duration");
    assert_eq!(on(duration), ["Long"], "what the headphones confirmed");
    assert!(!duration.enabled);
    assert_eq!(
        duration.sub.as_deref(),
        Some(
            "Device Center sets both in one change, so duration cannot change until sensitivity has a value Device Center knows."
        )
    );
}

// The pause and the power off name what is worn.
#[test]
fn the_wearing_lines_name_headphones_or_earbuds() {
    let headphones = rows(&xm5());
    let pause = "Pause when you take them off";
    assert_eq!(
        switch(&headphones, pause).sub.as_deref(),
        Some("The headphones pause the music themselves.")
    );
    let power = switch(&headphones, "Auto power off");
    assert_eq!(
        power.sub.as_deref(),
        Some("Powers off when you take the headphones off. No timer.")
    );
    assert_eq!(
        power.write(),
        Some(Setting::AutoPowerOff(AutoPowerOff::Off))
    );
    let earbuds = rows(&device("WF-1000XM4", DeviceClass::Earbuds));
    assert_eq!(
        switch(&earbuds, pause).sub.as_deref(),
        Some("The earbuds pause the music themselves.")
    );
    assert_eq!(
        switch(&earbuds, "Auto power off").sub.as_deref(),
        Some("Powers off when you take the earbuds out. No timer.")
    );
}

// Scene sonyv2-timer. This test asserted that a WF-C700N takes the times. It does not have them by a
// confirmed command: a real one lists the timer (T1 0x24), asked with type 04 (mos9527
// docs/device-support/WF-C700N.md, HeadphonesV2.cpp L260-264, 6d6296ad), and no second source has
// the command that sets it.
#[test]
fn a_timer_is_shown_with_the_reason_it_cannot_change() {
    let mut s = device("WF-C700N", DeviceClass::Earbuds);
    s.auto_power_off = live(AutoPowerOff::After(PowerOffTime::Min15));
    let power = rows(&s).into_iter().find_map(|r| match r {
        Row::Value(v) if v.title == "Auto power off" => Some(v),
        Row::Value(_)
        | Row::ModeStrip(_)
        | Row::Choice(_)
        | Row::Switch(_)
        | Row::Slider(_)
        | Row::Reason(_) => None,
    });
    let power = power.expect("a value row");
    assert_eq!(power.value.as_deref(), Some("15 minutes"));
    assert_eq!(
        power.sub.as_deref(),
        Some("Not confirmed on this model yet, so Device Center only shows it.")
    );
}

// Rule A1: values of a lost link are dated and nothing can be sent.
#[test]
fn a_lost_link_offers_no_change() {
    let rows = rows(&lost(xm5()));
    assert_eq!(switch(&rows, "DSEE").write(), None);
    assert_eq!(strip(&rows).write(0), None);
    assert_eq!(choice(&rows, "Preset").write(0), None);
    assert_eq!(slider(&rows, "Ambient level").write(0), None);
}

/// The inputs of the mock's Loft Cans as a `LinkBuds` Clip, the one model that is only read. (The
/// WH-1000XM4C was one until 2026-12-25.)
fn clip() -> DeviceSnapshot {
    let mut s = xm6();
    s.model = Some("LinkBuds Clip");
    s.class = Some(DeviceClass::Earbuds);
    s.settings = SettingsSupport::ReadingsOnly;
    s.listening_modes = &[];
    s
}

// Scene sonyv2-readonly (approved 2026-12-21 by the coordinator, under the owner's delegation).
// Which groups there are is the model table's.
#[test]
fn a_model_that_is_only_read_shows_values_and_one_footnote() {
    let s = clip();
    assert!(has_page(&s));
    let Some(Page::Groups { groups, footnote }) = page(&s, &Writes::new(), &now()) else {
        panic!("the device has a page");
    };
    assert_eq!(
        footnote.as_deref(),
        Some(
            "Device Center only shows the settings of this model. Change them in the Sony Sound Connect app."
        )
    );
    let rows: Vec<Row> = groups.into_iter().flat_map(|g| g.rows).collect();
    let shown: Vec<_> = rows
        .iter()
        .map(|r| match r {
            Row::Value(v) => (v.title.as_str(), v.value.as_deref(), v.sub.as_deref()),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Reason(_) => panic!("a control: {r:?}"),
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("Preset", Some("Custom"), None),
            ("Bands", Some("+4, +3, +1, 0, 0, -1, 0, +2, +3, +1"), None),
            ("DSEE", Some("On"), None),
            (
                "Voice notifications",
                None,
                Some("Turned off for the test.")
            ),
        ]
    );
}

// ours: what the headphones' own list does not name has no control, only the session's reason.
#[test]
fn an_equalizer_and_dsee_the_device_does_not_list_have_no_control() {
    let mut s = xm6();
    s.model = Some("WH-1000XM4C");
    s.ten_band_equalizer = Some(none("the device lists no equalizer"));
    s.dsee = none("the device lists no DSEE setting");
    let rows = rows(&s);
    for title in ["Equalizer", "DSEE"] {
        let row = rows.iter().find_map(|r| match r {
            Row::Value(v) if v.title == title => Some(v),
            Row::Value(_)
            | Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Reason(_) => None,
        });
        let row = row.unwrap_or_else(|| panic!("{title}: {rows:?}"));
        assert_eq!(row.value, None, "{title}");
        assert!(row.sub.as_deref().unwrap().contains("device lists no"));
    }
    assert!(
        !rows
            .iter()
            .any(|r| matches!(r, Row::Slider(b) if b.title.ends_with("Hz")))
    );
}

// Scene sonyv2-readonly-buds: the LinkBuds Clip has no noise control (observed, the model table).
#[test]
fn the_linkbuds_clip_shows_its_equalizer_and_dsee() {
    let s = clip();
    assert!(has_page(&s));
    assert_eq!(
        titles(&s),
        ["Equalizer", "Enhancements", "Voice notifications"]
    );
}

// Scene sonyv2-own: what the device lists itself has a row, and nothing else does.
#[test]
fn what_the_device_lists_has_rows_of_its_own() {
    let mut s = device("WF-1000XM5", DeviceClass::Earbuds);
    let before = titles(&s);
    for (setting, value) in [
        (Listed::Codec, 0x10),
        (Listed::BackgroundMusic, 1),
        (Listed::RoomSize, 1),
        (Listed::Cinema, 0),
        (Listed::TapSensitivity, 0),
        (Listed::HeadGestures, 0),
        (Listed::BatteryCare, 0),
    ] {
        s.listed.insert(setting, live(value));
    }
    let new: Vec<_> = titles(&s)
        .into_iter()
        .filter(|t| !before.contains(t))
        .collect();
    assert_eq!(new, [MUSIC, WAYS, TOUCH]);
    let rows = rows(&s);
    let nod = switch(&rows, "Head gestures");
    assert_eq!(nod.write(), Some(Setting::Listed(Listed::HeadGestures, 1)));
    let room = choice(&rows, "Room");
    assert_eq!(
        room.options
            .iter()
            .map(|o| (&*o.label, o.on))
            .collect::<Vec<_>>(),
        [("Small", false), ("Medium", true), ("Large", false)]
    );
    assert!(rows.iter().any(|r| matches!(r, Row::Value(v)
        if v.title == "Codec" && v.value.as_deref() == Some("LDAC"))));
    // The group that is there already takes the row.
    let battery: Vec<_> = groups(&s)
        .into_iter()
        .filter(|g| g.title == BATTERY)
        .collect();
    assert_eq!(battery.len(), 1);
    assert_eq!(battery[0].rows.len(), 2);
}
