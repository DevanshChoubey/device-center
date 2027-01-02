//! Every expected text is the approved mock's (design/mock/index.html `pageOppo`, `opNoise`,
//! `opTog`, `opRO`, `OP_NC`, `OP_LEVELS`, `OP_EQ`, `ST_LINE`; approved by the owner on 2026-12-16
//! as drawn in a8fd67f), and each test names the mock state it checks. The Nord Buds 4's modes,
//! presets and switches are derived-private (PN-OPPO-27, as dc-protocol's `oppo::models` records
//! them); its read-only switches are the guard's list
//! (`docs/oppo-id-audit.md`). The other models' rows (`pageOppo` with `OP_MODELS`, drawn at the
//! owner's request on 2026-12-16) are checked against dc-protocol's `oppo::models` the same way.

use dc_api::oppo::{
    AncLevel, Bass, BassRange, Feature, LinkSwitch, NoiseMode, OppoEqPreset, OppoModel,
    OppoReadings, OppoSetting, Tone, Tones, model_by_label, model_by_product_id,
};
use dc_api::{ApiError, DeviceSnapshot, ListeningMode, Setting, SettingsSupport};
use dc_core::{
    Brand, DeviceClass, DeviceId, Freshness, LinkState, ReadError, Reading, Timestamp, WriteState,
};

use super::*;
use crate::view::fixtures::{at, live_at, now};

pub(super) const NAME: &str = "Trail Buds";
const AUTO: NoiseMode = NoiseMode::NoiseCancelling {
    level: Some(AncLevel::Auto),
};
const LOW: NoiseMode = NoiseMode::NoiseCancelling {
    level: Some(AncLevel::Low),
};
const DUAL_LINE: &str = "The earbuds have not said yet how they switch it, so Device Center only shows it. You can change it in the OnePlus app.";
const REALME_DUAL_LINE: &str = "The earbuds have not said yet how they switch it, so Device Center only shows it. You can change it in the Realme app.";
const HIRES_LINE: &str = "Read only: changing it drops the connection or is refused by the earbuds. Change it in the OnePlus app.";
const BASS_NOTE: &str = "Turn on Dynamic bass to change the level.";
const W3_NOTE: &str =
    "Device Center only shows the settings of this model. Change them in the Realme app.";

pub(super) fn live<T>(value: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

pub(super) fn pending<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Pending {
            requested,
            last_confirmed,
            since: Timestamp::from_millis(0),
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

pub(super) fn not_confirmed<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::NotConfirmed {
            requested,
            last_confirmed,
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

pub(super) fn not_read<T>() -> Reading<T> {
    Reading::Error(ReadError::NotReadYet)
}

fn not_on_model<T>() -> Reading<T> {
    Reading::Unsupported {
        reason: "not on Nord Buds 4".to_owned(),
    }
}

/// The mock's Trail Buds (`D.oppo`): a `OnePlus` Nord Buds 4, connected, with `OP_DEF`: noise
/// cancelling auto, Balanced, spatial audio off, in-ear detection on; dynamic bass off and dual
/// connection on (`pageOppo`'s read-only rows).
pub(super) fn trail() -> DeviceSnapshot {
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
    s.oppo = Some(Box::new(OppoReadings {
        noise_control: live(AUTO),
        eq_preset: live(OppoEqPreset::Balanced),
        bass_level: live(2),
        bass_tones: not_on_model(),
        bass_range: BassRange::new(-5, 5),
        in_ear_detection: live(true),
        game_mode: not_on_model(),
        dual_connection: live(true),
        wind_noise: not_on_model(),
        vocal_enhancement: not_on_model(),
        spatial_audio: live(false),
        high_res: not_on_model(),
        dynamic_bass: live(false),
        auto_answer: not_on_model(),
        // the groups under this page are tested in `extras`
        hearing_profile: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        custom_eq: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        custom_before: Vec::new(),
        hosts: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        // gestures have a page of their own, tested in `touch`
        gestures: dc_api::oppo::OppoGestures::default(),
        // found by its name, as a snapshot saved before the product id was kept
        product_id: None,
        by_name: None,
        silent_link: false,
        noise_unread: Vec::new(),
        link_switches: Vec::new(),
        find: dc_api::FindSound::Quiet,
    }));
    s
}

/// The row of a label. Two rows share the name "Buds Wireless 3"; these tests mean BudsLink's
/// (`200005`, deviceConfigs/RealmeBudsWireless3.js, c7d169b), found by its id.
fn by_label(brand: Brand, label: &str) -> Option<&'static OppoModel> {
    if brand == Brand::Realme && label == "Buds Wireless 3" {
        return model_by_product_id(0x20_0005);
    }
    model_by_label(brand, label)
}

/// Every model of the table.
fn table_models() -> Vec<&'static OppoModel> {
    let mut models = Vec::new();
    for brand in [Brand::OnePlus, Brand::Realme] {
        for name in MODEL_NAMES {
            models.extend(by_label(brand, name));
        }
    }
    models
}

/// The labels of dc-protocol's `oppo::models` (derived-upstream, as that table records them).
const MODEL_NAMES: [&str; 8] = [
    "Buds Air 7",
    "Buds Air 7 Pro",
    "Buds Air 8",
    "Buds Wireless 3",
    "Buds Wireless 5 ANC",
    "Buds 4",
    "Nord Buds 4",
    "Nord Buds 4 Pro",
];

/// A connected `model` called Trail Buds, with a value for each of its settings: its first noise
/// mode (noise cancelling auto when it has it), its first preset, bass level +2, dynamic bass on
/// and every other switch off.
pub(super) fn of(brand: Brand, label: &'static str) -> DeviceSnapshot {
    let model = by_label(brand, label).expect("in the table");
    let mut s = trail();
    s.brand = Some(brand);
    s.model = Some(label);
    let switch = |f: Feature, on: bool| {
        if model.has(f) {
            live(on)
        } else {
            not_on_model()
        }
    };
    let noise = model
        .noise
        .iter()
        .map(|n| n.mode)
        .find(|m| *m == AUTO)
        .unwrap_or(model.noise[0].mode);
    s.oppo = Some(Box::new(OppoReadings {
        noise_control: live(noise),
        eq_preset: live(model.eq_presets[0].0),
        bass_level: if model.bass() == Some(Bass::Level) {
            live(2)
        } else {
            not_on_model()
        },
        bass_tones: if model.bass() == Some(Bass::Tones) {
            live(TONES)
        } else {
            not_on_model()
        },
        bass_range: BassRange::new(-5, 5),
        in_ear_detection: switch(Feature::InEarDetection, true),
        game_mode: switch(Feature::GameMode, false),
        dual_connection: switch(Feature::DualConnection, true),
        wind_noise: switch(Feature::WindNoise, false),
        vocal_enhancement: switch(Feature::VocalEnhancement, false),
        spatial_audio: switch(Feature::SpatialAudio, false),
        high_res: switch(Feature::HighRes, false),
        dynamic_bass: switch(Feature::DynamicBass, true),
        auto_answer: switch(Feature::AutoAnswer, false),
        // the groups under this page are tested in `extras`
        hearing_profile: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        custom_eq: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        custom_before: Vec::new(),
        hosts: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        // gestures have a page of their own, tested in `touch`
        gestures: dc_api::oppo::OppoGestures::default(),
        product_id: Some(model.product_id),
        by_name: None,
        silent_link: false,
        noise_unread: Vec::new(),
        link_switches: Vec::new(),
        find: dc_api::FindSound::Quiet,
    }));
    s
}

/// Three bass levels: low tones +1, middle 0, high -2.
const TONES: Tones = Tones {
    low: 1,
    middle: 0,
    high: -2,
};

fn bass(g: &Groups) -> &BassRow {
    g.sound
        .iter()
        .find_map(|c| match c {
            Control::Bass(b) => Some(b),
            Control::Eq(_)
            | Control::Switch(_)
            | Control::ReadOnly { .. }
            | Control::Heading { .. }
            | Control::Dash { .. } => None,
        })
        .expect("the bass level row")
}

/// The write a control asks for.
#[expect(
    clippy::unnecessary_wraps,
    reason = "compared with a control's `write`, which is an `Option`"
)]
pub(super) fn oppo(o: OppoSetting) -> Option<Setting> {
    Some(Setting::Oppo(o))
}

