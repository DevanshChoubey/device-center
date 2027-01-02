// Names, model numbers and what each model takes are facts from the projects named in
// `docs/huawei-id-audit.md`, which has the evidence of each row. The table is ours.

//! The Huawei and Honor models this app knows, as data.
//!
//! The earbuds list the serial port service, which any maker may use, so the whole Bluetooth name
//! decides, and nothing is sent to a device whose name is not in [`HUAWEI_MODELS`]. The name can be
//! changed by the user, so settings are read and changed only after the earbuds report a model
//! number of the same row.

use dc_core::DeviceClass;

use super::messages::{CancellingLevel, EqPreset};
use crate::model::{DeviceFacts, SPP_UUID};

/// Who made the earbuds. Each maker has its own list of commands (`guard::sent`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maker {
    /// Huawei.
    Huawei,
    /// Honor, which left Huawei in 2020 and has changed the protocol since.
    Honor,
}

/// What is known about a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    /// Frames of this model, recorded by its owner, are published or described byte by byte.
    Recorded,
    /// A project was used on this model; no frames of it are published.
    Used,
    /// Huawei's own app, or two separate sources, say what it answers (`evidence::AGREED`).
    Agreed,
    /// Only its name is known. Nothing is sent to it.
    NameOnly,
}

/// A feature a model may have beside the batteries and the firmware version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// The noise control mode.
    NoiseControl,
    /// The noise cancelling level.
    CancellingLevel,
    /// Which earbuds are worn.
    InEar,
    /// Wearing detection.
    WearDetection,
    /// Low latency.
    LowLatency,
    /// The touch controls of the headphones: on or locked.
    TouchControls,
    /// The equalizer preset.
    Equalizer,
    /// AI awareness: the earbuds go to awareness while you speak.
    AiAwareness,
    /// How long AI awareness lasts after you stop speaking.
    AwarenessTime,
    /// What a double tap does, on each earbud.
    DoubleTap,
    /// What press and hold does.
    Hold,
    /// The noise control modes press and hold steps through.
    HoldModes,
    /// The gestures of Huawei earbuds, each a setting ([`super::gestures`]).
    Gestures,
}

/// The features that are settings.
const SETTINGS: [Feature; 12] = [
    Feature::NoiseControl,
    Feature::CancellingLevel,
    Feature::WearDetection,
    Feature::LowLatency,
    Feature::TouchControls,
    Feature::Equalizer,
    Feature::AiAwareness,
    Feature::AwarenessTime,
    Feature::DoubleTap,
    Feature::Hold,
    Feature::HoldModes,
    Feature::Gestures,
];

/// The second byte of a noise control change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Second {
    /// `FF`: the level that was used last.
    Resume,
    /// The level the earbuds last reported, or the first of the row's levels.
    Level,
    /// `02`: plain awareness.
    Normal,
    /// Honor: the level the earbuds last reported, up to 3.
    Reported,
    /// Honor's Earbuds 3 Pro: the level last reported while noise cancelling was on, with every mode,
    /// off too, or Intelligent. They report 0 in the other modes, and keep whatever byte they are sent.
    Kept,
    /// Honor's app (AI Space): the strength noise cancelling last reported, up to 3, with every mode. Off carries it too, or 0
    /// where none was heard; another mode is refused then.
    InUse,
    /// The X10 Pro: the strength noise cancelling last reported, or 3 ("dynamic") where none was heard (`OpenFreebuds`
    /// `honor_earbuds_x10_pro.py`).
    OrDynamic,
    /// The `FreeLace Pro`: asked both the newer way (`2B 2A`) and the oldest (`2B 05`), and written to in the form that answers,
    /// the newer first: the mode and `FF`, or the mode alone.
    Either,
    /// The oldest models' form: noise control is asked for with `2B 05` and changed with the mode alone, without a second byte.
    Scalar,
}

/// Which byte a noise cancelling level has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Numbering {
    /// Huawei: 0 general, 1 cozy, 2 ultra, 3 dynamic.
    Huawei,
    /// Honor's Earbuds 3 Pro: 0 cozy, 1 moderate, 2 ultra, 3 intelligent.
    HonorFirst,
}

impl Numbering {
    const fn levels(self) -> [CancellingLevel; 4] {
        match self {
            Self::Huawei => [General, Cozy, Ultra, Dynamic],
            Self::HonorFirst => [Cozy, Moderate, Ultra, Intelligent],
        }
    }
}

/// How a model changes its noise control mode. Off is `00 00`, except with [`Second::Kept`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noise {
    /// The byte after noise cancelling.
    pub cancelling: Second,
    /// The byte after awareness; `None` for a model without awareness.
    pub awareness: Option<Second>,
}

