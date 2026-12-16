//! Every expected text is the approved mock's (design/mock/index.html `pageOppo`, `opNoise`,
//! `opTog`, `opRO`, `OP_NC`, `OP_LEVELS`, `OP_EQ`, `ST_LINE`; approved by the owner on 2026-12-16
//! as drawn in a8fd67f), and each test names the mock state it checks. The Nord Buds 4's modes,
//! presets and switches are derived-upstream (`spizganed/QuickBuds` models.json :140, 3f8e25c, as
//! `dc_protocol::oppo::models` records them); its read-only switches are the guard's list
//! (`docs/oppo-id-audit.md`).

use dc_api::oppo::{AncLevel, Feature, NoiseMode, OppoEqPreset, OppoReadings, OppoSetting};
use dc_api::{ApiError, DeviceSnapshot, ListeningMode, Setting, SettingsSupport};
use dc_core::{
    Brand, DeviceClass, DeviceId, Freshness, LinkState, ReadError, Reading, Timestamp, WriteState,
};

use super::*;
use crate::view::fixtures::{at, live_at, now};

const NAME: &str = "Trail Buds";
const AUTO: NoiseMode = NoiseMode::NoiseCancelling {
    level: Some(AncLevel::Auto),
};
const LOW: NoiseMode = NoiseMode::NoiseCancelling {
    level: Some(AncLevel::Low),
};
const DYNAMIC_BASS_LINE: &str = "Read only on this model: only the maker's data lists it, and nothing shows it working. Change it in the OnePlus app.";
const DUAL_LINE: &str =
    "Read only: changing it can disconnect your other device. Change it in the OnePlus app.";

fn live<T>(value: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn pending<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Pending {
            requested,
            last_confirmed,
            since: Timestamp::from_millis(0),
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn not_confirmed<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::NotConfirmed {
            requested,
            last_confirmed,
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn not_on_model<T>() -> Reading<T> {
    Reading::Unsupported {
        reason: "not on Nord Buds 4".to_owned(),
    }
}

/// The mock's Trail Buds (`D.oppo`): a `OnePlus` Nord Buds 4, connected, with `OP_DEF`: noise
/// cancelling auto, Balanced, spatial audio off, in-ear detection on; dynamic bass off and dual
/// connection on (`pageOppo`'s read-only rows).
fn trail() -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([9; 16]),
        Some(NAME.to_owned()),
        Some("Nord Buds 4"),
        Some(DeviceClass::Earbuds),
    );
    s.brand = Some(Brand::OnePlus);
    s.settings = SettingsSupport::CliOnly;
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    s.oppo = Some(OppoReadings {
        noise_control: live(AUTO),
        eq_preset: live(OppoEqPreset::Balanced),
        bass_level: not_on_model(),
        in_ear_detection: live(true),
        game_mode: not_on_model(),
        dual_connection: live(true),
        wind_noise: not_on_model(),
        vocal_enhancement: not_on_model(),
        spatial_audio: live(false),
        high_res: not_on_model(),
        dynamic_bass: live(false),
        auto_answer: not_on_model(),
    });
    s
}

fn readings(s: &mut DeviceSnapshot) -> &mut OppoReadings {
    s.oppo.as_mut().unwrap()
}

fn page_of(s: &DeviceSnapshot) -> OppoPage {
    page(s, &Writes::new(), &now()).expect("the device has the page")
}

fn groups(p: &OppoPage) -> &Groups {
    match p {
        OppoPage::Groups(g) => g,
        other => panic!("groups expected, got {other:?}"),
    }
}

fn strip(g: &Groups) -> &NoiseStrip {
    match &g.noise {
        Noise::Strip(s) => s,
        Noise::Dash(line) => panic!("a strip expected, got {line}"),
    }
}

fn status(g: &Groups) -> String {
    strip(g).block.status_text(NAME)
}

fn eq(g: &Groups) -> &EqChips {
    g.sound
        .iter()
        .find_map(|c| match c {
            Control::Eq(e) => Some(e),
            Control::Switch(_) | Control::ReadOnly { .. } | Control::Dash { .. } => None,
        })
        .expect("the EQ preset row")
}

fn switch_row(g: &Groups, title: &str) -> SwitchRow {
    g.sound
        .iter()
        .chain(&g.controls)
        .find_map(|c| match c {
            Control::Switch(s) if s.title == title => Some(s.clone()),
            Control::Switch(_)
            | Control::Eq(_)
            | Control::ReadOnly { .. }
            | Control::Dash { .. } => None,
        })
        .unwrap_or_else(|| panic!("the {title} switch"))
}

fn titles(controls: &[Control]) -> Vec<&'static str> {
    controls
        .iter()
        .map(|c| match c {
            Control::Eq(_) => EQ_ROW,
            Control::Switch(s) => s.title,
            Control::ReadOnly { title, .. } | Control::Dash { title, .. } => title,
        })
        .collect()
}