pub(super) fn readings(s: &mut DeviceSnapshot) -> &mut OppoReadings {
    s.oppo.as_mut().unwrap()
}

fn page_of(s: &DeviceSnapshot) -> OppoPage {
    page(s, &Writes::new(), &now()).expect("the device has the page")
}

fn groups(p: &OppoPage) -> &Groups {
    match p {
        OppoPage::Groups(g) => g,
        OppoPage::Reading(_) | OppoPage::Lines { .. } => panic!("groups expected, got {p:?}"),
    }
}

fn strip(g: &Groups) -> &NoiseStrip {
    match &g.noise {
        Some(Noise::Strip(s)) => s,
        Some(Noise::Dash(line) | Noise::Value(line) | Noise::ReadOnly { line, .. }) => {
            panic!("a strip expected, got {line}")
        }
        None => panic!("a strip expected, got no noise control"),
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
            Control::Switch(_)
            | Control::Bass(_)
            | Control::ReadOnly { .. }
            | Control::Heading { .. }
            | Control::Dash { .. } => None,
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
            | Control::Bass(_)
            | Control::ReadOnly { .. }
            | Control::Heading { .. }
            | Control::Dash { .. } => None,
        })
        .unwrap_or_else(|| panic!("the {title} switch"))
}

fn titles(controls: &[Control]) -> Vec<&'static str> {
    controls
        .iter()
        .map(|c| match c {
            Control::Eq(_) => EQ_ROW,
            Control::Bass(b) => b.title,
            Control::Switch(s) => s.title,
            Control::ReadOnly { title, .. }
            | Control::Dash { title, .. }
            | Control::Heading { title, .. } => title,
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
fn every_model_of_the_table_has_the_page() {
    assert!(has_page(&trail()));
    let models = table_models();
    assert_eq!(models.len(), MODEL_NAMES.len());
    for model in models {
        let s = of(model.brand, model.name);
        assert!(has_page(&s), "{}", model.name);
        let drawn = page(&s, &Writes::new(), &now());
        assert!(drawn.is_some(), "{}", model.name);
    }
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
            ("Noise Cancelling", true, false, true),
        ]
    );
    assert_eq!(
        status(g),
        "Noise cancelling, auto \u{b7} confirmed by the device"
    );
    let levels = strip(g)
        .levels
        .as_ref()
        .expect("levels while noise cancelling is on");
    assert_eq!(labels(&levels.chips), ["Auto", "Low", "Mid", "High"]);
    assert_eq!(on(&levels.chips), ["Auto"]);
    assert_eq!(
        titles(&g.sound),
        ["EQ preset", "Bass level", "Spatial audio", "Dynamic bass"]
    );
    assert_eq!(titles(&g.controls), ["In-ear detection", "Dual connection"]);
    assert_eq!(labels(&eq(g).chips), ["Balanced", "Vocal", "Bass"]);
    assert_eq!(on(&eq(g).chips), ["Balanced"]);
    let spatial = switch_row(g, "Spatial audio");
    assert!(!spatial.on && spatial.enabled && spatial.sub.is_none());
    let ear = switch_row(g, "In-ear detection");
    assert!(ear.on);
    assert_eq!(ear.sub, Some("The earbuds pause music when one comes out"));
    // Since 2026-12-26 a switch: the maker's own list has it (`guard::official`). It was the mock's read-only row.
    let bass = switch_row(g, "Dynamic bass");
    assert!(!bass.on && bass.enabled);
    assert!(g.controls.contains(&Control::ReadOnly {
        title: "Dual connection",
        line: Some(DUAL_LINE.to_owned()),
        value: "On".to_owned(),
    }));
    assert_eq!(
        g.note,
        "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: the bass level and dynamic bass. They come from the maker's own list for this model. A change counts only when the earbuds confirm it."
    );
}