/// One model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HuaweiModel {
    /// The name, which is also its Bluetooth name.
    pub name: &'static str,
    /// Its other Bluetooth names.
    pub other_names: &'static [&'static str],
    /// The end of the model number it reports, after the last `-`. Empty when no source has it.
    pub ids: &'static [&'static str],
    /// The model code it reports, where a source has this and not the number.
    pub code: Option<&'static str>,
    /// Who made it.
    pub maker: Maker,
    /// What it is.
    pub class: DeviceClass,
    /// Whether it has one battery instead of left, right and case.
    pub one_battery: bool,
    /// Whether its batteries are asked for as Huawei's old app does, by the first field alone.
    pub old_battery_question: bool,
    /// Whether its charging bytes are known to mean charging.
    pub charging: bool,
    /// What is known about it.
    pub evidence: Evidence,
    /// How the noise control mode is changed.
    pub noise: Option<Noise>,
    /// The noise cancelling levels it takes.
    pub levels: &'static [CancellingLevel],
    /// Which byte each level has.
    pub numbering: Numbering,
    /// The equalizer presets it takes, with their numbers.
    pub presets: &'static [(EqPreset, u8)],
    /// The other features it has, without noise control, its level and the equalizer.
    pub others: &'static [Feature],
    /// Features that are read and never changed, with the reason.
    pub read_only: &'static [(Feature, &'static str)],
    /// Why a feature is left out, where there is more to say than that no source shows it.
    pub why_not: &'static [(Feature, &'static str)],
}

/// Why a feature with no evidence is left out.
pub const UNPROVEN: &str = "no recording of this model shows how it does this";
/// Why nothing is sent to a model.
pub const NAME_ONLY: &str =
    "device-center knows this model by name only; no recording shows what it answers";
/// Why the settings of earbuds that report another model number are left alone.
pub const OTHER_MODEL: &str =
    "the earbuds report a model number that does not belong to their name";

const NO_NOISE_CONTROL: &str = "this model has no noise control";
const LEVELS_DISAGREE: &str = "the sources disagree on what this model's level numbers mean";
const LEVELS_FAILED: &str = "changing the level failed on a real FreeBuds 5i";
const LATENCY_IS_HEAD: &str = "on this model the sources disagree on what this command changes";
const PRESETS_DISAGREE: &str = "the sources disagree on which equalizer presets this model has";
const HONOR_LEVELS: &str = "the sources disagree on what Honor's level numbers mean";
pub(super) const HONOR_WEAR: &str = "the earbuds answer this change and do not make it";
const NO_EQUALIZER: &str = "this model has no equalizer";
const HONOR_SILENT: &str = "these earbuds do not answer this request";

impl HuaweiModel {
    /// Why nothing is sent to this model, if nothing is.
    #[must_use]
    pub const fn nothing_sent(&self) -> Option<&'static str> {
        match self.evidence {
            Evidence::NameOnly => Some(NAME_ONLY),
            Evidence::Recorded | Evidence::Used | Evidence::Agreed => None,
        }
    }

    /// Why `feature` is not read on this model, or `None` when it is.
    #[must_use]
    pub fn lacks(&self, feature: Feature) -> Option<&'static str> {
        let has = match feature {
            Feature::NoiseControl => self.noise.is_some(),
            Feature::CancellingLevel => !self.levels.is_empty(),
            Feature::Equalizer => !self.presets.is_empty(),
            Feature::Gestures => self.gestures().is_some(),
            Feature::InEar
            | Feature::WearDetection
            | Feature::LowLatency
            | Feature::TouchControls
            | Feature::AiAwareness
            | Feature::AwarenessTime
            | Feature::DoubleTap
            | Feature::Hold
            | Feature::HoldModes => self.others.contains(&feature),
        };
        if has {
            return None;
        }
        Some(reason(self.why_not, feature).unwrap_or(UNPROVEN))
    }

    /// Why `feature` is not changed on this model, or `None` when it is.
    #[must_use]
    pub fn never_changes(&self, feature: Feature) -> Option<&'static str> {
        self.lacks(feature)
            .or_else(|| reason(self.read_only, feature))
    }

    /// Whether any setting can be changed.
    #[must_use]
    pub fn has_settings(&self) -> bool {
        SETTINGS
            .into_iter()
            .any(|f| self.never_changes(f).is_none())
    }

    /// Whether a reported model number (`BTFT0013-000141`) is this row's.
    #[must_use]
    pub fn reports(&self, number: &str) -> bool {
        number
            .rsplit_once('-')
            .is_some_and(|(_, id)| self.ids.contains(&id))
    }

    /// Whether a reported model code or number names this row's code: `IRO-T10`, alone or before a `-`.
    #[must_use]
    pub fn has_code(&self, reported: &str) -> bool {
        self.code.is_some_and(|code| {
            reported
                .strip_prefix(code)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
        })
    }

    /// Whether a source has what this model reports about itself, so that it can be checked.
    #[must_use]
    pub const fn can_be_checked(&self) -> bool {
        !self.ids.is_empty() || self.code.is_some()
    }

    /// The level of a byte. One the model does not take is unknown.
    #[must_use]
    pub fn level(&self, byte: u8) -> CancellingLevel {
        self.numbering
            .levels()
            .into_iter()
            .nth(usize::from(byte))
            .filter(|level| self.levels.contains(level))
            .unwrap_or(CancellingLevel::Unknown(byte))
    }

    /// The byte of a level the model takes.
    #[must_use]
    pub fn level_byte(&self, level: CancellingLevel) -> Option<u8> {
        let at = self
            .numbering
            .levels()
            .into_iter()
            .position(|l| l == level)?;
        u8::try_from(at)
            .ok()
            .filter(|_| self.levels.contains(&level))
    }

    /// The preset of a number.
    #[must_use]
    pub fn preset(&self, number: u8) -> EqPreset {
        self.presets
            .iter()
            .find(|(_, n)| *n == number)
            .map_or(EqPreset::Unknown(number), |(p, _)| *p)
    }

    /// The number of a preset; `None` when the model has none.
    #[must_use]
    pub fn preset_number(&self, preset: EqPreset) -> Option<u8> {
        self.presets
            .iter()
            .find(|(p, _)| *p == preset)
            .map(|(_, n)| *n)
    }
}

