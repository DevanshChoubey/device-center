// Which model speaks which dialect, which commands it answers and what its bytes mean are facts from
// the projects named at each entry, read 2026-12-21 at these commits: silverpoetry/HyperEars
// 4b5ab1a (GPL-3.0), wh201906/mEDIFIER 10056b5 (MIT), GlitchPunkWTF/edifier-proto 23fce8a (no
// licence), rxliuli/earlink e0c8f93 (GPL-3.0), mechanig/edifier-control 08a4f96 (MIT),
// LucasJVieira/portal-anc 5a536ce (MIT), OldWooood/edifier-fit900nb 259d49b (own licence),
// trulyliu/NeoBuds-Connect 302ec81 (MIT), TIANLI0/EncoDeck 50f492e (GPL-3.0), jeromeof/devicePEQ
// f4630d2 (0BSD), xandroalmeida/edifier-atom-max b8dd216 (no licence),
// marcwgls/earbuds-tray-windows 858eefc (GPL-3.0), TheAirBlow/remEDIFIER 6c4b99f (names, and the
// mode tables). Only names, numbers and layouts are taken; the code is ours. See
// `docs/edifier-id-audit.md`.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Edifier models: how each is reached, what it answers and what may be changed on it.
//!
//! The Bluetooth name decides, whole and never as a part of a longer name, and only on a device that
//! lists Edifier's serial service (`super::models::is_edifier`). A name that is not here is a device
//! whose model is not known; it speaks [`FAMILY`].

use dc_core::DeviceClass;

use super::frame::Dialect;
use super::messages::{EqPreset, GROUP_X5, NoiseMode, Request, SoundMode};

/// The group a noise control report of version 1 stands for: it names none.
pub const NO_GROUP: u8 = 0x00;

/// Where the control link of a model is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlLink {
    /// The GATT characteristics of the LE address that names the classic one.
    LowEnergy,
    /// Edifier's serial service on the classic device.
    Serial,
}

/// Which request answers with the battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatterySource {
    /// The device state: left, right and case.
    DeviceState,
    /// One percentage, of headphones.
    Percent,
}

/// The values of a setting: their bytes, and those that may be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choices<T: 'static> {
    /// Every byte with a known meaning.
    pub known: &'static [(u8, T)],
    /// The values the maker's app, two sources or a capture of the model show being set. The order is the one to
    /// show them in.
    pub settable: &'static [T],
}

impl<T: Copy + PartialEq> Choices<T> {
    /// What a byte means.
    #[must_use]
    pub fn value(&self, byte: u8) -> Option<T> {
        self.known.iter().find(|(b, _)| *b == byte).map(|(_, v)| *v)
    }

    /// The byte that sets `value`, if it may be set.
    #[must_use]
    pub fn settable_byte(&self, value: T) -> Option<u8> {
        self.known
            .iter()
            .find(|(_, v)| *v == value && self.settable.contains(v))
            .map(|(b, _)| *b)
    }
}

/// The noise control of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoiseControl {
    /// The group in its reports, which says what the mode bytes mean; [`NO_GROUP`] in version 1.
    pub group: u8,
    /// The modes.
    pub modes: Choices<NoiseMode>,
}

impl NoiseControl {
    /// The payload that sets `mode`, if it may be set.
    #[must_use]
    pub fn payload(&self, mode: NoiseMode) -> Option<Vec<u8>> {
        let byte = self.modes.settable_byte(mode)?;
        Some(if self.group == NO_GROUP {
            vec![byte]
        } else {
            vec![self.group, byte]
        })
    }
}

/// What a model speaks and has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Protocol {
    /// How it frames its messages.
    pub dialect: Dialect,
    /// Where its control link is.
    pub link: ControlLink,
    /// Which request answers with the battery.
    pub battery: BatterySource,
    /// Whether it is known to answer the firmware version request.
    pub version: bool,
    /// Its noise control; `None` when it has none, or none we can read: it is never asked then, unless `asks_group`.
    pub noise: Option<NoiseControl>,
    /// Whether noise control is asked for to learn which group the device has ([`super::menus`]).
    pub asks_group: bool,
    /// Its sound modes (game mode).
    pub sound_modes: Option<Choices<SoundMode>>,
    /// Its equalizer presets.
    pub equalizer: Option<Choices<EqPreset>>,
    /// Whether it says how LDAC is set.
    pub ldac: bool,
}