// The words of a dynamic bass this app only reads: the realme Buds T200, whose list has no switch for it.
#[test]
fn a_dynamic_bass_that_is_not_changed_says_why() {
    let p = page_of(&by_id(0x06_5452));
    assert_eq!(
        read_only(groups(&p), "Dynamic bass").1,
        "Not confirmed on this model yet, so Device Center only shows it. Change it in the Realme app."
    );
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
    assert_eq!(
        strip(g).write(ListeningMode::Ambient),
        oppo(OppoSetting::NoiseControl(NoiseMode::Transparency))
    );
    assert_eq!(strip(g).write(ListeningMode::NoiseCancelling), None, "on");
    let levels = strip(g).levels.as_ref().unwrap();
    assert_eq!(levels.write(1), oppo(OppoSetting::NoiseControl(LOW)));
    assert_eq!(levels.write(0), None, "on");
    assert_eq!(
        eq(g).write(1),
        oppo(OppoSetting::EqPreset(OppoEqPreset::Vocal))
    );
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
    let waiting: Vec<_> = levels
        .chips
        .iter()
        .filter(|c| c.pending)
        .map(|c| c.label)
        .collect();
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
    assert_eq!(on(&levels.chips), [] as [&str; 0]);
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
        Some(Setting::Oppo(OppoSetting::Switch(
            Feature::SpatialAudio,
            true
        )))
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
    assert_eq!(on(&eq(g).chips), [] as [&str; 0]);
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
    let o = readings(&mut s);
    o.noise_control = not_read();
    o.eq_preset = not_read();
    o.in_ear_detection = not_read();
    o.dual_connection = not_read();
    o.spatial_audio = not_read();
    o.dynamic_bass = not_read();
    o.bass_level = not_read();
    assert_eq!(
        page_of(&s),
        OppoPage::Reading(Skeleton {
            segments: 3,
            sound: vec![
                ("EQ preset", 120.0),
                ("Bass level", 120.0),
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
    o.bass_level = Reading::Error(why.clone());
}

const ROWS: [&str; 7] = [
    "Noise control",
    "EQ preset",
    "Bass level",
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
        OppoPage::Reading(_) | OppoPage::Groups(_) => panic!("lines expected, got {p:?}"),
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
    o.bass_level = live(2).make_stale(since);
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        g.note,
        "Changes are off until the earbuds send current values."
    );
    assert_eq!(on(&eq(g).chips), ["Balanced"]);
    nothing_can_change(g);
    assert!(matches!(o_freshness(&s), Some(Freshness::Stale { .. })));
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
        WriteLine::Refused("The device is not connected; connect it and try again.".to_owned())
    );
    assert_eq!(switch_row(g, "Spatial audio").line, WriteLine::None);
}

// The rule of `view::kit` (design/mock/NOTES.md, "A refusal is said in every state of its row"): the
// refusal stands in place of "did not confirm" and its "Try again".
#[test]
fn a_refusal_is_said_in_every_state_of_its_row() {
    let words = "The device is not connected; connect it and try again.".to_owned();
    let refused = |o| {
        let mut writes = Writes::new();
        writes.refuse(trail().id, Setting::Oppo(o), ApiError::NotConnected);
        writes
    };
    for make in [not_confirmed::<bool>, pending::<bool>] {
        let mut s = trail();
        readings(&mut s).spatial_audio = make(true, false);
        let writes = refused(OppoSetting::Switch(Feature::SpatialAudio, true));
        let p = page(&s, &writes, &now()).unwrap();
        let row = switch_row(groups(&p), "Spatial audio");
        assert_eq!(row.line, WriteLine::Refused(words.clone()));
        assert_eq!(row.retry, None);
        // the refusal of another row's change is not said here
        let writes = refused(OppoSetting::Switch(Feature::InEarDetection, true));
        let p = page(&s, &writes, &now()).unwrap();
        let row = switch_row(groups(&p), "Spatial audio");
        assert!(!matches!(row.line, WriteLine::Refused(_)));
    }

    let mut s = trail();
    readings(&mut s).eq_preset = not_confirmed(OppoEqPreset::Bass, OppoEqPreset::Balanced);
    let writes = refused(OppoSetting::EqPreset(OppoEqPreset::Bass));
    let p = page(&s, &writes, &now()).unwrap();
    assert_eq!(eq(groups(&p)).line, WriteLine::Refused(words.clone()));
    assert_eq!(eq(groups(&p)).retry, None);

    let mut s = trail();
    readings(&mut s).noise_control = not_confirmed(NoiseMode::Off, AUTO);
    let writes = refused(OppoSetting::NoiseControl(NoiseMode::Off));
    let p = page(&s, &writes, &now()).unwrap();
    assert_eq!(
        strip(groups(&p)).block.status,
        ModeStatus::Refused(words.clone())
    );
    assert_eq!(strip(groups(&p)).retry, None);

    let mut s = of(Brand::OnePlus, "Buds 4");
    readings(&mut s).bass_level = not_confirmed(4, 2);
    let writes = refused(OppoSetting::BassLevel(4));
    let p = page(&s, &writes, &now()).unwrap();
    assert_eq!(bass(groups(&p)).line, WriteLine::Refused(words));
    assert_eq!(bass(groups(&p)).retry, None);
}

// The Buds 4: an Adaptive segment after noise cancelling, with its own face; the bass level after
// the EQ preset; game mode and high-res audio (read only, with why).
#[test]
fn the_buds_4_page_has_adaptive_and_the_bass_level() {
    let s = of(Brand::OnePlus, "Buds 4");
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        buttons(g),
        vec![
            ("Off", false, false, true),
            ("Transparency", false, false, true),
            ("Noise Cancelling", true, false, true),
            ("Adaptive", false, false, true),
        ]
    );
    let adaptive = strip(g).block.buttons[3];
    assert_eq!(adaptive.face, Face::Adaptive);
    assert_eq!(
        strip(g).write(adaptive.mode),
        oppo(OppoSetting::NoiseControl(NoiseMode::Adaptive))
    );
    assert_eq!(
        titles(&g.sound),
        [
            "EQ preset",
            "Bass level",
            "Spatial audio",
            "Dynamic bass",
            "High-res audio",
        ]
    );
    assert_eq!(
        titles(&g.controls),
        ["In-ear detection", "Game mode", "Dual connection"]
    );
    assert!(g.sound.contains(&Control::ReadOnly {
        title: "High-res audio",
        line: Some(HIRES_LINE.to_owned()),
        value: "Off".to_owned(),
    }));
    let dynamic = switch_row(g, "Dynamic bass");
    assert!(dynamic.enabled, "the Buds 4 change it");
    assert_eq!(
        switch_row(g, "Game mode").write(),
        oppo(OppoSetting::Switch(Feature::GameMode, true))
    );
}

// The bass level: its slider moves only while dynamic bass is confirmed on (dc-api refuses a level
// otherwise), and a slider let go where it was asks for nothing.
#[test]
fn the_bass_level_needs_dynamic_bass_on() {
    let mut s = of(Brand::OnePlus, "Buds 4");
    let p = page_of(&s);
    let row = bass(groups(&p));
    assert_eq!((row.level, row.enabled, &row.note), (2, true, &None));
    assert_eq!(row.write(-3), oppo(OppoSetting::BassLevel(-3)));
    assert_eq!(row.write(2), None);
    assert_eq!(bass_words(2), "+2");
    assert_eq!(bass_words(0), "0");
    assert_eq!(bass_words(-3), "-3");
    readings(&mut s).dynamic_bass = live(false);
    let p = page_of(&s);
    let row = bass(groups(&p));
    assert!(!row.enabled);
    assert_eq!(row.note.as_deref(), Some(BASS_NOTE));
    assert_eq!(row.write(-3), None);
    readings(&mut s).dynamic_bass = live(true);
    readings(&mut s).bass_level = pending(4, 2);
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        bass(g).line,
        WriteLine::Waiting("Waiting for Trail Buds to confirm +4\u{2026}".to_owned())
    );
    assert!(!eq(g).enabled, "one write at a time");
    readings(&mut s).bass_level = not_confirmed(4, 2);
    let p = page_of(&s);
    assert_eq!(
        bass(groups(&p)).line,
        WriteLine::NotConfirmed {
            text: "Trail Buds did not confirm the change. Still +2.".to_owned()
        }
    );
}