fn reason(list: &[(Feature, &'static str)], feature: Feature) -> Option<&'static str> {
    list.iter().find(|(f, _)| *f == feature).map(|(_, r)| *r)
}

/// A row that is only a name; the others change what they know.
const fn named(name: &'static str, ids: &'static [&'static str]) -> HuaweiModel {
    HuaweiModel {
        name,
        other_names: &[],
        ids,
        code: None,
        maker: Maker::Huawei,
        class: DeviceClass::Earbuds,
        one_battery: false,
        old_battery_question: false,
        charging: true,
        evidence: Evidence::NameOnly,
        noise: None,
        levels: &[],
        numbering: Numbering::Huawei,
        presets: &[],
        others: &[],
        read_only: &[],
        why_not: &[],
    }
}

/// A Honor row that is only a name.
const fn honor(
    name: &'static str,
    other_names: &'static [&'static str],
    ids: &'static [&'static str],
) -> HuaweiModel {
    HuaweiModel {
        maker: Maker::Honor,
        other_names,
        charging: false,
        ..named(name, ids)
    }
}

use CancellingLevel::{Cozy, Dynamic, General, Intelligent, Moderate, Ultra};
use EqPreset::{Adaptive, Bass, Default, Game, Movie, Podcast, Sport, Treble, Voice};
use Feature::{
    AiAwareness, AwarenessTime, CancellingLevel as Level, DoubleTap, Equalizer, Hold, HoldModes,
    InEar, LowLatency, NoiseControl, TouchControls, WearDetection,
};

const RESUME: Noise = Noise {
    cancelling: Second::Resume,
    awareness: Some(Second::Resume),
};
/// The same without awareness.
const TWO_MODES: Noise = Noise {
    cancelling: Second::Resume,
    awareness: None,
};
/// Models whose captures name the level with every change.
const EXPLICIT: Noise = Noise {
    cancelling: Second::Level,
    awareness: Some(Second::Normal),
};
/// Off and noise cancelling, in the oldest form.
const OLD_TWO: Noise = Noise {
    cancelling: Second::Scalar,
    awareness: None,
};
/// The `FreeLace Pro`: off, noise cancelling and awareness, in the newer form or the oldest.
const EITHER: Noise = Noise {
    cancelling: Second::Either,
    awareness: Some(Second::Either),
};
const ALL_LEVELS: &[CancellingLevel] = &[Dynamic, Cozy, General, Ultra];
const THREE_LEVELS: &[CancellingLevel] = &[Dynamic, Cozy, General];
const FOUR_PRESETS: &[(EqPreset, u8)] = &[(Default, 1), (Bass, 2), (Treble, 3), (Voice, 9)];
const ALL_OTHERS: &[Feature] = &[InEar, WearDetection, LowLatency];
const WORN: &[Feature] = &[InEar, WearDetection];
const OPEN: &[(Feature, &str)] = &[(NoiseControl, NO_NOISE_CONTROL), (Level, NO_NOISE_CONTROL)];

/// The Honor earbuds sold under two names with one model number.
const X5_PRO: HuaweiModel = HuaweiModel {
    evidence: Evidence::Recorded,
    noise: Some(Noise {
        cancelling: Second::Reported,
        awareness: Some(Second::Reported),
    }),
    others: &[WearDetection],
    read_only: &[(WearDetection, HONOR_WEAR)],
    why_not: &[
        (Level, HONOR_LEVELS),
        (LowLatency, HONOR_SILENT),
        (Equalizer, HONOR_SILENT),
    ],
    ..honor(
        "HONOR CHOICE Earbuds X5 Pro",
        &["荣耀亲选耳机 X5 Pro", "荣耀亲选耳机X5 Pro"],
        &["00USFY"],
    )
};

/// Honor earbuds whose noise control is what Honor's app has for them (`PairFree` 67877f4 `data/honor/devices.json`, modes 0, 1
/// and 2; `evidence::AGREED`). Nothing is changed unless they report the app's product id after `00`. The strength is not
/// offered by itself; `noise` is how a change of the mode carries it.
const fn honor_noise(
    name: &'static str,
    other_names: &'static [&'static str],
    ids: &'static [&'static str],
    noise: Noise,
) -> HuaweiModel {
    HuaweiModel {
        evidence: Evidence::Agreed,
        noise: Some(noise),
        ..honor(name, other_names, ids)
    }
}

/// The strength goes with every mode, as Honor's app sends it.
const IN_USE: Noise = Noise {
    cancelling: Second::InUse,
    awareness: Some(Second::InUse),
};
/// The X10 Pro: a strength with noise cancelling, `FF` with awareness.
const X10_PRO: Noise = Noise {
    cancelling: Second::OrDynamic,
    awareness: Some(Second::Resume),
};

