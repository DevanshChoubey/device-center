// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBudsConfig.js (model list order
// :36-69), deviceConfigs/*.js and RedmiTemplate.js (EQ codes :132-148), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Xiaomi and Redmi model table: ids, parts and capability flags.
//!
//! This file is one coherent table of cases (rule C7 exception for a capability table), so it
//! stays in one piece even though it is long.

use dc_core::Part;

/// A device value that keeps its raw byte when the model's table does not know it (rule A3).
pub trait Open: Copy + PartialEq + 'static {
    /// The value for a raw byte that is in no table.
    fn unknown(raw: u8) -> Self;
}

/// An ordered table of `(wire byte, value)` pairs, in upstream's order (the order `dc` lists).
#[derive(Debug, PartialEq, Eq)]
pub struct CodeTable<T: 'static>(pub &'static [(u8, T)]);

impl<T: 'static> Clone for CodeTable<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for CodeTable<T> {}

impl<T: Open> CodeTable<T> {
    /// The value for `raw`, or `Unknown(raw)` when the table lacks it.
    pub fn value(&self, raw: u8) -> T {
        self.0
            .iter()
            .find(|(code, _)| *code == raw)
            .map_or_else(|| T::unknown(raw), |(_, v)| *v)
    }

    /// The wire byte for `value`; `None` when the table lacks it (and for `Unknown`).
    pub fn raw(&self, value: T) -> Option<u8> {
        self.0.iter().find(|(_, v)| *v == value).map(|(c, _)| *c)
    }

    /// True when the table has no entry.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// True when `value` is in the table.
    pub fn contains(&self, value: T) -> bool {
        self.raw(value).is_some()
    }

    /// The values in table order.
    pub fn values(&self) -> impl Iterator<Item = T> + '_ {
        self.0.iter().map(|(_, v)| *v)
    }
}

macro_rules! open_enum {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($(#[$vm])* $v,)+
            /// A byte the model's table does not list.
            Unknown(u8),
        }
        impl Open for $name {
            fn unknown(raw: u8) -> Self {
                Self::Unknown(raw)
            }
        }
    };
}

open_enum!(
    /// Noise control mode (`noiseControl`).
    NoiseMode {
        /// Off.
        Off,
        /// Noise cancelling.
        NoiseCancelling,
        /// Transparency.
        Transparency,
    }
);

open_enum!(
    /// Named noise-cancelling strength (`noiseCancellationStrength`).
    NcLevel {
        /// Low.
        Low,
        /// Mid.
        Mid,
        /// High.
        High,
        /// Adaptive.
        Adaptive,
    }
);

open_enum!(
    /// Transparency strength (`transparencyStrength`).
    TransparencyLevel {
        /// Regular.
        Regular,
        /// Voice boost.
        Voice,
        /// Ambient.
        Ambient,
    }
);

open_enum!(
    /// EQ preset (`RedmiTemplate.js:132-148`; every config uses these codes).
    XiaomiEq {
        /// Standard.
        Standard,
        /// Voice.
        Voice,
        /// Bass.
        Bass,
        /// Treble.
        Treble,
        /// Boost volume.
        BoostVolume,
        /// Custom ten-band curve.
        Custom,
        /// Classic.
        Classic,
        /// Legendary.
        Legendary,
        /// Soothing boost.
        SoothingBoost,
        /// Harman.
        Harman,
        /// Harman master.
        HarmanMaster,
        /// Standard 2.
        Standard2,
        /// Outdoor.
        Outdoor,
        /// Underwater.
        Underwater,
        /// Balanced.
        Balanced,
    }
);

open_enum!(
    /// What a gesture does. The byte is per model and kind, so there is no global code.
    GestureAction {
        /// No action.
        NoAction,
        /// Play or pause.
        PlayPause,
        /// Previous track.
        SkipBack,
        /// Next track.
        SkipForward,
        /// Volume up.
        VolumeUp,
        /// Volume down.
        VolumeDown,
        /// Game mode.
        GameMode,
        /// Take a photo.
        TakePhoto,
        /// Voice assistant.
        VoiceAssistant,
        /// Cycle noise control.
        NoiseControl,
        /// Change volume (swipe).
        ChangeVolume,
    }
);

open_enum!(
    /// Immersive-sound scene (`spatialAudioScenes`).
    SpatialScene {
        /// Standard.
        Standard,
        /// Music.
        Music,
        /// Video.
        Video,
        /// Game.
        Game,
        /// Audiobooks.
        Audiobooks,
    }
);

/// Which gesture a setting belongs to (`gestureTypes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureKind {
    /// Single tap (wire type 04).
    Single,
    /// Double tap (01).
    Double,
    /// Triple tap (02).
    Triple,
    /// Touch and hold (03).
    Hold,
    /// Swipe (05).
    Swipe,
}

