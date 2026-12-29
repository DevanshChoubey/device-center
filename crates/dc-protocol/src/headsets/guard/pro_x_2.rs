//! The equalizer of a Logitech PRO X 2 LIGHTSPEED: five bands, and the filters worked out for them.
//!
//! [`encode`] is the only way to the [`Frame`]s for it, and checks what is sent. The headset wants the filters beside the gains: once for
//! what is played (48 kHz) and once for the microphone (16 kHz). They are the peaking filters of the Audio EQ Cookbook, as
//! fixed-point numbers. The layout and the sum: csmarvz/g-lite c73c221, `docs/research/prox2.md` L56-L68; it was heard on a real one
//! (L81). No code was copied.
//!
//! Only for the bands that a real one has: another frequency or width would need other numbers, so it is not changed.

use super::{Feature, Frame, Refusal, SOFTWARE_ID};
use crate::headsets::centurion::BRIDGE;
use crate::headsets::models::{Extra, Family, Model};
use crate::wire::{Basis, Source};

/// Feature: the equalizer.
pub const EQUALIZER: u16 = 0x0636;
/// Its bands.
pub const BANDS: usize = 5;
/// Their frequencies.
pub const HERTZ: [u16; BANDS] = [80, 240, 750, 2200, 6600];
/// Their width, the same for all.
const WIDTH: u8 = 2;
const MOST: i8 = 12;
/// The place that is kept while the headset is off.
const KEPT: u8 = 0x80;
/// How much of a message fits the first frame, and each one after it.
const FIRST: usize = 56;
const LATER: usize = 60;

/// Gains in decibels.
pub type Gains = [i8; BANDS];

/// What can be asked. Nothing else makes a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// At which place the headset has the equalizer.
    Find,
    /// The bands it uses.
    Bands,
    /// Uses these gains.
    Use(Gains),
    /// Keeps these gains while it is off.
    Keep(Gains),
}

/// A command we send.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// The function of the feature.
    pub function: u8,
    /// What it is.
    pub name: &'static str,
    /// What it rests on.
    pub basis: Basis,
}

macro_rules! two {
    ($function:literal, $name:literal, $hc:literal, $solaar:literal) => {
        Sent {
            function: $function,
            name: $name,
            basis: Basis::Separate([
                Source::Command {
                    name: $name,
                    id: 0x0636,
                    url: concat!(
                        "https://github.com/Sapd/HeadsetControl/blob/17fc34ffe23904e6396646e036d8133670608d3e/lib/devices/logitech_gpro_x2_lightspeed.hpp#",
                        $hc
                    ),
                    date: "2026-12-28",
                },
                Source::Command {
                    name: $name,
                    id: 0x0636,
                    url: concat!(
                        "https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/onboard_eq.py#",
                        $solaar
                    ),
                    date: "2026-12-28",
                },
            ]),
        }
    };
}

/// Every command.
pub static SENT: &[Sent] = &[
    two!(1, "equalizer, bands", "L557-L620", "L155-L175"),
    two!(2, "equalizer, set the bands", "L622-L640", "L177-L184"),
];

