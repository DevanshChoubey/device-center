//! The page of an OPPO-family model no owner has confirmed (gap G125). Every expected text is the
//! approved mock's (design/mock/index.html `pageOppoMore`, the `readOnly === "unconfirmed"` branch,
//! scene `oppo-unconf`; NOTES.md, the section on models not confirmed yet;
//! approved by the owner on 2026-12-17, "Approve as drawn"). Each model's rows are its row of
//! dc-protocol's `oppo::models` (derived-private, the key named at each model); the values are
//! synthetic inputs.

use dc_api::oppo::{
    AncLevel, Feature, NoiseMode, OppoEqPreset, OppoModel, OppoReadings, model_by_product_id,
    unconfirmed_models,
};
use dc_api::oppo::{Bass, BassRange, Tones};
use dc_api::{DeviceSnapshot, SettingsSupport};
use dc_core::{DeviceClass, DeviceId, Freshness, LinkState, ReadError, Reading, WriteState};

use crate::view::device::brand_label;
use crate::view::fixtures::{at, live_at, now};
use crate::view::oppo::{
    Control, EARLIER_NOTE, EQ_SKELETON, Groups, Noise, OppoPage, SWITCH_SKELETON, Skeleton,
    has_page, page,
};
use crate::view::sony_touch::OFF_NOTE;
use crate::writes::Writes;

const NAME: &str = "Studio Cans";

/// derived-private: PN-OPPO-168, the `OnePlus` Buds Ace 3 (`066414`): the Nord Buds 4 noise tree,
/// presets and switches.
const BUDS_ACE3: u32 = 0x06_6414;
/// derived-private: PN-OPPO-190, the OPPO Enco Air3 (`064C10`): no noise control, the Vocal
/// preset, dual connection, game mode and spatial audio.
const ENCO_AIR3: u32 = 0x06_4C10;
/// derived-private: PN-OPPO-200, the OPPO Enco Free4 (`068C10`).
const ENCO_FREE4: u32 = 0x06_8C10;
/// derived-private: PN-OPPO-211, the OPPO Enco Free4 Dynaudio (`06C010`).
const ENCO_DYNAUDIO: u32 = 0x06_C010;
/// derived-private: PN-OPPO-187, the OPPO Enco X2 (`063C10`): its noise control stays closed, and its
/// presets are not ported yet (docs/oppo-id-audit.md, "Opened by the maker's own list").
const ENCO_X2: u32 = 0x06_3C10;
/// derived-private: PN-OPPO-172, the OPPO Enco Quiet (`050010`): no setting data.
const ENCO_QUIET: u32 = 0x05_0010;
/// derived-private: PN-OPPO-156, the `OnePlus` Bullets Wireless Z2 (`050414`): no setting data.
const BULLETS_Z2: u32 = 0x05_0414;
/// derived-private: PN-OPPO-217, the realme Buds Wireless 2S (`050412`): no setting data.
const WIRELESS_2S: u32 = 0x05_0412;
/// derived-private: PN-OPPO-159, the `OnePlus` Buds Pro (`060C14`).
const BUDS_PRO: u32 = 0x06_0C14;
/// derived-private: PN-OPPO-240, the DIZO `GoPods` (`C70A70`): no setting data.
const GOPODS: u32 = 0xC7_0A70;

fn live<T>(value: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn not_on<T>(why: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: why.to_owned(),
    }
}

fn model(id: u32) -> &'static OppoModel {
    model_by_product_id(id).expect("in the table")
}

/// A connected unconfirmed model called Studio Cans, as dc-api reads it: a value for each
/// setting of its row (its first noise mode, its first preset, every switch off but dual
/// connection), and every other setting `Unsupported` as dc-api words it.
fn of(id: u32) -> DeviceSnapshot {
    of_row(model(id))
}