impl Protocol {
    /// The request that answers with the battery.
    #[must_use]
    pub fn battery_command(&self) -> Request {
        match self.battery {
            BatterySource::DeviceState => Request::DeviceState,
            BatterySource::Percent => Request::Battery,
        }
    }

    /// Whether its noise control reports name no group.
    pub(super) fn ungrouped_noise(&self) -> bool {
        self.noise.is_some_and(|n| n.group == NO_GROUP)
    }

    /// Whether anything can be changed on it.
    #[must_use]
    pub fn has_settings(&self) -> bool {
        self.noise.is_some_and(|n| !n.modes.settable.is_empty())
            || self.sound_modes.is_some_and(|c| !c.settable.is_empty())
            || self.equalizer.is_some_and(|c| !c.settable.is_empty())
    }
}

/// An Edifier model.
#[derive(Debug, PartialEq, Eq)]
pub struct EdifierModel {
    /// The name to show, without the maker.
    pub name: &'static str,
    /// The Bluetooth names that mean it, as [`key`] writes them.
    keys: &'static [&'static str],
    /// What kind of device it is, if known.
    pub class: Option<DeviceClass>,
    /// What it speaks and has.
    pub protocol: &'static Protocol,
}

/// The modes of the X5 Pro's group, `17`.
pub(super) const X5_MODES: Choices<NoiseMode> = Choices {
    known: &[
        (0x01, NoiseMode::NoiseCancelling),
        (0x02, NoiseMode::Ambient),
        (0x03, NoiseMode::Off),
    ],
    settable: &[
        NoiseMode::NoiseCancelling,
        NoiseMode::Ambient,
        NoiseMode::Off,
    ],
};

/// What a device whose model is not known is spoken to with: the X5 Pro's protocol.
pub static FAMILY: Protocol = Protocol {
    dialect: Dialect::V2Xor,
    link: ControlLink::LowEnergy,
    battery: BatterySource::DeviceState,
    version: true,
    noise: Some(NoiseControl {
        group: GROUP_X5,
        modes: X5_MODES,
    }),
    sound_modes: None,
    equalizer: None,
    ldac: false,
    asks_group: false,
};

/// What a device whose model is not known is called.
pub const FAMILY_NAME: &str = "Edifier headphones or earbuds";

/// A device whose model is not known.
pub static UNKNOWN: EdifierModel = EdifierModel {
    name: FAMILY_NAME,
    keys: &[],
    class: None,
    protocol: &FAMILY,
};

/// Version 1 noise control: `[mode, ambient level]`. The level is not read, and a change leaves it
/// as it is.
const V1_NOISE: NoiseControl = NoiseControl {
    group: NO_GROUP,
    modes: Choices {
        known: &[
            (0x01, NoiseMode::Off),
            (0x02, NoiseMode::NoiseCancelling),
            (0x03, NoiseMode::Ambient),
        ],
        settable: &[
            NoiseMode::NoiseCancelling,
            NoiseMode::Ambient,
            NoiseMode::Off,
        ],
    },
};

/// Noise control group `10`.
const fn group_10(settable: &'static [NoiseMode]) -> NoiseControl {
    NoiseControl {
        group: 0x10,
        modes: Choices {
            known: &[
                (0x01, NoiseMode::Deep),
                (0x02, NoiseMode::Comfort),
                (0x03, NoiseMode::Wind),
                (0x04, NoiseMode::Ambient),
                (0x05, NoiseMode::Off),
            ],
            settable,
        },
    }
}

/// Noise control group `1B`.
const fn group_1b(settable: &'static [NoiseMode]) -> NoiseControl {
    NoiseControl {
        group: 0x1B,
        modes: Choices {
            known: &[
                (0x01, NoiseMode::Deep),
                (0x02, NoiseMode::Comfort),
                (0x03, NoiseMode::Broadband),
                (0x04, NoiseMode::Wind),
                (0x05, NoiseMode::Ambient),
                (0x06, NoiseMode::Off),
            ],
            settable,
        },
    }
}

/// Every mode of group `10`.
const ALL_10: &[NoiseMode] = &[
    NoiseMode::Deep,
    NoiseMode::Comfort,
    NoiseMode::Wind,
    NoiseMode::Ambient,
    NoiseMode::Off,
];

/// Every mode of group `1B`.
const ALL_1B: &[NoiseMode] = &[
    NoiseMode::Deep,
    NoiseMode::Comfort,
    NoiseMode::Broadband,
    NoiseMode::Wind,
    NoiseMode::Ambient,
    NoiseMode::Off,
];

