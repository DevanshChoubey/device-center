//! The Soundcore parts of `docs/brands.md`, `docs/devices.md` and `docs/soundcore-id-audit.md` against the model
//! table and the wire guard: every count, every model row, and which models are changed, only shown or only recognised.

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::collections::{BTreeMap, BTreeSet};

use dc_protocol::soundcore::guard::{
    MODEL_SENDS, NEVER_SENT, SENT_IDS, Sends, model_off, nothing_sent, read_only,
};
use dc_protocol::soundcore::models::{Body, SOUNDCORE_MODELS, SoundcoreModel, SoundcoreModelId};

const BRANDS: &str = include_str!("../../../docs/brands.md");
const DEVICES: &str = include_str!("../../../docs/devices.md");
const AUDIT: &str = include_str!("../../../docs/soundcore-id-audit.md");
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// The models BudsLink has.
const BUDS_LINK: [SoundcoreModelId; 2] =
    [SoundcoreModelId::Liberty4Nc, SoundcoreModelId::Liberty5Pro];

/// The models 0.1.17 adds, recognised only there and read since; every other one but `BUDS_LINK`'s is in the notes of 0.1.16.
const NEW_IN_0_1_17: [&str; 3] = ["P31i", "R60i NC", "Sleep A30"];

/// The models added since 0.1.33.
const NEW_SINCE_0_1_33: [&str; 4] = ["R50i VI", "A30i", "Life Note C", "Life Q20+"];

/// The models that were display only in 0.1.16 and take a setting since.
const SETTINGS_SINCE_0_1_16: [&str; 7] = [
    "Liberty 4",
    "Life Q30 / Q30",
    "Space One Pro",
    "Liberty 3 Pro",
    "Liberty 5",
    "Sport X20",
    "Space 2",
];

/// The models that were only recognised in 0.1.16, and are read and take a setting since.
const SETTINGS_AND_SHOWN_SINCE_0_1_16: [&str; 5] =
    ["Liberty 4 Pro", "Life P3", "V20i", "Space One", "Space Q45"];

/// The models that were only recognised in 0.1.16 and are read since.
const SHOWN_SINCE_0_1_16: [&str; 6] = [
    "Life Tune",
    "Life P2 Mini",
    "A20i",
    "P20i / P25i / R50i",
    "C50i",
    "Q11i",
];

/// What this app does with a model, from the guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    /// Every listed command.
    Full,
    /// Some settings.
    Partly,
    /// The state is read, and nothing is changed.
    Shown,
    /// Nothing is sent.
    Recognised,
}

fn tier(m: &SoundcoreModel) -> Tier {
    if nothing_sent(m).is_some() {
        return Tier::Recognised;
    }
    if read_only(m).is_some() {
        return Tier::Shown;
    }
    let sends = &MODEL_SENDS
        .iter()
        .find(|s| s.model == m.id)
        .expect("an entry of the guard")
        .sends;
    match sends {
        Sends::EveryListedId => Tier::Full,
        Sends::Only(_) => Tier::Partly,
    }
}

fn names(want: Tier) -> Vec<&'static str> {
    SOUNDCORE_MODELS
        .iter()
        .filter(|m| tier(m) == want)
        .map(|m| m.name)
        .collect()
}

/// How many models are sent nothing for a reason of their own, and not for want of a recording.
fn turned_off() -> usize {
    SOUNDCORE_MODELS
        .iter()
        .filter(|m| model_off(m).is_some())
        .count()
}

/// "a, b and c".
fn list(names: &[&str]) -> String {
    let (last, rest) = names.split_last().expect("a name");
    if rest.is_empty() {
        (*last).to_owned()
    } else {
        format!("{} and {last}", rest.join(", "))
    }
}

/// `text` with each run of white space as one space, so a line break does not matter.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The models the audit says may never be recognised: the first cells of its table, without the model code.
fn may_never_be_recognised() -> BTreeSet<&'static str> {
    AUDIT
        .split("### Eight models that may never be recognised")
        .nth(1)
        .and_then(|rest| rest.split("If such a model").next())
        .expect("the section")
        .lines()
        .filter(|l| l.starts_with("| L"))
        .map(|l| {
            let cell = l.trim_start_matches("| ");
            cell.split(" (").next().expect("a name")
        })
        .collect()
}