/// 1 as a fixed-point number of these sums.
const ONE: i128 = 1 << 60;
/// The sine and cosine of 2 pi f / 48000 for each band, times 2^60.
const PLAYED: [(i128, i128); BANDS] = [
    (12_073_145_099_220_182, 1_152_858_289_189_234_675),
    (36_214_139_617_198_850, 1_152_352_607_441_273_550),
    (113_006_068_906_017_470, 1_147_369_872_436_662_991),
    (327_447_398_547_478_752, 1_105_443_891_370_975_229),
    (876_688_389_971_609_992, 748_762_621_044_815_613),
];
/// The same for 16000.
const SPOKEN: [(i128, i128); BANDS] = [
    (36_214_139_617_198_850, 1_152_352_607_441_273_550),
    (108_499_498_187_194_104, 1_147_804_798_159_531_539),
    (334_675_446_864_527_722, 1_103_277_091_691_359_535),
    (876_688_389_971_609_992, 748_762_621_044_815_613),
    (602_399_831_387_229_772, -983_027_181_175_349_298),
];
/// 10^(g / 40) for a gain of -12 to 12 dB, times 2^60.
const LOUDER: [i128; 25] = [
    577_829_539_483_298_095,
    612_068_092_215_160_834,
    648_335_406_741_065_481,
    686_751_694_754_806_378,
    727_444_290_940_845_056,
    770_548_075_038_041_663,
    816_205_918_912_234_752,
    864_569_160_119_536_842,
    915_798_103_530_019_342,
    970_062_552_674_469_456,
    1_027_542_372_575_421_786,
    1_088_428_085_928_025_206,
    1_152_921_504_606_846_976,
    1_221_236_398_591_807_481,
    1_293_599_204_530_468_460,
    1_370_249_776_285_276_345,
    1_451_442_179_953_525_678,
    1_537_445_535_995_216_958,
    1_628_544_911_260_127_140,
    1_725_042_263_870_807_019,
    1_827_257_444_093_416_062,
    1_935_529_254_513_882_635,
    2_050_216_573_033_451_057,
    2_171_699_542_405_898_179,
    2_300_380_830_259_261_285,
];

const fn times(a: i128, b: i128) -> i128 {
    a.saturating_mul(b) >> 60
}

fn over(a: i128, b: i128) -> Option<i128> {
    a.checked_mul(ONE)?.checked_div(b)
}

/// The five numbers of the filter of one band: b0, b1, b2, a1, a2, each divided by a0.
fn filter((sine, cosine): (i128, i128), gain: i8) -> Option<[i128; 5]> {
    let louder = usize::try_from(gain.checked_add(MOST)?).ok()?;
    let louder = *LOUDER.get(louder)?;
    // sin / (2 x width), and the width is 2.
    let half = sine >> 2;
    let (more, less) = (times(half, louder), over(half, louder)?);
    let all = ONE.saturating_add(less);
    let turn = cosine.saturating_mul(-2);
    let parts = [
        ONE.saturating_add(more),
        turn,
        ONE.saturating_sub(more),
        turn,
        ONE.saturating_sub(less),
    ];
    let mut out = [0; 5];
    for (to, part) in out.iter_mut().zip(parts) {
        *to = over(part, all)?;
    }
    Some(out)
}

/// A number with `bits` behind the point as the headset takes it: the upper and then the lower half, 24 bits of it in use.
fn words(value: i128, bits: u32) -> Option<[u8; 4]> {
    let down = 60_u32.checked_sub(bits)?;
    let round = 1_i128.checked_shl(down.checked_sub(1)?)?;
    let value = value.saturating_add(round).checked_shr(down)?;
    let value = value.clamp(i128::from(i32::MIN), i128::from(i32::MAX));
    let [_, third, second, first] = i32::try_from(value).ok()?.to_le_bytes();
    Some([second, first, 0, third])
}

/// One of the two parts: `kind` 1 is what is played, 2 the microphone.
fn part(kind: u8, turns: &[(i128, i128); BANDS], gains: Gains) -> Option<Vec<u8>> {
    let mut filters = Vec::with_capacity(BANDS);
    for (turn, gain) in turns.iter().zip(&gains) {
        filters.push(filter(*turn, *gain)?);
    }
    // Nothing may be larger than 1, with some room.
    let highest = filters.iter().map(|[b0, ..]| b0.saturating_abs()).max()?;
    let scale = highest.max(ONE).checked_mul(119)?.checked_div(100)?;
    // The numbers after the head: one for the count, ten for each band, two for the scale.
    let mut out = vec![kind, 0, 53, 0, 5, 0];
    for [b0, b1, b2, a1, a2] in filters {
        out.extend(words(over(b0, scale)?, 31)?);
        out.extend(words(over(b1, scale)?, 30)?);
        out.extend(words(over(b2, scale)?, 31)?);
        out.extend(words(a1, 30)?);
        out.extend(words(a2, 31)?);
    }
    out.extend(words(scale, 26)?);
    Some(out)
}