fn on<V>(chips: &[Chip<V>]) -> Vec<&'static str> {
    chips.iter().filter(|c| c.on).map(|c| c.label).collect()
}

fn labels<V>(chips: &[Chip<V>]) -> Vec<&'static str> {
    chips.iter().map(|c| c.label).collect()
}

fn buttons(g: &Groups) -> Vec<(&'static str, bool, bool, bool)> {
    strip(g)
        .block
        .buttons
        .iter()
        .map(|b| (b.label, b.on, b.pending, b.enabled))
        .collect()
}

fn nothing_can_change(g: &Groups) {
    assert!(strip(g).block.buttons.iter().all(|b| !b.enabled), "{g:?}");
    if let Some(levels) = &strip(g).levels {
        assert!(!levels.enabled);
    }
    assert!(!eq(g).enabled);
    assert!(!switch_row(g, "Spatial audio").enabled);
    assert!(!switch_row(g, "In-ear detection").enabled);
}

#[test]
fn only_a_model_the_approved_page_covers_has_it() {
    assert!(has_page(&trail()));
    // the Nord Buds 4 Pro has high-res audio, which the page has no row for (NOTES.md)
    let mut pro = trail();
    pro.model = Some("Nord Buds 4 Pro");
    assert!(!has_page(&pro));
    // a Realme model has presets and switches the page does not draw
    let mut air7 = trail();
    air7.brand = Some(Brand::Realme);
    air7.model = Some("Buds Air 7");
    assert!(!has_page(&air7));
    // before the earbuds said which model they are
    let mut family = trail();
    family.brand = None;
    family.model = Some(dc_api::oppo::FAMILY_LABEL);
    assert!(!has_page(&family));
    // not an OPPO-family snapshot
    let mut other = trail();
    other.oppo = None;
    assert!(!has_page(&other));
}

// `oppo`: the strip, the levels while noise cancelling is on, Sound and Controls in the mock's
// order, the read-only rows with their lines, and the footnote.
#[test]
fn the_page_has_the_mock_rows() {
    let p = page_of(&trail());
    let g = groups(&p);
    assert_eq!(
        buttons(g),
        vec![
            ("Off", false, false, true),
            ("Transparency", false, false, true),
            ("Noise Cancelling", true, false, false),
        ]
    );
    assert_eq!(status(g), "Noise cancelling, auto \u{b7} confirmed by the device");
    let levels = strip(g).levels.as_ref().expect("levels while noise cancelling is on");
    assert_eq!(labels(&levels.chips), ["Auto", "Low", "Mid", "High"]);
    assert_eq!(on(&levels.chips), ["Auto"]);
    assert_eq!(
        titles(&g.sound),
        ["EQ preset", "Spatial audio", "Dynamic bass"]
    );
    assert_eq!(titles(&g.controls), ["In-ear detection", "Dual connection"]);
    assert_eq!(labels(&eq(g).chips), ["Balanced", "Vocal", "Bass"]);
    assert_eq!(on(&eq(g).chips), ["Balanced"]);
    let spatial = switch_row(g, "Spatial audio");
    assert!(!spatial.on && spatial.enabled && spatial.sub.is_none());
    let ear = switch_row(g, "In-ear detection");
    assert!(ear.on);
    assert_eq!(ear.sub, Some("The earbuds pause music when one comes out"));
    assert!(g.sound.contains(&Control::ReadOnly {
        title: "Dynamic bass",
        line: DYNAMIC_BASS_LINE.to_owned(),
        value: "Off",
    }));
    assert!(g.controls.contains(&Control::ReadOnly {
        title: "Dual connection",
        line: DUAL_LINE.to_owned(),
        value: "On",
    }));
    assert_eq!(g.note, "Every setting shows what the earbuds last confirmed.");
}

