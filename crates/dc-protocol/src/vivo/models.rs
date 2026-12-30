// Facts (service UUID, model names, model codes, what each model answers) from the projects named in
// `docs/vivo-id-audit.md`: the names from TIANLI0/EncoDeck VivoCatalog.g.cs at 50f492e, the rest
// from runs on real earbuds. Only names and numbers are taken; the code is ours.

//! The vivo and iQOO models. Each has a [`Profile`]. Five were tried on real earbuds by a public
//! project; their generation decides the frame version and the noise control payload. What such a model
//! takes beyond that run is on the maker's own list (`guard::writes` says which). The others are of
//! [`Generation::Listed`]: the maker's list says which features they have, and they are spoken to in
//! the message version their greeting names (`docs/vivo-id-audit.md`, "Frame version").

use crate::model::{DeviceFacts, Uuid128};

use super::messages::EqPreset;

/// The control service, an RFCOMM service whose number is vivo's Bluetooth company id. The standard
/// serial port service of the same earbuds does not answer.
pub const VIVO_UUID: Uuid128 = Uuid128([
    0x00, 0x00, 0x08, 0x37, 0xd1, 0x02, 0x11, 0xe1, 0x9b, 0x23, 0x00, 0x02, 0x5b, 0x00, 0xa5, 0xa5,
]);

/// The name on the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maker {
    /// vivo.
    Vivo,
    /// iQOO, vivo's second brand.
    Iqoo,
}

/// The shape of the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Earbuds: left, right and the case.
    Earbuds,
    /// Headphones: one battery.
    Headband,
}

/// A protocol generation. The generations share the command numbers and differ in the frame version
/// of control requests, the payloads of noise control and the reports they must be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Generation {
    /// vivo TWS Air3 Pro.
    Air3Pro,
    /// vivo TWS 3e.
    Tws3e,
    /// vivo TWS 4.
    Tws4,
    /// vivo TWS 5 and 5 Hi-Fi.
    Tws5,
    /// A model of the maker's list that no project here was built for. The frame version is the one
    /// its greeting names.
    Listed {
        /// The model's `noise_reduction` number in the maker's list; 0 is no noise control.
        noise: u8,
    },
}

impl Generation {
    /// The frame version of control requests of a model tried on real earbuds; `None` for a model of
    /// [`Self::Listed`], whose greeting names it. The greeting, and on a tried model the battery and
    /// the report registrations, are version 4.
    ///
    /// The TWS 4 is version 3 because a project read every change back on one with version 3
    /// (`ex1side/vivo-tws`, firmware 2.60.1); another project's notes of the vendor app show
    /// version 4 (`docs/vivo-id-audit.md`).
    #[must_use]
    pub const fn control_version(self) -> Option<u8> {
        match self {
            Self::Air3Pro | Self::Tws3e | Self::Tws4 => Some(3),
            Self::Tws5 => Some(4),
            Self::Listed { .. } => None,
        }
    }

    /// The payload of the noise control question.
    #[must_use]
    pub const fn noise_question(self) -> &'static [u8] {
        match self {
            // 5 and 9 are the classes of the TWS 5 and 5 Pro; real TWS 5 take the question `00`.
            Self::Tws5 | Self::Listed { noise: 5 | 9 } => &[0],
            Self::Air3Pro | Self::Tws3e | Self::Tws4 | Self::Listed { .. } => &[],
        }
    }

    /// The bytes after the mode in a noise control change where they are fixed; `None` where they
    /// are the noise cancelling level and the kind of transparency.
    #[must_use]
    pub const fn fixed_noise_tail(self) -> Option<&'static [u8]> {
        match self {
            Self::Air3Pro => Some(&[4, 0]),
            Self::Tws3e => Some(&[3]),
            Self::Tws4 | Self::Tws5 | Self::Listed { .. } => None,
        }
    }
}

/// What a model takes.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per setting; this is a capability table"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    /// The protocol generation.
    pub generation: Generation,
    /// The start of the model code the earbuds report, without the variant letters; empty where the
    /// maker's list gives the model none.
    pub code: &'static str,
    /// The firmware it was tried with, where the project says.
    pub firmware: Option<&'static str>,
    /// Whether the earbuds are asked to report changes.
    pub registers: bool,
    /// Whether noise control is read and its mode changed.
    pub noise: bool,
    /// Whether the noise cancelling level and the kind of transparency are read and changed.
    pub levels: bool,
    /// The equalizer presets that may be chosen. Empty: the equalizer is not read either.
    pub presets: &'static [EqPreset],
    /// Whether game mode is read and changed.
    pub game_mode: bool,
    /// Whether wear detection is read and changed, and where each earbud is is read.
    pub wear: bool,
}