/// As [`of`], for the row `m`.
fn of_row(m: &'static OppoModel) -> DeviceSnapshot {
    assert!(m.is_unconfirmed(), "{} is confirmed", m.name);
    let why = if m.has_no_data() {
        "no data for this model yet".to_owned()
    } else {
        format!("not on {}", m.name)
    };
    let switch = |f: Feature| {
        if m.has(f) {
            live(f == Feature::DualConnection)
        } else {
            not_on(&why)
        }
    };
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([9; 16]),
        Some(NAME.to_owned()),
        Some(m.name),
        Some(DeviceClass::Earbuds),
    );
    s.brand = Some(m.brand);
    s.settings = SettingsSupport::CliOnly;
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    s.oppo = Some(Box::new(OppoReadings {
        noise_control: m
            .noise
            .first()
            .map_or_else(|| not_on(&why), |n| live(n.mode)),
        eq_preset: m
            .eq_presets
            .first()
            .map_or_else(|| not_on(&why), |(p, _)| live(*p)),
        bass_level: if m.bass() == Some(Bass::Level) {
            live(2)
        } else {
            not_on(&why)
        },
        bass_tones: if m.bass() == Some(Bass::Tones) {
            live(Tones {
                low: 1,
                middle: 0,
                high: -2,
            })
        } else {
            not_on(&why)
        },
        bass_range: BassRange::new(-5, 5),
        in_ear_detection: switch(Feature::InEarDetection),
        game_mode: switch(Feature::GameMode),
        dual_connection: switch(Feature::DualConnection),
        wind_noise: switch(Feature::WindNoise),
        vocal_enhancement: switch(Feature::VocalEnhancement),
        spatial_audio: switch(Feature::SpatialAudio),
        high_res: switch(Feature::HighRes),
        dynamic_bass: switch(Feature::DynamicBass),
        auto_answer: switch(Feature::AutoAnswer),
        // the hearing profile and custom curves are not on this page (no screen for them yet)
        hearing_profile: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        custom_eq: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        custom_before: Vec::new(),
        hosts: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        // gestures are not on this page (no gesture screen yet)
        gestures: dc_api::oppo::OppoGestures::default(),
        product_id: Some(m.product_id),
        by_name: None,
        silent_link: false,
        noise_unread: Vec::new(),
        link_switches: Vec::new(),
        find: dc_api::FindSound::Quiet,
    }));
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
        OppoPage::Reading(_) | OppoPage::Lines { .. } => panic!("groups expected, got {p:?}"),
    }
}

/// A row with the value the earbuds reported and no line (`val`).
fn value(title: &'static str, value: &str) -> Control {
    Control::ReadOnly {
        title,
        line: None,
        value: value.to_owned(),
    }
}

/// A row that waits for what the earbuds list on the link.
fn waits(title: &'static str, value: &str, brand: &str) -> Control {
    Control::ReadOnly {
        title,
        line: Some(format!(
            "The earbuds have not said yet how they switch it, so Device Center only shows it. You can change it in the {brand} app."
        )),
        value: value.to_owned(),
    }
}

/// The footnote of the mock's branch, for `model` without its brand and `brand`'s word.
fn note(model: &str, brand: &str) -> String {
    // derived-doc: design/mock/index.html `pageOppoMore` (readOnly "unconfirmed"), approved 2026-12-17.
    format!(
        "These settings are not confirmed on the {model} yet, so Device Center only shows them. Change them in the {brand} app."
    )
}

// `oppo-unconf`: a model of which nothing is changed has each value as a row, no control
// (no strip, chip, slider or switch), and the footnote that says why.
#[test]
fn an_unconfirmed_model_has_values_only_and_its_own_footnote() {
    let p = page_of(&of(ENCO_QUIET));
    let g = groups(&p);
    assert_eq!(g.noise, None);
    assert_eq!((g.sound.len(), g.controls.len()), (0, 0));
    assert_eq!(g.note, note("Enco Quiet", "OPPO"));
    // Noise control that stays closed is a value too; the words are the mock's `OP_NC`.
    let mut s = of(ENCO_X2);
    readings(&mut s).noise_control = live(NoiseMode::Transparency);
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(g.noise, Some(Noise::Value("Transparency".to_owned())));
    // So is dual connection, which restarted a real pair.
    assert!(g.controls.contains(&value("Dual connection", "On")));
}

