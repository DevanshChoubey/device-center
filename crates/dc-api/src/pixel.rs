//! Everything Pixel Buds specific a front end imports: the readings, the settings and the value
//! types they hold. Shared types (snapshot, `Setting`, readings) stay at the crate root.

use dc_core::{ReadError, Reading};
use dc_protocol::pixel::messages::EqPreset;
use dc_protocol::pixel::models::{PIXEL_BUDS, PIXEL_MODELS, PixelModel};

pub use crate::pixel_snapshot::{
    AncState, EqBands, GestureLoop, HoldAction, HoldActions, NoiseMode, PixelEqPreset,
    PixelReadings, PixelSetting, PixelSide, PixelSwitch,
};
use crate::session::pixel::request_for;
use crate::{ApiError, DeviceSnapshot};

/// Why a setting is only shown on a model: nobody has shown the change working there. The reason of
/// [`refusal`] for it, so a page where most settings have it can say it once.
pub const NOT_CONFIRMED: &str = "not confirmed on this model yet, so Device Center only shows it";

/// Why the session of this device would refuse `setting` now, `None` when it would send it. It is
/// the session's own check, on the snapshot's model and readings, so a front end offers exactly
/// what can be sent; nothing is sent here. [`ApiError::NotSupported`] is a refusal that lasts.
#[must_use]
pub fn refusal(snapshot: &DeviceSnapshot, setting: PixelSetting) -> Option<ApiError> {
    let Some(readings) = &snapshot.pixel else {
        return Some(ApiError::NotSupported {
            reason: "this is not a Pixel Buds device",
        });
    };
    request_for(model_named(snapshot.model), setting, readings).err()
}

/// The table's entry of a name; the generic one, which allows the least, for any other.
fn model_named(name: Option<&str>) -> &'static PixelModel {
    PIXEL_MODELS
        .iter()
        .find(|m| Some(m.name) == name)
        .unwrap_or(&PIXEL_BUDS)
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

/// `bands` with band `index` (0 is low bass, 4 is upper treble) set to `halves` half decibels. The
/// other bands keep the exact gains the buds reported. `None` for a sixth band or a gain outside
/// -6 to 6.
#[must_use]
pub fn with_gain(bands: EqBands, index: usize, halves: i8) -> Option<EqBands> {
    let [bits, ..] = EqBands::halves([halves, 0, 0, 0, 0])?.bits();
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

    fn buds(name: &'static str, pixel: PixelReadings) -> DeviceSnapshot {
        let id = dc_core::DeviceId::from_bytes([1; 16]);
        let mut s = DeviceSnapshot::not_connected(id, None, Some(name), None);
        s.pixel = Some(Box::new(pixel));
        s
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
        let mut s = buds("Pixel Buds", readings());
        assert_eq!(
            refusal(&s, PixelSetting::NoiseControl(NoiseMode::Transparency)),
            None
        );
        assert!(matches!(
            refusal(&s, PixelSetting::NoiseControl(NoiseMode::Adaptive)),
            Some(ApiError::NotSupported { .. })
        ));
        s.pixel.as_mut().unwrap().noise_modes = read(vec![NoiseMode::Adaptive]);
        assert_eq!(
            refusal(&s, PixelSetting::NoiseControl(NoiseMode::Adaptive)),
            None
        );
        assert!(matches!(
            refusal(&s, PixelSetting::VolumeEq(true)),
            Some(ApiError::StateUnknown { .. })
        ));
    }

    // provenance: our rule H3 and the table (`PIXEL_MODELS`, docs/pixel-id-audit.md): the balance is
    // written on the models of Google's own table, and on none that is not known
    #[test]
    fn a_refusal_depends_on_the_model() {
        let mut p = readings();
        p.balance = read(WriteState::Confirmed(0));
        let refused = |model| {
            let mut s = buds("Pixel Buds", p.clone());
            s.model = model;
            refusal(&s, PixelSetting::Balance(10))
        };
        assert_eq!(refused(Some("Pixel Buds Pro")), None);
        assert_eq!(refused(Some("Pixel Buds 2a")), None);
        for model in [None, Some("Pixel Buds")] {
            assert!(
                matches!(refused(model), Some(ApiError::NotSupported { .. })),
                "{model:?}"
            );
        }
        assert_eq!(
            refused(Some("Pixel Buds")),
            Some(ApiError::NotSupported {
                reason: "this app could not tell which Pixel Buds model this is, and models differ here"
            })
        );
    }

    // provenance: docs/pixel-id-audit.md, "Settings beyond BudsLink": what is written on which model,
    // and volume notifications (a hearing-safety notice) on none
    #[test]
    fn a_refusal_follows_the_model() {
        let mut p = readings();
        p.multipoint = read(WriteState::Confirmed(true));
        p.volume_notifications = read(WriteState::Confirmed(true));
        p.hold_modes = read(WriteState::Confirmed(GestureLoop {
            active: true,
            off: false,
            aware: true,
            adaptive: false,
        }));
        let off = PixelSetting::Switch(PixelSwitch::Multipoint, false);
        let modes = PixelSetting::HoldModes(GestureLoop {
            active: true,
            off: true,
            aware: true,
            adaptive: false,
        });
        let quiet = PixelSetting::Switch(PixelSwitch::VolumeNotifications, false);
        for (name, multipoint, hold_modes) in [
            ("Pixel Buds", false, false),
            ("Pixel Buds Pro", true, false),
            ("Pixel Buds Pro 2", true, true),
            ("Pixel Buds 2a", true, true),
        ] {
            let s = buds(name, p.clone());
            assert_eq!(refusal(&s, off).is_none(), multipoint, "{name}");
            assert_eq!(refusal(&s, modes).is_none(), hold_modes, "{name}");
            assert!(
                matches!(refusal(&s, quiet), Some(ApiError::NotSupported { .. })),
                "{name}"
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
        let moved = with_gain(held, 1, -8).unwrap();
        assert_eq!(moved.tenths(), [1, -40, 3, 2, 2]);
        assert_eq!(moved.bits()[0], held.bits()[0]);
        assert_eq!(with_gain(held, 5, 0), None);
        assert_eq!(with_gain(held, 0, 13), None);
        // the half decibels of Google's own app
        let half = with_gain(held, 1, 3).unwrap();
        assert_eq!(half.tenths(), [1, 15, 3, 2, 2]);
    }
}