// `oppo-transparency`: no level row while noise cancelling is neither on nor asked for.
#[test]
fn transparency_has_no_level_row() {
    let mut s = trail();
    readings(&mut s).noise_control = live(NoiseMode::Transparency);
    let p = page_of(&s);
    let g = groups(&p);
    assert!(strip(g).levels.is_none());
    assert_eq!(status(g), "Transparency \u{b7} confirmed by the device");
}

// A click asks for a value from the confirmed one; choosing Noise Cancelling from another mode
// asks for Auto (NOTES.md, "OnePlus and Realme settings").
#[test]
fn each_control_asks_for_its_value() {
    let p = page_of(&trail());
    let g = groups(&p);
    let oppo = |o: OppoSetting| Some(Setting::Oppo(o));
    assert_eq!(
        strip(g).write(ListeningMode::Ambient),
        oppo(OppoSetting::NoiseControl(NoiseMode::Transparency))
    );
    assert_eq!(strip(g).write(ListeningMode::NoiseCancelling), None, "on");
    let levels = strip(g).levels.as_ref().unwrap();
    assert_eq!(levels.write(1), oppo(OppoSetting::NoiseControl(LOW)));
    assert_eq!(levels.write(0), None, "on");
    assert_eq!(eq(g).write(1), oppo(OppoSetting::EqPreset(OppoEqPreset::Vocal)));
    assert_eq!(
        switch_row(g, "Spatial audio").write(),
        oppo(OppoSetting::Switch(Feature::SpatialAudio, true))
    );
    let mut off = trail();
    readings(&mut off).noise_control = live(NoiseMode::Off);
    let p = page_of(&off);
    assert_eq!(
        strip(groups(&p)).write(ListeningMode::NoiseCancelling),
        oppo(OppoSetting::NoiseControl(AUTO))
    );
}

// `oppo-nc-wait`: the segment asked for waits, the line says so, and every other control is off.
#[test]
fn a_mode_that_waits_turns_every_control_off() {
    let mut s = trail();
    readings(&mut s).noise_control = pending(NoiseMode::Transparency, AUTO);
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        status(g),
        "Waiting for Trail Buds to confirm Transparency\u{2026}"
    );
    assert_eq!(
        buttons(g),
        vec![
            ("Off", false, false, false),
            ("Transparency", false, true, false),
            ("Noise Cancelling", true, false, false),
        ]
    );
    nothing_can_change(g);
}

// `oppo-level-wait`: the level chip waits; the segment stays on.
#[test]
fn a_level_that_waits_is_pending_on_its_chip() {
    let mut s = trail();
    readings(&mut s).noise_control = pending(LOW, AUTO);
    let p = page_of(&s);
    let g = groups(&p);
    let levels = strip(g).levels.as_ref().unwrap();
    assert_eq!(on(&levels.chips), ["Auto"]);
    let waiting: Vec<_> = levels.chips.iter().filter(|c| c.pending).map(|c| c.label).collect();
    assert_eq!(waiting, ["Low"]);
    assert_eq!(
        status(g),
        "Waiting for Trail Buds to confirm Noise cancelling, low\u{2026}"
    );
    nothing_can_change(g);
}

// Asking for noise cancelling from Off shows the levels while it waits (`showLv`).
#[test]
fn noise_cancelling_asked_for_shows_the_levels() {
    let mut s = trail();
    readings(&mut s).noise_control = pending(AUTO, NoiseMode::Off);
    let p = page_of(&s);
    let levels = strip(groups(&p)).levels.as_ref().expect("the levels");
    assert!(on(&levels.chips).is_empty());
}

// `oppo-nc-failed`.
#[test]
fn a_mode_not_confirmed_says_what_is_still_on() {
    let mut s = trail();
    readings(&mut s).noise_control = not_confirmed(NoiseMode::Off, AUTO);
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        status(g),
        "Trail Buds did not confirm Off. Still on Noise cancelling, auto."
    );
    assert!(strip(g).block.status_is_error());
    assert_eq!(
        strip(g).retry,
        Some(Setting::Oppo(OppoSetting::NoiseControl(NoiseMode::Off)))
    );
}

