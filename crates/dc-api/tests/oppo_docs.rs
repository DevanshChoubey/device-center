//! The OPPO-family parts of `docs/brands.md` and `docs/devices.md` against the model table: every
//! count, every model row, and which rows are confirmed, change something or change nothing. The
//! app-page wording of each row is checked in `dc-app` (`view::oppo` tests), which owns the page.

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::collections::BTreeSet;

use dc_api::oppo::{
    Bass, Gesture, OppoSetting, Side, changes, changes_bass, changes_gesture, gestures_not_tried,
    not_tried,
};
use dc_core::Brand;
use dc_protocol::oppo::bitmap::Capabilities;
use dc_protocol::oppo::guard::write_off_on_link;
use dc_protocol::oppo::messages::Request;
use dc_protocol::oppo::models::{Feature, OPPO_MODELS, OppoModel, all_models, on_shared_service};

const BRANDS: &str = include_str!("../../../docs/brands.md");
const DEVICES: &str = include_str!("../../../docs/devices.md");

/// The family's brands, as the docs write them.
const FAMILY: [(Brand, &str); 4] = [
    (Brand::OnePlus, "OnePlus"),
    (Brand::Oppo, "OPPO"),
    (Brand::Realme, "Realme"),
    (Brand::Dizo, "DIZO"),
];

fn brand_word(brand: Brand) -> &'static str {
    FAMILY
        .iter()
        .find(|(b, _)| *b == brand)
        .map(|(_, w)| *w)
        .expect("a family brand")
}

/// The model as the docs name it: its name, with its product id where another row of the brand
/// has the same name.
fn cell(m: &OppoModel) -> String {
    let same = all_models()
        .filter(|o| o.brand == m.brand && o.name == m.name)
        .count();
    if same == 1 {
        m.name.to_owned()
    } else {
        format!("{} (`{:06X}`)", m.name, m.product_id)
    }
}

/// A link that settles every gate the guard has: switch changes (bit 7), gestures (3), find my
/// earbuds (5), the device list (29), custom curves (34), the bass level (38) and the earbuds' 3D
/// effect (43); neither disputed game-sound bit (41, 49) nor 3D audio by type (47). Nine bytes, as
/// the captured answers, so bits 41 and 49 are read clear (a bitmap too short to hold them settles
/// no game mode).
fn settled_link() -> Capabilities {
    let mut reply = [0u8; 10];
    for bit in [3usize, 5, 7, 29, 34, 38, 43] {
        reply[1 + bit / 8] |= 1 << (bit % 8);
    }
    Capabilities::from_reply(&reply).expect("a zero status")
}

/// Whether a gesture of `m` can be changed.
fn changes_gestures(m: &OppoModel) -> bool {
    Gesture::ALL
        .into_iter()
        .any(|g| changes_gesture(m, Side::Left, g))
}

/// What is changed on an unconfirmed model, in the words and the order of its app page (G125).
fn changed_words(m: &OppoModel) -> String {
    let link = settled_link();
    let mut what: Vec<&str> = Vec::new();
    if m.noise
        .iter()
        .any(|n| changes(m, OppoSetting::NoiseControl(n.mode)))
    {
        what.push("noise control");
    }
    if m.eq_presets
        .iter()
        .any(|(p, _)| changes(m, OppoSetting::EqPreset(*p)))
    {
        what.push("the EQ preset");
    }
    match m.bass().filter(|_| changes_bass(m)) {
        Some(Bass::Level) => what.push("the bass level"),
        Some(Bass::Tones) => what.push("the dynamic bass levels"),
        None => {}
    }
    for f in [
        Feature::SpatialAudio,
        Feature::DynamicBass,
        Feature::HighRes,
        Feature::VocalEnhancement,
        Feature::InEarDetection,
        Feature::GameMode,
        Feature::WindNoise,
        Feature::AutoAnswer,
        Feature::DualConnection,
        Feature::HearingProfile,
    ] {
        let set = Request::SetFeatureSwitch(f, true);
        if m.has(f) && write_off_on_link(m, &set, Some(&link)).is_none() {
            what.push(if f == Feature::HearingProfile {
                "the hearing profile"
            } else {
                f.name()
            });
        }
    }
    if changes_gestures(m) {
        what.push("gestures");
    }
    match what.as_slice() {
        [] => String::new(),
        ["gestures"] => "gestures are".to_owned(),
        [one] => format!("{one} is"),
        [first @ .., last] => format!("{} and {last} are", first.join(", ")),
    }
}

