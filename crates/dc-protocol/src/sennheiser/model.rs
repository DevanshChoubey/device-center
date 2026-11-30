// Ported from BudsLink src/lib/devices/senhBuds/senhBudsConfig.js and
// src/lib/devices/senhBuds/deviceConfigs/*.js (c7d169b), GPL-3.0-or-later.
// Deviation: `deviceConfigs/MomentumWireless5.js` names its id list `modalais`, so upstream's lookup
// (`senhBudsSocket.js:508`) never matches it; we match on the intended id `M5AEBT`.
// Deviation: pause-on-transparency is a capability of the HDB 630 only (`transPause` is set in
// `HDB630.js:71` and in no other model that has controls).
// Not ported: the HDB 630 parametric EQ (`peq`), `spatialAudio`, `dualConnection`, `notifcation`,
// the per-band `band` frequencies (upstream UI only), icons.

//! The Sennheiser model table, capability flags and model-id parsing.

/// What the device is, which decides whether it has one battery or three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Form {
    /// A headband (over-ear or on-ear) headset with a single battery.
    Headband,
    /// True-wireless earbuds with a left and right battery and a case.
    Earbuds,
}

/// An audio (sound) mode, numbered as on the wire (`deviceConfigs/HDB630.js:11-17`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioMode {
    /// No processing (0).
    Off,
    /// The equaliser (1).
    Eq,
    /// Podcast voice enhancement (2).
    Podcast,
    /// Personalised sound (3).
    Personalized,
    /// The parametric equaliser (4, HDB 630 only). Read and shown; its bands are not ported.
    Peq,
    /// A mode number this table does not know (the raw wire byte). Never in [`Caps::audio_modes`].
    Unknown(u8),
}

/// An auto power off setting (`deviceConfigs/MomentumWireless4.js:50`, minutes `[0, 15, 30, 60]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutoPowerOff {
    /// Never power off.
    Never,
    /// After 15 minutes.
    Min15,
    /// After 30 minutes.
    Min30,
    /// After 60 minutes.
    Min60,
}

impl AutoPowerOff {
    /// The delay in minutes (0 for never).
    #[must_use]
    pub const fn minutes(self) -> u8 {
        match self {
            Self::Never => 0,
            Self::Min15 => 15,
            Self::Min30 => 30,
            Self::Min60 => 60,
        }
    }
}

/// Equaliser capabilities of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqCaps {
    /// The band centres shown to the user, in hertz.
    pub displayed_hz: [u16; 5],
    /// The gain range in tenths of a dB, plus or minus (upstream `range: 6`, that is 60).
    pub range_tenths: i8,
    /// The named presets, each as five gains in tenths of a dB.
    pub presets: &'static [(&'static str, [i8; 5])],
}

/// What a model can do. Every flag comes from the model's upstream config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per upstream capability; a bitset would hide which feature each is"
)]
pub struct Caps {
    /// Noise control mode (off, ANC, transparency).
    pub noise_control: bool,
    /// Adaptive noise control (`noiseControl.adaptive`).
    pub adaptive: bool,
    /// Anti-wind setting (`noiseControl.wind`).
    pub anti_wind: bool,
    /// The audio modes the model offers (empty when none).
    pub audio_modes: &'static [AudioMode],
    /// Equaliser, when the model has one.
    pub eq: Option<EqCaps>,
    /// Bass boost (`eq.bassBoost`).
    pub bass_boost: bool,
    /// Crossfeed (`crossfeed`).
    pub crossfeed: bool,
    /// Number of sidetone levels (0 when absent).
    pub sidetone_levels: u8,
    /// Comfort calls (`comfortCalls`).
    pub comfort_call: bool,
    /// Pause on transparency (`transPause`).
    pub pause_on_transparency: bool,
    /// In-ear (on-head) detection (`inEarDetection`).
    pub on_head_detection: bool,
    /// Smart pause (`smartPause`).
    pub smart_pause: bool,
    /// Auto answer (`autoAnswer`).
    pub auto_answer: bool,
    /// The auto power off choices (empty when absent).
    pub auto_power_off: &'static [AutoPowerOff],
    /// The device reports the active codec (`reportsCodec`).
    pub codec: bool,
}

/// One Sennheiser model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SennheiserModel {
    /// The id the device reports (first token of the model-id reply).
    pub id: &'static str,
    /// The marketing name.
    pub name: &'static str,
    /// Headband or earbuds.
    pub form: Form,
    /// What the model can do.
    pub caps: Caps,
    /// The notification groups to register for (`registerNotification`).
    pub notifications: &'static [u8],
}

/// Why a model-id reply could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ModelIdError {
    /// The reply had no bytes.
    #[error("the model-id reply is empty")]
    Empty,
    /// The reply is not ASCII text.
    #[error("the model-id reply is not ASCII text")]
    NotAscii,
}

