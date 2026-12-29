// Facts (service UUID, model ids, battery layout per model) from BudsLink
// (https://github.com/maniacx/BudsLink), senhBuds/senhBudsDevice.js (:19-22) and
// senhBuds/deviceConfigs/*.js (:5-9: the model id and the batteries), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, each checked against a second source named in
// `docs/sennheiser-id-audit.md`. Only numbers and names are taken; the code is ours.
// What each model can read and change is from the sources of real devices named there, read 2026-12-21.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Recognising Sennheiser headphones and earbuds. The family is recognised by its control service
//! alone; the model comes from the model id the device reports after connecting.

use super::messages::{Dial, Press, Switch, TapAction};
use super::picks::Pick;
use super::taps;
use crate::model::Uuid128;

/// The control service, an RFCOMM service of its own. The link is opened on this service and
/// never on a channel number: another channel of the same headset is Apple's iAP2, and GAIA frames
/// sent there reportedly power the headset off.
pub const SENNHEISER_UUID: Uuid128 = Uuid128([
    0xa2, 0x12, 0x9f, 0xf3, 0x08, 0x1b, 0x4c, 0x45, 0x8a, 0xfe, 0x46, 0x9d, 0x9c, 0x48, 0x42, 0xec,
]);

/// The transparency levels of a model with [`SennheiserModel::level_steps`]: low, middle and high.
pub const LEVEL_STEPS: [u8; 3] = [1, 50, 100];

/// How a model reports its batteries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Headphones: one battery.
    Headband,
    /// Earbuds: left, right and the case.
    Earbuds,
}

/// Something a model can report, and maybe change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// Noise cancelling on or off.
    NoiseCancelling,
    /// Adaptive noise cancelling on or off.
    Adaptive,
    /// The anti-wind setting.
    AntiWind,
    /// A switch.
    Switch(Switch),
    /// How much outside sound comes through, on this dial.
    TransparencyLevel(Dial),
    /// The time until the device turns itself off.
    PowerOff,
    /// How loud your own voice is on calls.
    Sidetone,
    /// The sound mode: the equalizer or speech clarity.
    SoundMode,
    /// The gains of the equalizer.
    Equalizer,
    /// The phones and computers the device is paired with.
    PairedDevices,
    /// What the device says and plays by itself.
    Prompts,
    /// How light a tap may be.
    TapSensitivity,
    /// The codec in use.
    Codec,
    /// What a tap does. Which model has it is in [`super::taps`], not in the lists here.
    Press(Press),
    /// A setting that only the headphones of [`super::nautilus`] have.
    Pick(Pick),
}

impl Feature {
    /// What it is called in a message.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NoiseCancelling => "noise cancelling",
            Self::Adaptive => "adaptive noise cancelling",
            Self::AntiWind => "anti-wind",
            Self::Switch(switch) => switch.name(),
            Self::TransparencyLevel(_) => "transparency level",
            Self::PowerOff => "auto power off",
            Self::Sidetone => "sidetone",
            Self::SoundMode => "sound mode",
            Self::Equalizer => "equalizer",
            Self::PairedDevices => "list of paired devices",
            Self::Prompts => "voice prompts",
            Self::TapSensitivity => "tap sensitivity",
            Self::Codec => "codec",
            Self::Press(_) => "taps",
            Self::Pick(pick) => pick.name(),
        }
    }
}

/// A model this app knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SennheiserModel {
    /// The model name.
    pub name: &'static str,
    /// The first word of the model id the device reports (`M4AEBT` of `M4AEBT Black`).
    pub id: &'static str,
    /// How it reports its batteries.
    pub body: Body,
    /// Whether it has noise cancelling with the adaptive mode. The True Wireless models and the
    /// Accentum have a plain noise cancelling switch instead: see [`Self::readable`].
    pub noise_control: bool,
    /// What this app reads on it.
    pub readable: &'static [Feature],
    /// What this app changes on it; each is in [`Self::readable`] too, because a change is only
    /// confirmed by reading it back.
    pub changeable: &'static [Feature],
    /// Whether anti-wind has the automatic setting. The Momentum 5 takes it and stays on "max".
    pub anti_wind_auto: bool,
    /// How many bands its equalizer has; 0 when this app does not read it.
    pub eq_bands: usize,
    /// Whether the equalizer is known from the device's reports alone (`1082`: every gain, sent when they are
    /// asked for and after each change), because `1003` does not hold the curve or nobody has shown that it does.
    pub eq_by_report: bool,
    /// The highest sidetone level; 0 when this app does not change it.
    pub sidetone_max: u8,
}

impl SennheiserModel {
    /// Whether it is one of the headphones with the older commands ([`super::older`]). Its name says which it is and stands in for the
    /// model id, which it never sends.
    #[must_use]
    pub fn is_older(&self) -> bool {
        self.id == self.name && !self.is_nautilus()
    }

