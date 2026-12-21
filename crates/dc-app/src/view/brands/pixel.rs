//! The settings of Pixel Buds devices on their device page (gap G134): noise control, Volume EQ
//! and the five-band equalizer with its presets and the bands the buds last saved.
//!
//! There is one Pixel Buds entry for every model with the Maestro service, so what a page has
//! comes from what these buds report, never from a model name. Adaptive is a segment only where
//! the buds have shown it, and a setting they refuse to report is a dash with their answer.
//! What can be sent is `dc_api::pixel`'s to say.

use dc_api::pixel::{
    AncState, EqBands, NoiseMode, PixelEqPreset, PixelReadings, PixelSetting, preset_of, refusal,
    with_gain,
};
use dc_api::{ApiError, DeviceSnapshot, Setting};
use dc_core::{Reading, WriteState};

use crate::view::device::link_is_connected;
use crate::view::kit::{Face, Field, Kit, Page, Range, Segment};
use crate::view::skeleton::reading_in_flight;
use crate::view::time::Now;
use crate::writes::Writes;

#[cfg(test)]
mod tests;

/// The noise control group's title and its row's.
const NOISE: &str = "Noise control";
/// The preset row.
const PRESET_ROW: &str = "EQ preset";
/// The last saved bands' row.
const SAVED_ROW: &str = "Last saved equalizer";
/// The bands, lowest first.
const BANDS: [&str; 5] = ["Low bass", "Bass", "Mid", "Treble", "Upper treble"];
/// A band's range in tenths of a decibel, one whole decibel a step: the buds report tenths that
/// the phone's app set, and this app sets whole decibels.
const GAINS: Range = Range::new(-60, 60).step(10);

/// The presets with bands of their own.
const PRESETS: [PixelEqPreset; 6] = [
    PixelEqPreset::Default,
    PixelEqPreset::BassBoost,
    PixelEqPreset::BassReducer,
    PixelEqPreset::Balanced,
    PixelEqPreset::VocalBoost,
    PixelEqPreset::Clarity,
];

/// The settings of `s`, or `None` for a device that is not a Pixel Buds.
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let p = s.pixel.as_ref()?;
    let refused = refused(s, writes);
    let mut k = Kit::new(s, writes, now);
    noise(&mut k, s, p, refused);
    k.group("Sound");
    k.switch(
        "Volume EQ",
        Field::from(&answered(&p.volume_eq, refused)).codeless(),
        |on| Setting::Pixel(PixelSetting::VolumeEq(on)),
    );
    k.group("Equalizer");
    let eq = answered(&p.eq, refused);
    if eq.value().is_some() || reading_in_flight(s, &p.eq, now) {
        equalizer(&mut k, p, &eq);
    } else {
        // One reading is behind the preset and the bands: why it has no value is said once.
        k.value("Equalizer", Field::from(&eq).codeless(), |b| {
            bands_words(*b)
        });
    }
    k.value(
        SAVED_ROW,
        Field::reported(&readable(&p.last_saved_eq)).codeless(),
        |b| saved_words(*b),
    );
    Some(k.finish())
}

/// The reading as a row words it: a refusal is a sentence. The rows are `codeless`: dc-api's raw
/// number of a reply that did not decode is the length of the reply, not a code of the buds.
fn readable<T: Clone>(reading: &Reading<T>) -> Reading<T> {
    match reading {
        Reading::Unsupported { reason } => Reading::Unsupported {
            reason: sentence(reason),
        },
        Reading::Value { .. } | Reading::Error(_) => reading.clone(),
    }
}

/// Whether the buds answered the last request with a refusal.
fn refused(s: &DeviceSnapshot, writes: &Writes) -> bool {
    matches!(writes.refusal(s.id), Some(ApiError::Refused { .. }))
}

/// [`readable`], and a change the buds refused is not one they left unanswered: the setting is
/// what they hold, and the kit words the refusal beside it.
fn answered<T: Clone>(reading: &Reading<WriteState<T>>, refused: bool) -> Reading<WriteState<T>> {
    match readable(reading) {
        Reading::Value {
            value: WriteState::NotConfirmed { last_confirmed, .. },
            freshness,
        } if refused => Reading::Value {
            value: WriteState::Confirmed(last_confirmed),
            freshness,
        },
        reading @ (Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_)) => {
            reading
        }
    }
}

