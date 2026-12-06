// Derived from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsDevice.js
// (the noise modes :197-266, :333-336, the preset :392-401) and
// googleBuds/configureWindow.js (the preset labels :78-87), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Pixel Buds part of a device snapshot: the readings only Pixel Buds have, the settings a
//! front end can ask for, and how a Pixel device's snapshot is filled when no session reads it.
//!
//! Battery, parts and firmware of a Pixel device live in the generic [`DeviceSnapshot`] fields.
//! Every Sony-only field of a Pixel device is `Unsupported`, and every Pixel-only reading of any
//! other device is absent ([`DeviceSnapshot::pixel`] is `None`).

use dc_core::{Part, PartReading, ReadError, Reading, Timestamp, WriteState};
pub use dc_protocol::pixel::messages::{AncState, EqBands, NoiseMode};
use dc_protocol::pixel::models::PixelModel;

use crate::DeviceSnapshot;
use crate::session::reading::{time_out, update};

/// What a Pixel Buds device's EQ is set to, as a name. The six static presets are bands the app
/// can write; `LastSaved` and `Custom` are only ever derived (`Custom` is written with bands).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PixelEqPreset {
    /// Flat.
    Default,
    /// Bass boost.
    BassBoost,
    /// Bass reducer.
    BassReducer,
    /// Balanced.
    Balanced,
    /// Vocal boost.
    VocalBoost,
    /// Clarity.
    Clarity,
    /// The bands the buds last saved.
    LastSaved,
    /// Any other bands.
    Custom,
}

impl PixelEqPreset {
    /// The name BudsLink shows (`configureWindow.js:78-87`).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::BassBoost => "Bass Boost",
            Self::BassReducer => "Bass Reducer",
            Self::Balanced => "Balanced",
            Self::VocalBoost => "Vocal Boost",
            Self::Clarity => "Clarity",
            Self::LastSaved => "Last Saved",
            Self::Custom => "Custom",
        }
    }
}

/// The readings only Pixel Buds have. Battery, parts and firmware are in the generic
/// [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1). A setting that can be
/// changed is a [`WriteState`]: the value shown is the last one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PixelReadings {
    /// The noise mode.
    pub noise_control: Reading<WriteState<AncState>>,
    /// The noise modes the buds offer, in upstream's order.
    pub noise_modes: Reading<Vec<NoiseMode>>,
    /// Volume EQ on or off.
    pub volume_eq: Reading<WriteState<bool>>,
    /// The current EQ bands.
    pub eq: Reading<WriteState<EqBands>>,
    /// The name of the current EQ, derived from `eq`; it has `eq`'s freshness.
    pub eq_preset: Reading<PixelEqPreset>,
    /// The bands the buds last saved.
    pub last_saved_eq: Reading<EqBands>,
}

/// A Pixel Buds setting a front end can ask the device to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PixelSetting {
    /// Set the noise mode.
    NoiseControl(NoiseMode),
    /// Turn volume EQ on or off.
    VolumeEq(bool),
    /// Set the five EQ band gains.
    EqBands(EqBands),
    /// Set the EQ to a preset: one of the six static ones, or `LastSaved`. `Custom` is refused;
    /// write bands instead.
    EqPreset(PixelEqPreset),
}

/// Why every Sony-only reading of a Pixel device is `Unsupported`.
pub(crate) fn not_on_pixel(model: &PixelModel) -> String {
    format!("not available on {}", model.name)
}

fn fill<T>(error: &ReadError) -> Reading<T> {
    Reading::Error(error.clone())
}

impl PixelReadings {
    /// Every reading is `error`.
    pub(crate) fn all(error: &ReadError) -> Self {
        Self {
            noise_control: fill(error),
            noise_modes: fill(error),
            volume_eq: fill(error),
            eq: fill(error),
            eq_preset: fill(error),
            last_saved_eq: fill(error),
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` (the link dropped) a pending write
    /// is not confirmed; without it the link is still up and the write's own wait decides.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        if end_writes {
            visit_pixel(self, &mut Stale(since));
        } else {
            visit_pixel(self, &mut StaleKeepingWrites(since));
        }
    }
}

/// Fills the snapshot of a Pixel device that no session is reading: its parts, battery,
/// firmware, Pixel readings and the Sony fields. Every reading says `error`.
pub(crate) fn pixel_unreadable(s: &mut DeviceSnapshot, model: &PixelModel, error: &ReadError) {
    fn why<T>(model: &PixelModel) -> Reading<T> {
        Reading::Unsupported {
            reason: not_on_pixel(model),
        }
    }
    s.listening = why(model);
    s.equalizer = why(model);
    s.speak_to_chat = why(model);
    s.speak_to_chat_config = why(model);
    s.touch_functions = why(model);
    s.nc_cycle = why(model);
    s.dsee = why(model);
    s.pause_when_taken_off = why(model);
    s.auto_power_off = why(model);
    s.voice_notifications = why(model);
    s.paired_hosts = why(model);
    s.parts = model.parts;
    s.battery = model
        .parts
        .iter()
        .map(|part: &Part| PartReading {
            part: *part,
            reading: fill(error),
        })
        .collect();
    s.firmware = fill(error);
    s.pixel = Some(PixelReadings::all(error));
}

/// A pass over every Pixel-specific reading.
pub(crate) trait Visit {
    /// A reading that cannot be written.
    fn reading<T>(&mut self, reading: &mut Reading<T>);

    /// A setting; by default as any other reading.
    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        self.reading(reading);
    }
}

/// Runs `v` over every Pixel-specific reading.
pub(crate) fn visit_pixel(p: &mut PixelReadings, v: &mut impl Visit) {
    // Every field is named, so a reading added to `PixelReadings` cannot be missed.
    let PixelReadings {
        noise_control,
        noise_modes,
        volume_eq,
        eq,
        eq_preset,
        last_saved_eq,
    } = p;
    v.write(noise_control);
    v.reading(noise_modes);
    v.write(volume_eq);
    v.write(eq);
    v.reading(eq_preset);
    v.reading(last_saved_eq);
}

/// The link dropped at `.0`: a pending write is not confirmed and every value is stale.
pub(crate) struct Stale(pub(crate) Timestamp);

impl Visit for Stale {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        update(reading, |r| r.make_stale(self.0));
    }

    fn write<T>(&mut self, reading: &mut Reading<WriteState<T>>) {
        update(reading, time_out);
        self.reading(reading);
    }
}

/// The device went silent at `.0` with the link still up: every value is stale, a pending write
/// stays pending.
struct StaleKeepingWrites(Timestamp);

impl Visit for StaleKeepingWrites {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        update(reading, |r| r.make_stale(self.0));
    }
}
