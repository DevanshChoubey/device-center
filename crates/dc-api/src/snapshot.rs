//! What a front end sees of a device: one snapshot with every reading and its freshness.

use std::fmt;

use dc_core::{
    Battery, DeviceClass, DeviceId, LinkState, Part, PartReading, ReadError, Reading, WriteState,
};

pub use crate::galaxy_snapshot::{
    AmbientCustom, ConversationTimeout, CycleSet, GalaxyEq, GalaxyReadings, GalaxySetting,
    NoiseControl, NoiseCycle, TouchAction, TouchHold, WearState,
};
pub use dc_protocol::sony::v1::{
    AutoPowerOff, EqPreset, ListeningMode, NcAsmSetting, PowerOffTime, Speak2ChatSensitivity,
    Speak2ChatTimeout, SpeakToChatConfig,
};

/// Equalizer state: the preset and its six band gains (each -10 to 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Equalizer {
    /// The selected preset.
    pub preset: EqPreset,
    /// Band gains, -10 to 10.
    pub bands: [i8; 6],
}

/// One host (phone, laptop) the device is paired with, as the device lists it.
///
/// The Bluetooth address the device reports is deliberately not kept: it is not needed to show
/// the list and must not reach a log or a front end. The name is personal too, so [`fmt::Debug`]
/// prints only whether the host is connected and playing.
#[derive(Clone, PartialEq, Eq)]
pub struct PairedHost {
    /// The name the device shows for the host.
    pub name: String,
    /// Whether the host is connected to the device now.
    pub connected: bool,
    /// Whether this host is the one playing audio to the device.
    pub playing: bool,
}

impl fmt::Debug for PairedHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairedHost")
            .field("name", &"<redacted>")
            .field("connected", &self.connected)
            .field("playing", &self.playing)
            .finish()
    }
}

/// Everything known about one device, as of the moment it was published.
///
/// Every reading carries its freshness or a typed reason it has none (rules A1, A2). A setting
/// that can be changed is a [`WriteState`]: the value shown is always the last one the device
/// confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSnapshot {
    /// Stable device id.
    pub id: DeviceId,
    /// The device's name, if the OS reports one.
    pub name: Option<String>,
    /// The matched model name, if recognised.
    pub model: Option<&'static str>,
    /// Kind of device, if recognised.
    pub class: Option<DeviceClass>,
    /// Where the connection stands.
    pub link: LinkState,
    /// The battery parts the model reports (left, right, case, or the single battery), in the
    /// model's order. Empty when the model is not recognised. A front end lists every one of
    /// them: a part missing from [`DeviceSnapshot::battery`] has not been read on this link yet.
    pub parts: &'static [Part],
    /// Battery per part, in the model's part order. A part appears once it has been read.
    pub battery: Vec<PartReading<Battery>>,
    /// Noise control / ambient sound.
    pub listening: Reading<WriteState<NcAsmSetting>>,
    /// Equalizer.
    pub equalizer: Reading<WriteState<Equalizer>>,
    /// Firmware version.
    pub firmware: Reading<String>,
    /// Speak-to-chat on or off.
    pub speak_to_chat: Reading<WriteState<bool>>,
    /// Speak-to-chat sensitivity and timeout.
    pub speak_to_chat_config: Reading<WriteState<SpeakToChatConfig>>,
    /// DSEE (audio upsampling) on or off.
    pub dsee: Reading<WriteState<bool>>,
    /// Pause playback when the device is taken off, on or off.
    pub pause_when_taken_off: Reading<WriteState<bool>>,
    /// Automatic power off.
    pub auto_power_off: Reading<WriteState<AutoPowerOff>>,
    /// Voice notifications on or off.
    pub voice_notifications: Reading<WriteState<bool>>,
    /// The hosts the device is paired with, in the order it lists them.
    pub paired_hosts: Reading<Vec<PairedHost>>,
    /// The readings only Galaxy Buds have; `None` on every other device. On a Galaxy device the
    /// battery, parts and firmware are in the generic fields above and every Sony-only field is
    /// `Unsupported`.
    pub galaxy: Option<GalaxyReadings>,
}

impl DeviceSnapshot {
    /// A device that is not connected and has never been read: no model parts known
    /// ([`DeviceSnapshot::parts`] empty; the device manager fills them from the model), no
    /// battery parts read yet, every other reading [`ReadError::NotConnected`].
    pub fn not_connected(
        id: DeviceId,
        name: Option<String>,
        model: Option<&'static str>,
        class: Option<DeviceClass>,
    ) -> Self {
        Self {
            id,
            name,
            model,
            class,
            link: LinkState::NotConnected { last_seen: None },
            parts: &[],
            battery: Vec::new(),
            listening: Reading::Error(ReadError::NotConnected),
            equalizer: Reading::Error(ReadError::NotConnected),
            firmware: Reading::Error(ReadError::NotConnected),
            speak_to_chat: Reading::Error(ReadError::NotConnected),
            speak_to_chat_config: Reading::Error(ReadError::NotConnected),
            dsee: Reading::Error(ReadError::NotConnected),
            pause_when_taken_off: Reading::Error(ReadError::NotConnected),
            auto_power_off: Reading::Error(ReadError::NotConnected),
            voice_notifications: Reading::Error(ReadError::NotConnected),
            paired_hosts: Reading::Error(ReadError::NotConnected),
            galaxy: None,
        }
    }
}

/// A setting a front end can ask the device to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// Noise control: mode, focus on voice and ambient level.
    Listening(NcAsmSetting),
    /// Select an equalizer preset.
    EqPreset(EqPreset),
    /// Set the six band gains of the current preset.
    EqBands([i8; 6]),
    /// Turn speak-to-chat on or off.
    SpeakToChat(bool),
    /// Set the speak-to-chat sensitivity and timeout together (written whole).
    SpeakToChatConfig(SpeakToChatConfig),
    /// Turn DSEE (audio upsampling) on or off.
    Dsee(bool),
    /// Turn pausing playback when the headphones are taken off on or off.
    PauseWhenTakenOff(bool),
    /// Set automatic power off; the variants a model accepts depend on the model.
    AutoPowerOff(AutoPowerOff),
    /// Turn voice notifications on or off.
    VoiceNotifications(bool),
    /// A Galaxy Buds setting; only a Galaxy Buds session accepts it.
    Galaxy(GalaxySetting),
}

/// How a write ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    /// The device reported exactly the requested value.
    Confirmed,
    /// The device did not confirm in time, the link dropped, or it reported another value.
    NotConfirmed,
}