// The earbuds keep the bass with the equalizer in use (`oppo-buds4-bass-own`, `oppo-buds4-bass-noeq`): with a person's own one,
// or a number the app does not know, the level is shown and its slider is off, and the row says why.
#[test]
fn the_bass_level_is_only_shown_while_no_known_preset_is_in_use() {
    let mut s = of(Brand::OnePlus, "Buds 4");
    readings(&mut s).eq_preset = Reading::Error(ReadError::InvalidValue {
        what: "equalizer preset",
        raw: 4,
    });
    let why = |s: &DeviceSnapshot| {
        let p = page_of(s);
        let row = bass(groups(&p));
        assert_eq!((row.level, row.enabled), (2, false));
        assert_eq!(row.write(-3), None);
        row.note.clone().unwrap()
    };
    assert_eq!(
        why(&s),
        "Device Center does not know which EQ preset is in use, so it only shows the bass."
    );
    readings(&mut s).custom_eq = Reading::Value {
        value: vec![dc_api::oppo::CustomPreset {
            id: 4,
            name: "Mine".to_owned(),
            selected: true,
            min: -6,
            max: 6,
            bands: Vec::new(),
        }],
        freshness: live_at("2026-12-29T10:00:00Z"),
    };
    assert_eq!(
        why(&s),
        "Your own equalizer is in use and keeps its own bass. Choose an EQ preset to change it."
    );
}

// A Realme Buds Air 7: its four presets, its levels, and every switch it has in its group.
#[test]
fn the_buds_air_7_page_has_the_realme_presets_and_switches() {
    let s = of(Brand::Realme, "Buds Air 7");
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(buttons(g).len(), 3);
    assert_eq!(
        labels(&eq(g).chips),
        ["Balanced", "Deep bass", "Vocal", "Clear bass"]
    );
    assert_eq!(
        titles(&g.sound),
        [
            "EQ preset",
            "Spatial audio",
            "Dynamic bass",
            "High-res audio",
            "Vocal enhancement",
            "Dynamic bass levels",
            "Low tones",
            "Middle tones",
            "High tones",
        ]
    );
    assert_eq!(
        titles(&g.controls),
        [
            "In-ear detection",
            "Game mode",
            "Wind noise reduction",
            "Auto answer",
            "Dual connection",
        ]
    );
    // A call answered by accident lets others hear the room: the row says so before it is turned on.
    let line = "The earbuds answer calls without a press. The caller can hear you at once.";
    assert!(g.controls.iter().any(|c| matches!(
        c,
        Control::Switch(row) if row.title == "Auto answer" && row.sub == Some(line)
    )));
    assert!(g.controls.contains(&Control::ReadOnly {
        title: "Dual connection",
        line: Some(REALME_DUAL_LINE.to_owned()),
        value: "On".to_owned(),
    }));
    assert_eq!(
        eq(g).write(1),
        oppo(OppoSetting::EqPreset(OppoEqPreset::DeepBass))
    );
}

// The Buds Wireless 3: this app only reads them, so the page has each value and no control, and
// the footnote says why. Noise cancelling without levels is "Noise cancelling".
#[test]
fn the_buds_wireless_3_page_has_values_only() {
    let mut s = of(Brand::Realme, "Buds Wireless 3");
    readings(&mut s).noise_control = live(NoiseMode::NoiseCancelling { level: None });
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(g.noise, Some(Noise::Value("Noise cancelling".to_owned())));
    let value = |title: &'static str, value: &str| Control::ReadOnly {
        title,
        line: None,
        value: value.to_owned(),
    };
    assert_eq!(
        g.sound,
        [
            value("EQ preset", "Balanced"),
            value("Bass level", "+2"),
            value("Spatial audio", "Off"),
            value("Dynamic bass", "On"),
        ]
    );
    assert_eq!(g.controls, [value("Game mode", "Off")]);
    assert_eq!(g.note, W3_NOTE);
}

/// The rows of `docs/devices.md` for the family's brands: brand, model cell, and the last cell.
fn devices_md_rows() -> Vec<(Brand, &'static str, &'static str)> {
    const DEVICES: &str = include_str!("../../../../../docs/devices.md");
    DEVICES
        .lines()
        .filter_map(|l| {
            let cells: Vec<&str> = l.trim_matches('|').split('|').map(str::trim).collect();
            let brand = match *cells.get(1)? {
                "OnePlus" => Brand::OnePlus,
                "OPPO" => Brand::Oppo,
                "Realme" => Brand::Realme,
                "DIZO" => Brand::Dizo,
                _ => return None,
            };
            Some((brand, *cells.get(2)?, *cells.last()?))
        })
        .collect()
}

/// The model of a row: its cell gives the product id (`` (`200005`) ``) where two rows share the name.
fn devices_md_model(brand: Brand, cell: &'static str) -> &'static OppoModel {
    let model = match cell.split_once(" (`") {
        Some((_, id)) => model_by_product_id(
            u32::from_str_radix(id.trim_end_matches("`)"), 16).expect("a hex id"),
        ),
        None => model_by_label(brand, cell),
    }
    .unwrap_or_else(|| panic!("{cell} is not in the table"));
    assert_eq!(model.brand, brand, "{cell}");
    model
}

// Each row of `docs/devices.md` says that the model's settings are in the app: every model of the
// table has the page (since 2026-12-21; only some confirmed models had it before). Which rows change
// something is checked in dc-api (`tests/oppo_docs.rs`).
#[test]
fn devices_md_says_which_models_have_their_settings_in_the_app() {
    let rows = devices_md_rows();
    assert_ne!(rows.len(), 0);
    for (brand, cell, note) in rows {
        let model = devices_md_model(brand, cell);
        let in_app = note.contains("settings in the app (G105)")
            || note.contains("the app and `dcx` read its")
            || note.contains(" changed in the app (G125) and `dcx`");
        assert!(in_app, "{cell}: {note}");
        assert!(!note.ends_with("not in the app"), "{cell}: {note}");
        assert!(has_page(&row_of(model)), "{cell}");
    }
}

/// A connected `model` called Trail Buds with a value for each setting its row has: its first noise
/// mode, its first preset, every switch off.
pub(super) fn row_of(model: &'static OppoModel) -> DeviceSnapshot {
    let mut s = trail();
    s.brand = Some(model.brand);
    s.model = Some(model.name);
    let o = readings(&mut s);
    o.product_id = Some(model.product_id);
    o.noise_control = model
        .noise
        .first()
        .map_or_else(not_on_model, |n| live(n.mode));
    o.eq_preset = model
        .eq_presets
        .first()
        .map_or_else(not_on_model, |(p, _)| live(*p));
    o.bass_level = if model.bass() == Some(Bass::Level) {
        live(0)
    } else {
        not_on_model()
    };
    o.bass_tones = if model.bass() == Some(Bass::Tones) {
        live(TONES)
    } else {
        not_on_model()
    };
    o.bass_range = BassRange::new(-5, 5);
    let switch = |f: Feature| {
        if model.has(f) {
            live(false)
        } else {
            not_on_model()
        }
    };
    o.in_ear_detection = switch(Feature::InEarDetection);
    o.game_mode = switch(Feature::GameMode);
    o.dual_connection = switch(Feature::DualConnection);
    o.wind_noise = switch(Feature::WindNoise);
    o.vocal_enhancement = switch(Feature::VocalEnhancement);
    o.spatial_audio = switch(Feature::SpatialAudio);
    o.high_res = switch(Feature::HighRes);
    o.dynamic_bass = switch(Feature::DynamicBass);
    o.auto_answer = switch(Feature::AutoAnswer);
    s
}

fn by_id(id: u32) -> DeviceSnapshot {
    row_of(model_by_product_id(id).expect("in the table"))
}

fn control<'a>(g: &'a Groups, title: &str) -> &'a Control {
    let at = titles(&g.sound)
        .iter()
        .chain(&titles(&g.controls))
        .position(|t| *t == title)
        .unwrap_or_else(|| panic!("the {title} row"));
    g.sound.iter().chain(&g.controls).nth(at).expect("a row")
}