/// A model of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VivoModel {
    /// The model name, as the earbuds advertise it.
    pub name: &'static str,
    /// The name on the box.
    pub maker: Maker,
    /// The shape.
    pub body: Body,
    /// What it takes.
    pub profile: Profile,
}

const FIVE: &[EqPreset] = &[
    EqPreset::Standard,
    EqPreset::Vocal,
    EqPreset::Bass,
    EqPreset::Treble,
    EqPreset::Audiobook,
];

const FOUR: &[EqPreset] = &[
    EqPreset::Standard,
    EqPreset::Vocal,
    EqPreset::Bass,
    EqPreset::Treble,
];

const FOUR_AND_HIFI: &[EqPreset] = &[
    EqPreset::Standard,
    EqPreset::Vocal,
    EqPreset::Bass,
    EqPreset::Treble,
    EqPreset::MasterHiFi,
];

const SIX: &[EqPreset] = &[
    EqPreset::Standard,
    EqPreset::Vocal,
    EqPreset::Bass,
    EqPreset::Treble,
    EqPreset::Audiobook,
    EqPreset::MasterHiFi,
];

/// The presets this app can set of the maker's table of effects `number` (`TIANLI0/EncoDeck`
/// `VivoModel.cs` L64-L74 at 42fdf8d, the same in `OppoPodsManager` `VivoAudioEffectCatalog.cs`). Value
/// 4, "immersive audio", is in some tables and has no name here; it is not set.
const fn presets_of(number: u8) -> &'static [EqPreset] {
    match number {
        0 => &[],
        4..=6 | 12..=14 => FIVE,
        25 | 27 => FOUR_AND_HIFI,
        28 | 30 => SIX,
        _ => FOUR,
    }
}

/// A model of the maker's list that no project here was built for: what the list says it has
/// (`noise_reduction`, `earphone_monitor`, `audio_effect`, `low_latency_gaming`).
const fn listed(
    name: &'static str,
    code: &'static str,
    noise: u8,
    wear: bool,
    effects: u8,
    game_mode: bool,
) -> VivoModel {
    let maker = match name.as_bytes() {
        [b'i', ..] => Maker::Iqoo,
        _ => Maker::Vivo,
    };
    let body = match name.as_bytes() {
        [.., b'p', b'h', b'o', b'n', b'e', b's'] => Body::Headband,
        _ => Body::Earbuds,
    };
    VivoModel {
        name,
        maker,
        body,
        profile: Profile {
            generation: Generation::Listed { noise },
            code,
            firmware: None,
            registers: false,
            noise: noise != 0,
            levels: false,
            presets: presets_of(effects),
            game_mode,
            wear,
        },
    }
}

const fn run(name: &'static str, profile: Profile) -> VivoModel {
    VivoModel {
        name,
        maker: Maker::Vivo,
        body: Body::Earbuds,
        profile,
    }
}