/// Whether `dcx` changes anything on `m`, on a link that settles every gate.
fn changes_something(m: &OppoModel) -> bool {
    let link = settled_link();
    let noise = m
        .noise
        .iter()
        .any(|n| changes(m, OppoSetting::NoiseControl(n.mode)));
    let eq = m
        .eq_presets
        .iter()
        .any(|(p, _)| changes(m, OppoSetting::EqPreset(*p)));
    let bass = changes_bass(m);
    let switch = Feature::ALL.into_iter().any(|f| {
        m.has(f) && write_off_on_link(m, &Request::SetFeatureSwitch(f, true), Some(&link)).is_none()
    });
    let find = write_off_on_link(m, &Request::Find(true), Some(&link)).is_none();
    let gestures = changes_gestures(m);
    noise || eq || bass || switch || find || gestures
}

fn confirmed(m: &OppoModel) -> bool {
    !m.is_unconfirmed()
}

fn family(brands: &[Brand]) -> Vec<&'static OppoModel> {
    all_models().filter(|m| brands.contains(&m.brand)).collect()
}

/// The cells of the devices.md rows of the family's brands.
fn device_rows() -> Vec<Vec<&'static str>> {
    DEVICES
        .lines()
        .filter(|l| l.starts_with("| "))
        .map(|l| {
            l.trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect::<Vec<_>>()
        })
        .filter(|cells| {
            cells
                .get(1)
                .is_some_and(|b| FAMILY.iter().any(|(_, w)| w == b))
        })
        .collect()
}

#[test]
fn devices_md_has_one_row_per_model_of_the_table() {
    let rows = device_rows();
    let table: BTreeSet<(String, String)> = all_models()
        .map(|m| (brand_word(m.brand).to_owned(), cell(m)))
        .collect();
    let docs: BTreeSet<(String, String)> = rows
        .iter()
        .map(|c| (c[1].to_owned(), c[2].to_owned()))
        .collect();
    assert_eq!(rows.len(), docs.len(), "a model has two rows");
    assert_eq!(docs, table);
    assert_eq!(rows.len(), all_models().count());
}