/// The start of the footnote of a model whose changes `what` only the maker's own list opens.
fn untried(what: &str) -> String {
    let dual = if what.contains("dual connection") {
        " When dual connection is changed, the earbuds may disconnect for a moment."
    } else {
        ""
    };
    format!(
        "As far as we know, nobody has tried these changes on this model yet: {what}. They come from the \
         maker's own list for this model. A change counts only when the earbuds confirm it.{dual}"
    )
}

// What only the maker's own list opens (`guard::official`) has the rows of a confirmed model, the other settings
// stay values, and the footnote says that nobody is known to have tried it, never that it is confirmed.
#[test]
fn what_only_the_makers_list_opens_has_its_control_and_says_nobody_tried_it() {
    let mut s = of(BUDS_ACE3);
    readings(&mut s).noise_control = live(NoiseMode::Transparency);
    let p = page_of(&s);
    let g = groups(&p);
    let Some(Noise::Strip(strip)) = &g.noise else {
        panic!("{:?}", g.noise);
    };
    assert_eq!(strip.block.buttons.len(), 3);
    let Some(Control::Eq(eq)) = g.sound.first() else {
        panic!("{:?}", g.sound);
    };
    let labels: Vec<&str> = eq.chips.iter().map(|c| c.label).collect();
    assert_eq!(labels, ["Balanced", "Vocal", "Bass"]);
    for title in ["Spatial audio", "High-res audio"] {
        assert!(g.sound.contains(&value(title, "Off")), "{title}");
    }
    for title in ["Dynamic bass", "In-ear detection"] {
        let mut rows = g.sound.iter().chain(&g.controls);
        assert!(
            rows.any(|c| c.title() == title && matches!(c, Control::Switch(_))),
            "{title}"
        );
    }
    let new = untried(
        "noise control, the EQ preset, the bass level, in-ear detection, dual connection, dynamic bass and the hearing profile",
    );
    let rest = "Device Center shows the other settings and does not change them. Change them in the OnePlus app.";
    assert_eq!(g.note, format!("{new} {rest}"));
    assert!(!g.note.contains(" confirmed on the "));
    // A page with nothing else has no sentence about the others.
    let p = page_of(&of(0x06_5C14));
    assert_eq!(groups(&p).note, untried("the EQ preset"));
}

// The Open Buds' fourth preset is read and not offered (docs/oppo-id-audit.md): it has a chip only while it is on.
#[test]
fn a_preset_that_is_only_read_is_no_chip_unless_it_is_on() {
    let chips = |shown| {
        let mut s = of(0x06_5C14);
        readings(&mut s).eq_preset = live(shown);
        let p = page_of(&s);
        let Some(Control::Eq(eq)) = groups(&p).sound.first() else {
            panic!("{p:?}");
        };
        eq.chips.iter().map(|c| c.label).collect::<Vec<_>>()
    };
    assert_eq!(
        chips(OppoEqPreset::Vibrant),
        ["Default", "Vibrant", "Vocal"]
    );
    assert_eq!(
        chips(OppoEqPreset::Bass),
        ["Default", "Vibrant", "Vocal", "Bass"]
    );
}

// The brand words of the four brands: "OPPO" and "DIZO" are new in G125; "OnePlus" and "Realme"
// are the mock's. `{model}` is the model's name without the brand.
#[test]
fn the_footnote_names_the_model_and_its_brand() {
    for (id, model, brand) in [
        (BULLETS_Z2, "Bullets Wireless Z2", "OnePlus"),
        (ENCO_QUIET, "Enco Quiet", "OPPO"),
        (WIRELESS_2S, "Buds Wireless 2S", "Realme"),
        (GOPODS, "GoPods", "DIZO"),
    ] {
        let p = page_of(&of(id));
        assert_eq!(groups(&p).note, note(model, brand), "{model}");
    }
}