/// The value and the line of a row this app only reads.
fn read_only<'a>(g: &'a Groups, title: &str) -> (&'a str, &'a str) {
    match control(g, title) {
        Control::ReadOnly {
            value,
            line: Some(line),
            ..
        } => (value, line),
        other @ (Control::Eq(_)
        | Control::Bass(_)
        | Control::Switch(_)
        | Control::ReadOnly { .. }
        | Control::Heading { .. }
        | Control::Dash { .. }) => panic!("{title} is not a value with its reason: {other:?}"),
    }
}

const NORD_BUDS_3_PRO: u32 = 0x06_4414;

// Every confirmed model: a row for each setting of its table row and no other, a chip for each
// preset it changes, and a value with a reason for each setting that is not changed.
#[test]
fn every_setting_of_a_confirmed_model_has_its_row() {
    let mut seen = 0;
    for (brand, cell, _) in devices_md_rows() {
        let model = devices_md_model(brand, cell);
        if model.is_unconfirmed() || dc_api::oppo::changes_nothing(model) {
            continue;
        }
        seen += 1;
        let g = match page_of(&row_of(model)) {
            OppoPage::Groups(g) => g,
            OppoPage::Lines { rows, .. } => {
                assert!(rows.is_empty(), "{cell}: {rows:?}");
                assert!(
                    model.noise.is_empty() && model.eq_presets.is_empty(),
                    "{cell}"
                );
                assert!(model.features.is_empty(), "{cell}");
                continue;
            }
            OppoPage::Reading(_) => panic!("{cell}: every value was read"),
        };
        assert_eq!(g.noise.is_some(), !model.noise.is_empty(), "{cell}");
        let shown = [titles(&g.sound), titles(&g.controls)].concat();
        let has_eq = !model.eq_presets.is_empty() || model.eq_not_ported();
        assert_eq!(shown.contains(&EQ_ROW), has_eq, "{cell}");
        for (feature, _, title, _) in SWITCHES {
            assert_eq!(
                shown.contains(&title),
                model.has(feature),
                "{cell}: {title}"
            );
        }
        for c in g.sound.iter().chain(&g.controls) {
            match c {
                Control::Eq(eq) => {
                    assert_eq!(eq.chips.len(), model.eq_presets.len(), "{cell}");
                    assert_eq!(on(&eq.chips).len(), 1, "{cell}");
                    assert_eq!(eq.unknown, None, "{cell}");
                }
                Control::ReadOnly { title, line, .. } => {
                    let line = line.as_deref().unwrap_or_default();
                    assert!(line.ends_with(" app."), "{cell}, {title}: {line}");
                }
                Control::Dash { title, .. } => {
                    assert!(*title == EQ_ROW && model.eq_not_ported(), "{cell}: {title}");
                }
                Control::Bass(_) | Control::Switch(_) | Control::Heading { .. } => {}
            }
        }
    }
    // derived-doc: docs/brands.md, the confirmed models: 18 OnePlus, 13 OPPO and 24 Realme, less the
    // Buds Wireless 3 of `200005`
    assert_eq!(seen, 54);
}

// `oppo-nord3pro`, `oppo-nord3pro-preset`: preset 4 has no agreed name, so its chip has its number.
#[test]
fn a_preset_without_a_name_is_a_chip_with_its_number() {
    let mut s = by_id(NORD_BUDS_3_PRO);
    let p = page_of(&s);
    let chips = eq(groups(&p));
    assert_eq!(labels(&chips.chips), ["Balanced", "Preset 4", "Bass"]);
    assert_eq!(on(&chips.chips), ["Balanced"]);
    let preset_4 = OppoEqPreset::Unknown(4);
    assert_eq!(chips.write(1), oppo(OppoSetting::EqPreset(preset_4)));
    readings(&mut s).eq_preset = live(preset_4);
    let p = page_of(&s);
    assert_eq!(on(&eq(groups(&p)).chips), ["Preset 4"]);
    assert_eq!(eq(groups(&p)).unknown, None, "it is in the model's list");
    readings(&mut s).eq_preset = not_confirmed(OppoEqPreset::Bass, preset_4);
    assert_eq!(
        eq(groups(&page_of(&s))).line,
        WriteLine::NotConfirmed {
            text: "Trail Buds did not confirm the change. Still Preset 4.".to_owned()
        }
    );
}

// `oppo-nord3pro-level`: the earbuds report noise cancelling and not its level.
#[test]
fn a_level_the_earbuds_did_not_say_marks_none() {
    let mut s = by_id(NORD_BUDS_3_PRO);
    readings(&mut s).noise_control = live(NoiseMode::NoiseCancelling { level: None });
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(status(g), "Noise cancelling \u{b7} confirmed by the device");
    let levels = strip(g).levels.as_ref().expect("the level chips");
    assert_eq!(labels(&levels.chips), ["Auto", "Low", "Mid", "High"]);
    assert_eq!(on(&levels.chips), [] as [&str; 0]);
    assert_eq!(
        levels.note,
        Some("The earbuds have not said which level is on, so none is marked.")
    );
    assert_eq!(levels.write(0), oppo(OppoSetting::NoiseControl(AUTO)));
    readings(&mut s).noise_control = live(LOW);
    let p = page_of(&s);
    let levels = strip(groups(&p)).levels.as_ref().expect("the level chips");
    assert_eq!((on(&levels.chips), levels.note), (vec!["Low"], None));
}