    /// Whether it is one of the headphones with packets of their own ([`super::nautilus`]). Its id is its Bluetooth name.
    #[must_use]
    pub fn is_nautilus(&self) -> bool {
        self.id == "MOMENTUM 3" || self.battery_in_steps()
    }

    /// Whether it says how full its battery is in five steps.
    #[must_use]
    pub fn battery_in_steps(&self) -> bool {
        ["PXC 550", "PXC 550-II"].contains(&self.id)
    }

    /// Whether this app reads `feature` on it.
    #[must_use]
    pub fn reads(&self, feature: Feature) -> bool {
        match feature {
            Feature::Press(press) => self.tap_choices(press).next().is_some(),
            Feature::NoiseCancelling
            | Feature::Adaptive
            | Feature::AntiWind
            | Feature::Switch(_)
            | Feature::TransparencyLevel(_)
            | Feature::PowerOff
            | Feature::Sidetone
            | Feature::SoundMode
            | Feature::Equalizer
            | Feature::PairedDevices
            | Feature::Prompts
            | Feature::TapSensitivity
            | Feature::Codec
            | Feature::Pick(_) => self.readable.contains(&feature),
        }
    }

    /// Whether this app changes `feature` on it.
    #[must_use]
    pub fn changes(&self, feature: Feature) -> bool {
        self.changeable.contains(&feature)
            || (matches!(feature, Feature::Press(_)) && self.reads(feature))
    }

    /// What `press` can do on it, in the order to show it; nothing on a model whose taps the maker's app does not change.
    pub fn tap_choices(&self, press: Press) -> impl Iterator<Item = TapAction> + use<> {
        let taps = taps::MODELS.iter().find(|t| t.model == self.id);
        taps.into_iter().flat_map(move |t| t.choices(press.tap()))
    }

    /// Whether it says how full its battery is: the maker's file of the IE 80S BT has none.
    #[must_use]
    pub fn has_battery(&self) -> bool {
        self.id != "IE 80S BT"
    }

    /// Whether noise cancelling and transparency are two switches that can both be on, with only
    /// transparency heard: the True Wireless 4 (gabors0/smartcontrol-linux docs/PROTOCOL.md L59 at
    /// 786b396) and the Accentum (onlyilkr/sennsei docs/PROTOCOL.md L139-L147 at d1f4165), both
    /// from real devices. On such a model "noise cancelling is on" alone does not say what is
    /// heard.
    #[must_use]
    pub fn transparency_wins(&self) -> bool {
        !self.noise_control
            && self.reads(Feature::NoiseCancelling)
            && self.reads(Feature::Switch(Switch::Transparency))
    }

    /// Whether its equalizer is there only on newer firmware, so that it is asked how it is built first (`1000`), and
    /// nothing of the equalizer is read or changed without an answer this app knows. The older one has the same
    /// numbers for other things (earshot 2da98aa `sennheiser.md` L451, L472-L480: from 3.16.4 on the Accentum and the Momentum
    /// Sport, 5.0.26 on the Accentum True Wireless).
    #[must_use]
    pub fn asks_for_equalizer(&self) -> bool {
        ["ACAEBT", "ATW1", "MSPORT1"].contains(&self.id)
    }

    /// Whether its transparency level has the three steps of [`LEVEL_STEPS`] alone: the maker's app sets no other (earshot
    /// 2da98aa `sennheiser.md` L377). A real Momentum True Wireless 4 took every level.
    #[must_use]
    pub fn level_steps(&self) -> bool {
        ["ATW1", "MTW3", "MSPORT1"].contains(&self.id)
    }

    /// Whether a source names the middle of its noise level "neutral", neither noise cancelling nor
    /// transparency: the Momentum 5 (Asfax03L/momentum-5-control docs/COMPATIBILITE.en.md L32 at
    /// ec29ea8) and the Accentum Plus (Mefgner README.md L205). No source does for the Momentum 4 or
    /// the HDB 630 (docs/sennheiser-id-audit.md).
    #[must_use]
    pub fn neutral_middle(&self) -> bool {
        ["Momentum 5 Wireless", "Accentum Plus Wireless"].contains(&self.name)
    }