// The Enco Air3 has no noise control: no "Noise control" group, and only the rows its row lists
// (derived-private: PN-OPPO-190), in the mock's groups and order. Today it had no page at all.
#[test]
fn only_the_settings_the_model_has_are_rows() {
    let s = of(ENCO_AIR3);
    assert!(has_page(&s));
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(g.noise, None);
    assert!(matches!(g.sound.first(), Some(Control::Eq(_))));
    assert_eq!(g.sound.get(1..), Some(&[value("Spatial audio", "Off")][..]));
    assert_eq!(
        g.controls,
        [
            waits("Game mode", "Off", "OPPO"),
            waits("Dual connection", "On", "OPPO")
        ]
    );
}

// A model with no data shows its battery (the hero, not this view) and the footnote, and no
// setting row.
#[test]
fn a_model_with_no_data_has_the_footnote_and_no_row() {
    let s = of(GOPODS);
    assert!(model(GOPODS).has_no_data());
    assert!(has_page(&s));
    let p = page_of(&s);
    assert_eq!(
        *groups(&p),
        Groups {
            noise: None,
            sound: Vec::new(),
            controls: Vec::new(),
            note: note("GoPods", "DIZO"),
        }
    );
}

// A setting dc-api does not read (its presets not ported yet) is no row, never a dash or a guess.
#[test]
fn a_setting_that_is_not_read_is_no_row() {
    let mut s = of(ENCO_X2);
    readings(&mut s).eq_preset = not_on("this model's equalizer presets are not supported yet");
    let p = page_of(&s);
    let g = groups(&p);
    assert!(
        g.sound.iter().all(|c| !matches!(
            c,
            Control::ReadOnly {
                title: "EQ preset",
                ..
            }
        )),
        "{:?}",
        g.sound
    );
}

// `oppo-unconf-noise`: noise control as on a confirmed model, with the modes the guard's `READ_BACK` has for the model, every setting
// two public sources open likewise (`guard::TWO_SOURCES`), and every other setting as its value.
#[test]
fn a_model_whose_noise_control_was_read_back_has_its_strip() {
    for (id, name, brand, modes, levels) in [
        (ENCO_DYNAUDIO, "Enco Free4 Dynaudio", "OPPO", 4, 4),
        // Its light and smart modes are the maker's list's alone.
        (BUDS_PRO, "Buds Pro", "OnePlus", 3, 3),
    ] {
        let mut s = of(id);
        readings(&mut s).noise_control = live(NoiseMode::NoiseCancelling {
            level: Some(AncLevel::High),
        });
        let p = page_of(&s);
        let g = groups(&p);
        let Some(Noise::Strip(strip)) = &g.noise else {
            panic!("{name}: {:?}", g.noise);
        };
        assert_eq!(strip.block.buttons.len(), modes, "{name}");
        assert!(strip.block.buttons.iter().all(|b| b.enabled), "{name}");
        let chips = strip.levels.as_ref().map_or(0, |l| l.chips.len());
        assert_eq!(chips, levels, "{name}");
        // The presets of the first were read back too (`oppo-unconf-eq`); those of the other are the maker's
        // list's alone. The names are the maker's.
        let presets = id == BUDS_PRO;
        // The Dynaudio's switches 04, 06 and 11: biu-ykxl/oppo-enco-controller docs/VERIFIED.md:76-80, 4cfd976. The Buds
        // Pro's 04 and 11: the maker's own list.
        let opened: &[&str] = if presets {
            &["In-ear detection", "Dual connection"]
        } else {
            &["In-ear detection", "Game mode", "Dual connection"]
        };
        for c in g.sound.iter().chain(&g.controls) {
            if let Control::Eq(eq) = c {
                let labels: Vec<&str> = eq.chips.iter().map(|c| c.label).collect();
                let dynaudio = [
                    "Ultimate sound",
                    "Vocal",
                    "Thundering bass",
                    "Dynaudio featured",
                ];
                let pro = ["Balanced", "Bass", "Vocal", "Bold"];
                assert_eq!(labels, if presets { pro } else { dynaudio });
            } else if opened.contains(&c.title()) {
                // Two of them wait for what the link says, and say so.
                let waits = c.title() != "In-ear detection";
                match c {
                    Control::Switch(row) => assert!(row.enabled && !waits, "{c:?}"),
                    Control::ReadOnly { line, .. } => {
                        let line = line.as_deref().unwrap_or_default();
                        assert!(waits && line.starts_with("The earbuds have not said yet"));
                    }
                    Control::Eq(_)
                    | Control::Bass(_)
                    | Control::Heading { .. }
                    | Control::Dash { .. } => panic!("{c:?}"),
                }
            } else {
                assert!(matches!(c, Control::ReadOnly { line: None, .. }), "{c:?}");
            }
        }
        let (what, new) = if presets {
            (
                "noise control and the EQ preset are",
                "some noise control modes, in-ear detection, dual connection and the hearing profile",
            )
        } else {
            (
                "noise control, in-ear detection, game mode, dual connection and the hearing profile are",
                "the EQ preset",
            )
        };
        let new = untried(new);
        // Nothing of the Buds Pro is only shown.
        let rest = format!(
            " Device Center shows the other settings and does not change them. Change them in the {brand} app."
        );
        let rest = if presets { "" } else { &rest };
        let said = format!("Only {what} confirmed on the {name}. {new}{rest}");
        assert_eq!(g.note, said);
    }
    // The Enco X2, whose list has two kinds of transparency: nothing says which one a change gives.
    let mut s = of(ENCO_X2);
    readings(&mut s).noise_control = live(NoiseMode::Off);
    let p = page_of(&s);
    assert!(!matches!(&groups(&p).noise, Some(Noise::Strip(_)) | None));
}