/// Every model. The first five were tried on real earbuds.
pub static VIVO_MODELS: &[VivoModel] = &[
    run(
        "vivo TWS Air3 Pro",
        Profile {
            generation: Generation::Air3Pro,
            code: "DPD2431",
            firmware: None,
            registers: false,
            noise: true,
            levels: false,
            presets: FIVE,
            game_mode: true,
            wear: true,
        },
    ),
    run(
        "vivo TWS 3e",
        Profile {
            generation: Generation::Tws3e,
            code: "DPD2321",
            firmware: Some("2.5.9"),
            registers: true,
            noise: true,
            levels: false,
            presets: FIVE,
            game_mode: false,
            wear: true,
        },
    ),
    run(
        "vivo TWS 4",
        Profile {
            generation: Generation::Tws4,
            code: "DPD2327",
            firmware: Some("2.60.1"),
            registers: true,
            noise: true,
            levels: true,
            presets: FIVE,
            game_mode: true,
            wear: true,
        },
    ),
    // The battery, noise control and its levels were tried; the rest is from the maker's app and list.
    run(
        "vivo TWS 5",
        Profile {
            generation: Generation::Tws5,
            code: "DPD2523",
            firmware: Some("2.11.1"),
            registers: false,
            noise: true,
            levels: true,
            presets: FIVE,
            game_mode: true,
            wear: true,
        },
    ),
    run(
        "vivo TWS 5 Hi-Fi",
        Profile {
            generation: Generation::Tws5,
            code: "DPD2523",
            firmware: Some("2.10.55"),
            registers: true,
            noise: true,
            levels: true,
            presets: &[
                EqPreset::Standard,
                EqPreset::Vocal,
                EqPreset::Bass,
                EqPreset::Treble,
                EqPreset::Audiobook,
                EqPreset::MasterHiFi,
            ],
            game_mode: true,
            wear: true,
        },
    ),
    listed("vivo TWS 1", "", 0, true, 0, false),
    listed("vivo TWS Neo", "", 0, true, 1, false),
    listed("vivo TWS 2", "", 1, true, 1, false),
    listed("vivo TWS 2e", "", 0, false, 1, false),
    listed("vivo TWS Air", "DPD2135", 0, false, 1, false),
    listed("vivo TWS A1", "DPD2135", 0, false, 3, false),
    listed("vivo TWS 3", "DPD2205", 2, true, 1, false),
    listed("iQOO TWS Air", "DPD2135", 0, false, 2, false),
    listed("vivo TWS 3 Pro", "DPD2206", 3, true, 1, false),
    listed("vivo TWS Air Pro", "DPD2220", 4, true, 1, false),
    listed("vivo TWS A1 Pro", "DPD2220", 4, true, 3, false),
    listed("iQOO TWS Air Pro", "DPD2220", 4, true, 2, false),
    listed("vivo TWS X1", "DPD2205", 2, true, 3, false),
    listed("iQOO TWS 1", "DPD2205", 2, true, 2, false),
    listed("vivo TWS Air2", "DPD2313", 0, false, 4, false),
    listed("vivo TWS A2", "DPD2313", 0, false, 6, false),
    listed("iQOO TWS Air2", "DPD2313", 0, false, 5, false),
    listed("iQOO TWS 1e", "DPD2321", 4, true, 5, false),
    listed("iQOO TWS 2", "DPD2327", 5, true, 5, true),
    listed("vivo TWS 4 Hi-Fi", "DPD2328", 5, true, 4, true),
    listed("vivo TWS 3i", "DPD2407", 0, false, 4, false),
    listed("iQOO TWS 1i", "DPD2407", 0, false, 5, false),
    listed("vivo TWS A3", "DPD2407", 0, false, 6, false),
    listed("vivo TWS 3i (Long Battery)", "DPD2407", 0, false, 4, false),
    listed("vivo TWS Air3", "DPD2430", 0, false, 4, true),
    listed("iQOO TWS Air3", "DPD2430", 0, false, 5, true),
    listed("vivo TWS A4", "DPD2430", 0, false, 6, true),
    listed("iQOO TWS Air3 Pro", "DPD2431", 6, true, 5, true),
    listed(
        "vivo TWS Air3 Pro (Long Battery)",
        "DPD2431",
        6,
        true,
        4,
        true,
    ),
    listed("iQOO TWS 5", "DPD2523", 5, true, 13, true),
    listed("vivo TWS 5i", "DPD2543", 0, false, 4, true),
    listed("vivo TWS A5", "DPD2543", 0, false, 6, true),
    listed("iQOO TWS 5i", "DPD2543", 0, false, 5, true),
    listed("iQOO TWS 5e", "DPD2545", 4, true, 5, true),
    listed("vivo TWS 5e", "DPD2546", 2, true, 12, true),
    listed("vivo TWS 5 Pro", "DPD2524", 9, true, 28, true),
    listed("vivo Headphones", "DPD2534", 5, true, 12, true),
    listed("iQOO Headphones", "DPD2534", 5, true, 13, true),
];

/// The letters and digits of a name, in lower case.
fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The model with exactly this name; case, spaces and punctuation do not count.
#[must_use]
pub fn model_by_name(name: &str) -> Option<&'static VivoModel> {
    let name = plain(name);
    VIVO_MODELS.iter().find(|m| plain(m.name) == name)
}