    /// The settings this app changes on it though no source says that a real one took the change. Words for a
    /// sentence.
    #[must_use]
    pub fn not_tried(&self) -> &'static [&'static str] {
        match self.id {
            "M4AEBT" => NOT_TRIED_M4,
            "ACAEBT" => NOT_TRIED_ACCENTUM,
            "ACPAEBT" => NOT_TRIED_ACCENTUM_PLUS,
            "ATW1" => NOT_TRIED_ACCENTUM_TW,
            "MTW3" => NOT_TRIED_TW3,
            "MTW4" => NOT_TRIED_TW4,
            "MSPORT1" => NOT_TRIED_SPORT,
            "CX 350BT" | "HD 250BT" => &["sound mode"],
            "HD 350BT" | "HD 450BT" | "HD 450SE" | "HD 458BT" => &["sound mode", "sidetone"],
            "MOMENTUM 3" => NOT_TRIED_M3,
            "PXC 550" | "PXC 550-II" => NOT_TRIED_PXC,
            "IE 80S BT" => &[
                "smart pause",
                "auto answer",
                "voice prompts",
                "auto power off",
            ],
            _ => &[],
        }
    }

    /// The dial of its transparency level, if this app reads one.
    #[must_use]
    pub fn dial(&self) -> Option<Dial> {
        self.readable.iter().find_map(|f| match f {
            Feature::TransparencyLevel(dial) => Some(*dial),
            Feature::NoiseCancelling
            | Feature::Adaptive
            | Feature::AntiWind
            | Feature::Switch(_)
            | Feature::PowerOff
            | Feature::Sidetone
            | Feature::SoundMode
            | Feature::Equalizer
            | Feature::PairedDevices
            | Feature::Prompts
            | Feature::TapSensitivity
            | Feature::Codec
            | Feature::Press(_)
            | Feature::Pick(_) => None,
        })
    }
}

// See `SennheiserModel::not_tried`.
const NOT_TRIED_M3: &[&str] = &[
    "noise cancelling",
    "smart pause",
    "voice prompts",
    "language of the voice",
];
const NOT_TRIED_PXC: &[&str] = &[
    "noise cancelling",
    "sound preset",
    "boost",
    "virtual speakers",
    "reverb",
    "dynamic loudness",
    "call enhancement",
    "smart pause",
    "voice prompts",
    "language of the voice",
];
const NOT_TRIED_M4: &[&str] = &["sidetone"];
const NOT_TRIED_ACCENTUM: &[&str] = &[
    "on-head detection",
    "auto answer",
    "comfort call",
    "sidetone",
    "auto power off",
    "sound mode",
    "equalizer",
    "bass boost",
    "voice prompts",
    "touch controls",
    "low latency",
];
const NOT_TRIED_ACCENTUM_PLUS: &[&str] = &[
    "pause in transparency",
    "equalizer",
    "on-head detection",
    "smart pause",
    "auto answer",
    "comfort call",
    "sidetone",
    "auto power off",
    "sound mode",
    "voice prompts",
    "touch controls",
];
const NOT_TRIED_ACCENTUM_TW: &[&str] = &[
    "noise cancelling",
    "transparency",
    "pause in transparency",
    "smart pause",
    "auto answer",
    "sidetone",
    "auto power off",
    "transparency level",
    "sound mode",
    "equalizer",
    "bass boost",
    "voice prompts",
    "touch controls",
    "low latency",
    "battery protection",
    "taps",
];
const NOT_TRIED_TW3: &[&str] = &[
    "noise cancelling",
    "transparency",
    "pause in transparency",
    "smart pause",
    "auto answer",
    "auto power off",
    "transparency level",
    "sound mode",
    "voice prompts",
    "touch controls",
    "low latency",
    "taps",
];
const NOT_TRIED_TW4: &[&str] = &[
    "pause in transparency",
    "smart pause",
    "auto answer",
    "sidetone",
    "sound mode",
    "voice prompts",
    "touch controls",
    "low latency",
    "battery protection",
    "taps",
];
const NOT_TRIED_SPORT: &[&str] = &[
    "pause in transparency",
    "smart pause",
    "auto answer",
    "sidetone",
    "auto power off",
    "transparency level",
    "sound mode",
    "equalizer",
    "bass boost",
    "voice prompts",
    "battery protection",
    "tap sensitivity",
    "taps",
];

const fn switch(switch: Switch) -> Feature {
    Feature::Switch(switch)
}