// What two public sources open on the Enco Free4 (`guard::TWO_SOURCES`) has the rows of a confirmed model: the
// strip, the chips with the maker's names, and the switches; game mode once the link allows it. 3D audio, dual
// connection and high-res audio stay values.
#[test]
fn an_opened_setting_has_the_row_of_a_confirmed_model() {
    let mut s = of(ENCO_FREE4);
    readings(&mut s).link_switches = vec![dc_api::oppo::LinkSwitch {
        feature: Feature::GameMode,
        refused: None,
    }];
    let p = page_of(&s);
    let g = groups(&p);
    assert!(matches!(g.noise, Some(Noise::Strip(_))));
    let Some(Control::Eq(eq)) = g.sound.first() else {
        panic!("{:?}", g.sound);
    };
    let labels: Vec<&str> = eq.chips.iter().map(|c| c.label).collect();
    // derived-upstream: Omega-Destroyer/PairFree 629c134, data/oneplus/devices.json L10142-L10168 ("Pure vocals" is
    // Vocal here).
    assert_eq!(labels, ["Ultimate sound", "Vocal", "Thundering bass"]);
    let mut switches = Vec::new();
    for c in g.sound.iter().chain(&g.controls).skip(1) {
        match c {
            Control::Switch(row) => {
                assert!(row.enabled, "{c:?}");
                switches.push(row.title);
            }
            Control::ReadOnly { line, .. } => assert_eq!(*line, None, "{c:?}"),
            Control::Eq(_) | Control::Bass(_) | Control::Heading { .. } | Control::Dash { .. } => {
                panic!("{c:?}")
            }
        }
    }
    assert_eq!(switches, ["In-ear detection", "Game mode"]);
    assert_eq!(
        g.note,
        "Only noise control, the EQ preset, in-ear detection, game mode and gestures are confirmed on the Enco Free4. As far as we know, nobody has tried these changes on this model yet: the hearing profile. They come from the maker's own list for this model. A change counts only when the earbuds confirm it. Device Center shows the other settings and does not change them. Change them in the OPPO app."
    );
}