// `oppo-nord3pro`, `oppo-t500`, `oppo-t01`: a setting that is not changed is its value and why.
#[test]
fn a_setting_that_is_not_changed_is_its_value_and_why() {
    let p = page_of(&by_id(NORD_BUDS_3_PRO));
    assert_eq!(
        read_only(groups(&p), "Game mode"),
        (
            "Off",
            "The earbuds have not said yet how they switch it, so Device Center only shows it. You can change it in the OnePlus app."
        )
    );
    // The Buds Wireless 3 of `200005` aside, the Nord Buds 2 is the one confirmed model whose noise control is not changed.
    let mut nord2 = by_id(0x06_2414);
    readings(&mut nord2).noise_control = live(NoiseMode::Transparency);
    let p = page_of(&nord2);
    assert_eq!(
        groups(&p).noise,
        Some(Noise::ReadOnly {
            value: "Transparency".to_owned(),
            line: "Not confirmed on this model yet, so Device Center only shows it. You can change it in the OnePlus app.".to_owned(),
        })
    );
    // The T500's since 2026-12-25, by the maker's own list: a control, and the footnote says that nobody tried it.
    let p = page_of(&by_id(0x06_7052));
    assert!(matches!(groups(&p).noise, Some(Noise::Strip(_))));
    assert_eq!(
        groups(&p).note,
        "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: noise control, the dynamic bass levels, dual connection and spatial audio. They come from the maker's own list for this model. A change counts only when the earbuds confirm it. When dual connection is changed, the earbuds may disconnect for a moment."
    );
    let mut t01 = by_id(0x06_4412);
    readings(&mut t01).eq_preset = live(OppoEqPreset::Unknown(1));
    let p = page_of(&t01);
    assert_eq!(groups(&p).noise, None);
    let why = "Device Center does not know the names of these earbuds' presets yet, so it only shows the preset. You can change it in the Realme app.";
    assert_eq!(read_only(groups(&p), EQ_ROW), ("Preset 1", why));
    // a number that is not in the list is still what they reported
    readings(&mut t01).eq_preset = Reading::Error(ReadError::InvalidValue {
        what: "equalizer preset",
        raw: 7,
    });
    let p = page_of(&t01);
    assert_eq!(read_only(groups(&p), EQ_ROW), ("Preset 7", why));
}

/// Game mode and 3D audio as the capabilities read on the link leave them.
fn on_link(game: Option<&str>, spatial: Option<&str>) -> Vec<LinkSwitch> {
    [(Feature::GameMode, game), (Feature::SpatialAudio, spatial)]
        .map(|(feature, refused)| LinkSwitch {
            feature,
            refused: refused.map(str::to_owned),
        })
        .to_vec()
}

// `oppo-nord3pro-link`, `-link-wait`, `-link-phone`: a switch once the link's capabilities accept the
// change, the reason where they do not, and no switch without a link.
#[test]
fn game_mode_and_3d_audio_are_switches_once_the_link_accepts_them() {
    let mut s = by_id(NORD_BUDS_3_PRO);
    let before = "The earbuds have not said yet how they switch it, so Device Center only shows it. You can change it in the OnePlus app.";
    for title in ["Game mode", "Spatial audio"] {
        assert_eq!(read_only(groups(&page_of(&s)), title), ("Off", before));
    }
    readings(&mut s).link_switches = on_link(None, None);
    let p = page_of(&s);
    let game = switch_row(groups(&p), "Game mode");
    assert_eq!(game.sub, Some("Less audio delay, for games"));
    assert!(game.enabled && !game.on);
    assert_eq!(
        game.write(),
        oppo(OppoSetting::Switch(Feature::GameMode, true))
    );
    assert_eq!(
        switch_row(groups(&p), "Spatial audio").write(),
        oppo(OppoSetting::Switch(Feature::SpatialAudio, true))
    );
    readings(&mut s).game_mode = pending(true, false);
    let p = page_of(&s);
    let game = switch_row(groups(&p), "Game mode");
    assert!(
        game.pending && !game.on,
        "nothing is shown before it is confirmed"
    );
    nothing_can_change(groups(&p));

    let phone = "these earbuds leave 3D audio to the phone, so Device Center only shows it";
    let mut s = by_id(NORD_BUDS_3_PRO);
    readings(&mut s).link_switches = on_link(None, Some(phone));
    let p = page_of(&s);
    assert_eq!(
        read_only(groups(&p), "Spatial audio"),
        (
            "Off",
            "These earbuds leave 3D audio to the phone, so Device Center only shows it. You can change it in the OnePlus app."
        )
    );
    assert!(switch_row(groups(&p), "Game mode").enabled);
}

fn dual_on_link(refused: Option<&str>) -> Vec<LinkSwitch> {
    vec![LinkSwitch {
        feature: Feature::DualConnection,
        refused: refused.map(str::to_owned),
    }]
}

// `oppo`, `oppo-dual-wait`: dual connection is a switch once the link's capabilities accept the change,
// with the approved line of the other brands' multipoint rows; the reason elsewhere.
#[test]
fn dual_connection_is_a_switch_once_the_link_accepts_it() {
    let mut s = trail();
    assert_eq!(
        read_only(groups(&page_of(&s)), "Dual connection"),
        ("On", DUAL_LINE)
    );
    readings(&mut s).link_switches = dual_on_link(None);
    let p = page_of(&s);
    let dual = switch_row(groups(&p), "Dual connection");
    assert!(dual.on && dual.enabled);
    assert_eq!(
        dual.sub,
        Some("Turning it off disconnects the other device.")
    );
    let off = OppoSetting::Switch(Feature::DualConnection, false);
    assert_eq!(dual.write(), oppo(off));

    readings(&mut s).dual_connection = pending(false, true);
    let p = page_of(&s);
    let dual = switch_row(groups(&p), "Dual connection");
    assert!(
        dual.pending && dual.on,
        "on until the earbuds report it off"
    );
    nothing_can_change(groups(&p));

    readings(&mut s).dual_connection = live(false);
    let p = page_of(&s);
    assert_eq!(
        switch_row(groups(&p), "Dual connection").sub,
        Some("The earbuds keep one connection at a time.")
    );

    let not_listed = "these earbuds do not list switch changes, so Device Center only shows it";
    readings(&mut s).link_switches = dual_on_link(Some(not_listed));
    assert_eq!(
        read_only(groups(&page_of(&s)), "Dual connection"),
        (
            "Off",
            "These earbuds do not list switch changes, so Device Center only shows it. You can change it in the OnePlus app."
        )
    );
    // The Buds Pro 2's, which only the maker's own list opens, waits for the link like the others.
    let pro2 = of(Brand::OnePlus, "Buds Pro 2");
    assert_eq!(
        read_only(groups(&page_of(&pro2)), "Dual connection").1,
        "The earbuds have not said yet how they switch it, so Device Center only shows it. You can change it in the OnePlus app."
    );
}