/// Game mode, on or off.
const fn game(settable: &'static [SoundMode]) -> Choices<SoundMode> {
    Choices {
        known: &[(0x00, SoundMode::Music), (0x01, SoundMode::Game)],
        settable,
    }
}

/// Music, game and spatial sound.
const fn scenes(settable: &'static [SoundMode]) -> Choices<SoundMode> {
    Choices {
        known: &[
            (0x00, SoundMode::Music),
            (0x01, SoundMode::Game),
            (0x02, SoundMode::Spatial),
        ],
        settable,
    }
}

/// The equalizer of version 1 models.
const fn v1_equalizer(settable: &'static [EqPreset]) -> Choices<EqPreset> {
    Choices {
        known: &[
            (0x00, EqPreset::Classic),
            (0x01, EqPreset::Pop),
            (0x02, EqPreset::Classical),
            (0x03, EqPreset::Rock),
        ],
        settable,
    }
}

/// The W820NB: edifier-proto `models/w820nb.md` L10-L38 and earlink `docs/protocol.md` L57-L84, two
/// authors with their own headphones.
const V1_HEADPHONES: Protocol = Protocol {
    dialect: Dialect::V1,
    link: ControlLink::Serial,
    battery: BatterySource::Percent,
    version: true,
    noise: Some(V1_NOISE),
    sound_modes: Some(game(&[SoundMode::Music, SoundMode::Game])),
    equalizer: None,
    ldac: false,
    asks_group: false,
};

/// The W820NB Double Gold: the log of Edifier's app with real headphones, mEDIFIER
/// `doc/KnownCommands/W820NB_Double_Gold.txt` (every byte below), and `SimpleEdifier`
/// `commands.xml` L4-L30 (475d102). LDAC is read only: a change would interrupt the audio.
const DOUBLE_GOLD: Protocol = Protocol {
    equalizer: Some(v1_equalizer(&[
        EqPreset::Classic,
        EqPreset::Pop,
        EqPreset::Classical,
        EqPreset::Rock,
    ])),
    ldac: true,
    asks_group: false,
    ..V1_HEADPHONES
};

/// The W200BT Plus: mEDIFIER `Qt/devices/deviceinfo.json` (tested by its author), which hides noise
/// control and game mode. One source, so nothing is changed.
const W200BT_PLUS: Protocol = Protocol {
    noise: None,
    sound_modes: None,
    equalizer: Some(v1_equalizer(&[])),
    ..V1_HEADPHONES
};

/// The same while a person tries its equalizer (`crate::buds_trial`).
static W200BT_PLUS_TRIED: EdifierModel = headphones(
    "W200BT Plus",
    &["w200btplus"],
    &Protocol {
        equalizer: Some(v1_equalizer(&[
            EqPreset::Classic,
            EqPreset::Pop,
            EqPreset::Classical,
            EqPreset::Rock,
        ])),
        ..W200BT_PLUS
    },
);

/// The row of the model with this name: the one everybody has, or the one a trial uses.
#[must_use]
pub fn row(name: &str, tried: bool) -> Option<&'static EdifierModel> {
    if tried {
        return Some(&W200BT_PLUS_TRIED).filter(|m| m.name == name);
    }
    MODELS.iter().find(|m| m.name == name)
}

/// Version 2 headphones on the serial service with an XOR-ed payload: the W860NB PRO of `HyperEars`
/// `docs/edifier-bes-protocol.md` L70-L112 (each mode seen live).
const W860NB_PRO: Protocol = Protocol {
    dialect: Dialect::V2Xor,
    link: ControlLink::Serial,
    battery: BatterySource::Percent,
    version: true,
    noise: Some(group_10(ALL_10)),
    sound_modes: None,
    equalizer: None,
    ldac: false,
    asks_group: false,
};