/// Every one of these was changed and read back on a real Momentum 4, frames and all.
const MOMENTUM_4: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Sidetone,
    Feature::Equalizer,
    Feature::SoundMode,
    Feature::Prompts,
    switch(Switch::Touch),
];
/// Read 2026-12-25 for the equalizer, eight bands, on two real ones (`guard::setting_allowed`); the curve is known from the
/// reports, because every capture of `1003` holds zeros. Read 2026-12-26: sidetone, 0 to 4, on two real ones
/// (Asfax03L/momentum-5-control ee40f99 `docs/MOMENTUM5.md` L548-L550; Scharkenberg/Momentum5, at the guard), and the sound
/// modes 1 and 2 (the same L270-L271; Ariazonaa/momentum-control 48e6dee `tests/CapturedPackets/M5/m5-6.21.5-hardware.json`
/// L350-L362, L725-L737: set and read back).
const MOMENTUM_5: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Sidetone,
    Feature::SoundMode,
    Feature::Equalizer,
    Feature::Prompts,
    switch(Switch::Touch),
    switch(Switch::BatteryProtection),
    switch(Switch::Immersive),
    switch(Switch::HeadTracking),
];
/// No source shows the transparency switch on the HDB 630. Its equalizer, read 2026-12-25: jeffsmith82/sennheiser-controls
/// 6a16264 `core/src/gaia.rs` L312-L350 (a capture of the vendor's app and its own writes, with a report after each) and
/// hatemosphere/hdb630-control-macos af0a230 `docs/02-gaia-v3-commands.md` L79-L82, `docs/10-eq-feature-status.md` (its `1003`
/// answers zeros).
const HDB_630: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Equalizer,
];
/// The pause, read 2026-12-25: onlyilkr/sennsei d1f4165 `docs/PROTOCOL.md` L114, L156-L159 (a real one, both ways) and the
/// vendor's file for the model (Omega-Destroyer/PairFree 629c134 `data/sennheiser/devices.json` L31, `commands.json` L480).
const ACCENTUM: &[Feature] = &[
    Feature::NoiseCancelling,
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    Feature::PowerOff,
    Feature::Sidetone,
    Feature::SoundMode,
    Feature::Equalizer,
    switch(Switch::BassBoost),
    Feature::Prompts,
    switch(Switch::Touch),
    switch(Switch::LowLatency),
];
const ACCENTUM_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    Feature::PowerOff,
    Feature::Sidetone,
    Feature::SoundMode,
    Feature::Equalizer,
    switch(Switch::BassBoost),
    Feature::Prompts,
    switch(Switch::Touch),
    switch(Switch::LowLatency),
    Feature::Codec,
];
/// The last two, read 2026-12-25: Cat-Ling/accentum-plus-linux ef78125 `accentum_plus/transport.py` L618-L621,
/// `tests/test_protocol.py` L58-L71 (answers of a real one: `00 03 84`, and a curve that is not flat) and the vendor's file for the model
/// (PairFree, as above, `devices.json` L110-L118); for the bands also Mefgner/SennheiserControl 5ca1ad1
/// `src/accentum_control/eq.py` L186 (a capture of the vendor's app). Nobody says that a change was read back.
const ACCENTUM_PLUS: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Sidetone,
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    Feature::Equalizer,
    Feature::SoundMode,
    Feature::Prompts,
    switch(Switch::Touch),
];
const ACCENTUM_PLUS_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Sidetone,
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    Feature::Equalizer,
    Feature::SoundMode,
    Feature::Prompts,
    switch(Switch::Touch),
    Feature::Codec,
];
/// Read 2026-12-25: fagostini/Budkeeper 11046fc `docs/SPEC.md` L138, L155, L268-L269 (a real one, 3.18.51: read back and
/// listened to) and the vendor's file for the model (PairFree, as above, `devices.json` L798-L812).
const MOMENTUM_SPORT: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::AntiWind,
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    Feature::PowerOff,
    Feature::Sidetone,
    Feature::TransparencyLevel(Dial::Transparency),
    Feature::SoundMode,
    Feature::Equalizer,
    switch(Switch::BassBoost),
    Feature::Prompts,
    switch(Switch::BatteryProtection),
    Feature::TapSensitivity,
];
const MOMENTUM_SPORT_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::AntiWind,
    switch(Switch::Transparency),
    Feature::TransparencyLevel(Dial::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    Feature::PowerOff,
    Feature::Sidetone,
    Feature::SoundMode,
    Feature::Equalizer,
    switch(Switch::BassBoost),
    Feature::Prompts,
    switch(Switch::BatteryProtection),
    Feature::TapSensitivity,
    Feature::Codec,
];
const MOMENTUM_TW4: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::Transparency),
    switch(Switch::Transparency),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Sidetone,
    switch(Switch::PauseInTransparency),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    // Read 2026-12-25: gabors0/smartcontrol-linux 786b396 `docs/PROTOCOL.md` L31-L32, L64 (a real one: the change, and the report with
    // every band) and the vendor's file for the model from firmware 5.0.0 (PairFree 629c134 `devices.json` L1087).
    Feature::Equalizer,
    Feature::SoundMode,
    Feature::Prompts,
    switch(Switch::Touch),
    switch(Switch::LowLatency),
    switch(Switch::BatteryProtection),
];
const MOMENTUM_4_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Sidetone,
    Feature::Equalizer,
    Feature::PairedDevices,
    Feature::SoundMode,
    Feature::Prompts,
    switch(Switch::Touch),
    Feature::Codec,
];
const MOMENTUM_5_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Sidetone,
    Feature::SoundMode,
    Feature::Equalizer,
    Feature::PairedDevices,
    Feature::Prompts,
    switch(Switch::Touch),
    switch(Switch::BatteryProtection),
    switch(Switch::Immersive),
    switch(Switch::HeadTracking),
    Feature::Codec,
];
const HDB_630_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Equalizer,
    Feature::PairedDevices,
];
/// On-head detection was read on a real Momentum True Wireless 4, and the maker's file for the model does not have it.
const MOMENTUM_TW4_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::Transparency),
    switch(Switch::Transparency),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Sidetone,
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    Feature::Equalizer,
    Feature::SoundMode,
    Feature::Prompts,
    switch(Switch::Touch),
    switch(Switch::LowLatency),
    switch(Switch::BatteryProtection),
    Feature::Codec,
];