// Turning it off can end this computer's own link: the change is then not confirmed, and no value is
// shown on the page (rules A1, A5).
#[test]
fn a_link_lost_by_dual_connection_leaves_no_value() {
    let mut s = trail();
    let lost = at("2026-11-25T14:32:00Z");
    s.link = LinkState::Lost { at: lost };
    readings(&mut s).dual_connection = not_confirmed(false, true).make_stale(lost);
    let (titles, texts, note) = lines(&page_of(&s));
    let dual = titles.iter().position(|t| *t == "Dual connection").unwrap();
    assert_eq!(texts[dual], "Not connected");
    assert_eq!(note, Some("Changes are off while not connected."));
}

// `oppo-air5pro`: the presets are not known, so nothing was read, and the row does not blame the
// earbuds.
#[test]
fn an_equalizer_whose_presets_are_not_known_says_so() {
    // The realme Buds Air 3 Neo; the Enco Air5 Pro of the scene has its presets since 2026-12-25.
    let p = page_of(&by_id(0x06_1812));
    assert_eq!(
        control(groups(&p), EQ_ROW),
        &Control::Dash {
            title: EQ_ROW,
            line: "Device Center does not know this model's presets yet, so it does not read them. You can change them in the Realme app.".to_owned(),
        }
    );
}

// `oppo-encobuds`, `oppo-battery`.
#[test]
fn a_model_with_no_setting_row_says_only_what_is_true() {
    let (rows, _, note) = lines(&page_of(&by_id(0x06_2410)));
    assert_eq!((rows, note), (vec![], None), "its gestures are under More");
    // The words for a confirmed model with nothing but its battery: the last one, the realme Buds Air 3 Neo, has game
    // mode since 2026-12-25.
    assert_eq!(
        BATTERY_ONLY_NOTE,
        "Device Center reads only the battery and the firmware version of these earbuds."
    );
    let mut confirmed = table_models().into_iter().filter(|m| !m.is_unconfirmed());
    assert!(confirmed.all(dc_api::oppo::has_settings));
}

/// Trail Buds that have not said which model they are, with a Nord Buds 4's name.
pub(super) fn named_only() -> DeviceSnapshot {
    let mut s = trail();
    s.model = Some(dc_api::oppo::FAMILY_LABEL);
    s.brand = None;
    s.oppo.as_mut().unwrap().by_name = Some(0x06_7014);
    s
}

// provenance: design/mock/index.html `BY_NAME` and `pageOppo`, scenes `oppo-byname` and
// `oppo-byname-unread` (approved 2026-12-24 by the coordinator, under the owner's delegation, G156): the
// page of the model, under the banner.
#[test]
fn earbuds_recognised_by_their_name_have_the_controls_of_what_they_reported() {
    let s = named_only();
    let drawn = page(&s, &Writes::default(), &now()).unwrap();
    assert_eq!(
        by_name_banner(&s, &drawn),
        Some(
            "These earbuds are recognised by their name. Only settings they have reported can be changed."
        )
    );
    let named = page(&trail(), &Writes::default(), &now()).unwrap();
    let (OppoPage::Groups(g), OppoPage::Groups(usual)) = (drawn, named) else {
        panic!("no groups");
    };
    assert_eq!(g, usual, "the same rows, controls and footnote");
    assert!(!find::offered(&s), "nothing rings by a name");

    // Noise control as a value the model does not list, and one setting that never came.
    let mut s = named_only();
    let o = s.oppo.as_mut().unwrap();
    o.noise_control = Reading::Error(ReadError::InvalidValue {
        what: "noise control",
        raw: 1,
    });
    o.spatial_audio = Reading::Error(ReadError::NoReply);
    let Some(OppoPage::Groups(g)) = page(&s, &Writes::default(), &now()) else {
        panic!("no groups");
    };
    let Some(Noise::Strip(strip)) = &g.noise else {
        panic!("{:?}", g.noise);
    };
    assert!(strip.block.buttons.iter().all(|b| !b.enabled && !b.on));
    assert_eq!(
        strip.block.status,
        ModeStatus::Note(
            "Noise control: unrecognised value (0x01). No option is selected.".to_owned()
        )
    );
    assert_eq!(
        control(&g, "Spatial audio"),
        &Control::Dash {
            title: "Spatial audio",
            line: "Trail Buds did not report this setting.".to_owned()
        }
    );
    assert!(matches!(control(&g, EQ_ROW), Control::Eq(eq) if eq.enabled));
}

// provenance: design/mock/index.html `pageOppoByName`, scene `oppo-byname-ro` (approved 2026-12-23 by the
// coordinator, under the owner's delegation, G156).
#[test]
fn a_model_no_owner_has_confirmed_has_values_and_no_control_by_its_name() {
    let mut s = named_only();
    // OnePlus Buds Ace 3 (docs/oppo-id-audit.md)
    s.oppo.as_mut().unwrap().by_name = Some(0x06_6414);
    let drawn = page(&s, &Writes::default(), &now()).unwrap();
    assert_eq!(
        by_name_banner(&s, &drawn),
        Some(
            "These earbuds are recognised by their name, so changes are off until they say which model they are."
        )
    );
    let OppoPage::Groups(g) = drawn else {
        panic!("no groups");
    };
    assert_eq!(g.note, "", "said once, in the banner");
    assert_eq!(
        g.noise,
        Some(Noise::Value("Noise cancelling, auto".to_owned()))
    );
    let rows: Vec<(&str, &str)> = g
        .sound
        .iter()
        .chain(&g.controls)
        .map(|c| match c {
            Control::ReadOnly {
                title,
                line: None,
                value,
            } => (*title, value.as_str()),
            other @ (Control::ReadOnly { .. }
            | Control::Heading { .. }
            | Control::Dash { .. }
            | Control::Eq(_)
            | Control::Bass(_)
            | Control::Switch(_)) => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("EQ preset", "Balanced"),
            ("Bass level", "+2"),
            ("Spatial audio", "Off"),
            ("Dynamic bass", "Off"),
            ("In-ear detection", "On"),
            ("Dual connection", "On"),
        ]
    );
    assert!(!find::offered(&s), "nothing rings by a name");
}