// A setting of the row that did not answer is its row with the reason and a dash (rule A1), as on
// the Buds Wireless 3's page; the others keep their values.
#[test]
fn a_setting_that_did_not_answer_is_a_dash() {
    let mut s = of(ENCO_AIR3);
    readings(&mut s).game_mode = Reading::Error(ReadError::NoReply);
    let p = page_of(&s);
    let g = groups(&p);
    assert_eq!(
        g.controls,
        [
            Control::Dash {
                title: "Game mode",
                line: format!("{NAME} did not answer."),
            },
            waits("Dual connection", "On", "OPPO"),
        ]
    );
}

// Not connected (`!live`): the rows of the settings the model has, each "Not connected" and a
// dash, and the mock's footnote; a model with no data has no row.
#[test]
fn not_connected_has_only_the_models_rows() {
    let rows_of = |id: u32| {
        let mut s = of(id);
        s.link = LinkState::NotConnected { last_seen: None };
        s.oppo = Some(Box::new(not_connected(model(id))));
        match page_of(&s) {
            OppoPage::Lines { rows, note } => {
                assert_eq!(note, Some(OFF_NOTE));
                rows.into_iter().map(|(t, _)| t).collect::<Vec<_>>()
            }
            p @ (OppoPage::Reading(_) | OppoPage::Groups(_)) => panic!("lines expected, got {p:?}"),
        }
    };
    assert_eq!(
        rows_of(ENCO_AIR3),
        ["EQ preset", "Spatial audio", "Dual connection", "Game mode"]
    );
    assert_eq!(rows_of(GOPODS), Vec::<&str>::new());
}

/// The readings dc-api keeps while nothing is connected: `NotConnected`, except those the model
/// lacks.
fn not_connected(m: &OppoModel) -> OppoReadings {
    let why = if m.has_no_data() {
        "no data for this model yet".to_owned()
    } else {
        format!("not on {}", m.name)
    };
    let gate = |has: bool| -> Reading<WriteState<bool>> {
        if has {
            Reading::Error(ReadError::NotConnected)
        } else {
            not_on(&why)
        }
    };
    OppoReadings {
        noise_control: if m.noise.is_empty() {
            not_on(&why)
        } else {
            Reading::Error(ReadError::NotConnected)
        },
        eq_preset: if m.eq_presets.is_empty() {
            not_on(&why)
        } else {
            Reading::Error(ReadError::NotConnected)
        },
        bass_level: not_on(&why),
        bass_tones: not_on(&why),
        bass_range: None,
        in_ear_detection: gate(m.has(Feature::InEarDetection)),
        game_mode: gate(m.has(Feature::GameMode)),
        dual_connection: gate(m.has(Feature::DualConnection)),
        wind_noise: gate(m.has(Feature::WindNoise)),
        vocal_enhancement: gate(m.has(Feature::VocalEnhancement)),
        spatial_audio: gate(m.has(Feature::SpatialAudio)),
        high_res: gate(m.has(Feature::HighRes)),
        dynamic_bass: gate(m.has(Feature::DynamicBass)),
        auto_answer: gate(m.has(Feature::AutoAnswer)),
        // the hearing profile and custom curves are not on this page (no screen for them yet)
        hearing_profile: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        custom_eq: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        custom_before: Vec::new(),
        hosts: dc_core::Reading::Error(dc_core::ReadError::NotReadYet),
        // gestures are not on this page (no gesture screen yet)
        gestures: dc_api::oppo::OppoGestures::default(),
        product_id: Some(m.product_id),
        by_name: None,
        silent_link: false,
        noise_unread: Vec::new(),
        link_switches: Vec::new(),
        find: dc_api::FindSound::Quiet,
    }
}

// A levelled noise mode is worded as the strip words it, with no control.
#[test]
fn a_levelled_noise_mode_is_its_words() {
    let mut s = of(ENCO_X2);
    readings(&mut s).noise_control = live(NoiseMode::NoiseCancelling {
        level: Some(AncLevel::High),
    });
    let p = page_of(&s);
    assert_eq!(
        groups(&p).noise,
        Some(Noise::Value("Noise cancelling, high".to_owned()))
    );
}