/// From the maker's file for the model alone, as every setting without a source at the lists here: `rests_on::RESTS_ON`.
const ACCENTUM_TW: &[Feature] = &[
    Feature::NoiseCancelling,
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    Feature::PowerOff,
    Feature::Sidetone,
    Feature::TransparencyLevel(Dial::Transparency),
    Feature::SoundMode,
    Feature::Equalizer,
    switch(Switch::BassBoost),
    Feature::Prompts,
    switch(Switch::Touch),
    switch(Switch::LowLatency),
    switch(Switch::BatteryProtection),
];
const ACCENTUM_TW_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    Feature::PowerOff,
    Feature::Sidetone,
    Feature::TransparencyLevel(Dial::Transparency),
    Feature::SoundMode,
    Feature::Equalizer,
    switch(Switch::BassBoost),
    Feature::Prompts,
    switch(Switch::Touch),
    switch(Switch::LowLatency),
    switch(Switch::BatteryProtection),
    Feature::Codec,
];
/// The same; its file has no sidetone.
const MOMENTUM_TW3: &[Feature] = &[
    Feature::NoiseCancelling,
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    Feature::PowerOff,
    Feature::TransparencyLevel(Dial::Transparency),
    Feature::SoundMode,
    Feature::Prompts,
    switch(Switch::Touch),
    switch(Switch::LowLatency),
];
const MOMENTUM_TW3_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    Feature::PowerOff,
    Feature::TransparencyLevel(Dial::Transparency),
    Feature::SoundMode,
    Feature::Prompts,
    switch(Switch::Touch),
    switch(Switch::LowLatency),
    Feature::Codec,
];

/// The older headphones, from the maker's files alone (`rests_on::RESTS_ON`). Their three-band equalizer is not read: it is a set of
/// filters that the maker's app computes, and nothing gives them back.
const OLDER_PLAIN: &[Feature] = &[Feature::SoundMode];
const OLDER_HD: &[Feature] = &[Feature::SoundMode, Feature::Sidetone];
/// The file of the IE 80S BT has no battery.
const IE_80S: &[Feature] = &[
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    Feature::Prompts,
    Feature::PowerOff,
];
const IE_80S_READ: &[Feature] = &[
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    Feature::Prompts,
    Feature::PowerOff,
    Feature::Codec,
];

// The headphones of `super::nautilus`; `super::rests_on` has a row for each.
const MOMENTUM_3: &[Feature] = &[
    Feature::Pick(Pick::NoisePlace),
    switch(Switch::SmartPause),
    Feature::Prompts,
    Feature::Pick(Pick::Language),
];
const MOMENTUM_3_READ: &[Feature] = &[
    Feature::Pick(Pick::NoisePlace),
    switch(Switch::SmartPause),
    Feature::Prompts,
    Feature::Pick(Pick::Language),
    Feature::Codec,
];
const PXC_550: &[Feature] = &[
    Feature::Pick(Pick::NoiseMode),
    Feature::Pick(Pick::Sound),
    Feature::Pick(Pick::Boost),
    Feature::Pick(Pick::Distance),
    Feature::Pick(Pick::Reverb),
    Feature::Pick(Pick::Loudness),
    Feature::Pick(Pick::CallEnhancement),
    switch(Switch::SmartPause),
    Feature::Prompts,
    Feature::Pick(Pick::Language),
];

