//! Sound presets stored in the headphones' own equalizer slot, with the way back.
//!
//! What a Sony WH-1000XM4 does with the writes used here, and what is not known, is in
//! `docs/sound-presets.md` with its sources. In short: a curve sent without a preset is kept in
//! Manual; whether Custom 1 or Custom 2 can be filled is not shown by any recording, so they are not
//! offered. Only [`Setting::EqBands`](crate::Setting::EqBands) and [`Setting::EqPreset`](crate::Setting::EqPreset) are sent.
//!
//! A change is a [`Job`]: a pure machine that says what to send or wait for next. The front end
//! keeps the copy of the old values ([`Originals`]) before it sends the first step.

mod fit;
mod job;
mod originals;

pub use fit::{Fit, FitError, closest};
pub use job::{CHECK_AFTER, End, Job, Next, Refused};
pub use originals::{Original, Originals, OriginalsError, Replaced};

use dc_core::{Freshness, LinkState, Reading, WriteState};

use crate::{DeviceSnapshot, EqPreset, Equalizer};

/// What the six values of [`Equalizer::bands`] are, in order.
// derived-upstream: BudsLink src/preferences/devices/sony/configureWindow.js:257, commit c7d169b7;
// marconvcm/sony-device-center README.md, commit 3510c9ae (MIT), names the same centres.
pub const BAND_NAMES: [&str; 6] = [
    "Clear Bass",
    "400 Hz",
    "1 kHz",
    "2.5 kHz",
    "6.3 kHz",
    "16 kHz",
];

/// A preset of ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundPreset {
    /// Less at both ends.
    Voices,
    /// Less bass.
    LessBoom,
    /// Softer bass and treble.
    Night,
}

impl SoundPreset {
    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Voices => "Voices",
            Self::LessBoom => "Less boom",
            Self::Night => "Night",
        }
    }

    /// What it does.
    #[must_use]
    pub const fn about(self) -> &'static str {
        match self {
            Self::Voices => "Less bass and top end, so speech stands out",
            Self::LessBoom => "Only less bass",
            Self::Night => "Softer bass and treble",
        }
    }
}

/// What a model is offered: its slot, and each preset in its own steps.
#[derive(Debug, PartialEq, Eq)]
pub struct Offer {
    /// The model's name in the model table.
    pub model: &'static str,
    /// The slot a curve is kept in.
    pub slot: EqPreset,
    /// The presets, each -10 to 10 steps in the order of [`BAND_NAMES`].
    pub presets: &'static [(SoundPreset, [i8; 6])],
}

impl Offer {
    /// The values of `preset` on this model.
    #[must_use]
    pub fn bands(&self, preset: SoundPreset) -> Option<[i8; 6]> {
        self.presets
            .iter()
            .find(|(p, _)| *p == preset)
            .map(|(_, bands)| *bands)
    }

    /// The preset whose values are `bands`.
    #[must_use]
    pub fn named(&self, bands: [i8; 6]) -> Option<SoundPreset> {
        self.presets
            .iter()
            .find(|(_, b)| *b == bands)
            .map(|(p, _)| *p)
    }
}

/// The values are our own choice: modest, and cuts only, so no frequency is louder than with the
/// equalizer flat.
const OFFERS: &[Offer] = &[Offer {
    model: "WH-1000XM4",
    slot: EqPreset::Manual,
    presets: &[
        (SoundPreset::Voices, [-3, -1, 0, 0, -1, -3]),
        (SoundPreset::LessBoom, [-4, -1, 0, 0, 0, 0]),
        (SoundPreset::Night, [-3, 0, 0, -1, -2, -3]),
    ],
}];

/// What `model` is offered; `None` for a model whose slot is not known to keep a curve.
#[must_use]
pub fn offer(model: &str) -> Option<&'static Offer> {
    OFFERS.iter().find(|o| o.model == model)
}

/// What `device` is offered.
#[must_use]
pub fn offer_of(device: &DeviceSnapshot) -> Option<&'static Offer> {
    offer(device.model?)
}

/// The equalizer as the connected headphones last reported it on this link. `None` while a change
/// waits, and for a value from an earlier link.
#[must_use]
pub fn current(device: &DeviceSnapshot) -> Option<Equalizer> {
    match device.link {
        LinkState::Connected { .. } => {}
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => return None,
    }
    let Reading::Value { value, freshness } = &device.equalizer else {
        return None;
    };
    match freshness {
        Freshness::Live { .. } | Freshness::Snapshot { .. } => {}
        Freshness::Stale { .. } => return None,
    }
    match value {
        WriteState::Confirmed(shown) => Some(*shown),
        WriteState::NotConfirmed { last_confirmed, .. } => Some(*last_confirmed),
        WriteState::Pending { .. } => None,
    }
}

/// `bands` in words: "Clear Bass -3 · 400 Hz -1 · …".
#[must_use]
pub fn describe(bands: [i8; 6]) -> String {
    let parts: Vec<String> = BAND_NAMES
        .iter()
        .zip(bands)
        .map(|(name, gain)| match gain {
            1.. => format!("{name} +{gain}"),
            _ => format!("{name} {gain}"),
        })
        .collect();
    parts.join(" \u{b7} ")
}

#[cfg(test)]
mod tests;