// While the first read is in flight (`oppo-reading`) the skeleton has only the model's rows: no
// strip for a model without noise control.
#[test]
fn the_skeleton_has_only_the_models_rows() {
    let mut s = of(ENCO_AIR3);
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:32:00Z"),
    };
    let o = readings(&mut s);
    o.eq_preset = Reading::Error(ReadError::NotReadYet);
    o.spatial_audio = Reading::Error(ReadError::NotReadYet);
    o.game_mode = Reading::Error(ReadError::NotReadYet);
    o.dual_connection = Reading::Error(ReadError::NotReadYet);
    assert_eq!(
        page_of(&s),
        OppoPage::Reading(Skeleton {
            segments: 0,
            sound: vec![
                ("EQ preset", EQ_SKELETON),
                ("Spatial audio", SWITCH_SKELETON)
            ],
            controls: vec![
                ("Game mode", SWITCH_SKELETON),
                ("Dual connection", SWITCH_SKELETON)
            ],
        })
    );
}

// Values from an earlier link: the page says when changes come back, as a confirmed model's.
#[test]
fn stale_values_say_when_changes_come_back() {
    let stale = Reading::Value {
        value: WriteState::Confirmed(false),
        freshness: Freshness::Stale {
            since: at("2026-11-25T14:29:00Z"),
        },
    };
    let mut s = of(ENCO_AIR3);
    readings(&mut s).game_mode = stale;
    let p = page_of(&s);
    assert_eq!(groups(&p).note, EARLIER_NOTE);
}

// One literal footnote per brand, as the mock words it (derived-doc: design/mock/index.html
// `pageOppoMore`, readOnly "unconfirmed", approved 2026-12-17).
#[test]
fn the_footnote_of_each_brand_is_the_mocks() {
    for (id, want) in [
        (
            BULLETS_Z2,
            "These settings are not confirmed on the Bullets Wireless Z2 yet, so Device Center only shows them. Change them in the OnePlus app.",
        ),
        (
            ENCO_QUIET,
            "These settings are not confirmed on the Enco Quiet yet, so Device Center only shows them. Change them in the OPPO app.",
        ),
        (
            WIRELESS_2S,
            "These settings are not confirmed on the Buds Wireless 2S yet, so Device Center only shows them. Change them in the Realme app.",
        ),
        (
            GOPODS,
            "These settings are not confirmed on the GoPods yet, so Device Center only shows them. Change them in the DIZO app.",
        ),
    ] {
        let p = page_of(&of(id));
        assert_eq!(groups(&p).note, want);
    }
}

/// Whether the page of `m` has a setting that is only shown (docs/oppo-id-audit.md, "What stays closed, and why"): high-res audio
/// everywhere, 3D audio of `OnePlus` and OPPO, dynamic bass of realme, the game mode of the Nord Buds and Buds N, noise
/// control and dual connection of the Enco X2, and what the realme Buds Air Pro has besides its game mode.
fn has_values_only(m: &OppoModel) -> bool {
    let realme = m.brand == dc_core::Brand::Realme;
    m.has(Feature::HighRes)
        || (m.has(Feature::SpatialAudio) && !realme)
        || (m.has(Feature::DynamicBass) && realme && m.bass() != Some(Bass::Level))
        || [0x06_1414, 0x06_1814, 0x06_3C10, 0x20_0006].contains(&m.product_id)
}