/// Every model this app knows. A model with nothing readable only reports its batteries.
pub static SENNHEISER_MODELS: &[SennheiserModel] = &[
    SennheiserModel {
        name: "Momentum 4 Wireless",
        id: "M4AEBT",
        body: Body::Headband,
        noise_control: true,
        readable: MOMENTUM_4_READ,
        changeable: MOMENTUM_4,
        anti_wind_auto: true,
        eq_bands: 5,
        eq_by_report: false,
        sidetone_max: 4,
    },
    SennheiserModel {
        name: "Accentum Wireless",
        id: "ACAEBT",
        body: Body::Headband,
        noise_control: false,
        readable: ACCENTUM_READ,
        changeable: ACCENTUM,
        anti_wind_auto: false,
        eq_bands: 5,
        eq_by_report: true,
        sidetone_max: 2,
    },
    SennheiserModel {
        name: "Accentum Plus Wireless",
        id: "ACPAEBT",
        body: Body::Headband,
        noise_control: false,
        readable: ACCENTUM_PLUS_READ,
        changeable: ACCENTUM_PLUS,
        anti_wind_auto: false,
        eq_bands: 5,
        eq_by_report: false,
        sidetone_max: 4,
    },
    SennheiserModel {
        name: "Accentum True Wireless",
        id: "ATW1",
        body: Body::Earbuds,
        noise_control: false,
        readable: ACCENTUM_TW_READ,
        changeable: ACCENTUM_TW,
        anti_wind_auto: false,
        eq_bands: 5,
        eq_by_report: true,
        sidetone_max: 2,
    },
    SennheiserModel {
        name: "Momentum True Wireless 3",
        id: "MTW3",
        body: Body::Earbuds,
        noise_control: false,
        readable: MOMENTUM_TW3_READ,
        changeable: MOMENTUM_TW3,
        anti_wind_auto: false,
        eq_bands: 0,
        eq_by_report: false,
        sidetone_max: 0,
    },
    SennheiserModel {
        name: "Momentum True Wireless 4",
        id: "MTW4",
        body: Body::Earbuds,
        noise_control: false,
        readable: MOMENTUM_TW4_READ,
        changeable: MOMENTUM_TW4,
        anti_wind_auto: false,
        eq_bands: 5,
        eq_by_report: true,
        sidetone_max: 2,
    },
    SennheiserModel {
        name: "Momentum 5 Wireless",
        id: "M5AEBT",
        body: Body::Headband,
        noise_control: true,
        readable: MOMENTUM_5_READ,
        changeable: MOMENTUM_5,
        anti_wind_auto: false,
        eq_bands: 8,
        eq_by_report: true,
        sidetone_max: 4,
    },
    SennheiserModel {
        name: "HDB 630",
        id: "HDBT",
        body: Body::Headband,
        noise_control: true,
        readable: HDB_630_READ,
        changeable: HDB_630,
        anti_wind_auto: true,
        eq_bands: 5,
        eq_by_report: true,
        sidetone_max: 0,
    },
    SennheiserModel {
        name: "Momentum Sport",
        id: "MSPORT1",
        body: Body::Earbuds,
        noise_control: false,
        readable: MOMENTUM_SPORT_READ,
        changeable: MOMENTUM_SPORT,
        anti_wind_auto: false,
        eq_bands: 5,
        eq_by_report: true,
        sidetone_max: 2,
    },
    older("CX 350BT", OLDER_PLAIN, 0),
    older("HD 250BT", OLDER_PLAIN, 0),
    older("HD 350BT", OLDER_HD, 2),
    older("HD 450BT", OLDER_HD, 2),
    older("HD 450SE", OLDER_HD, 2),
    older("HD 458BT", OLDER_HD, 2),
    SennheiserModel {
        readable: IE_80S_READ,
        ..older("IE 80S BT", IE_80S, 0)
    },
    SennheiserModel {
        name: "Momentum 3 Wireless",
        readable: MOMENTUM_3_READ,
        ..older("MOMENTUM 3", MOMENTUM_3, 0)
    },
    older("PXC 550", PXC_550, 0),
    older("PXC 550-II", PXC_550, 0),
];

/// One of the older headphones: `sidetone` is there, or not.
const fn older(
    name: &'static str,
    features: &'static [Feature],
    sidetone_max: u8,
) -> SennheiserModel {
    SennheiserModel {
        name,
        id: name,
        body: Body::Headband,
        noise_control: false,
        readable: features,
        changeable: features,
        anti_wind_auto: false,
        eq_bands: 0,
        eq_by_report: false,
        sidetone_max,
    }
}

/// The longest model id payload that is read; anything longer is not a model id.
const MAX_ID: usize = 64;

/// What a model id payload says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelId {
    /// A model of the table.
    Known(&'static SennheiserModel),
    /// A well-formed id of no model we know: its first word, letters and digits only, at most 16.
    Unknown(String),
    /// Not text, or too long.
    Invalid,
}

/// Reads a model id payload: text up to an optional NUL, whose first word names the model.
#[must_use]
pub fn model_id(payload: &[u8]) -> ModelId {
    if payload.len() > MAX_ID {
        return ModelId::Invalid;
    }
    let end = payload
        .iter()
        .position(|b| *b == 0)
        .unwrap_or(payload.len());
    let (text, rest) = payload.split_at(end);
    if rest.iter().any(|b| *b != 0) {
        return ModelId::Invalid;
    }
    let Ok(text) = std::str::from_utf8(text) else {
        return ModelId::Invalid;
    };
    let word = text.split(' ').next().unwrap_or("");
    if let Some(model) = SENNHEISER_MODELS
        .iter()
        .find(|m| !m.is_older() && !m.is_nautilus() && m.id == word)
    {
        return ModelId::Known(model);
    }
    if word.is_empty() || word.len() > 16 || !word.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return ModelId::Invalid;
    }
    ModelId::Unknown(word.to_owned())
}