// A neckband: one battery (`batteryLR` false), or parts from the battery reply, which only
// neckbands without `oneButton` have (`OppoModel::parts_from_reply`).
#[test]
fn each_devices_md_row_says_what_the_table_says() {
    for c in device_rows() {
        let m = all_models()
            .find(|m| brand_word(m.brand) == c[1] && cell(m) == c[2])
            .expect("a row of the table");
        let class = if !m.left_right_case || m.parts_from_reply() {
            "Neckband"
        } else {
            "Earbuds"
        };
        assert_eq!(c[0], class, "{}", c[2]);
        assert_eq!(&c[3..8], ["🟡", "🟡", "🟡", "", ""], "{}", c[2]);
        let note = c[8];
        assert!(note.starts_with("not tested on hardware; "), "{note}");
        // docs/oppo-id-audit.md, "Opened with two public sources" and "Equalizer of two unconfirmed models"
        let some = format!(
            "{} changed in the app (G125) and `dcx`, the other settings are only read: no owner confirmed them",
            changed_words(m)
        );
        let expected: &[&str] = if !confirmed(m) && changes_something(m) {
            &[some.as_str()]
        } else if !confirmed(m) && m.has_no_data() {
            &["not confirmed by an owner: the app and `dcx` read its battery only"]
        } else if !confirmed(m) {
            &["not confirmed by an owner: the app and `dcx` read its settings and change none"]
        } else if !changes_something(m) {
            &[
                "the app and `dcx` read its settings and change none",
                "`dcx` reads its settings and changes none, not in the app",
            ]
        } else {
            &[
                "settings in the app (G105) and `dcx`",
                "settings in `dcx`, not in the app",
            ]
        };
        let mut said = note.trim_start_matches("not tested on hardware; ");
        // What the row adds, exactly where the table has it: the models on the chip's shared service,
        // and the one whose real earbuds make no sound (docs/oppo-id-audit.md, "Find my earbuds").
        let mut new = not_tried(m);
        if gestures_not_tried(m).is_some() {
            new.push("gestures");
        }
        let new = new.join(", ").replace("the ", "");
        let new = match new.rsplit_once(", ") {
            Some((first, last)) => format!("{first} and {last}"),
            None => new,
        };
        let tried = format!(
            "; nobody is known to have tried its {}",
            new.replace("some ", "")
        );
        for (applies, words) in [
            (
                on_shared_service(&m.label()).is_some(),
                "; recognised only under its own Bluetooth name",
            ),
            (
                m.product_id == 0x06_5452,
                "; no find my earbuds: they make no sound",
            ),
            (!new.is_empty(), tried.as_str()),
        ] {
            let without = said.strip_suffix(words);
            assert_eq!(without.is_some(), applies, "{}: {said}", c[2]);
            said = without.unwrap_or(said);
        }
        assert!(expected.contains(&said), "{}: {said}", c[2]);
    }
}

/// The Models cell of the brand table row that starts with `| <brand> |`.
fn models_cell(brand: &str) -> &'static str {
    let row = BRANDS
        .lines()
        .find(|l| l.starts_with(&format!("| {brand} |")))
        .expect("a brand row");
    row.trim_end_matches(" |")
        .rsplit(" | ")
        .next()
        .expect("a models cell")
}

/// Every run of digits in `text` once `names` and the mock gap ids are taken out: each must be a
/// count the test checks.
fn numbers(text: &str, names: &[String]) -> BTreeSet<usize> {
    let mut text = text.replace("G105", "").replace("G125", "");
    for name in names {
        text = text.replace(name.as_str(), "");
    }
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().expect("digits"))
        .collect()
}

fn count(models: &[&OppoModel], pick: fn(&OppoModel) -> bool) -> usize {
    models.iter().filter(|m| pick(m)).count()
}

/// The confirmed rows that change nothing, as the brand row names them.
fn read_only_confirmed(models: &[&OppoModel], with_brand: bool) -> Vec<String> {
    models
        .iter()
        .filter(|m| confirmed(m) && !changes_something(m))
        .map(|m| {
            if with_brand {
                format!("{} {}", brand_word(m.brand), cell(m))
            } else {
                cell(m)
            }
        })
        .collect()
}