impl GestureKind {
    /// The wire type byte.
    pub fn wire(self) -> u8 {
        match self {
            GestureKind::Single => 0x04,
            GestureKind::Double => 0x01,
            GestureKind::Triple => 0x02,
            GestureKind::Hold => 0x03,
            GestureKind::Swipe => 0x05,
        }
    }

    /// The kind for a wire type byte; `None` for an unlisted one.
    pub fn from_wire(raw: u8) -> Option<Self> {
        [
            GestureKind::Single,
            GestureKind::Double,
            GestureKind::Triple,
            GestureKind::Hold,
            GestureKind::Swipe,
        ]
        .into_iter()
        .find(|k| k.wire() == raw)
    }
}

/// Noise-cancelling strength style (`noiseCancellationStrength` vs `ancLevel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NcStrength {
    /// The model has no strength.
    None,
    /// Named levels.
    Named(CodeTable<NcLevel>),
    /// A level from 0 to `max`.
    Level {
        /// Highest level (`ancLevel`).
        max: u8,
    },
}

/// Immersive sound support (`immersiveSound`, `headTracking`, `spatialAudioScenes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Immersive {
    /// None.
    None,
    /// An on/off switch (config `4F`).
    Plain,
    /// A state with head tracking (config `1D`) and optional scenes (`36`).
    HeadTracking {
        /// The scenes, when the model has them.
        scenes: Option<CodeTable<SpatialScene>>,
    },
}

/// One gesture kind with its action table.
pub type GestureEntry = (GestureKind, CodeTable<GestureAction>);

/// What a model does, one field per upstream flag the 32 configs run.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per upstream capability flag; a capability table is data (rule A10)"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XiaomiCaps {
    /// `noiseControl`; empty means none.
    pub noise_modes: CodeTable<NoiseMode>,
    /// `noiseCancellationStrength` or `ancLevel`.
    pub nc_strength: NcStrength,
    /// `transparencyStrength`; empty means none.
    pub transparency: CodeTable<TransparencyLevel>,
    /// `adaptiveNcSwitch`.
    pub adaptive_nc: bool,
    /// `eqPreset`; empty means none.
    pub eq: CodeTable<XiaomiEq>,
    /// `gestureOptions.gestures`, in upstream's kind order.
    pub gestures: &'static [GestureEntry],
    /// `gestureOptions.noiseControlModes`: the touch-and-hold noise-control cycle.
    pub noise_cycle: bool,
    /// `autoAnswer`.
    pub auto_answer: bool,
    /// `dualConnection`.
    pub dual_connection: bool,
    /// `adaptiveSound`.
    pub adaptive_sound: bool,
    /// `lowLatencyMode`.
    pub low_latency: bool,
    /// `inEarDetection`.
    pub in_ear: bool,
    /// `immersiveSound`, `headTracking`.
    pub immersive: Immersive,
}

impl XiaomiCaps {
    /// A model that upstream runs only for battery and firmware.
    pub const BATTERY_ONLY: XiaomiCaps = XiaomiCaps {
        noise_modes: CodeTable(&[]),
        nc_strength: NcStrength::None,
        transparency: CodeTable(&[]),
        adaptive_nc: false,
        eq: CodeTable(&[]),
        gestures: &[],
        noise_cycle: false,
        auto_answer: false,
        dual_connection: false,
        adaptive_sound: false,
        low_latency: false,
        in_ear: false,
        immersive: Immersive::None,
    };

    /// True when the EQ has a custom ten-band curve.
    pub fn custom_eq(&self) -> bool {
        self.eq.contains(XiaomiEq::Custom)
    }

    /// The action table for one gesture kind, when the model has it.
    pub fn gesture(&self, kind: GestureKind) -> Option<CodeTable<GestureAction>> {
        self.gestures
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, t)| *t)
    }
}

/// One Xiaomi or Redmi model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XiaomiModel {
    /// Display name without a repeated "Xiaomi " (plan call 9).
    pub name: &'static str,
    /// USB vendor ids the model reports.
    pub vid: &'static [u16],
    /// Product ids the model reports.
    pub pids: &'static [u16],
    /// The parts whose battery it reports.
    pub parts: &'static [Part],
    /// What it does.
    pub caps: XiaomiCaps,
}

const LRC: &[Part] = &[Part::Left, Part::Right, Part::Case];
const L_ONLY: &[Part] = &[Part::Left];

use GestureAction as A;