/// The W820NB Plus: edifier-control `README.md` L58-L70 and portal-anc `portal-anc.ps1` L106-L248,
/// each with real headphones. They disagree about noise control mode 3 (wind, or a mode during a
/// call), so it has no meaning here.
///
/// The sound mode and the equalizer: edifier-control sets each and reads it back on its owner's
/// headphones (`README.md` L65-L68, `tests/smoke.py` L45-L48, 08a4f96); Edifier's app has the same
/// numbers (Blackcat-guo/edifier-connect-next 59cf291, `core/src/tables.rs` L264-L271, group 55), and
/// a third owner's headphones say group 55 (tiagoxbl/edifier-control 2e251d1, `README.md` L40). The
/// two name preset 5 differently (custom, or "enthusiast"), so it is only read.
const W820NB_PLUS: Protocol = Protocol {
    noise: Some(NoiseControl {
        group: 0x10,
        modes: Choices {
            known: &[
                (0x01, NoiseMode::Deep),
                (0x02, NoiseMode::Comfort),
                (0x04, NoiseMode::Ambient),
                (0x05, NoiseMode::Off),
            ],
            settable: &[
                NoiseMode::Deep,
                NoiseMode::Comfort,
                NoiseMode::Ambient,
                NoiseMode::Off,
            ],
        },
    }),
    sound_modes: Some(scenes(&[
        SoundMode::Music,
        SoundMode::Game,
        SoundMode::Spatial,
    ])),
    equalizer: Some(Choices {
        known: &[
            (0x00, EqPreset::Classic),
            (0x01, EqPreset::Dynamic),
            (0x02, EqPreset::Vocal),
            (0x03, EqPreset::Bass),
            (0x04, EqPreset::Treble),
            (0x05, EqPreset::Custom),
        ],
        settable: &[
            EqPreset::Classic,
            EqPreset::Dynamic,
            EqPreset::Vocal,
            EqPreset::Bass,
            EqPreset::Treble,
        ],
    }),
    ..W860NB_PRO
};

/// The W830NB: the framing is in devicePEQ `EDIFIER_W830NB_FINDINGS.md` L46-L96 (a capture), noise
/// control and the scenes in the recordings `EncoDeck` `EdifierSettings.cs` L75-L190 describes. The
/// two sources disagree about the ambient payload (with or without a level), so ambient is only read.
///
/// The scenes: `EncoDeck` (8ee8018) `EdifierSettings.cs` L182-L186 and
/// `EdifierDeviceController.cs` L423-L430, set and read back by an owner, and the capture of a
/// `Fit900NB` below, with the same three numbers.
const W830NB: Protocol = Protocol {
    version: false,
    noise: Some(group_1b(&[
        NoiseMode::Deep,
        NoiseMode::Comfort,
        NoiseMode::Broadband,
        NoiseMode::Wind,
        NoiseMode::Off,
    ])),
    sound_modes: Some(scenes(&[
        SoundMode::Music,
        SoundMode::Game,
        SoundMode::Spatial,
    ])),
    ..W860NB_PRO
};

/// The `Fit900NB`: edifier-fit900nb `docs/fit900nb-protocol.md` L115-L260 (a capture of 2026-11-08;
/// each scene set and read back). Its mode table is the one `HyperEars` saw live for group `10`.
///
/// The equalizer: another owner's capture, `QuietFlow` (f861e06) `docs/protocol-fit900nb.md` L54-L56, and
/// Edifier's app (edifier-connect-next 59cf291, `core/src/tables.rs` L152, the group the capture
/// names). It answers `FF` in game or spatial mode, which is no preset.
const FIT900NB: Protocol = Protocol {
    dialect: Dialect::V2Plain,
    equalizer: Some(v1_equalizer(&[
        EqPreset::Classic,
        EqPreset::Pop,
        EqPreset::Classical,
        EqPreset::Rock,
    ])),
    sound_modes: Some(scenes(&[
        SoundMode::Music,
        SoundMode::Game,
        SoundMode::Spatial,
    ])),
    ..W860NB_PRO
};

/// The Atom Max: edifier-atom-max `investigacao-edifier-atom-max.md` L46-L107 (a capture). Only
/// modes 1 and 5 were ever set on it; it infers the others.
const ATOM_MAX: Protocol = Protocol {
    dialect: Dialect::V2Plain,
    link: ControlLink::LowEnergy,
    noise: Some(group_10(&[NoiseMode::Deep, NoiseMode::Off])),
    ..W860NB_PRO
};

/// The Evo Pro earbuds: `HyperEars` `docs/edifier-bes-protocol.md` L113-L150 (a capture), and the
/// mode table of the group in edifier-fit900nb L150.
const EVO_PRO: Protocol = Protocol {
    dialect: Dialect::V2Xor,
    link: ControlLink::Serial,
    battery: BatterySource::DeviceState,
    version: true,
    noise: Some(group_1b(ALL_1B)),
    sound_modes: None,
    equalizer: None,
    ldac: false,
    asks_group: false,
};

/// The `FitBuds` Turbo: `HyperEars` `docs/edifier-bes-protocol.md` L152-L168 (frames of real
/// earbuds). Changing game mode is in that source only.
const FITBUDS_TURBO: Protocol = Protocol {
    dialect: Dialect::V2Plain,
    version: false,
    sound_modes: Some(game(&[])),
    ..EVO_PRO
};