fn noise(k: &mut Kit<'_>, s: &DeviceSnapshot, p: &PixelReadings, refused: bool) {
    let mode = |face, label, mode| Segment::new(face, label, AncState::Known(mode));
    let mut segments = vec![
        mode(Face::Off, "Off", NoiseMode::Off),
        mode(Face::Transparency, "Transparency", NoiseMode::Transparency),
        mode(
            Face::NoiseCancelling,
            "Noise Cancelling",
            NoiseMode::NoiseCancelling,
        ),
    ];
    let adaptive = p
        .noise_modes
        .value()
        .is_some_and(|modes| modes.contains(&NoiseMode::Adaptive));
    if adaptive {
        segments.push(mode(Face::Adaptive, "Adaptive", NoiseMode::Adaptive));
    }
    k.group(NOISE);
    k.modes(
        NOISE,
        Field::from(&answered(&p.noise_control, refused)).codeless(),
        &segments,
        |state| noise_words(*state),
        |state| Setting::Pixel(PixelSetting::NoiseControl(asked_mode(state))),
    );
    if link_is_connected(s)
        && p.noise_control.value().is_some()
        && let Some(note) = no_adaptive(s.model, p)
    {
        k.group_note(note);
    }
}

/// The mode a segment stands for. Every segment is a known one; Off is never sent for another
/// state because no segment holds one.
fn asked_mode(state: AncState) -> NoiseMode {
    match state {
        AncState::Known(mode) => mode,
        AncState::Unavailable | AncState::Unknown(_) => NoiseMode::Off,
    }
}

/// Why there is no Adaptive segment: dc-api's reason where the buds reported their modes.
fn no_adaptive(model: Option<&str>, p: &PixelReadings) -> Option<String> {
    let modes = p.noise_modes.value();
    if modes.is_some_and(|modes| modes.contains(&NoiseMode::Adaptive)) {
        return None;
    }
    let refusal = refusal(model, p, PixelSetting::NoiseControl(NoiseMode::Adaptive))?;
    Some(match (modes, refusal) {
        (Some(_), ApiError::NotSupported { reason }) => sentence(reason),
        (Some(_) | None, _) => {
            "Adaptive is offered once the buds report their noise control modes.".to_owned()
        }
    })
}

/// A reason as a sentence of its own.
fn sentence(reason: &str) -> String {
    let mut letters = reason.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), letters.as_str())
    })
}

fn noise_words(state: AncState) -> String {
    match state {
        AncState::Known(NoiseMode::Off) => "Off".to_owned(),
        AncState::Known(NoiseMode::Transparency) => "Transparency".to_owned(),
        AncState::Known(NoiseMode::NoiseCancelling) => "Noise cancelling".to_owned(),
        AncState::Known(NoiseMode::Adaptive) => "Adaptive".to_owned(),
        AncState::Unavailable => "not available right now".to_owned(),
        AncState::Unknown(raw) => format!("unrecognised value (0x{raw:02X})"),
    }
}

/// The preset chips and one slider per band: one reading, and one write behind them. A write
/// speaks on one row only: its band's when it moves one band, else the preset's.
fn equalizer(k: &mut Kit<'_>, p: &PixelReadings, eq: &Reading<WriteState<EqBands>>) {
    let name = |bands: EqBands| preset_of(bands, &p.last_saved_eq).ok();
    let write = eq.value().and_then(asked);
    let moved = write.and_then(|(want, held)| moved_band(want, held));
    let by_band = moved.is_some() && write.is_some_and(|(want, _)| !is_preset(name(want)));

    let mut options: Vec<(&str, Option<PixelEqPreset>)> = PRESETS
        .iter()
        .map(|preset| (preset_label(*preset), Some(*preset)))
        .collect();
    // Last saved bands that are a preset's are that preset's chip already.
    if let Some(saved) = p.last_saved_eq.value()
        && name(*saved) == Some(PixelEqPreset::LastSaved)
    {
        let last = PixelEqPreset::LastSaved;
        options.push((preset_label(last), Some(last)));
    }
    let held = eq.value().map(|state| *state.shown());
    k.choice(
        PRESET_ROW,
        Field::from(eq).map(|bands| match held {
            Some(held) if by_band => name(held),
            Some(_) | None => name(bands),
        }),
        &options,
        |preset| preset_words(*preset),
        |preset| {
            Setting::Pixel(match (preset, write) {
                (Some(PixelEqPreset::Custom) | None, Some((want, _))) => {
                    PixelSetting::EqBands(want)
                }
                (preset, _) => PixelSetting::EqPreset(preset.unwrap_or(PixelEqPreset::Custom)),
            })
        },
    );
    for (index, title) in BANDS.into_iter().enumerate() {
        k.slider(
            title,
            Field::from(eq).map(|bands| match held {
                Some(held) if !by_band => tenths(held, index),
                Some(_) | None => tenths(bands, index),
            }),
            GAINS,
            |gain| gain_words(*gain),
            |gain| Setting::Pixel(band_setting(held, index, gain)),
        );
    }
}