const fn plain(name: &'static str, vid: &'static [u16], pids: &'static [u16]) -> XiaomiModel {
    XiaomiModel {
        name,
        vid,
        pids,
        parts: LRC,
        caps: XiaomiCaps::BATTERY_ONLY,
    }
}

const MODES: CodeTable<NoiseMode> = CodeTable(&[
    (0x00, NoiseMode::Off),
    (0x01, NoiseMode::NoiseCancelling),
    (0x02, NoiseMode::Transparency),
]);
const NC_3PRO: CodeTable<NcLevel> = CodeTable(&[
    (0x01, NcLevel::Low),
    (0x00, NcLevel::Mid),
    (0x02, NcLevel::High),
    (0x03, NcLevel::Adaptive),
]);
const NC_5PRO: CodeTable<NcLevel> = CodeTable(&[
    (0x01, NcLevel::Low),
    (0x00, NcLevel::Mid),
    (0x02, NcLevel::High),
]);
const TR_2: CodeTable<TransparencyLevel> = CodeTable(&[
    (0x00, TransparencyLevel::Regular),
    (0x01, TransparencyLevel::Voice),
]);
const TR_3: CodeTable<TransparencyLevel> = CodeTable(&[
    (0x00, TransparencyLevel::Regular),
    (0x01, TransparencyLevel::Voice),
    (0x02, TransparencyLevel::Ambient),
]);
const EQ_CUSTOM: CodeTable<XiaomiEq> = CodeTable(&[
    (0x00, XiaomiEq::Standard),
    (0x06, XiaomiEq::Treble),
    (0x05, XiaomiEq::Bass),
    (0x01, XiaomiEq::Voice),
    (0x0A, XiaomiEq::Custom),
]);
const EQ_PLAY: CodeTable<XiaomiEq> = CodeTable(&[
    (0x00, XiaomiEq::Standard),
    (0x06, XiaomiEq::Treble),
    (0x05, XiaomiEq::Bass),
    (0x01, XiaomiEq::Voice),
    (0x07, XiaomiEq::BoostVolume),
]);
const EQ_LITE: CodeTable<XiaomiEq> = CodeTable(&[
    (0x00, XiaomiEq::Standard),
    (0x06, XiaomiEq::Treble),
    (0x05, XiaomiEq::Bass),
    (0x01, XiaomiEq::Voice),
    (0x07, XiaomiEq::BoostVolume),
    (0x0A, XiaomiEq::Custom),
]);
const SCENES: CodeTable<SpatialScene> = CodeTable(&[
    (0x01, SpatialScene::Standard),
    (0x02, SpatialScene::Music),
    (0x03, SpatialScene::Video),
    (0x04, SpatialScene::Game),
    (0x05, SpatialScene::Audiobooks),
]);

/// Single and triple taps on the Pro models (with "no action" 08).
const TAP_NONE: CodeTable<A> = CodeTable(&[
    (0x08, A::NoAction),
    (0x01, A::PlayPause),
    (0x02, A::SkipBack),
    (0x03, A::SkipForward),
    (0x04, A::VolumeUp),
    (0x05, A::VolumeDown),
]);
/// Double tap on the Pro models (no "no action").
const TAP_DOUBLE: CodeTable<A> = CodeTable(&[
    (0x01, A::PlayPause),
    (0x02, A::SkipBack),
    (0x03, A::SkipForward),
    (0x04, A::VolumeUp),
    (0x05, A::VolumeDown),
]);
const HOLD_NC: CodeTable<A> = CodeTable(&[(0x08, A::VoiceAssistant), (0x06, A::NoiseControl)]);
const SWIPE: CodeTable<A> = CodeTable(&[(0x00, A::NoAction), (0x0B, A::ChangeVolume)]);