/// Whether a device has the Sennheiser control service.
#[must_use]
pub fn is_sennheiser(uuids: &[Uuid128]) -> bool {
    uuids.contains(&SENNHEISER_UUID)
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: senhBudsDevice.js:19, c7d169b; derived-doc:
    // skurtz97/momentum-anc docs/protocol.md L12 (the SDP record of a real Momentum 4), read
    // 2026-12-05
    #[test]
    fn the_service_is_the_one_both_sources_name() {
        assert_eq!(
            Uuid128::parse("a2129ff3-081b-4c45-8afe-469d9c4842ec"),
            Some(SENNHEISER_UUID)
        );
        assert!(is_sennheiser(&[SENNHEISER_UUID]));
        assert!(!is_sennheiser(&[crate::model::SPP_UUID]));
    }

    // provenance: derived-doc, the sources in docs/sennheiser-id-audit.md, `1B03`: two owners' projects name the
    // middle of the dial, for these two models only.
    #[test]
    fn the_middle_is_named_only_where_a_source_names_it() {
        let named: Vec<_> = SENNHEISER_MODELS
            .iter()
            .filter(|m| m.neutral_middle())
            .map(|m| m.name)
            .collect();
        assert_eq!(named, ["Accentum Plus Wireless", "Momentum 5 Wireless"]);
    }

    // derived-doc: skurtz97/momentum-anc docs/protocol.md L80, the bytes a real Momentum 4 sent
    // ("M4AEBT PRIDE"); rohit746/sennheiser-control-mac docs/PROTOCOL.md L138, a real Accentum
    // ("ACAEBT Black"); read 2026-12-05
    #[test]
    fn observed_model_ids_name_their_models() {
        let m4 = b"M4AEBT PRIDE\0";
        assert!(matches!(model_id(m4), ModelId::Known(m) if m.name == "Momentum 4 Wireless"));
        assert!(
            matches!(model_id(b"ACAEBT Black"), ModelId::Known(m) if m.name == "Accentum Wireless")
        );
    }

    // derived-upstream: deviceConfigs/*.js:5, c7d169b; derived-doc: xndbogdan/sennheiser-control
    // crates/protocol/src/product.rs L75-L80 at f96ff51, read 2026-12-05
    #[test]
    fn every_model_has_its_id_and_body() {
        let table: Vec<(&str, Body, bool)> = SENNHEISER_MODELS
            .iter()
            .map(|m| (m.id, m.body, m.noise_control))
            .collect();
        assert_eq!(
            table,
            [
                ("M4AEBT", Body::Headband, true),
                ("ACAEBT", Body::Headband, false),
                ("ACPAEBT", Body::Headband, false),
                ("ATW1", Body::Earbuds, false),
                ("MTW3", Body::Earbuds, false),
                ("MTW4", Body::Earbuds, false),
                // derived-upstream: deviceConfigs/MomentumWireless5.js and HDB630.js, a7fce99;
                // derived-doc: Asfax03L/momentum-5-control docs/MOMENTUM5.md at ec29ea8 (a real
                // Momentum 5) and xndbogdan/sennheiser-control crates/protocol/src/product.rs L81
                // at 37d0c24, read 2026-12-21
                ("M5AEBT", Body::Headband, true),
                ("HDBT", Body::Headband, true),
                ("MSPORT1", Body::Earbuds, false),
                // The older headphones: PairFree 67877f4 data/sennheiser/gaia2.json L10-L1064, the names their files have
                ("CX 350BT", Body::Headband, false),
                ("HD 250BT", Body::Headband, false),
                ("HD 350BT", Body::Headband, false),
                ("HD 450BT", Body::Headband, false),
                ("HD 450SE", Body::Headband, false),
                ("HD 458BT", Body::Headband, false),
                ("IE 80S BT", Body::Headband, false),
                // The same data/sennheiser/nautilus.json L8-L1149
                ("MOMENTUM 3", Body::Headband, false),
                ("PXC 550", Body::Headband, false),
                ("PXC 550-II", Body::Headband, false),
            ]
        );
    }

    // Read-back is the only proof of a change, so nothing is changed that is not read.
    #[test]
    fn everything_changed_is_read() {
        for m in SENNHEISER_MODELS {
            for f in m.changeable {
                assert!(m.reads(*f), "{}: {}", m.name, f.name());
            }
            assert!(!m.changes(Feature::PairedDevices));
            assert_eq!(m.eq_bands > 0, m.reads(Feature::Equalizer), "{}", m.name);
            assert_eq!(
                m.sidetone_max > 0,
                m.changes(Feature::Sidetone),
                "{}",
                m.name
            );
            assert_eq!(
                m.noise_control,
                m.reads(Feature::Adaptive) && m.reads(Feature::AntiWind)
            );
        }
    }

    // provenance: observed, Ariazonaa/momentum-control tests/CapturedPackets/M5/m5-6.21.5-hardware.json
    // (1206) at dee4ab1, a real Momentum 5, read 2026-12-21
    #[test]
    fn a_momentum_5_is_named() {
        assert!(
            matches!(model_id(b"M5AEBT Black\0"), ModelId::Known(m) if m.name == "Momentum 5 Wireless")
        );
    }

    // What docs/sennheiser-id-audit.md found no evidence for.
    #[test]
    fn settings_without_evidence_stay_off() {
        let model = |id: &str| SENNHEISER_MODELS.iter().find(|m| m.id == id).unwrap();
        for id in ["ATW1", "MTW3"] {
            assert!(!model(id).reads(Feature::AntiWind));
        }
        let sound = SENNHEISER_MODELS
            .iter()
            .filter(|m| !m.is_older() && m.reads(Feature::SoundMode));
        // All but the HDB 630, which no reading of the maker's app has (`rests_on`, 2026-12-29).
        assert_eq!(
            sound.map(|m| m.id).collect::<Vec<_>>(),
            [
                "M4AEBT", "ACAEBT", "ACPAEBT", "ATW1", "MTW3", "MTW4", "M5AEBT", "MSPORT1"
            ]
        );
        let bands: Vec<_> = SENNHEISER_MODELS
            .iter()
            .filter(|m| m.reads(Feature::Equalizer))
            .map(|m| (m.id, m.eq_bands, m.eq_by_report))
            .collect();
        assert_eq!(
            bands,
            [
                ("M4AEBT", 5, false),
                ("ACAEBT", 5, true),
                ("ACPAEBT", 5, false),
                ("ATW1", 5, true),
                ("MTW4", 5, true),
                ("M5AEBT", 8, true),
                ("HDBT", 5, true),
                ("MSPORT1", 5, true),
            ]
        );
        // The three opened on 2026-12-29 answer `1000` first; the Momentum True Wireless 3 has only the older equalizer.
        let asks = SENNHEISER_MODELS.iter().filter(|m| m.asks_for_equalizer());
        assert_eq!(
            asks.map(|m| m.id).collect::<Vec<_>>(),
            ["ACAEBT", "ATW1", "MSPORT1"]
        );
        // A real Momentum Sport locks its touch controls otherwise than the maker's app says.
        let touch = Feature::Switch(Switch::Touch);
        assert!(!model("MSPORT1").reads(touch) && !model("HDBT").reads(touch));
        // The maker's app hides low latency there, and one owner's program never sends it.
        let latency = Feature::Switch(Switch::LowLatency);
        for id in ["M4AEBT", "M5AEBT", "ACPAEBT", "MSPORT1"] {
            assert!(!model(id).reads(latency), "{id}");
        }
        let sport = model("MSPORT1");
        assert!(
            sport.changes(Feature::TransparencyLevel(Dial::Transparency)) && sport.level_steps()
        );
        assert!(!sport.reads(Feature::Adaptive) && !sport.anti_wind_auto);
        assert!(!model("HDBT").reads(Feature::Switch(Switch::Transparency)));
        let on_head = Feature::Switch(Switch::OnHead);
        assert!(model("MTW4").reads(on_head) && !model("MTW4").changes(on_head));
        assert!(!model("MTW4").reads(Feature::Adaptive));
        let wins = SENNHEISER_MODELS.iter().filter(|m| m.transparency_wins());
        assert_eq!(
            wins.map(|m| m.id).collect::<Vec<_>>(),
            ["ACAEBT", "ATW1", "MTW3", "MTW4", "MSPORT1"]
        );
    }

    #[test]
    fn other_ids_are_unknown_or_invalid() {
        assert_eq!(model_id(b"HD450\0"), ModelId::Unknown("HD450".to_owned()));
        assert_eq!(
            model_id(b"M4AEBTX Black"),
            ModelId::Unknown("M4AEBTX".to_owned())
        );
        assert_eq!(model_id(b""), ModelId::Invalid);
        assert_eq!(model_id(b"\0"), ModelId::Invalid);
        assert_eq!(model_id(b"M4AEBT\0junk"), ModelId::Invalid);
        assert_eq!(model_id(&[0xFF, 0xFE]), ModelId::Invalid);
        assert_eq!(model_id(b"a/b"), ModelId::Invalid);
        assert_eq!(model_id(&[b'A'; 65]), ModelId::Invalid);
    }
}