/// The bands a write asks for, with those the buds hold, while it waits or was not confirmed.
fn asked(state: &WriteState<EqBands>) -> Option<(EqBands, EqBands)> {
    match state {
        WriteState::Confirmed(_) => None,
        WriteState::Pending {
            requested,
            last_confirmed,
            ..
        }
        | WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } => Some((*requested, *last_confirmed)),
    }
}

/// The one band two equalizers differ in, if it is just one, and one a slider can set.
fn moved_band(want: EqBands, held: EqBands) -> Option<usize> {
    let mut differ = want
        .bits()
        .into_iter()
        .zip(held.bits())
        .enumerate()
        .filter(|(_, (want, held))| want != held);
    let (index, _) = differ.next()?;
    let whole = tenths(want, index) % 10 == 0;
    (differ.next().is_none() && whole).then_some(index)
}

fn is_preset(name: Option<PixelEqPreset>) -> bool {
    name.is_some_and(|preset| preset != PixelEqPreset::Custom)
}

fn tenths(bands: EqBands, index: usize) -> i32 {
    bands.tenths().get(index).copied().map_or(0, i32::from)
}

/// Band `index` at `gain` tenths, which every stop of [`GAINS`] has as whole decibels; the others
/// as the buds hold them. Without held bands no slider is drawn, and dc-api refuses Custom.
fn band_setting(held: Option<EqBands>, index: usize, gain: i32) -> PixelSetting {
    held.zip(i8::try_from(gain / 10).ok())
        .and_then(|(held, whole)| with_gain(held, index, whole))
        .map_or(
            PixelSetting::EqPreset(PixelEqPreset::Custom),
            PixelSetting::EqBands,
        )
}

fn preset_label(preset: PixelEqPreset) -> &'static str {
    match preset {
        PixelEqPreset::Default => "Default",
        PixelEqPreset::BassBoost => "Bass boost",
        PixelEqPreset::BassReducer => "Bass reducer",
        PixelEqPreset::Balanced => "Balanced",
        PixelEqPreset::VocalBoost => "Vocal boost",
        PixelEqPreset::Clarity => "Clarity",
        PixelEqPreset::LastSaved => "Last saved",
        PixelEqPreset::Custom => "Custom",
    }
}

/// A preset inside a sentence. `None`: the last saved bands were not reported, so whether these
/// are those is not known.
fn preset_words(preset: Option<PixelEqPreset>) -> String {
    match preset {
        Some(preset) => preset_label(preset).to_owned(),
        None => "custom or last saved bands".to_owned(),
    }
}

/// "+5", "-0.3", "0".
fn signed_tenths(tenths: i32) -> String {
    let sign = match tenths.signum() {
        1 => "+",
        -1 => "-",
        _ => "",
    };
    let size = tenths.unsigned_abs();
    match size % 10 {
        0 => format!("{sign}{}", size / 10),
        tenth => format!("{sign}{}.{tenth}", size / 10),
    }
}

fn gain_words(tenths: i32) -> String {
    format!("{} dB", signed_tenths(tenths))
}

/// "+5 +0.3 0 0 -2 dB", as `dcx` words it.
fn bands_words(bands: EqBands) -> String {
    let gains = bands.tenths().map(|t| signed_tenths(i32::from(t)));
    format!("{} dB", gains.join(" "))
}

/// The bands, with the preset they are, if any.
fn saved_words(bands: EqBands) -> String {
    let none = Reading::Unsupported {
        reason: String::new(),
    };
    match preset_of(bands, &none) {
        Ok(preset) if preset != PixelEqPreset::Custom => {
            format!("{} ({})", preset_label(preset), bands_words(bands))
        }
        Ok(_) | Err(_) => bands_words(bands),
    }
}
