//! What a front end sees of a device: one snapshot with every reading and its freshness.

use dc_core::{
    Battery, DeviceClass, DeviceId, LinkState, Part, PartReading, ReadError, Reading, WriteState,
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
}

/// How a write ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    /// The device reported exactly the requested value.
    Confirmed,
    /// The device did not confirm in time, the link dropped, or it reported another value.
    NotConfirmed,
}