/// The parameters of a change.
fn change(place: u8, gains: Gains) -> Option<Vec<u8>> {
    let mut out = vec![place, 5];
    for (hertz, gain) in HERTZ.iter().zip(&gains) {
        out.extend(hertz.to_be_bytes());
        out.extend([gain.cast_unsigned(), WIDTH]);
    }
    // The count again, a byte nobody can name, the length of the rest.
    out.extend([0x05, 0x5A, 0xE3, 0x00]);
    out.extend([0x03, 0x0E, 0, 2, 0, 0, 0]);
    out.extend(part(1, &PLAYED, gains)?);
    out.extend(part(2, &SPOKEN, gains)?);
    Some(out)
}

/// The gains, when the answer to [`Ask::Bands`] has the known bands.
#[must_use]
pub fn gains(answer: &[u8]) -> Option<Gains> {
    let [_place, 5, bands @ ..] = answer else {
        return None;
    };
    let mut out = [0; BANDS];
    let bands = bands.get(..20)?.as_chunks::<4>().0;
    for ((to, hertz), band) in out.iter_mut().zip(HERTZ).zip(bands) {
        let [high, low, gain, WIDTH] = band else {
            return None;
        };
        let gain = gain.cast_signed();
        if u16::from_be_bytes([*high, *low]) != hertz || !(-MOST..=MOST).contains(&gain) {
            return None;
        }
        *to = gain;
    }
    Some(out)
}

/// The function of a question, for its answer.
#[must_use]
pub const fn function_of(ask: Ask) -> u8 {
    match ask {
        Ask::Find => 0,
        Ask::Bands => 1,
        Ask::Use(_) | Ask::Keep(_) => 2,
    }
}

/// The frames of a message to the headset: 56 bytes of it in the first, 60 in each other, which are sent one after the other.
fn frames(message: &[u8]) -> Option<Vec<Frame>> {
    let [high, low] = u16::try_from(message.len()).ok()?.to_be_bytes();
    let (first, rest) = message.split_at(message.len().min(FIRST));
    let head = [BRIDGE, 0x10 | SOFTWARE_ID, high, low];
    let mut parts = vec![[&head[..], first].concat()];
    parts.extend(rest.chunks(LATER).map(<[u8]>::to_vec));
    let last = parts.len().checked_sub(1)?;
    let mut out = Vec::with_capacity(parts.len());
    for (n, part) in parts.into_iter().enumerate() {
        let length = u8::try_from(part.len()).ok()?.checked_add(1)?;
        let number = u8::try_from(n).ok()?.checked_mul(2)?;
        let flags = number | u8::from(n < last);
        out.push(Frame {
            bytes: [&[0x51, length, flags][..], &part].concat(),
        });
    }
    Some(out)
}

/// Makes the frames for `ask`; `feature` is where this headset said that it has the equalizer.
///
/// # Errors
/// [`Refusal`] for another model, and for a gain that is not offered.
pub fn encode(model: &Model, ask: Ask, feature: Option<Feature>) -> Result<Vec<Frame>, Refusal> {
    const COMMAND: u32 = (EQUALIZER as u32) << 8;
    if model.family != Family::Centurion || model.extra(Extra::Band(0)).is_none() {
        return Err(Refusal::NotOnModel(super::NO_QUESTION));
    }
    let place = || {
        let found = feature.filter(|f| f.id == EQUALIZER && f.index != 0);
        found.ok_or(Refusal::NotOnModel(super::NO_QUESTION))
    };
    let (index, about) = match ask {
        Ask::Find => (0, Some(EQUALIZER.to_be_bytes().to_vec())),
        Ask::Bands => (place()?.index, Some(vec![0])),
        Ask::Use(gains) => (place()?.index, change(0, gains)),
        Ask::Keep(gains) => (place()?.index, change(KEPT, gains)),
    };
    let function = function_of(ask);
    if index != 0 && !SENT.iter().any(|s| s.function == function) {
        return Err(Refusal::NotListed(COMMAND | u32::from(function)));
    }
    let about = about.ok_or(Refusal::Value(COMMAND | u32::from(function)))?;
    let head = [0, index, (function << 4) | SOFTWARE_ID];
    frames(&[&head[..], &about].concat()).ok_or(Refusal::Value(COMMAND))
}

#[cfg(test)]
mod tests;