/// The `FitClip` Ultra: `HyperEars` `EdifierWireCodecTest.kt` L71-L86 and `docs/compatibility.md`
/// L122 (frames of real earbuds). It has no noise control and drops the link when asked
/// (`EncoDeck` `EdifierProfiles.cs` L86).
const FITCLIP_ULTRA: Protocol = Protocol {
    version: false,
    noise: None,
    sound_modes: Some(game(&[])),
    ..EVO_PRO
};

/// The `NeoBuds` Pro 3: earbuds-tray-windows `docs/PROTOCOLS_EDIFIER.md` L38-L84 (a capture). Real ones
/// reported noise control group `20`, mode `06`, while Edifier's app showed off (L88 there). What each
/// mode of that group is, is from Edifier's app (`guard::FROM_THE_APP`).
const NEOBUDS_PRO_3: Protocol = Protocol {
    version: false,
    noise: Some(NoiseControl {
        group: 0x20,
        modes: Choices {
            known: &[
                (0x01, NoiseMode::Adaptive),
                (0x02, NoiseMode::Deep),
                (0x03, NoiseMode::Comfort),
                (0x04, NoiseMode::Ambient),
                (0x05, NoiseMode::Wind),
                (0x06, NoiseMode::Off),
            ],
            settable: &[
                NoiseMode::Adaptive,
                NoiseMode::Deep,
                NoiseMode::Comfort,
                NoiseMode::Wind,
                NoiseMode::Ambient,
                NoiseMode::Off,
            ],
        },
    }),
    ..EVO_PRO
};

/// The `NeoBuds` Evo: NeoBuds-Connect `MECHANICS.md` L58-L92 and L142-L145 (tried on real earbuds,
/// firmware 1.2.0). The noise control table is also in edifier-fit900nb L151. The writes of the sound
/// mode and the equalizer it has from Edifier's app 8.5.6, with class and address (`guard::FROM_THE_APP`);
/// a person's own curve is only shown.
const NEOBUDS_EVO: Protocol = Protocol {
    noise: Some(NoiseControl {
        group: 0x1F,
        modes: Choices {
            known: &[
                (0x01, NoiseMode::Deep),
                (0x02, NoiseMode::Comfort),
                (0x03, NoiseMode::Light),
                (0x04, NoiseMode::Ambient),
                (0x05, NoiseMode::Wind),
                (0x06, NoiseMode::Off),
            ],
            settable: &[
                NoiseMode::Deep,
                NoiseMode::Comfort,
                NoiseMode::Light,
                NoiseMode::Wind,
                NoiseMode::Ambient,
                NoiseMode::Off,
            ],
        },
    }),
    sound_modes: Some(game(&[SoundMode::Music, SoundMode::Game])),
    equalizer: Some(Choices {
        known: &[
            (0x00, EqPreset::Classic),
            (0x01, EqPreset::Dynamic),
            (0x02, EqPreset::Vocal),
            (0x03, EqPreset::Custom),
        ],
        settable: &[EqPreset::Classic, EqPreset::Dynamic, EqPreset::Vocal],
    }),
    ..EVO_PRO
};

/// Models of the maker's own list that nobody recorded: how each is reached and framed. Only the batteries and the firmware
/// are asked for. Noise control is not: `FitClip` earbuds drop the link when they are asked, and the list does not say which
/// group a model has.
///
/// derived-upstream: PairFree 67877f47, `data/edifier/commands.json` (`models`), `EdifierDevices.kt` L10 and L13, and
/// `docs/edifier/PROTOCOL.md` sections 1, 2 and 4: a reading of Edifier Connect 8.5.8 and its product list. The list calls the
/// `X5` Pro and the W820NB Plus plain, and real ones XOR; what a real one sends decides, so those stay as they are.
const LISTED_EARBUDS: Protocol = Protocol {
    dialect: Dialect::V2Plain,
    link: ControlLink::Serial,
    battery: BatterySource::DeviceState,
    version: true,
    noise: None,
    sound_modes: None,
    equalizer: None,
    ldac: false,
    asks_group: true,
};
const LISTED_HEADPHONES: Protocol = Protocol {
    battery: BatterySource::Percent,
    ..LISTED_EARBUDS
};
const LISTED_EARBUDS_XOR: Protocol = Protocol {
    dialect: Dialect::V2Xor,
    ..LISTED_EARBUDS
};
const LISTED_HEADPHONES_XOR: Protocol = Protocol {
    dialect: Dialect::V2Xor,
    ..LISTED_HEADPHONES
};
/// The `NeoBuds` Pro: the older frame, whose reports name no group.
const LISTED_EARBUDS_V1: Protocol = Protocol {
    dialect: Dialect::V1,
    asks_group: false,
    ..LISTED_EARBUDS
};
/// Open earbuds that clip on are not asked: a real `FitClip Ultra` drops the link on the question.
const LISTED_CLIP_XOR: Protocol = Protocol {
    asks_group: false,
    ..LISTED_EARBUDS_XOR
};
/// The W800BT Plus: no serial link in the list, and the two characteristics that we use.
const LISTED_LOW_ENERGY: Protocol = Protocol {
    link: ControlLink::LowEnergy,
    ..LISTED_HEADPHONES
};