/// The preset table shared by the Momentum Wireless 4 and the HDB 630
/// (`deviceConfigs/MomentumWireless4.js:25-32`, identical in `HDB630.js:26-33`), in tenths of a dB.
const PRESETS: &[(&str, [i8; 5])] = &[
    ("flat", [0, 0, 0, 0, 0]),
    ("rock", [0, 20, 25, 15, -20]),
    ("pop", [0, -25, 0, 25, 0]),
    ("dance", [35, 20, -15, 15, 30]),
    ("hipHop", [30, 15, -15, 0, -15]),
    ("classical", [-20, -15, 0, 35, 40]),
    ("movie", [0, 0, 20, 20, -20]),
    ("jazz", [-32, 0, 22, 22, 0]),
];

const APO: &[AutoPowerOff] = &[
    AutoPowerOff::Never,
    AutoPowerOff::Min15,
    AutoPowerOff::Min30,
    AutoPowerOff::Min60,
];

/// `registerNotification` of the models with controls (`MomentumWireless4.js:57-68`).
const FULL_NOTIFICATIONS: &[u8] = &[0x00, 0x02, 0x03, 0x04, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d];
/// `registerNotification` of the basic models (core, device, battery).
const BASIC_NOTIFICATIONS: &[u8] = &[0x00, 0x02, 0x03];

/// Capabilities of a model whose upstream config enables nothing beyond battery.
const NO_CAPS: Caps = Caps {
    noise_control: false,
    adaptive: false,
    anti_wind: false,
    audio_modes: &[],
    eq: None,
    bass_boost: false,
    crossfeed: false,
    sidetone_levels: 0,
    comfort_call: false,
    pause_on_transparency: false,
    on_head_detection: false,
    smart_pause: false,
    auto_answer: false,
    auto_power_off: &[],
    codec: false,
};

const M4_CAPS: Caps = Caps {
    noise_control: true,
    adaptive: true,
    anti_wind: true,
    audio_modes: &[
        AudioMode::Off,
        AudioMode::Eq,
        AudioMode::Podcast,
        AudioMode::Personalized,
    ],
    eq: Some(EqCaps {
        displayed_hz: [63, 250, 1000, 4000, 8000],
        range_tenths: 60,
        presets: PRESETS,
    }),
    bass_boost: true,
    sidetone_levels: 5,
    comfort_call: true,
    on_head_detection: true,
    smart_pause: true,
    auto_answer: true,
    auto_power_off: APO,
    codec: true,
    ..NO_CAPS
};

const HDB_CAPS: Caps = Caps {
    audio_modes: &[
        AudioMode::Off,
        AudioMode::Eq,
        AudioMode::Podcast,
        AudioMode::Personalized,
        AudioMode::Peq,
    ],
    eq: Some(EqCaps {
        displayed_hz: [50, 250, 800, 3000, 8000],
        range_tenths: 60,
        presets: PRESETS,
    }),
    crossfeed: true,
    pause_on_transparency: true,
    ..M4_CAPS
};

const fn basic(id: &'static str, name: &'static str, form: Form) -> SennheiserModel {
    SennheiserModel {
        id,
        name,
        form,
        caps: NO_CAPS,
        notifications: BASIC_NOTIFICATIONS,
    }
}

/// Every supported model, in upstream list order (`senhBudsConfig.js:11-19`).
pub static MODELS: [SennheiserModel; 7] = [
    basic("M5AEBT", "Momentum Wireless 5", Form::Headband),
    SennheiserModel {
        id: "M4AEBT",
        name: "Momentum Wireless 4",
        form: Form::Headband,
        caps: M4_CAPS,
        notifications: FULL_NOTIFICATIONS,
    },
    basic("MTW4", "Momentum True Wireless 4", Form::Earbuds),
    SennheiserModel {
        id: "HDBT",
        name: "HDB 630",
        form: Form::Headband,
        caps: HDB_CAPS,
        notifications: FULL_NOTIFICATIONS,
    },
    basic("ACAEBT", "Accentum Wireless", Form::Headband),
    basic("ATW1", "Accentum True Wireless", Form::Earbuds),
    basic("ACPAEBT", "Accentum Plus Wireless", Form::Headband),
];

/// Finds the model named by a model-id reply (`senhBudsSocket.js:501-508`): the first
/// space-separated token must equal a model id exactly.
///
/// # Errors
/// [`ModelIdError`] when the reply is empty or not ASCII text. An unknown or empty first token is
/// `Ok(None)`.
pub fn model_from_id(reply: &[u8]) -> Result<Option<&'static SennheiserModel>, ModelIdError> {
    if reply.is_empty() {
        return Err(ModelIdError::Empty);
    }
    if !reply.is_ascii() {
        return Err(ModelIdError::NotAscii);
    }
    let token = reply.split(|b| *b == b' ').next().unwrap_or_default();
    Ok(MODELS.iter().find(|m| m.id.as_bytes() == token))
}

#[cfg(test)]
mod tests;