/// The cells of the Soundcore rows of devices.md, by model.
fn device_rows() -> BTreeMap<&'static str, Vec<&'static str>> {
    let rows: Vec<Vec<&str>> = DEVICES
        .lines()
        .filter(|l| l.starts_with("| "))
        .map(|l| l.trim_matches('|').split('|').map(str::trim).collect())
        .filter(|c: &Vec<&str>| c.get(1) == Some(&"Soundcore"))
        .collect();
    let count = rows.len();
    let by_name: BTreeMap<_, _> = rows.into_iter().map(|c| (c[2], c)).collect();
    assert_eq!(by_name.len(), count, "a model has two rows");
    by_name
}

// our rule E2: nothing was tried on hardware, so every model is Untested with no firmware and no reporter. The expected
// notes are the model table and the wire guard (`SOUNDCORE_MODELS`, `MODEL_SENDS`, `OFF_MODELS`). The app's page draws
// what `SoundcoreOffer` answers from the same guard (`dc-app` `view::brands::soundcore`, whose tests cover each tier).
#[test]
fn devices_md_has_one_true_row_per_model() {
    let rows = device_rows();
    assert_eq!(rows.len(), SOUNDCORE_MODELS.len());
    let never = may_never_be_recognised();
    for m in &SOUNDCORE_MODELS {
        let c = rows.get(m.name).unwrap_or_else(|| panic!("{}", m.name));
        let class = match m.body {
            Body::Earbuds => "Earbuds",
            Body::Headband => "Headphones",
        };
        assert_eq!(c[0], class, "{}", m.name);
        assert_eq!(&c[3..8], ["🟡", "🟡", "🟡", "", ""], "{}", m.name);
        let mut note = String::from("not tested on hardware; ");
        note.push_str(match tier(m) {
            Tier::Full => "settings in the app (G131) and `dcx`",
            Tier::Partly => "some settings in the app (G131) and `dcx`",
            Tier::Shown => {
                "display only: the app and `dcx` show what it reports and change nothing"
            }
            Tier::Recognised if model_off(m).is_some() => {
                "recognised only, nothing is read: it uses a newer protocol"
            }
            Tier::Recognised => {
                "recognised only, nothing is read: no recording of one is published"
            }
        });
        if never.contains(m.name) {
            note.push_str("; may never be recognised");
        }
        assert_eq!(c[8], note, "{}", m.name);
    }
}

// the same two sources, for the counts and the names in the text of the docs.
#[test]
fn the_text_counts_what_the_table_has() {
    let total = SOUNDCORE_MODELS.len();
    let (full, partly) = (names(Tier::Full), names(Tier::Partly));
    let (shown, recognised) = (names(Tier::Shown), names(Tier::Recognised));
    let never = may_never_be_recognised();
    println!("models {total}: all settings {full:?}; some settings {partly:?}");
    println!("display only {}: {shown:?}", shown.len());
    println!("recognised only {}: {recognised:?}", recognised.len());
    println!("may never be recognised {}: {never:?}", never.len());
    println!(
        "sent ids {}, never sent {}",
        SENT_IDS.len(),
        NEVER_SENT.len()
    );
    assert_eq!(
        full.len() + partly.len() + shown.len() + recognised.len(),
        total
    );
    // observed, second hand: a real Life Q30 lists the vendor service `302a` (captures/a3028_05.24.txt), so it is not one of them any more
    assert_eq!(never.len(), 8, "the audit says eight");
    assert!(!never.contains("Life Q30 / Q30"));
    for name in &never {
        assert!(SOUNDCORE_MODELS.iter().any(|m| m.name == *name), "{name}");
    }

    let row = BRANDS
        .lines()
        .find(|l| l.starts_with("| Soundcore |"))
        .expect("the brand row");
    for want in [
        format!("{total} models"),
        format!("**Settings in the app and `dcx`:** {}", list(&full)),
        format!("some settings of the {}", list(&partly)),
        format!("**Display only** ({}): {}.", shown.len(), list(&shown)),
        format!("**Recognised only, sent nothing** ({})", recognised.len()),
        format!("the other {}", recognised.len() - turned_off()),
        "Eight models may never be recognised".to_owned(),
    ] {
        assert!(row.contains(&want), "brands.md: {want}");
    }
}