const fn headphones(
    name: &'static str,
    keys: &'static [&'static str],
    protocol: &'static Protocol,
) -> EdifierModel {
    EdifierModel {
        name,
        keys,
        class: Some(DeviceClass::Headphones),
        protocol,
    }
}

const fn earbuds(
    name: &'static str,
    keys: &'static [&'static str],
    protocol: &'static Protocol,
) -> EdifierModel {
    EdifierModel {
        name,
        keys,
        class: Some(DeviceClass::Earbuds),
        protocol,
    }
}

/// Every model with a name of its own.
///
/// Those with `LISTED_…` are from the maker's list. Those that speak [`FAMILY`] are named only: no source says how they frame their messages
/// (their names and kinds are in remEDIFIER `Assets/products.json`; the XS3 is in earlink). They are
/// spoken to like a device whose model is not known. An X5 Pro is not here: it is that device.
pub static MODELS: &[EdifierModel] = &[
    headphones("W820NB", &["w820nb"], &V1_HEADPHONES),
    headphones(
        "W820NB Double Gold",
        &["w820nbdoublegold", "w820nb双金标", "w820nb双金标版"],
        &DOUBLE_GOLD,
    ),
    headphones("W820NB Plus", &["w820nbplus"], &W820NB_PLUS),
    headphones("W830NB", &["w830nb"], &W830NB),
    headphones("W860NB PRO", &["w860nbpro"], &W860NB_PRO),
    headphones("W200BT Plus", &["w200btplus"], &W200BT_PLUS),
    headphones("Fit900NB", &["fit900nb"], &FIT900NB),
    headphones("Atom Max", &["atommax"], &ATOM_MAX),
    // Other makers sell an "Evo Pro", so the name must carry the sub-brand.
    earbuds("花再 Evo Pro", &["花再evopro"], &EVO_PRO),
    earbuds("FitBuds Turbo", &["fitbudsturbo"], &FITBUDS_TURBO),
    earbuds("FitClip Ultra", &["fitclipultra"], &FITCLIP_ULTRA),
    earbuds("NeoBuds Pro 3", &["neobudspro3"], &NEOBUDS_PRO_3),
    earbuds("NeoBuds Evo", &["neobudsevo"], &NEOBUDS_EVO),
    // Named only.
    headphones("WH950NB", &["wh950nb"], &LISTED_HEADPHONES),
    headphones("WH700NB", &["wh700nb"], &LISTED_HEADPHONES),
    headphones("WH700NB Pro", &["wh700nbpro"], &FAMILY),
    headphones("WH500", &["wh500"], &LISTED_HEADPHONES),
    headphones("W800BT Plus", &["w800btplus"], &LISTED_LOW_ENERGY),
    headphones("W800BT Pro", &["w800btpro"], &FAMILY),
    headphones("W800BT SE", &["w800btse"], &FAMILY),
    headphones("ES850NB", &["es850nb"], &FAMILY),
    headphones("Stax Spirit S3", &["staxspirits3"], &LISTED_HEADPHONES_XOR),
    headphones("Stax Spirit S5", &["staxspirits5"], &LISTED_HEADPHONES_XOR),
    earbuds("Stax Spirit S10", &["staxspirits10"], &LISTED_EARBUDS_XOR),
    earbuds("NeoBuds Pro", &["neobudspro"], &LISTED_EARBUDS_V1),
    earbuds("NeoBuds Pro 2", &["neobudspro2"], &LISTED_EARBUDS),
    earbuds("NeoBuds Plus", &["neobudsplus"], &FAMILY),
    earbuds("NeoBuds Planar", &["neobudsplanar"], &LISTED_EARBUDS_XOR),
    earbuds("NeoDots", &["neodots"], &LISTED_EARBUDS_XOR),
    earbuds("LolliClip", &["lolliclip"], &LISTED_CLIP_XOR),
    earbuds("Comfo C", &["comfoc"], &FAMILY),
    earbuds("Comfo Flex", &["comfoflex"], &FAMILY),
    earbuds("X1 Lite", &["x1lite"], &FAMILY),
    earbuds("X2s", &["x2s"], &LISTED_EARBUDS),
    earbuds("X3 Lite", &["x3lite"], &LISTED_EARBUDS),
    earbuds("X3 Pro", &["x3pro"], &LISTED_EARBUDS),
    earbuds("X5 Lite", &["x5lite"], &LISTED_EARBUDS),
    earbuds("XS3", &["xs3"], &LISTED_EARBUDS),
    earbuds("W240TN", &["w240tn"], &LISTED_EARBUDS),
    earbuds("W260NC", &["w260nc"], &FAMILY),
    earbuds("W320TN", &["w320tn"], &LISTED_EARBUDS),
];