/// The other Honor earbuds with frames of their own, recorded with Honor's app (`OpenFreebuds` d362277
/// `test_honor_3_pro.py`), and tried by a second owner (`PairFree` 67877f4 `data/honor/reports`).
const EARBUDS_3_PRO: HuaweiModel = HuaweiModel {
    evidence: Evidence::Recorded,
    code: Some("IRO-T10"),
    charging: true,
    noise: Some(Noise {
        cancelling: Second::Kept,
        awareness: Some(Second::Kept),
    }),
    levels: &[Intelligent, Cozy, Moderate, Ultra],
    numbering: Numbering::HonorFirst,
    others: &[
        InEar,
        WearDetection,
        AiAwareness,
        AwarenessTime,
        DoubleTap,
        Hold,
        HoldModes,
    ],
    why_not: &[(Equalizer, NO_EQUALIZER)],
    ..honor("HONOR Earbuds 3 Pro", &["荣耀Earbuds 3 Pro"], &[])
};

/// Every model.
pub static HUAWEI_MODELS: &[HuaweiModel] = &[
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(Noise {
            cancelling: Second::Resume,
            awareness: None,
        }),
        levels: THREE_LEVELS,
        presets: FOUR_PRESETS,
        others: ALL_OTHERS,
        ..named("HUAWEI FreeBuds 5", &["000141"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(RESUME),
        presets: FOUR_PRESETS,
        others: ALL_OTHERS,
        why_not: &[(Level, LEVELS_FAILED)],
        ..named("HUAWEI FreeBuds 5i", &["00013D", "000145"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(Noise {
            cancelling: Second::Level,
            awareness: None,
        }),
        levels: THREE_LEVELS,
        presets: &[(Default, 0), (Bass, 2), (Treble, 3), (Voice, 9)],
        others: ALL_OTHERS,
        ..named("HUAWEI FreeBuds 6", &["000155", "000161"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(RESUME),
        levels: ALL_LEVELS,
        presets: FOUR_PRESETS,
        others: ALL_OTHERS,
        ..named("HUAWEI FreeBuds 6i", &["000153"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(EXPLICIT),
        levels: THREE_LEVELS,
        presets: &[
            (Default, 5),
            (Voice, 9),
            (Bass, 2),
            (Movie, 13),
            (Podcast, 15),
            (Game, 14),
            (Sport, 16),
        ],
        others: ALL_OTHERS,
        ..named("HUAWEI FreeBuds 7", &["000174"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(RESUME),
        levels: ALL_LEVELS,
        presets: FOUR_PRESETS,
        others: ALL_OTHERS,
        ..named("HUAWEI FreeBuds 7i", &["000163"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(Noise {
            cancelling: Second::Level,
            awareness: None,
        }),
        levels: &[Cozy, General],
        presets: &[(Default, 1), (Bass, 2), (Treble, 3)],
        others: &[WearDetection],
        ..named("HUAWEI FreeBuds 4E", &["000135"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(EXPLICIT),
        levels: ALL_LEVELS,
        presets: &[(Default, 5), (Bass, 2), (Treble, 3), (Voice, 9)],
        others: ALL_OTHERS,
        ..named("HUAWEI FreeBuds Pro 2", &["000131"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(RESUME),
        presets: &[(Default, 5), (Bass, 2), (Treble, 3), (Voice, 9)],
        others: ALL_OTHERS,
        why_not: &[(Level, LEVELS_DISAGREE)],
        ..named("HUAWEI FreeBuds Pro 3", &["000149"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(RESUME),
        levels: ALL_LEVELS,
        presets: &[(Default, 5), (Bass, 2), (Treble, 3), (Voice, 9)],
        others: WORN,
        why_not: &[(LowLatency, LATENCY_IS_HEAD)],
        ..named("HUAWEI FreeBuds Pro 4", &["000157"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(RESUME),
        levels: ALL_LEVELS,
        presets: &[
            (Default, 5),
            (Voice, 9),
            (Bass, 2),
            (Movie, 13),
            (Podcast, 15),
            (Game, 14),
            (Sport, 16),
            (Adaptive, 17),
        ],
        others: ALL_OTHERS,
        ..named("HUAWEI FreeBuds Pro 5", &["00016B", "00016D"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        noise: Some(Noise {
            cancelling: Second::Level,
            awareness: Some(Second::Resume),
        }),
        levels: &[Cozy, Ultra, Dynamic],
        presets: FOUR_PRESETS,
        others: &[LowLatency],
        ..named("HUAWEI FreeBuds SE 4 ANC", &["000169"])
    },
    HuaweiModel {
        evidence: Evidence::Recorded,
        presets: &[(Default, 1), (Sport, 10), (Treble, 3), (Voice, 9)],
        others: &[WearDetection, LowLatency],
        why_not: OPEN,
        ..named("HUAWEI FreeClip 2", &["000167", "000173"])
    },
    HuaweiModel {
        evidence: Evidence::Used,
        noise: Some(RESUME),
        others: WORN,
        ..named("HUAWEI FreeBuds 4i", &["000124"])
    },
    // Changed because of what `evidence::AGREED` names.
    HuaweiModel {
        evidence: Evidence::Used,
        others: &[WearDetection, LowLatency],
        why_not: OPEN,
        ..named("HUAWEI FreeClip", &["00014B"])
    },
    HuaweiModel {
        evidence: Evidence::Used,
        others: &[WearDetection, LowLatency],
        ..named("HUAWEI FreeBuds SE 2", &["000147"])
    },
    HuaweiModel {
        evidence: Evidence::Used,
        one_battery: true,
        noise: Some(RESUME),
        levels: ALL_LEVELS,
        others: &[LowLatency],
        ..named("HUAWEI FreeLace Pro 2", &["00014D"])
    },
    HuaweiModel {
        evidence: Evidence::Agreed,
        presets: &[
            (Default, 1),
            (Sport, 10),
            (Bass, 2),
            (Treble, 3),
            (Voice, 9),
        ],
        others: &[LowLatency],
        ..named("HUAWEI FreeArc", &["00015D"])
    },
    HuaweiModel {
        evidence: Evidence::Agreed,
        others: &[LowLatency],
        ..named("HUAWEI FreeBuds SE 3", &["00015B"])
    },
    HuaweiModel {
        evidence: Evidence::Used,
        others: &[WearDetection],
        ..named("HUAWEI FreeBuds SE", &["00012B"])
    },
    // From Huawei's own app alone.
    HuaweiModel {
        evidence: Evidence::Agreed,
        noise: Some(TWO_MODES),
        levels: &[Cozy, General],
        others: &[WearDetection],
        why_not: &[(Equalizer, PRESETS_DISAGREE)],
        ..named("HUAWEI FreeBuds 4", &["000129"])
    },
    HuaweiModel {
        evidence: Evidence::Agreed,
        other_names: &["HUAWEI FreeBuds Pro 2 +"],
        noise: Some(RESUME),
        levels: ALL_LEVELS,
        others: &[WearDetection, LowLatency],
        ..named("HUAWEI FreeBuds Pro 2+", &["00013F"])
    },
    HuaweiModel {
        evidence: Evidence::Agreed,
        noise: Some(RESUME),
        levels: ALL_LEVELS,
        others: &[LowLatency],
        ..named("HUAWEI FreeBuds SE 5 MAX", &["00017D"])
    },
    // Its fifth sound, 25 for shooter games, has no name here.
    HuaweiModel {
        evidence: Evidence::Agreed,
        noise: Some(RESUME),
        levels: ALL_LEVELS,
        presets: &[(Default, 5), (Bass, 2), (Treble, 3), (Voice, 9)],
        others: &[WearDetection, LowLatency],
        ..named("HUAWEI FreeBuds Neo", &["000175"])
    },
    HuaweiModel {
        evidence: Evidence::Agreed,
        noise: Some(TWO_MODES),
        levels: &[Cozy, General],
        others: &[WearDetection],
        ..named("HUAWEI FreeBuds Lipstick", &["00012A"])
    },
    HuaweiModel {
        evidence: Evidence::Agreed,
        noise: Some(TWO_MODES),
        levels: THREE_LEVELS,
        others: &[WearDetection, LowLatency],
        ..named("HUAWEI FreeBuds Lipstick 2", &["000151"])
    },
    // Read only: the batteries and the firmware version.
    HuaweiModel {
        evidence: Evidence::Used,
        ..named("HUAWEI FreeBuds Pro", &["00003C"])
    },
    HuaweiModel {
        evidence: Evidence::Used,
        class: DeviceClass::Headphones,
        one_battery: true,
        others: &[TouchControls],
        ..named("HUAWEI FreeBuds Studio", &["00003B"])
    },
    HuaweiModel {
        evidence: Evidence::Used,
        one_battery: true,
        noise: Some(EITHER),
        ..named("HUAWEI FreeLace Pro", &["000117"])
    },
    HuaweiModel {
        evidence: Evidence::Agreed,
        other_names: &["FreeBuds 3"],
        noise: Some(OLD_TWO),
        ..named("HUAWEI FreeBuds 3", &["000027"])
    },
    HuaweiModel {
        evidence: Evidence::Agreed,
        old_battery_question: true,
        ..named("HUAWEI FreeBuds 3i", &["000039"])
    },
    // Known by name only.
    HuaweiModel {
        one_battery: true,
        ..named("HUAWEI FreeLace", &[])
    },
    X5_PRO,
    HuaweiModel {
        name: "HONOR CHOICE Earbuds X5s Pro",
        other_names: &["荣耀亲选耳机 X5s Pro", "荣耀亲选耳机X5s Pro"],
        ..X5_PRO
    },
    honor_noise("HONOR Earbuds 4", &[], &["00JK29"], IN_USE),
    honor("HONOR CHOICE Earbuds X5", &["荣耀亲选耳机 X5"], &[]),
    honor("HONOR Earbuds 2", &[], &[]),
    honor_noise("HONOR Earbuds 2 SE", &[], &["00L003"], IN_USE),
    honor_noise("HONOR Earbuds 2 Lite", &[], &["00L003"], IN_USE),
    EARBUDS_3_PRO,
    honor_noise("HONOR Earbuds S2", &["荣耀Earbuds S2"], &["00XBSG"], RESUME),
    honor_noise(
        "HONOR Earbuds X10 Pro",
        &["荣耀Earbuds X10 Pro"],
        &["00T19C"],
        X10_PRO,
    ),
    honor_noise("HONOR Earbuds X9", &[], &["00JJBK"], IN_USE),
    HuaweiModel {
        evidence: Evidence::Agreed,
        old_battery_question: true,
        ..honor("HONOR FlyPods 3", &[], &[])
    },
    HuaweiModel {
        evidence: Evidence::Agreed,
        old_battery_question: true,
        ..honor("HONOR Magic Earbuds", &[], &[])
    },
];

/// The presets of `OpenFreebuds` for the models below (`handler/config_eq` `KNOWN_BUILT_IN_PRESETS`, `driver/per_model/buds_se_2.py`
/// L17-L22, eeac9cd): the numbers and meanings that Huawei's app has for other models.
const TRIED_PRESETS: &[(EqPreset, u8)] = &[(Default, 1), (Bass, 2), (Treble, 3), (Voice, 9)];

/// The models whose equalizer a person may try (`crate::buds_trial`).
static TRIED: &[HuaweiModel] = &[
    HuaweiModel {
        evidence: Evidence::Used,
        presets: TRIED_PRESETS,
        others: &[WearDetection, LowLatency],
        ..named("HUAWEI FreeBuds SE 2", &["000147"])
    },
    HuaweiModel {
        evidence: Evidence::Used,
        one_battery: true,
        noise: Some(RESUME),
        levels: ALL_LEVELS,
        presets: TRIED_PRESETS,
        others: &[LowLatency],
        ..named("HUAWEI FreeLace Pro 2", &["00014D"])
    },
];

/// The row of the model with this name: the one everybody has, or the one a trial uses.
#[must_use]
pub fn row(name: &str, tried: bool) -> Option<&'static HuaweiModel> {
    let rows = if tried { TRIED } else { HUAWEI_MODELS };
    rows.iter().find(|m| m.name == name)
}

/// Recognises a Huawei or Honor device: the serial port service and one of the table's names, whole.
#[must_use]
pub fn match_huawei(facts: &DeviceFacts<'_>) -> Option<&'static HuaweiModel> {
    let name = facts.name?.trim();
    if !facts.uuids.contains(&SPP_UUID) {
        return None;
    }
    model_by_name(name)
}

/// The model with this Bluetooth name.
#[must_use]
pub fn model_by_name(name: &str) -> Option<&'static HuaweiModel> {
    HUAWEI_MODELS
        .iter()
        .find(|m| m.name == name || m.other_names.contains(&name))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::evidence::{self, AGREED, What, agreed};
    use super::Feature::Gestures;
    use super::*;

    fn recognise(name: Option<&str>, spp: bool) -> Option<&'static str> {
        let uuids: &[_] = if spp { &[SPP_UUID] } else { &[] };
        match_huawei(&DeviceFacts {
            name,
            modalias: None,
            uuids,
        })
        .map(|m| m.name)
    }

    // provenance: derived-doc: melianmiko/OpenFreebuds d2b4905 openfreebuds/driver/constants.py
    // (DEVICE_TO_DRIVER_MAP) and librebuds c7b0833 profiles/*.json (`btName`)
    #[test]
    fn only_a_whole_name_with_the_serial_port_is_recognised() {
        assert_eq!(
            recognise(Some("HUAWEI FreeBuds 5"), true),
            Some("HUAWEI FreeBuds 5")
        );
        assert_eq!(
            recognise(Some("FreeBuds 3"), true),
            Some("HUAWEI FreeBuds 3")
        );
        assert_eq!(
            recognise(Some("荣耀亲选耳机 X5s Pro"), true),
            Some("HONOR CHOICE Earbuds X5s Pro")
        );
        for (name, spp) in [
            (None, true),
            (Some("HUAWEI FreeBuds 5"), false),
            (Some("HUAWEI FreeBuds 5 Tom"), true),
            (Some("HUAWEI WATCH GT 5"), true),
            (Some("HONOR 200"), true),
            (Some("FreeBuds"), true),
        ] {
            assert_eq!(recognise(name, spp), None, "{name:?}");
        }
    }

    #[test]
    fn names_and_model_numbers_belong_to_one_row() {
        let mut names = HashSet::new();
        let mut ids = HashSet::new();
        for m in HUAWEI_MODELS {
            assert!(names.insert(m.name), "{}", m.name);
            for name in m.other_names {
                assert!(names.insert(name), "{name}");
            }
            for id in m.ids {
                // The X5 Pro and the X5s Pro are the same earbuds, and Honor's app has one product for the 2 SE and the 2 Lite.
                assert!(ids.insert(id) || ["00USFY", "00L003"].contains(id), "{id}");
            }
        }
    }

    // provenance: observed by others: the model numbers in the info replies of librebuds c7b0833
    // (FreeBuds 5) and MrFrederic/MFBuds e5aaee3 (X5 Pro)
    #[test]
    fn a_reported_model_number_must_be_the_rows() {
        let model = model_by_name("HUAWEI FreeBuds 5").unwrap();
        assert!(model.reports("BTFT0013-000141"));
        assert!(!model.reports("BTFT0019-000153"));
        assert!(!model.reports("000141"));
        assert!(
            model_by_name("HONOR CHOICE Earbuds X5 Pro")
                .unwrap()
                .reports("BTV-ME10-00USFY")
        );
    }

    // Nothing is changed on a model whose number cannot be checked, or on one without frames of its
    // own, except where Huawei's own app or two separate sources give the change for this very model
    // (`evidence`), and on the FreeBuds 4i, whose owner described its frames (docs/huawei-id-audit.md).
    #[test]
    fn a_model_that_takes_changes_has_evidence_and_a_number() {
        for m in HUAWEI_MODELS.iter().filter(|m| m.has_settings()) {
            assert!(m.can_be_checked(), "{}", m.name);
            let changed = SETTINGS
                .into_iter()
                .filter(|f| m.never_changes(*f).is_none());
            for feature in changed {
                assert!(
                    m.evidence == Evidence::Recorded
                        || agreed(m.name, What::Has(feature)).is_some()
                        // Huawei's own list, a line for each (`gestures::GESTURES`).
                        || feature == Gestures && m.gestures().is_some()
                        || m.name == "HUAWEI FreeBuds 4i",
                    "{} {feature:?}",
                    m.name
                );
            }
        }
        let settable: Vec<&str> = HUAWEI_MODELS
            .iter()
            .filter(|m| m.maker == Maker::Honor && m.has_settings())
            .map(|m| m.name)
            .collect();
        assert_eq!(
            settable,
            [
                "HONOR CHOICE Earbuds X5 Pro",
                "HONOR CHOICE Earbuds X5s Pro",
                "HONOR Earbuds 4",
                "HONOR Earbuds 2 SE",
                "HONOR Earbuds 2 Lite",
                "HONOR Earbuds 3 Pro",
                "HONOR Earbuds S2",
                "HONOR Earbuds X10 Pro",
                "HONOR Earbuds X9"
            ]
        );
    }

    // provenance: derived-doc: PairFree 67877f4 docs/honor/PROTOCOL.md L33-L41 and
    // data/honor/devices.json, product L001 (Honor AI Space 10.63.11.300); OpenFreebuds d362277
    // honor_earbuds_3_pro.py and test_honor_3_pro.py
    #[test]
    fn the_earbuds_3_pro_have_what_their_app_has() {
        let m = model_by_name("HONOR Earbuds 3 Pro").unwrap();
        for (byte, level) in [(0, Cozy), (1, Moderate), (2, Ultra), (3, Intelligent)] {
            assert_eq!(m.level(byte), level);
            assert_eq!(m.level_byte(level), Some(byte));
        }
        assert_eq!(m.level(4), CancellingLevel::Unknown(4));
        assert_eq!(m.level_byte(General), None);
        for feature in SETTINGS {
            let open = !matches!(feature, Equalizer | LowLatency | TouchControls | Gestures);
            assert_eq!(m.never_changes(feature).is_none(), open, "{feature:?}");
        }
        for (reported, same) in [
            ("IRO-T10", true),
            ("IRO-T10-00L001", true),
            ("IRO-T100", false),
            ("BTV-ME10-00USFY", false),
        ] {
            assert_eq!(m.has_code(reported), same, "{reported}");
        }
    }

    // Huawei's numbers stay what they were, and no other row has what only the 3 Pro was seen with.
    #[test]
    fn a_level_has_the_byte_of_its_model() {
        let m = model_by_name("HUAWEI FreeBuds 6i").unwrap();
        for (byte, level) in [(0, General), (1, Cozy), (2, Ultra), (3, Dynamic)] {
            assert_eq!(m.level(byte), level);
            assert_eq!(m.level_byte(level), Some(byte));
        }
        let five = model_by_name("HUAWEI FreeBuds 5").unwrap();
        assert_eq!(five.level(2), CancellingLevel::Unknown(2));
        assert_eq!(five.level_byte(Ultra), None);
        for m in HUAWEI_MODELS.iter().filter(|m| m.code.is_none()) {
            for feature in [AiAwareness, AwarenessTime, DoubleTap, Hold, HoldModes] {
                assert!(m.lacks(feature).is_some(), "{} {feature:?}", m.name);
            }
        }
    }

    #[test]
    fn every_feature_left_out_has_a_reason() {
        let pro3 = model_by_name("HUAWEI FreeBuds Pro 3").unwrap();
        assert_eq!(pro3.lacks(Feature::NoiseControl), None);
        assert_eq!(pro3.lacks(Feature::CancellingLevel), Some(LEVELS_DISAGREE));
        let x5 = model_by_name("HONOR CHOICE Earbuds X5 Pro").unwrap();
        assert_eq!(x5.lacks(Feature::WearDetection), None);
        assert_eq!(x5.never_changes(Feature::WearDetection), Some(HONOR_WEAR));
        let pro = model_by_name("HUAWEI FreeBuds Pro").unwrap();
        assert_eq!(pro.lacks(Feature::NoiseControl), Some(UNPROVEN));
        assert!(!pro.has_settings());
        assert_eq!(pro.nothing_sent(), None);
        let four = model_by_name("HUAWEI FreeLace").unwrap();
        assert_eq!(four.nothing_sent(), Some(NAME_ONLY));
    }

    // Each entry of the evidence table is a row or a feature of the model table, once, and rests on
    // something official or on two separate sources: the owner's rule of 2026-12-25.
    #[test]
    fn what_the_evidence_table_names_is_what_the_table_offers() {
        for (i, a) in AGREED.iter().enumerate() {
            assert_eq!(a.basis.lacks(a.command), None, "{} {:?}", a.model, a.what);
            let twice = |b: &evidence::Agreed| b.model == a.model && b.what == a.what;
            assert!(!AGREED.iter().skip(i + 1).any(twice), "{}", a.model);
            let m = model_by_name(a.model).unwrap();
            assert_eq!(m.name, a.model);
            let honor = a.what == What::Batteries
                || a.model == "HONOR Earbuds 3 Pro"
                || a.what == What::Has(NoiseControl) && m.maker == Maker::Honor;
            assert!(m.maker == Maker::Huawei || honor);
            assert_eq!(m.nothing_sent(), None, "{}", a.model);
            match a.what {
                What::Batteries => assert_eq!(m.evidence, Evidence::Agreed, "{}", a.model),
                What::Has(feature) => assert_eq!(m.never_changes(feature), None, "{}", a.model),
            }
        }
        for m in HUAWEI_MODELS
            .iter()
            .filter(|m| m.evidence == Evidence::Agreed)
        {
            assert!(agreed(m.name, What::Batteries).is_some(), "{}", m.name);
        }
    }

    // provenance: derived-doc: the pages and tables named in `evidence`, read again 2026-12-25
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "one check per row"
    )]
    #[test]
    fn the_rows_without_frames_of_their_own() {
        let row = |name: &str| *model_by_name(name).unwrap();
        for name in ["HONOR FlyPods 3", "HONOR Magic Earbuds"] {
            assert!(!row(name).has_settings(), "{name}");
        }
        assert!(row("HUAWEI FreeBuds SE 3").reports("BTFT0016-00015B"));
        let presets = |name| row(name).presets.to_vec();
        assert_eq!(presets("HUAWEI FreeBuds 5i"), FOUR_PRESETS);
        assert_eq!(
            presets("HUAWEI FreeBuds Pro 3"),
            [(Default, 5), (Bass, 2), (Treble, 3), (Voice, 9)]
        );
        assert_eq!(
            presets("HUAWEI FreeArc"),
            [
                (Default, 1),
                (Sport, 10),
                (Bass, 2),
                (Treble, 3),
                (Voice, 9)
            ]
        );
        let changed = |name| {
            let m = row(name);
            SETTINGS
                .into_iter()
                .filter(|f| m.never_changes(*f).is_none())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            changed("HUAWEI FreeBuds SE 2"),
            [WearDetection, LowLatency, Gestures]
        );
        assert_eq!(changed("HUAWEI FreeBuds SE"), [WearDetection, Gestures]);
        assert_eq!(changed("HUAWEI FreeBuds SE 3"), [LowLatency, Gestures]);
        assert_eq!(
            changed("HUAWEI FreeBuds 4"),
            [NoiseControl, Level, WearDetection, Gestures]
        );
        assert_eq!(
            changed("HUAWEI FreeBuds Pro 2+"),
            [NoiseControl, Level, WearDetection, LowLatency, Gestures]
        );
        assert_eq!(
            changed("HUAWEI FreeBuds SE 5 MAX"),
            [NoiseControl, Level, LowLatency, Gestures]
        );
        assert_eq!(
            changed("HUAWEI FreeBuds Neo"),
            [
                NoiseControl,
                Level,
                WearDetection,
                LowLatency,
                Equalizer,
                Gestures
            ]
        );
        assert_eq!(
            changed("HUAWEI FreeBuds Lipstick"),
            [NoiseControl, Level, WearDetection, Gestures]
        );
        assert_eq!(
            changed("HUAWEI FreeBuds Lipstick 2"),
            [NoiseControl, Level, WearDetection, LowLatency, Gestures]
        );
        // The app gives awareness to neither of these three, and ultra to none of them.
        for name in [
            "HUAWEI FreeBuds 4",
            "HUAWEI FreeBuds Lipstick",
            "HUAWEI FreeBuds Lipstick 2",
        ] {
            let m = row(name);
            assert_eq!(m.noise.map(|n| n.awareness), Some(None), "{name}");
            assert!(!m.levels.contains(&Ultra), "{name}");
        }
        assert_eq!(
            row("HUAWEI FreeBuds 4").lacks(Equalizer),
            Some(PRESETS_DISAGREE)
        );
        assert_eq!(
            presets("HUAWEI FreeBuds Neo"),
            presets("HUAWEI FreeBuds Pro 3")
        );
        assert_eq!(
            changed("HUAWEI FreeClip"),
            [WearDetection, LowLatency, Gestures]
        );
        assert_eq!(changed("HUAWEI FreeArc"), [LowLatency, Equalizer, Gestures]);
        assert_eq!(
            changed("HUAWEI FreeLace Pro 2"),
            [NoiseControl, Level, LowLatency, Gestures]
        );
        // Since 2027-01-01 noise control of these two, in the oldest form, from Huawei's own app (`evidence`).
        assert_eq!(changed("HUAWEI FreeLace Pro"), [NoiseControl]);
        assert_eq!(changed("HUAWEI FreeBuds 3"), [NoiseControl]);
    }
}