// the same two sources; the first two models are BudsLink's (`soundcore/deviceConfigs/`, c7d169b).
#[test]
fn the_brand_list_names_every_model_once() {
    let total = SOUNDCORE_MODELS.len();
    let section = BRANDS
        .split("<summary>Soundcore (<code>soundcore/</code>, 2; not in BudsLink, ")
        .nth(1)
        .and_then(|rest| rest.split("</details>").next())
        .expect("the model list");
    assert!(section.starts_with(&format!("{})</summary>", total - BUDS_LINK.len())));
    for (head, tiers) in [
        ("Settings", &[Tier::Full, Tier::Partly][..]),
        ("Display only", &[Tier::Shown]),
        ("Recognised only", &[Tier::Recognised]),
    ] {
        let want: Vec<&str> = SOUNDCORE_MODELS
            .iter()
            .filter(|m| tiers.contains(&tier(m)))
            .map(|m| m.name)
            .collect();
        println!("{head} ({})", want.len());
        let line = format!("- {head} ({}): {}\n", want.len(), want.join(", "));
        assert!(section.contains(&line), "brands.md list: {line}");
    }
}

// the same two sources, for the audit and the changelog.
#[test]
fn the_audit_and_the_changelog_count_what_the_table_has() {
    let partly = names(Tier::Partly);
    let (shown, recognised) = (names(Tier::Shown), names(Tier::Recognised));
    let audit = flat(AUDIT);
    for want in [
        format!(
            "{} command ids are sent to the Liberty 4 NC",
            SENT_IDS.len()
        ),
        format!(
            "{} models take some settings, each with the evidence of rule H2 for that model: the {} (",
            partly.len(),
            list(&partly)
        ),
        format!(
            "{} models are read only: the {} are sent",
            shown.len(),
            list(&shown)
        ),
        format!("{} more model codes", recognised.len() - turned_off()),
        format!("{} ids or ranges are never sent", NEVER_SENT.len()),
    ] {
        assert!(audit.contains(&want), "audit: {want}");
    }

    // The notes of a release do not change after it, so each section counts what it added, and the
    // sections together are the table.
    let section = |version: &str| {
        flat(
            CHANGELOG
                .split("\n## ")
                .find(|section| section.lines().next() == Some(version))
                .expect("the section of the release"),
        )
    };
    let added = section("0.1.17");
    assert!(added.contains("Three more Soundcore devices are recognised"));
    for name in NEW_IN_0_1_17 {
        assert!(!recognised.contains(&name), "{name} is read since");
        assert!(added.contains(name), "CHANGELOG 0.1.17: {name}");
    }

    for name in SETTINGS_SINCE_0_1_16
        .into_iter()
        .chain(SETTINGS_AND_SHOWN_SINCE_0_1_16)
    {
        assert!(partly.contains(&name), "{name} takes a setting");
    }
    for name in SHOWN_SINCE_0_1_16 {
        assert!(
            shown.contains(&name) || partly.contains(&name),
            "{name} is read"
        );
    }
    let changelog = section("0.1.16");
    let added = section("Unreleased");
    for name in NEW_SINCE_0_1_33 {
        assert!(added.contains(name), "CHANGELOG Unreleased: {name}");
    }
    let new =
        SOUNDCORE_MODELS.len() - BUDS_LINK.len() - NEW_IN_0_1_17.len() - NEW_SINCE_0_1_33.len();
    for want in [
        format!("{new} more Soundcore earbuds and headphones"),
        // These are historical release counts, not the current tiers.
        "10 are display only".to_owned(),
        "The other 23 are only recognised".to_owned(),
        "Nine of them may never be recognised".to_owned(),
    ] {
        assert!(changelog.contains(&want), "CHANGELOG: {want}");
    }
}
