//! Everything Pixel Buds specific a front end imports: the readings, the settings and the value
//! types they hold. Shared types (snapshot, `Setting`, readings) stay at the crate root.

use dc_core::{ReadError, Reading};
use dc_protocol::pixel::messages::EqPreset;
use dc_protocol::pixel::models::{PIXEL_BUDS, PIXEL_MODELS};

use crate::ApiError;
pub use crate::pixel_snapshot::{
    AncState, EqBands, GestureLoop, HoldAction, HoldActions, NoiseMode, PixelEqPreset,
    PixelReadings, PixelSetting, PixelSide, PixelSwitch,
};
use crate::session::pixel::request_for;

/// Why the session would refuse `setting` on these readings, `None` when it would send it. It is
/// the session's own check, so a front end offers exactly what can be sent; nothing is sent here.
///
/// `model` is the snapshot's model name. A name not in the table counts as Pixel Buds of a model
/// that is not known, which take the fewest settings.
#[must_use]
pub fn refusal(
    model: Option<&str>,
    readings: &PixelReadings,
    setting: PixelSetting,
) -> Option<ApiError> {
    let model = PIXEL_MODELS
        .iter()
        .find(|m| Some(m.name) == model)
        .unwrap_or(&PIXEL_BUDS);
    request_for(model, setting, readings).err()
}

fn static_preset(preset: EqPreset) -> PixelEqPreset {
    match preset {
        EqPreset::Default => PixelEqPreset::Default,
        EqPreset::BassBoost => PixelEqPreset::BassBoost,
        EqPreset::BassReducer => PixelEqPreset::BassReducer,
        EqPreset::Balanced => PixelEqPreset::Balanced,
        EqPreset::VocalBoost => PixelEqPreset::VocalBoost,
        EqPreset::Clarity => PixelEqPreset::Clarity,
    }
}

/// The preset these bands are: one of the six static ones first, then [`PixelEqPreset::LastSaved`],
/// else [`PixelEqPreset::Custom`], as [`PixelReadings::eq_preset`] names the confirmed bands.
///
/// # Errors
/// The last saved reading's own error when no static preset has these bands and the last saved
/// ones have not been reported: whether they are those is not known.
pub fn preset_of(
    bands: EqBands,
    last_saved: &Reading<EqBands>,
) -> Result<PixelEqPreset, ReadError> {
    if let Some(preset) = EqPreset::of(bands) {
        return Ok(static_preset(preset));
    }
    match last_saved {
        Reading::Value { value, .. } if *value == bands => Ok(PixelEqPreset::LastSaved),
        Reading::Value { .. } | Reading::Unsupported { .. } => Ok(PixelEqPreset::Custom),
        Reading::Error(error) => Err(error.clone()),
    }
}

/// `bands` with band `index` (0 is low bass, 4 is upper treble) set to `gain` whole decibels. The
/// other bands keep the exact gains the buds reported. `None` for a sixth band or a gain outside
/// -6 to 6.
#[must_use]
pub fn with_gain(bands: EqBands, index: usize, gain: i8) -> Option<EqBands> {
    let [bits, ..] = EqBands::new([gain, 0, 0, 0, 0])?.bits();
    let mut all = bands.bits();
    *all.get_mut(index)? = bits;
    EqBands::from_bits(all).ok()
}

#[cfg(test)]
mod tests {
    use dc_core::{Timestamp, WriteState};

    use super::*;

    fn read<T>(value: T) -> Reading<T> {
        Reading::Value {
            value,
            freshness: dc_core::Freshness::Snapshot {
                read_at: Timestamp::from_millis(0),
            },
        }
    }

    fn readings() -> PixelReadings {
        let mut p = PixelReadings::all(&ReadError::NotReadYet);
        p.noise_control = read(WriteState::Confirmed(AncState::Known(NoiseMode::Off)));
        p.noise_modes = read(vec![
            NoiseMode::Off,
            NoiseMode::Transparency,
            NoiseMode::NoiseCancelling,
        ]);
        p
    }

    // provenance: our rule (docs/pixel-id-audit.md, "Where the app differs"): Adaptive only when the
    // buds have shown it, and nothing is built on a reading they have not reported
    #[test]
    fn a_refusal_is_the_sessions_own() {
        let mut p = readings();
        assert_eq!(
            refusal(
                None,
                &p,
                PixelSetting::NoiseControl(NoiseMode::Transparency)
            ),
            None
        );
        assert!(matches!(
            refusal(None, &p, PixelSetting::NoiseControl(NoiseMode::Adaptive)),
            Some(ApiError::NotSupported { .. })
        ));
        p.noise_modes = read(vec![NoiseMode::Adaptive]);
        assert_eq!(
            refusal(None, &p, PixelSetting::NoiseControl(NoiseMode::Adaptive)),
            None
        );
        assert!(matches!(
            refusal(None, &p, PixelSetting::VolumeEq(true)),
            Some(ApiError::StateUnknown { .. })
        ));
    }

    // provenance: our rule H3 and the table (`PIXEL_MODELS`, docs/pixel-id-audit.md): the balance is
    // written on a Pro, and on no model that is not known or on which nobody has shown it
    #[test]
    fn a_refusal_depends_on_the_model() {
        let mut p = readings();
        p.balance = read(WriteState::Confirmed(0));
        let refused = |model| refusal(model, &p, PixelSetting::Balance(10));
        assert_eq!(refused(Some("Pixel Buds Pro")), None);
        for model in [None, Some("Pixel Buds"), Some("Pixel Buds 2a")] {
            assert!(
                matches!(refused(model), Some(ApiError::NotSupported { .. })),
                "{model:?}"
            );
        }
    }

    // provenance: derived-upstream, googleBudsConfig.js:62-71 (the preset bands) and
    // googleBudsDevice.js:392-401 (a static preset first, then the last saved), c7d169b
    #[test]
    fn bands_are_named_as_the_reading_names_them() {
        let bands = |gains| EqBands::new(gains).unwrap();
        let unread = Reading::Error(ReadError::NoReply);
        let saved = read(bands([1, 2, 3, 4, 5]));
        for (gains, last, name) in [
            ([5, 3, 0, 0, 0], &unread, Ok(PixelEqPreset::BassBoost)),
            ([1, 2, 3, 4, 5], &saved, Ok(PixelEqPreset::LastSaved)),
            ([1, 2, 3, 4, 4], &saved, Ok(PixelEqPreset::Custom)),
            ([1, 2, 3, 4, 4], &unread, Err(ReadError::NoReply)),
        ] {
            assert_eq!(preset_of(bands(gains), last), name, "{gains:?}");
        }
    }

    // provenance: observed, Pixel Buds Pro 2, release_5.203: the phone set 0.1, 0.0, 0.3, 0.2, 0.2 dB
    // (dc-protocol, pixel/captures/pro2_android.txt); the range is the buds' -6 to 6 dB
    #[test]
    fn one_gain_changes_and_the_others_keep_their_tenths() {
        let held = EqBands::from_bits([0.1_f32, 0.0, 0.3, 0.2, 0.2].map(f32::to_bits)).unwrap();
        let moved = with_gain(held, 1, -4).unwrap();
        assert_eq!(moved.tenths(), [1, -40, 3, 2, 2]);
        assert_eq!(moved.bits()[0], held.bits()[0]);
        assert_eq!(with_gain(held, 5, 0), None);
        assert_eq!(with_gain(held, 0, 7), None);
    }
}