const GESTURES_3PRO: &[GestureEntry] = &[
    (
        GestureKind::Double,
        CodeTable(&[
            (0x01, A::PlayPause),
            (0x02, A::SkipBack),
            (0x03, A::SkipForward),
        ]),
    ),
    (
        GestureKind::Triple,
        CodeTable(&[
            (0x02, A::SkipBack),
            (0x03, A::SkipForward),
            (0x04, A::VolumeUp),
            (0x05, A::VolumeDown),
        ]),
    ),
    (GestureKind::Hold, HOLD_NC),
];
const GESTURES_5PRO: &[GestureEntry] = &[
    (GestureKind::Single, TAP_NONE),
    (GestureKind::Double, TAP_DOUBLE),
    (GestureKind::Triple, TAP_NONE),
    (GestureKind::Hold, HOLD_NC),
];
const GESTURES_6PRO: &[GestureEntry] = &[
    (GestureKind::Single, TAP_NONE),
    (GestureKind::Double, TAP_DOUBLE),
    (GestureKind::Triple, TAP_NONE),
    (GestureKind::Hold, HOLD_NC),
    (GestureKind::Swipe, SWIPE),
];
const PLAY_TAP: CodeTable<A> = CodeTable(&[
    (0x08, A::NoAction),
    (0x01, A::PlayPause),
    (0x02, A::SkipBack),
    (0x03, A::SkipForward),
    (0x04, A::VolumeUp),
    (0x05, A::VolumeDown),
    (0x00, A::VoiceAssistant),
]);
const GESTURES_PLAY: &[GestureEntry] = &[
    (GestureKind::Single, PLAY_TAP),
    (GestureKind::Double, PLAY_TAP),
    (GestureKind::Triple, PLAY_TAP),
    (
        GestureKind::Hold,
        CodeTable(&[
            (0x00, A::NoAction),
            (0x08, A::VoiceAssistant),
            (0x09, A::TakePhoto),
            (0x01, A::PlayPause),
            (0x02, A::SkipBack),
            (0x03, A::SkipForward),
            (0x04, A::VolumeUp),
            (0x05, A::VolumeDown),
        ]),
    ),
];
const GESTURES_8LITE: &[GestureEntry] = &[
    (
        GestureKind::Single,
        CodeTable(&[
            (0x08, A::NoAction),
            (0x01, A::PlayPause),
            (0x02, A::SkipBack),
            (0x03, A::SkipForward),
            (0x04, A::VolumeUp),
            (0x05, A::VolumeDown),
            (0x09, A::TakePhoto),
        ]),
    ),
    (GestureKind::Double, TAP_NONE),
    (GestureKind::Triple, TAP_NONE),
    (
        GestureKind::Hold,
        CodeTable(&[
            (0x00, A::NoAction),
            (0x08, A::VoiceAssistant),
            (0x06, A::NoiseControl),
        ]),
    ),
];

/// `RedmiBuds3Pro.js`.
const CAPS_3PRO: XiaomiCaps = XiaomiCaps {
    noise_modes: MODES,
    nc_strength: NcStrength::Named(NC_3PRO),
    transparency: TR_2,
    gestures: GESTURES_3PRO,
    noise_cycle: true,
    auto_answer: true,
    dual_connection: true,
    in_ear: true,
    ..XiaomiCaps::BATTERY_ONLY
};
/// `RedmiBuds5Pro.js`.
const CAPS_5PRO: XiaomiCaps = XiaomiCaps {
    noise_modes: MODES,
    nc_strength: NcStrength::Named(NC_5PRO),
    transparency: TR_3,
    adaptive_nc: true,
    eq: EQ_CUSTOM,
    gestures: GESTURES_5PRO,
    noise_cycle: true,
    auto_answer: true,
    dual_connection: true,
    adaptive_sound: true,
    low_latency: true,
    in_ear: true,
    immersive: Immersive::Plain,
};
/// `RedmiBuds6Play.js`.
const CAPS_PLAY: XiaomiCaps = XiaomiCaps {
    eq: EQ_PLAY,
    gestures: GESTURES_PLAY,
    low_latency: true,
    ..XiaomiCaps::BATTERY_ONLY
};
/// `RedmiBuds6Pro.js`.
const CAPS_6PRO: XiaomiCaps = XiaomiCaps {
    noise_modes: MODES,
    nc_strength: NcStrength::Level { max: 20 },
    transparency: TR_3,
    adaptive_nc: true,
    eq: EQ_CUSTOM,
    gestures: GESTURES_6PRO,
    noise_cycle: true,
    auto_answer: true,
    dual_connection: true,
    adaptive_sound: true,
    low_latency: true,
    in_ear: true,
    immersive: Immersive::HeadTracking {
        scenes: Some(SCENES),
    },
};
/// `RedmiBuds8Lite.js`.
const CAPS_8LITE: XiaomiCaps = XiaomiCaps {
    noise_modes: MODES,
    eq: EQ_LITE,
    gestures: GESTURES_8LITE,
    noise_cycle: true,
    dual_connection: true,
    ..XiaomiCaps::BATTERY_ONLY
};
/// `RedmiBuds8Pro.js`: as the 6 Pro without low latency.
const CAPS_8PRO: XiaomiCaps = XiaomiCaps {
    low_latency: false,
    ..CAPS_6PRO
};

const fn with(
    name: &'static str,
    vid: &'static [u16],
    pids: &'static [u16],
    caps: XiaomiCaps,
) -> XiaomiModel {
    XiaomiModel {
        name,
        vid,
        pids,
        parts: LRC,
        caps,
    }
}