// `oppo-eq-wait` and `oppo-eq-failed`.
#[test]
fn an_eq_change_waits_then_says_what_is_still_on() {
    let mut s = trail();
    readings(&mut s).eq_preset = pending(OppoEqPreset::Bass, OppoEqPreset::Balanced);
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        eq(g).line,
        WriteLine::Waiting("Waiting for Trail Buds to confirm\u{2026}".to_owned())
    );
    assert_eq!(on(&eq(g).chips), ["Balanced"]);
    nothing_can_change(g);
    readings(&mut s).eq_preset = not_confirmed(OppoEqPreset::Bass, OppoEqPreset::Balanced);
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        eq(g).line,
        WriteLine::NotConfirmed {
            text: "Trail Buds did not confirm the change. Still Balanced.".to_owned()
        }
    );
    assert_eq!(
        eq(g).retry,
        Some(Setting::Oppo(OppoSetting::EqPreset(OppoEqPreset::Bass)))
    );
}

// `oppo-switch-wait` and `oppo-switch-failed`.
#[test]
fn a_switch_change_waits_then_says_what_is_still_on() {
    let mut s = trail();
    readings(&mut s).spatial_audio = pending(true, false);
    let p = page_of(&s);
    let g = groups(&p);
    let spatial = switch_row(g, "Spatial audio");
    assert!(spatial.pending && !spatial.on);
    assert_eq!(spatial.write(), None);
    nothing_can_change(g);
    readings(&mut s).spatial_audio = not_confirmed(true, false);
    let p = page_of(&s);
    let spatial = switch_row(groups(&p), "Spatial audio");
    assert_eq!(
        spatial.line,
        WriteLine::NotConfirmed {
            text: "Trail Buds did not confirm the change. Still off.".to_owned()
        }
    );
    assert_eq!(
        spatial.retry,
        Some(Setting::Oppo(OppoSetting::Switch(Feature::SpatialAudio, true)))
    );
}

// `oppo-unrec`: no segment is on and the line names the value. The earbuds refuse a change from a
// value they did not report (dc-api `request_for`: `StateUnknown`), so the segments are off; the
// other settings can still change.
#[test]
fn an_unrecognised_mode_selects_nothing() {
    let mut s = trail();
    readings(&mut s).noise_control = Reading::Error(ReadError::InvalidValue {
        what: "noise control",
        raw: 2,
    });
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        status(g),
        "Noise control: unrecognised value (0x02). No option is selected."
    );
    assert!(strip(g).block.buttons.iter().all(|b| !b.on && !b.enabled));
    assert!(strip(g).levels.is_none());
    assert!(eq(g).enabled);
}

// `oppo-eq-unknown`.
#[test]
fn a_preset_the_model_does_not_list_selects_nothing() {
    let mut s = trail();
    readings(&mut s).eq_preset = live(OppoEqPreset::Unknown(5));
    let p = page_of(&s);
    let g = groups(&p);
    assert!(on(&eq(g).chips).is_empty());
    assert_eq!(
        eq(g).unknown.as_deref(),
        Some(
            "The earbuds use preset 5, which is not in this model's list (a custom EQ set in the OnePlus app). No option is selected."
        )
    );
}

// `oppo-reading`.
#[test]
fn a_read_in_flight_is_a_skeleton() {
    let mut s = trail();
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:32:00Z"),
    };
    let not_read = || Reading::Error(ReadError::NotReadYet);
    let o = readings(&mut s);
    o.noise_control = not_read();
    o.eq_preset = not_read();
    o.in_ear_detection = not_read();
    o.dual_connection = not_read();
    o.spatial_audio = not_read();
    o.dynamic_bass = not_read();
    assert_eq!(
        page_of(&s),
        OppoPage::Reading(Skeleton {
            segments: 3,
            sound: vec![
                ("EQ preset", 120.0),
                ("Spatial audio", 40.0),
                ("Dynamic bass", 40.0)
            ],
            controls: vec![("In-ear detection", 40.0), ("Dual connection", 40.0)],
        })
    );
}