/// What the facts of a paired device say about it being a vivo or iQOO model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VivoMatch {
    /// A model of the table with the control service: a session can run.
    Model(&'static VivoModel),
    /// Nothing is sent: a model without the control service, or (`None`) a device with the control
    /// service whose name is no model's.
    NothingSent(Option<&'static VivoModel>),
    /// It has the control service, and the system has not reported its name yet.
    NeedsName,
}

/// Matches a paired device: by the control service and the exact name of a model, or else by one of
/// the two. `None` for a device with neither.
#[must_use]
pub fn match_vivo(facts: &DeviceFacts<'_>) -> Option<VivoMatch> {
    let service = facts.uuids.contains(&VIVO_UUID);
    let model = facts.name.and_then(model_by_name);
    match (service, model) {
        (true, Some(model)) => Some(VivoMatch::Model(model)),
        (true, None) if facts.name.is_none() => Some(VivoMatch::NeedsName),
        (true, None) => Some(VivoMatch::NothingSent(None)),
        (false, Some(model)) => Some(VivoMatch::NothingSent(Some(model))),
        (false, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matched(name: Option<&str>, uuids: &[Uuid128]) -> Option<VivoMatch> {
        match_vivo(&DeviceFacts {
            name,
            modalias: None,
            uuids,
        })
    }

    // provenance: derived-doc: ex1side/vivo-tws docs/superpowers/specs/2026-12-07-vivo-tws-design.md
    // L54 at 1394938 and Star-ZER0/Pods-Protocol-Reverse-Engineering handmade/vivo-Protocol.txt L1
    // at 7c5c566, read 2026-12-21
    #[test]
    fn the_service_is_the_one_the_sources_name() {
        assert_eq!(
            Uuid128::parse("00000837-d102-11e1-9b23-00025b00a5a5"),
            Some(VIVO_UUID)
        );
    }

    // provenance: derived-doc: the tables of docs/vivo-id-audit.md ("Models tried on hardware"),
    // from the projects at the commits named there, read 2026-12-21
    #[test]
    fn five_models_were_tried_and_their_generations_stay_apart() {
        let table: Vec<_> = VIVO_MODELS
            .iter()
            .filter(|m| m.profile.generation.control_version().is_some())
            .map(|m| {
                let p = m.profile;
                (m.name, p.generation, p.code, p.firmware)
            })
            .collect();
        assert_eq!(
            table,
            [
                ("vivo TWS Air3 Pro", Generation::Air3Pro, "DPD2431", None),
                ("vivo TWS 3e", Generation::Tws3e, "DPD2321", Some("2.5.9")),
                ("vivo TWS 4", Generation::Tws4, "DPD2327", Some("2.60.1")),
                ("vivo TWS 5", Generation::Tws5, "DPD2523", Some("2.11.1")),
                (
                    "vivo TWS 5 Hi-Fi",
                    Generation::Tws5,
                    "DPD2523",
                    Some("2.10.55")
                ),
            ]
        );
    }

    // provenance: derived-doc: Kyocius/CurryPods Assets/Vivo/Data/DeviceModels.json at 0eaa22f (the
    // maker's `tws_config`), the feature numbers of each model, read 2026-12-30
    #[test]
    fn a_listed_model_has_what_the_makers_list_gives_it() {
        let of = |name: &str| {
            let p = model_by_name(name).unwrap().profile;
            (p.noise, p.presets.len(), p.game_mode, p.wear, p.levels)
        };
        assert_eq!(of("vivo TWS 1"), (false, 0, false, true, false));
        assert_eq!(of("vivo TWS 2e"), (false, 4, false, false, false));
        assert_eq!(of("vivo TWS 3 Pro"), (true, 4, false, true, false));
        assert_eq!(of("iQOO TWS 1e"), (true, 5, false, true, false));
        assert_eq!(of("vivo TWS Air3"), (false, 5, true, false, false));
        assert_eq!(of("iQOO TWS 5"), (true, 5, true, true, false));
        assert_eq!(of("vivo TWS 5 Pro"), (true, 6, true, true, false));
        let listed = VIVO_MODELS
            .iter()
            .filter(|m| m.profile.generation.control_version().is_none());
        assert_eq!(listed.count(), 38);
    }

    // provenance: derived-doc: TIANLI0/EncoDeck VivoCatalog.g.cs L13-L55 at 50f492e (43 models),
    // read 2026-12-21
    #[test]
    fn every_name_is_in_the_table_once() {
        assert_eq!(VIVO_MODELS.len(), 43);
        for m in VIVO_MODELS {
            assert!(
                std::ptr::eq(model_by_name(m.name).unwrap(), m),
                "{}",
                m.name
            );
            assert_eq!(m.maker == Maker::Iqoo, m.name.starts_with("iQOO"));
            assert!(m.maker == Maker::Iqoo || m.name.starts_with("vivo"));
        }
        let heads: Vec<_> = VIVO_MODELS
            .iter()
            .filter(|m| m.body == Body::Headband)
            .map(|m| m.name)
            .collect();
        assert_eq!(heads, ["vivo Headphones", "iQOO Headphones"]);
    }

    #[test]
    fn only_a_model_of_the_table_with_the_service_is_spoken_to() {
        for m in VIVO_MODELS {
            assert_eq!(
                matched(Some(m.name), &[VIVO_UUID]),
                Some(VivoMatch::Model(m))
            );
            assert_eq!(
                matched(Some(m.name), &[]),
                Some(VivoMatch::NothingSent(Some(m)))
            );
        }
        // near a name is not the name
        for name in ["vivo TWS 4 Pro", "My vivo TWS 4", "vivo TWS"] {
            assert_eq!(
                matched(Some(name), &[VIVO_UUID]),
                Some(VivoMatch::NothingSent(None)),
                "{name}"
            );
            assert_eq!(matched(Some(name), &[]), None);
        }
        assert_eq!(matched(None, &[VIVO_UUID]), Some(VivoMatch::NeedsName));
        assert_eq!(matched(None, &[]), None);
        assert_eq!(matched(Some("vivo X200 Pro"), &[]), None);
    }
}