/// All 32 models in upstream list order (`redmiBudsConfig.js:36-69`).
pub static XIAOMI_MODELS: [XiaomiModel; 32] = [
    plain("FlipBuds Pro", &[0x0001], &[0x0000, 0x0001]),
    plain("Redmi AirDots 3 Pro", &[0x5A4D], &[0xEA03, 0xEA0D]),
    plain("Redmi Buds 3", &[0x2717], &[0x5027, 0x502A, 0x5066]),
    with("Redmi Buds 3 Pro", &[0x5A4D], &[0xEA0A, 0xEA0B], CAPS_3PRO),
    plain("Redmi Buds 4", &[0x2717], &[0x5037, 0x505D]),
    plain("Redmi Buds 4 Active", &[0x2717], &[0x5069, 0x505F]),
    plain("Redmi Buds 4 Pro", &[0x5A4D], &[0xEA0E, 0xEA0F]),
    plain("Redmi Buds 5", &[0x2717], &[0x506A, 0x506B, 0x5075]),
    with(
        "Redmi Buds 5 Pro",
        &[0x2717],
        &[0x506C, 0x506D, 0x506F],
        CAPS_5PRO,
    ),
    plain("Redmi Buds 6", &[0x2717], &[0x509F, 0x50A0]),
    plain("Redmi Buds 6 Active", &[0x2717], &[0x5088, 0x5089]),
    plain("Redmi Buds 6 Lite", &[0x2717], &[0x508A, 0x508B]),
    with("Redmi Buds 6 Play", &[0x2717], &[0x509B], CAPS_PLAY),
    with(
        "Redmi Buds 6 Pro",
        &[0x2717],
        &[0x509D, 0x509E, 0x50AF],
        CAPS_6PRO,
    ),
    plain("Redmi Buds 6s", &[0x2717], &[0x5095]),
    // Upstream's 7s config has no battery blocks: battery 1 is the left bud (plan call 10).
    XiaomiModel {
        name: "Redmi Buds 7s",
        vid: &[0x2717],
        pids: &[0x50B9],
        parts: L_ONLY,
        caps: XiaomiCaps::BATTERY_ONLY,
    },
    plain("Redmi Buds 8", &[0x2717], &[0x50F2]),
    plain("Redmi Buds 8 Active", &[0x2717], &[0x50E1, 0x50E2]),
    with(
        "Redmi Buds 8 Lite",
        &[0x2717],
        &[0x50EE, 0x50EF],
        CAPS_8LITE,
    ),
    // Upstream names this file "Redmi Buds 6 Pro" (a copy-paste slip; plan call 9).
    with("Redmi Buds 8 Pro", &[0x2717], &[0x50E3, 0x50E5], CAPS_8PRO),
    plain("Redmi Buds SE", &[0x2717], &[0x509A]),
    plain("Air SE", &[0x2717], &[0x509C]),
    plain(
        "Buds 3",
        &[0x2717],
        &[0x5026, 0x502B, 0x5066, 0x505E, 0x505A],
    ),
    plain("Buds 3 Pro", &[0x2717], &[0x5025]),
    plain("Buds 3T Pro", &[0x2717], &[0x502D]),
    plain("Buds 4", &[0x2717], &[0x5044]),
    plain("Buds 4 Pro", &[0x2717], &[0x5035, 0x2717, 0x503B]),
    plain("Buds 5", &[0x2717], &[0x5081, 0x5082]),
    plain("Buds 5 Pro", &[0x2717], &[0x50AD, 0x50B4, 0x50AB, 0x50AC]),
    plain("Buds 6", &[0x2717], &[0x50EA]),
    plain("Open Wear", &[0x2717], &[0x50B8, 0x50D7]),
    plain("Open Wear Pro", &[0x2717], &[0x507F, 0x5080]),
];