fn every_reading(s: &mut DeviceSnapshot, why: &ReadError) {
    let o = readings(s);
    o.noise_control = Reading::Error(why.clone());
    o.eq_preset = Reading::Error(why.clone());
    o.in_ear_detection = Reading::Error(why.clone());
    o.dual_connection = Reading::Error(why.clone());
    o.spatial_audio = Reading::Error(why.clone());
    o.dynamic_bass = Reading::Error(why.clone());
}

const ROWS: [&str; 6] = [
    "Noise control",
    "EQ preset",
    "Spatial audio",
    "In-ear detection",
    "Dual connection",
    "Dynamic bass",
];

fn lines(p: &OppoPage) -> (Vec<&'static str>, Vec<String>, Option<&'static str>) {
    match p {
        OppoPage::Lines { rows, note } => (
            rows.iter().map(|r| r.0).collect(),
            rows.iter().map(|r| r.1.clone()).collect(),
            *note,
        ),
        other => panic!("lines expected, got {other:?}"),
    }
}

// `oppo-noanswer`, `oppo-busy`, `oppo-bad`: one "Settings" group, each row with the line.
#[test]
fn nothing_read_is_one_group_of_lines() {
    for (why, line) in [
        (ReadError::NoReply, "Trail Buds did not answer."),
        (
            ReadError::ControlChannelBusy,
            "Another app is using the device's control channel.",
        ),
        (
            ReadError::NotReported,
            "Trail Buds sent a value Device Center could not read.",
        ),
    ] {
        let mut s = trail();
        every_reading(&mut s, &why);
        let (titles, texts, note) = lines(&page_of(&s));
        assert_eq!(titles, ROWS);
        assert!(texts.iter().all(|t| t == line), "{why:?}: {texts:?}");
        assert_eq!(note, None);
    }
}

// `oppo-nc`: not connected, every row says so and the footnote says why nothing can change.
#[test]
fn not_connected_is_one_group_of_not_connected_rows() {
    let mut s = trail();
    s.link = LinkState::NotConnected {
        last_seen: Some(at("2026-11-25T14:32:00Z")),
    };
    let (titles, texts, note) = lines(&page_of(&s));
    assert_eq!(titles, ROWS);
    assert!(texts.iter().all(|t| t == "Not connected"), "{texts:?}");
    assert_eq!(note, Some("Changes are off while not connected."));
}

// `oppo-earlier`: values from an earlier link are shown, nothing can change, and the footnote
// says when changes come back.
#[test]
fn values_from_an_earlier_link_turn_the_controls_off() {
    let mut s = trail();
    let since = at("2026-11-25T14:29:00Z");
    let o = readings(&mut s);
    o.noise_control = live(AUTO).make_stale(since);
    o.eq_preset = live(OppoEqPreset::Balanced).make_stale(since);
    o.in_ear_detection = live(true).make_stale(since);
    o.dual_connection = live(true).make_stale(since);
    o.spatial_audio = live(false).make_stale(since);
    o.dynamic_bass = live(false).make_stale(since);
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        g.note,
        "Changes are off until the earbuds send current values."
    );
    assert_eq!(on(&eq(g).chips), ["Balanced"]);
    nothing_can_change(g);
    assert!(matches!(
        o_freshness(&s),
        Some(Freshness::Stale { .. })
    ));
}

fn o_freshness(s: &DeviceSnapshot) -> Option<Freshness> {
    match &s.oppo.as_ref()?.noise_control {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

// A refusal before the change reached the earbuds is said under its control (G8).
#[test]
fn a_refused_change_is_said_under_its_control() {
    let s = trail();
    let mut writes = Writes::new();
    writes.refuse(
        s.id,
        Setting::Oppo(OppoSetting::EqPreset(OppoEqPreset::Vocal)),
        ApiError::NotConnected,
    );
    let p = page(&s, &writes, &now()).unwrap();
    let g = groups(&p);
    assert_eq!(
        eq(g).line,
        WriteLine::Refused(ApiError::NotConnected.to_string())
    );
    assert_eq!(switch_row(g, "Spatial audio").line, WriteLine::None);
}