#[test]
fn the_brand_rows_count_what_the_table_has() {
    // OPPO and OnePlus.
    let oneplus = family(&[Brand::OnePlus]);
    let oppo = family(&[Brand::Oppo]);
    let both = family(&[Brand::OnePlus, Brand::Oppo]);
    let cell_text = models_cell("OPPO and OnePlus");
    let unconfirmed = |m: &OppoModel| m.is_unconfirmed();
    let want = [
        format!("{} models: ", both.len()),
        format!(
            "OnePlus {} ({} confirmed, {} unconfirmed)",
            oneplus.len(),
            count(&oneplus, confirmed),
            count(&oneplus, unconfirmed)
        ),
        format!(
            "OPPO {} ({} confirmed, {} unconfirmed)",
            oppo.len(),
            count(&oppo, confirmed),
            count(&oppo, unconfirmed)
        ),
    ];
    for want in &want {
        assert!(cell_text.contains(want.as_str()), "{want}");
    }
    let named = read_only_confirmed(&both, true);
    // With no such model the row must not have the sentence at all.
    if named.is_empty() {
        assert!(!cell_text.contains("Read only although confirmed"));
    } else {
        assert!(
            cell_text.contains(&format!(
                "Read only although confirmed: {}.",
                named.join(", ")
            )),
            "{named:?}"
        );
    }
    let counts = BTreeSet::from([
        both.len(),
        oneplus.len(),
        oppo.len(),
        count(&oneplus, confirmed),
        count(&oneplus, unconfirmed),
        count(&oppo, confirmed),
        count(&oppo, unconfirmed),
    ]);
    assert!(numbers(cell_text, &named).is_subset(&counts), "{cell_text}");

    // Realme.
    let realme = family(&[Brand::Realme]);
    let cell_text = models_cell("Realme");
    let want = format!(
        "{} models: {} confirmed, {} unconfirmed",
        realme.len(),
        count(&realme, confirmed),
        count(&realme, unconfirmed)
    );
    assert!(cell_text.contains(&want), "{want}");
    let named = read_only_confirmed(&realme, false);
    assert!(
        cell_text.contains(&format!(
            "Read only although confirmed: {}.",
            named.join(", ")
        )),
        "{named:?}"
    );
    let counts = BTreeSet::from([
        realme.len(),
        count(&realme, confirmed),
        count(&realme, unconfirmed),
    ]);
    assert!(numbers(cell_text, &named).is_subset(&counts), "{cell_text}");

    // DIZO: none confirmed, and none has anything but its battery to read.
    let dizo = family(&[Brand::Dizo]);
    let cell_text = models_cell("DIZO");
    assert!(dizo.iter().all(|m| m.is_unconfirmed() && m.has_no_data()));
    assert!(cell_text.starts_with(&format!("{} models, none confirmed", dizo.len())));
    assert_eq!(numbers(cell_text, &[]), BTreeSet::from([dizo.len()]));
}

#[test]
fn the_brand_list_names_every_model_once() {
    let all: Vec<&OppoModel> = all_models().collect();
    let summary = format!(
        "<summary>OPPO, OnePlus, Realme and DIZO (<code>opoBuds/</code>, {}; private protocol \
         notes, {})</summary>",
        OPPO_MODELS.len(),
        all.len() - OPPO_MODELS.len()
    );
    assert!(BRANDS.contains(&summary), "{summary}");
    for (brand, word) in FAMILY {
        for (tier, is) in [("confirmed", true), ("unconfirmed", false)] {
            let want: Vec<String> = all
                .iter()
                .filter(|m| m.brand == brand && confirmed(m) == is)
                .map(|m| cell(m))
                .collect();
            let head = format!("- {word}, {tier} (");
            let line = BRANDS.lines().find(|l| l.starts_with(&head));
            if want.is_empty() {
                assert!(line.is_none(), "{head}");
                continue;
            }
            let line = line.unwrap_or_else(|| panic!("{head}"));
            let (n, names) = line
                .trim_start_matches(head.as_str())
                .split_once("): ")
                .expect("a count and names");
            assert_eq!(n.parse::<usize>().ok(), Some(want.len()), "{line}");
            let listed: Vec<&str> = names.split(", ").collect();
            assert_eq!(listed, want, "{line}");
        }
    }
    // Every model of BudsLink's table is named where the list says it comes from upstream.
    let upstream = BRANDS
        .split("From `opoBuds/`: ")
        .nth(1)
        .and_then(|rest| rest.split(". ").next())
        .expect("the upstream sentence")
        .replace('\n', " ");
    for m in &OPPO_MODELS {
        assert!(upstream.contains(&cell(m)), "{}", m.name);
    }
}