/// The first entry in upstream list order whose VID and PID lists both contain the pair
/// (`_parseVidPID`, `redmiBudsSocket.js:419-420`).
pub fn model_for(vid: u16, pid: u16) -> Option<&'static XiaomiModel> {
    XIAOMI_MODELS
        .iter()
        .find(|m| m.vid.contains(&vid) && m.pids.contains(&pid))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_name(name: &str) -> &'static XiaomiModel {
        XIAOMI_MODELS.iter().find(|m| m.name == name).unwrap()
    }

    // derived-upstream: redmiBudsConfig.js:36-69 (list order) and each deviceConfigs/*.js `name`, c7d169b; names with plan call 9 applied
    #[test]
    fn table_order_and_names() {
        assert_eq!(XIAOMI_MODELS.len(), 32);
        let names: Vec<&str> = XIAOMI_MODELS.iter().map(|m| m.name).collect();
        assert_eq!(names.first(), Some(&"FlipBuds Pro"));
        assert_eq!(names.get(19), Some(&"Redmi Buds 8 Pro"));
        assert_eq!(names.get(22), Some(&"Buds 3"));
        assert_eq!(names.get(30), Some(&"Open Wear"));
        assert_eq!(names.get(31), Some(&"Open Wear Pro"));
        assert_eq!(names.get(3), Some(&"Redmi Buds 3 Pro"));
        assert_eq!(names.get(15), Some(&"Redmi Buds 7s"));
    }

    // derived-upstream: each deviceConfigs/*.js `id: { vid, pid }` (RedmiBuds*.js, XiaomiBuds*.js, XiaomiOpenWear*.js), c7d169b
    #[test]
    fn ids_match_upstream() {
        let want: [(&str, u16, &[u16]); 32] = [
            ("FlipBuds Pro", 0x0001, &[0x0000, 0x0001]),
            ("Redmi AirDots 3 Pro", 0x5A4D, &[0xEA03, 0xEA0D]),
            ("Redmi Buds 3", 0x2717, &[0x5027, 0x502A, 0x5066]),
            ("Redmi Buds 3 Pro", 0x5A4D, &[0xEA0A, 0xEA0B]),
            ("Redmi Buds 4", 0x2717, &[0x5037, 0x505D]),
            ("Redmi Buds 4 Active", 0x2717, &[0x5069, 0x505F]),
            ("Redmi Buds 4 Pro", 0x5A4D, &[0xEA0E, 0xEA0F]),
            ("Redmi Buds 5", 0x2717, &[0x506A, 0x506B, 0x5075]),
            ("Redmi Buds 5 Pro", 0x2717, &[0x506C, 0x506D, 0x506F]),
            ("Redmi Buds 6", 0x2717, &[0x509F, 0x50A0]),
            ("Redmi Buds 6 Active", 0x2717, &[0x5088, 0x5089]),
            ("Redmi Buds 6 Lite", 0x2717, &[0x508A, 0x508B]),
            ("Redmi Buds 6 Play", 0x2717, &[0x509B]),
            ("Redmi Buds 6 Pro", 0x2717, &[0x509D, 0x509E, 0x50AF]),
            ("Redmi Buds 6s", 0x2717, &[0x5095]),
            ("Redmi Buds 7s", 0x2717, &[0x50B9]),
            ("Redmi Buds 8", 0x2717, &[0x50F2]),
            ("Redmi Buds 8 Active", 0x2717, &[0x50E1, 0x50E2]),
            ("Redmi Buds 8 Lite", 0x2717, &[0x50EE, 0x50EF]),
            ("Redmi Buds 8 Pro", 0x2717, &[0x50E3, 0x50E5]),
            ("Redmi Buds SE", 0x2717, &[0x509A]),
            ("Air SE", 0x2717, &[0x509C]),
            ("Buds 3", 0x2717, &[0x5026, 0x502B, 0x5066, 0x505E, 0x505A]),
            ("Buds 3 Pro", 0x2717, &[0x5025]),
            ("Buds 3T Pro", 0x2717, &[0x502D]),
            ("Buds 4", 0x2717, &[0x5044]),
            ("Buds 4 Pro", 0x2717, &[0x5035, 0x2717, 0x503B]),
            ("Buds 5", 0x2717, &[0x5081, 0x5082]),
            ("Buds 5 Pro", 0x2717, &[0x50AD, 0x50B4, 0x50AB, 0x50AC]),
            ("Buds 6", 0x2717, &[0x50EA]),
            ("Open Wear", 0x2717, &[0x50B8, 0x50D7]),
            ("Open Wear Pro", 0x2717, &[0x507F, 0x5080]),
        ];
        for (m, (name, vid, pids)) in XIAOMI_MODELS.iter().zip(want) {
            assert_eq!(m.name, name);
            assert_eq!(m.vid, &[vid][..], "{name}");
            assert_eq!(m.pids, pids, "{name}");
        }
    }

    // derived-upstream: RedmiBuds3.js:7, XiaomiBuds3.js:7 both list PID 5066; list order redmiBudsConfig.js:39 before :59, and _parseVidPID (:419-420) takes the first, c7d169b
    #[test]
    fn duplicate_pid_takes_the_first_entry() {
        assert_eq!(
            model_for(0x2717, 0x5066).map(|m| m.name),
            Some("Redmi Buds 3")
        );
    }

    // derived-upstream: XiaomiBuds4Pro.js:7 lists PID 2717, c7d169b
    #[test]
    fn buds4pro_keeps_pid_2717() {
        assert_eq!(
            model_for(0x2717, 0x2717).map(|m| m.name),
            Some("Buds 4 Pro")
        );
    }

    // derived-upstream: _parseVidPID (:419-420) requires both lists to match; RedmiBuds3Pro.js id (5A4D, EA0A), c7d169b
    #[test]
    fn vid_must_match_too() {
        assert!(model_for(0x2717, 0xEA0A).is_none());
        assert_eq!(
            model_for(0x5A4D, 0xEA0A).map(|m| m.name),
            Some("Redmi Buds 3 Pro")
        );
    }

    // derived-upstream: RedmiTemplate.js's placeholder PID is in no config, c7d169b
    #[test]
    fn unknown_pid_is_none() {
        assert!(model_for(0x2717, 0xFFF1).is_none());
    }

    fn actions(t: CodeTable<A>) -> Vec<(u8, A)> {
        t.0.to_vec()
    }

    // derived-upstream: RedmiBuds6Pro.js:13-115, c7d169b
    #[test]
    fn redmi_buds_6_pro_caps() {
        let c = by_name("Redmi Buds 6 Pro").caps;
        assert_eq!(
            c.eq.0,
            &[
                (0x00, XiaomiEq::Standard),
                (0x06, XiaomiEq::Treble),
                (0x05, XiaomiEq::Bass),
                (0x01, XiaomiEq::Voice),
                (0x0A, XiaomiEq::Custom)
            ]
        );
        assert!(c.custom_eq());
        assert_eq!(
            c.noise_modes.0,
            &[
                (0x00, NoiseMode::Off),
                (0x01, NoiseMode::NoiseCancelling),
                (0x02, NoiseMode::Transparency)
            ]
        );
        assert!(c.adaptive_nc);
        assert_eq!(c.nc_strength, NcStrength::Level { max: 20 });
        assert_eq!(
            c.transparency.0,
            &[
                (0x00, TransparencyLevel::Regular),
                (0x01, TransparencyLevel::Voice),
                (0x02, TransparencyLevel::Ambient)
            ]
        );
        let Immersive::HeadTracking { scenes: Some(s) } = c.immersive else {
            panic!("head tracking with scenes");
        };
        assert_eq!(s.0.len(), 5);
        assert_eq!(s.raw(SpatialScene::Game), Some(0x04));
        assert!(c.in_ear && c.low_latency && c.adaptive_sound);
        assert!(c.dual_connection && c.auto_answer && c.noise_cycle);
        let kinds: Vec<GestureKind> = c.gestures.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            kinds,
            [
                GestureKind::Single,
                GestureKind::Double,
                GestureKind::Triple,
                GestureKind::Hold,
                GestureKind::Swipe
            ]
        );
        let single = actions(c.gesture(GestureKind::Single).unwrap());
        assert_eq!(single.first(), Some(&(0x08, A::NoAction)));
        assert_eq!(single.len(), 6);
        let double = actions(c.gesture(GestureKind::Double).unwrap());
        assert_eq!(double.len(), 5);
        assert!(
            !c.gesture(GestureKind::Double)
                .unwrap()
                .contains(A::NoAction)
        );
        assert_eq!(
            actions(c.gesture(GestureKind::Hold).unwrap()),
            [(0x08, A::VoiceAssistant), (0x06, A::NoiseControl)]
        );
        assert_eq!(
            actions(c.gesture(GestureKind::Swipe).unwrap()),
            [(0x00, A::NoAction), (0x0B, A::ChangeVolume)]
        );
    }

    // derived-upstream: RedmiBuds3Pro.js, c7d169b
    #[test]
    fn redmi_buds_3_pro_caps() {
        let c = by_name("Redmi Buds 3 Pro").caps;
        assert_eq!(
            c.nc_strength,
            NcStrength::Named(CodeTable(&[
                (0x01, NcLevel::Low),
                (0x00, NcLevel::Mid),
                (0x02, NcLevel::High),
                (0x03, NcLevel::Adaptive)
            ]))
        );
        assert_eq!(c.transparency.0.len(), 2);
        assert!(c.eq.is_empty());
        let kinds: Vec<GestureKind> = c.gestures.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            kinds,
            [GestureKind::Double, GestureKind::Triple, GestureKind::Hold]
        );
        assert!(c.dual_connection && c.in_ear && c.auto_answer && c.noise_cycle);
        assert!(!c.adaptive_nc && c.immersive == Immersive::None);
    }

    // derived-upstream: RedmiBuds5Pro.js:12-101, c7d169b
    #[test]
    fn redmi_buds_5_pro_caps() {
        let c = by_name("Redmi Buds 5 Pro").caps;
        assert_eq!(c.immersive, Immersive::Plain);
        assert!(c.adaptive_nc && c.low_latency && c.adaptive_sound && c.custom_eq());
        assert!(matches!(c.nc_strength, NcStrength::Named(t) if t.0.len() == 3));
        assert_eq!(c.gestures.len(), 4);
        assert!(c.gesture(GestureKind::Swipe).is_none());
    }

    // derived-upstream: RedmiBuds6Play.js, c7d169b
    #[test]
    fn redmi_buds_6_play_caps() {
        let c = by_name("Redmi Buds 6 Play").caps;
        assert!(c.noise_modes.is_empty() && !c.noise_cycle && c.low_latency);
        assert_eq!(c.eq.raw(XiaomiEq::BoostVolume), Some(0x07));
        assert!(!c.custom_eq());
        let hold = c.gesture(GestureKind::Hold).unwrap();
        assert_eq!(hold.0.len(), 8);
        assert_eq!(hold.raw(A::NoAction), Some(0x00));
        assert_eq!(hold.raw(A::TakePhoto), Some(0x09));
        assert_eq!(
            c.gesture(GestureKind::Single)
                .unwrap()
                .raw(A::VoiceAssistant),
            Some(0x00)
        );
    }

    // derived-upstream: RedmiBuds8Lite.js, c7d169b
    #[test]
    fn redmi_buds_8_lite_caps() {
        let c = by_name("Redmi Buds 8 Lite").caps;
        assert_eq!(c.noise_modes.0.len(), 3);
        assert_eq!(c.nc_strength, NcStrength::None);
        assert!(c.transparency.is_empty() && !c.adaptive_nc);
        assert!(c.custom_eq() && c.eq.contains(XiaomiEq::BoostVolume));
        assert!(c.noise_cycle && c.dual_connection);
        assert_eq!(
            c.gesture(GestureKind::Single).unwrap().raw(A::TakePhoto),
            Some(0x09)
        );
    }

    // derived-upstream: RedmiBuds8Pro.js, c7d169b (as 6 Pro without lowLatencyMode)
    #[test]
    fn redmi_buds_8_pro_caps() {
        let c = by_name("Redmi Buds 8 Pro").caps;
        let p = by_name("Redmi Buds 6 Pro").caps;
        assert!(!c.low_latency);
        assert_eq!(
            XiaomiCaps {
                low_latency: true,
                ..c
            },
            p
        );
    }

    // derived-upstream: each file's `/* … */` comment block (for example RedmiBuds5.js:12-93), c7d169b
    #[test]
    fn commented_out_models_are_battery_only() {
        let with_features = [
            "Redmi Buds 3 Pro",
            "Redmi Buds 5 Pro",
            "Redmi Buds 6 Play",
            "Redmi Buds 6 Pro",
            "Redmi Buds 8 Lite",
            "Redmi Buds 8 Pro",
        ];
        let battery_only = XIAOMI_MODELS
            .iter()
            .filter(|m| !with_features.contains(&m.name))
            .count();
        assert_eq!(battery_only, 26);
        for m in XIAOMI_MODELS
            .iter()
            .filter(|m| !with_features.contains(&m.name))
        {
            assert_eq!(m.caps, XiaomiCaps::BATTERY_ONLY, "{}", m.name);
        }
    }

    // derived-upstream: RedmiBuds7s.js:9-92 (battery blocks inside the comment), plan call 10
    #[test]
    fn redmi_buds_7s_reports_left_only() {
        assert_eq!(by_name("Redmi Buds 7s").parts, &[Part::Left]);
        assert_eq!(
            by_name("Redmi Buds 6 Pro").parts,
            &[Part::Left, Part::Right, Part::Case]
        );
    }

    // derived-upstream: RedmiBuds3Pro.js noiseCancellationStrength, c7d169b
    #[test]
    fn code_table_unknown_and_raw() {
        let NcStrength::Named(t) = by_name("Redmi Buds 3 Pro").caps.nc_strength else {
            panic!("named");
        };
        assert_eq!(t.value(0x07), NcLevel::Unknown(7));
        assert_eq!(t.value(0x00), NcLevel::Mid);
        assert_eq!(t.raw(NcLevel::Adaptive), Some(0x03));
        assert_eq!(t.raw(NcLevel::Unknown(7)), None);
    }

    // derived-upstream: redmiBudsSocket.js gestureTypes (for example RedmiBuds6Pro.js:59-65), c7d169b
    #[test]
    fn gesture_wire_types() {
        assert_eq!(GestureKind::from_wire(0x04), Some(GestureKind::Single));
        assert_eq!(GestureKind::Swipe.wire(), 0x05);
        assert_eq!(GestureKind::from_wire(0x09), None);
    }
}