/// A Bluetooth name as the table has it: small letters and digits only, without the maker.
fn key(name: &str) -> String {
    let all: String = name
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    let rest = all.strip_prefix("漫步者").unwrap_or(&all);
    rest.strip_prefix("edifier").unwrap_or(rest).to_owned()
}

/// The settings that can be changed on the model with this name and that no real one was seen to take.
#[must_use]
pub fn not_tried(name: &str) -> &'static [&'static str] {
    if MODELS
        .iter()
        .any(|m| m.name == name && m.protocol.asks_group)
    {
        return &["noise control"];
    }
    match name {
        "NeoBuds Evo" => &["equalizer", "game mode"],
        "NeoBuds Pro 3" => &["noise control"],
        _ => &[],
    }
}

/// The model a Bluetooth name means, if it is one of [`MODELS`]. The caller has checked that the
/// device is an Edifier one.
#[must_use]
pub fn by_name(name: Option<&str>) -> Option<&'static EdifierModel> {
    let key = key(name?);
    MODELS.iter().find(|m| m.keys.contains(&key.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Option<&'static str> {
        by_name(Some(name)).map(|m| m.name)
    }

    // provenance: derived-doc: the Bluetooth names in edifier-fit900nb L3, edifier-atom-max L63,
    // earlink L64, devicePEQ L21, HyperEars EarbudAdapterHierarchyTest.kt L38-L55 and EncoDeck
    // EdifierSettingsTests.cs L175-L200 (commits in the header)
    #[test]
    fn a_name_means_one_model_and_never_a_part_of_one() {
        for (name, model) in [
            ("EDIFIER W820NB", Some("W820NB")),
            ("W820NB双金标版", Some("W820NB Double Gold")),
            ("EDIFIER W820NB Double Gold", Some("W820NB Double Gold")),
            ("EDIFIER W820NB Plus", Some("W820NB Plus")),
            ("EDIFIER W830NB", Some("W830NB")),
            ("EDIFIER W860NB Pro", Some("W860NB PRO")),
            ("EDIFIER Fit900NB", Some("Fit900NB")),
            ("EDIFIER Atom Max", Some("Atom Max")),
            ("漫步者・花再 Evo Pro", Some("花再 Evo Pro")),
            ("EDIFIER FitClip Ultra", Some("FitClip Ultra")),
            ("EDIFIER STAX SPIRIT S3", Some("Stax Spirit S3")),
            // Another model, a renamed device, and the X5 Pro, which the family protocol is for.
            ("Evo Pro", None),
            ("EDIFIER FitClip 2", None),
            ("EDIFIER Atom Max 2.0", None),
            ("EDIFIER W820NB Max", None),
            ("My W820NB", None),
            ("EDIFIER X5 Pro", None),
            ("EDIFIER", None),
            ("", None),
        ] {
            assert_eq!(named(name), model, "{name}");
        }
        assert_eq!(by_name(None), None);
    }

    #[test]
    fn every_model_is_found_by_its_name_and_no_name_is_shared() {
        for model in MODELS {
            assert_eq!(named(model.name), Some(model.name));
            for k in model.keys {
                assert_eq!(key(k), **k);
                assert_eq!(MODELS.iter().filter(|m| m.keys.contains(k)).count(), 1);
            }
        }
    }

    #[test]
    fn everything_settable_has_a_byte() {
        for model in MODELS.iter().chain([&UNKNOWN]) {
            let p = model.protocol;
            if let Some(n) = p.noise {
                for mode in n.modes.settable {
                    assert!(n.payload(*mode).is_some(), "{} {mode:?}", model.name);
                }
            }
            for mode in p.sound_modes.map_or(&[][..], |c| c.settable) {
                assert!(p.sound_modes.unwrap().settable_byte(*mode).is_some());
            }
            for preset in p.equalizer.map_or(&[][..], |c| c.settable) {
                assert!(p.equalizer.unwrap().settable_byte(*preset).is_some());
            }
        }
    }

    // derived-upstream: PairFree 67877f47, `data/edifier/commands.json` (`models`: the service) and `EdifierDevices.kt` L10 and
    // L13 (`V1`, `ENCRYPTED`), from the product list in Edifier Connect 8.5.8. Not seen on a real device.
    #[test]
    fn the_makers_list_says_how_a_model_is_reached_and_framed() {
        use BatterySource::{DeviceState, Percent};
        use ControlLink::{LowEnergy, Serial};
        use Dialect::{V1, V2Plain, V2Xor};
        for (names, link, dialect, battery) in [
            (
                &["WH950NB", "WH700NB", "WH500"][..],
                Serial,
                V2Plain,
                Percent,
            ),
            (
                &[
                    "NeoBuds Pro 2",
                    "X2s",
                    "X3 Lite",
                    "X3 Pro",
                    "X5 Lite",
                    "XS3",
                    "W240TN",
                    "W320TN",
                ],
                Serial,
                V2Plain,
                DeviceState,
            ),
            (
                &["Stax Spirit S3", "Stax Spirit S5"],
                Serial,
                V2Xor,
                Percent,
            ),
            (
                &["Stax Spirit S10", "NeoBuds Planar", "NeoDots", "LolliClip"],
                Serial,
                V2Xor,
                DeviceState,
            ),
            (&["NeoBuds Pro"], Serial, V1, DeviceState),
            (&["W800BT Plus"], LowEnergy, V2Plain, Percent),
        ] {
            for name in names {
                let p = by_name(Some(name)).unwrap().protocol;
                assert_eq!(
                    (p.link, p.dialect, p.battery),
                    (link, dialect, battery),
                    "{name}"
                );
                // FitClip earbuds drop the link when they are asked for noise control, and nobody knows the group of these.
                assert_eq!(p.noise, None, "{name}");
                assert!(!p.has_settings());
            }
        }
    }

    // provenance: derived-doc: the tables are in edifier-fit900nb L142-L153 (Edifier's app) and, for
    // `10` and `1B`, seen live by HyperEars L79-L85 and L121; for `1F` by NeoBuds-Connect
    // MECHANICS.md L80-L90
    #[test]
    fn the_same_byte_means_another_mode_in_another_group() {
        let mode = |model: &str, byte| {
            let noise = by_name(Some(model)).unwrap().protocol.noise.unwrap();
            noise.modes.value(byte)
        };
        assert_eq!(mode("W820NB", 1), Some(NoiseMode::Off));
        assert_eq!(mode("W860NB PRO", 3), Some(NoiseMode::Wind));
        assert_eq!(mode("W860NB PRO", 5), Some(NoiseMode::Off));
        assert_eq!(mode("W830NB", 3), Some(NoiseMode::Broadband));
        assert_eq!(mode("W830NB", 5), Some(NoiseMode::Ambient));
        assert_eq!(mode("NeoBuds Evo", 3), Some(NoiseMode::Light));
        assert_eq!(mode("NeoBuds Evo", 5), Some(NoiseMode::Wind));
        assert_eq!(mode("W820NB Plus", 3), None);
        // Group `20`: PairFree 67877f4 EdifierModeTables.kt L53, from Edifier's app.
        for (byte, is) in [
            (1, NoiseMode::Adaptive),
            (2, NoiseMode::Deep),
            (3, NoiseMode::Comfort),
            (4, NoiseMode::Ambient),
            (5, NoiseMode::Wind),
            (6, NoiseMode::Off),
        ] {
            assert_eq!(mode("NeoBuds Pro 3", byte), Some(is));
        }
        assert_eq!(not_tried("NeoBuds Pro 3"), ["noise control"]);
        assert_eq!(X5_MODES.value(3), Some(NoiseMode::Off));
        assert_eq!(X5_MODES.value(4), None);
    }
}