// Whatever the cause, what the earbuds did not send is "did not report", never a value.
#[test]
fn what_earbuds_known_by_name_did_not_send_is_not_reported() {
    let mut s = named_only();
    let o = s.oppo.as_mut().unwrap();
    o.noise_control = Reading::Error(ReadError::NoReply);
    o.eq_preset = Reading::Error(ReadError::NotReported);
    for reading in [
        &mut o.spatial_audio,
        &mut o.dynamic_bass,
        &mut o.in_ear_detection,
        &mut o.dual_connection,
    ] {
        *reading = Reading::Error(ReadError::NoReply);
    }
    o.bass_level = Reading::Error(ReadError::NoReply);
    let drawn = page(&s, &Writes::default(), &now()).unwrap();
    assert_eq!(by_name_banner(&s, &drawn), Some(BY_NAME_NOTE));
    let OppoPage::Lines { rows, note } = drawn else {
        panic!("no lines");
    };
    assert_eq!(note, None);
    assert_eq!(rows.len(), 7);
    for (title, line) in rows {
        assert_eq!(line, "Trail Buds did not report this setting.", "{title}");
    }
}

// The banner is for connected earbuds known by name alone, and not before their first read is over.
#[test]
fn no_other_page_has_the_banner_of_a_name() {
    let banner = |s: &DeviceSnapshot| {
        let drawn = page(s, &Writes::default(), &now()).unwrap();
        by_name_banner(s, &drawn)
    };
    assert_eq!(banner(&trail()), None, "they named their model");
    let mut away = named_only();
    away.link = LinkState::NotConnected { last_seen: None };
    assert_eq!(banner(&away), None, "the link's own banner says it");
    let mut reading = named_only();
    reading.link = LinkState::Connected { since: now().at };
    reading.oppo.as_mut().unwrap().noise_control = not_read();
    assert_eq!(banner(&reading), None);
}

// The Buds Air 7: three levels under a row that says what goes for all of them (`oppo-t310`), after the switches.
#[test]
fn the_three_bass_levels_have_a_slider_each() {
    let s = of(Brand::Realme, "Buds Air 7");
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        titles(&g.sound)[5..],
        [
            "Dynamic bass levels",
            "Low tones",
            "Middle tones",
            "High tones",
        ]
    );
    let Control::Heading { line, .. } = control(g, "Dynamic bass levels") else {
        panic!("no heading");
    };
    assert_eq!(
        line.as_deref(),
        Some("Changing the EQ preset sets these three, too.")
    );
    let rows = tones(g);
    let shown: Vec<_> = rows.iter().map(|r| (r.level, r.range, r.enabled)).collect();
    assert_eq!(
        shown,
        [(1, (-5, 5), true), (0, (-5, 5), true), (-2, (-5, 5), true)]
    );
    assert_eq!(rows[2].write(4), oppo(OppoSetting::BassTone(Tone::High, 4)));
    assert_eq!(rows[2].write(-2), None);
}

fn tones(g: &Groups) -> Vec<&BassRow> {
    g.sound
        .iter()
        .filter_map(|c| match c {
            Control::Bass(b) => Some(b),
            Control::Eq(_)
            | Control::Switch(_)
            | Control::Heading { .. }
            | Control::ReadOnly { .. }
            | Control::Dash { .. } => None,
        })
        .collect()
}

// A change of one tone waits on that tone's row alone, and every slider is off meanwhile.
#[test]
fn a_change_of_one_tone_is_said_under_that_tone() {
    let mut s = of(Brand::Realme, "Buds Air 7");
    let asked = Tones { middle: 3, ..TONES };
    readings(&mut s).bass_tones = pending(asked, TONES);
    let p = page_of(&s);
    let rows = tones(groups(&p));
    assert!(rows.iter().all(|r| !r.enabled));
    let lines: Vec<_> = rows.iter().map(|r| r.line.clone()).collect();
    let waits = "Waiting for Trail Buds to confirm +3\u{2026}".to_owned();
    assert_eq!(
        lines,
        [WriteLine::None, WriteLine::Waiting(waits), WriteLine::None]
    );
    readings(&mut s).bass_tones = not_confirmed(asked, TONES);
    let p = page_of(&s);
    let rows = tones(groups(&p));
    assert_eq!(rows[1].level, 0, "never what was asked");
    let text = "Trail Buds did not confirm the change. Still 0.".to_owned();
    assert_eq!(rows[1].line, WriteLine::NotConfirmed { text });
    assert_eq!(rows[1].retry, oppo(OppoSetting::BassTone(Tone::Middle, 3)));
    assert_eq!(rows[0].line, WriteLine::None);
}

// Why the three cannot be moved is said once, over them.
#[test]
fn the_row_over_the_three_levels_says_why_they_are_off() {
    let why = |s: &DeviceSnapshot| {
        let p = page_of(s);
        let g = groups(&p);
        assert!(tones(g).iter().all(|r| !r.enabled && r.note.is_none()));
        let Control::Heading { line, .. } = control(g, "Dynamic bass levels") else {
            panic!("no heading");
        };
        line.clone().unwrap()
    };
    let mut s = of(Brand::Realme, "Buds Air 7");
    readings(&mut s).dynamic_bass = live(false);
    assert_eq!(why(&s), "Turn on Dynamic bass to change the levels.");
    // `oppo-t500`: this app only shows the switch there, so it is turned on in the maker's app.
    assert_eq!(
        why(&by_id(0x06_7052)),
        "Turn on Dynamic bass in the Realme app to change the levels."
    );
    readings(&mut s).eq_preset = Reading::Error(ReadError::InvalidValue {
        what: "equalizer preset",
        raw: 4,
    });
    assert_eq!(
        why(&s),
        "Device Center does not know which EQ preset is in use, so it only shows the bass."
    );
    readings(&mut s).custom_eq = Reading::Value {
        value: vec![dc_api::oppo::CustomPreset {
            id: 4,
            name: "Mine".to_owned(),
            selected: true,
            min: -6,
            max: 6,
            bands: Vec::new(),
        }],
        freshness: live_at("2026-12-29T10:00:00Z"),
    };
    assert_eq!(
        why(&s),
        "Your own equalizer is in use and keeps its own levels. Choose an EQ preset to change them."
    );
}

// Earbuds that name no range that makes sense: the level as a value, and why.
#[test]
fn a_bass_without_a_range_is_only_shown() {
    let mut s = of(Brand::OnePlus, "Buds 4");
    readings(&mut s).bass_range = None;
    let p = page_of(&s);
    assert_eq!(
        read_only(groups(&p), "Bass level"),
        (
            "+2",
            "These earbuds do not say how far their bass goes, so Device Center only shows it."
        )
    );
}