// Every unconfirmed row: its brand is one of the four, its name does not start with its brand
// word (any case), and its page's footnote is the mock's sentence with the name less the brand.
#[test]
fn every_unconfirmed_row_has_the_footnote() {
    let mut rows = 0;
    for m in unconfirmed_models() {
        rows += 1;
        let brand = brand_label(m.brand);
        assert!(
            ["OPPO", "OnePlus", "Realme", "DIZO"].contains(&brand),
            "{} has brand {brand}",
            m.name
        );
        let prefix = [brand, " "].concat().to_lowercase();
        assert!(
            !m.name.to_lowercase().starts_with(&prefix),
            "{} starts with its brand",
            m.name
        );
        let short = m
            .name
            .strip_prefix([brand, " "].concat().as_str())
            .unwrap_or(m.name);
        // docs/oppo-id-audit.md, "Opened with two public sources", "Noise control of three unconfirmed models" and
        // "Equalizer of two unconfirmed models". The gestures of the Enco Air and Air2, which nobody is known to have
        // tried, are not called confirmed.
        let opened = match m.product_id {
            // Two of its modes were not tried: they have a sentence of their own.
            0x06_0C14 => "noise control and the EQ preset are",
            0x06_7410 => "noise control, the EQ preset and dual connection are",
            0x06_C010 => {
                "noise control, in-ear detection, game mode, dual connection and the hearing profile are"
            }
            0x06_8C10 => {
                "noise control, the EQ preset, in-ear detection, game mode and gestures are"
            }
            0x06_9010 => "noise control is",
            0x06_C810 => {
                "noise control, the EQ preset, in-ear detection, dual connection and the hearing profile are"
            }
            0x06_E010 => "the EQ preset and dual connection are",
            0x06_0812 => "in-ear detection, game mode, dual connection and the hearing profile are",
            0x06_3C10 | 0x20_0006 => "game mode is",
            _ => "",
        };
        let only = ["Only ", opened, " confirmed on the "].concat();
        let (before, after) = if opened.is_empty() {
            (
                "These settings are not confirmed on the ",
                " yet, so Device Center only shows them. Change them in the ",
            )
        } else {
            (
                only.as_str(),
                ", so Device Center shows the other settings and does not change them. Change them in the ",
            )
        };
        // Its words are dc-api's, tested there and against docs/devices.md.
        let want = match dc_api::oppo::settings_not_tried(m) {
            None => [before, short, after, brand, " app."].concat(),
            Some(new) => {
                let confirmed = if opened.is_empty() {
                    String::new()
                } else {
                    [only.as_str(), short, ". "].concat()
                };
                let rest = [
                    " Device Center shows the other settings and does not change them. Change them in the ",
                    brand,
                    " app.",
                ]
                .concat();
                let rest = if has_values_only(m) {
                    rest
                } else {
                    String::new()
                };
                [confirmed, new, rest].concat()
            }
        };
        let s = of_row(m);
        assert!(has_page(&s), "{}", m.name);
        assert_eq!(groups(&page_of(&s)).note, want, "{}", m.name);
    }
    // derived-private: the unconfirmed tier has 83 rows (task brief, PN-OPPO-151 and the rows of
    // dc-protocol's unconfirmed table)
    assert_eq!(rows, 83);
}

// A preset the model does not list (`oppo-eq-unknown`): never a raw id as the value. Where presets are changed no
// option is on and the mock's sentence says why; a page of values has a dash and its first sentence.
#[test]
fn an_unlisted_preset_is_a_dash_with_the_mocks_sentence() {
    let mut s = of(ENCO_AIR3);
    readings(&mut s).eq_preset = live(OppoEqPreset::Unknown(5));
    let p = page_of(&s);
    let Some(Control::Eq(eq)) = groups(&p).sound.first() else {
        panic!("{p:?}");
    };
    assert!(eq.chips.iter().all(|c| !c.on));
    assert_eq!(
        eq.unknown.as_deref(),
        Some(
            "The earbuds use preset 5, which is not in this model's list (a custom EQ set in the OPPO app). No option is selected."
        )
    );
    let writes = Writes::new();
    let o = s.oppo.as_ref().unwrap();
    let ctx = super::Ctx::of(&s, model(ENCO_AIR3), "OPPO", &writes, o);
    assert_eq!(
        super::eq_row(&ctx, OppoEqPreset::Unknown(5)),
        Control::Dash {
            title: "EQ preset",
            // derived-doc: design/mock/index.html `pageOppo` eqUnknown, NOTES.md `oppo-eq-unknown`
            // the first sentence only (since 2026-12-17: this page has no option to select)
            line: "The earbuds use preset 5, which is not in this model's list.".to_owned(),
        }
    );
}
