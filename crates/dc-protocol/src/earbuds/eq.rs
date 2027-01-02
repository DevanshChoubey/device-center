//! The equalizer of the person's own on SOUNDPEATS, TRUEFREE and `EarFun`: one frame per band, which the earbuds never say back.
//!
//! derived-upstream: PairFree 67877f47, `docs/soundpeats/PROTOCOL.md` sections 4 and 11 and `docs/earfun/PROTOCOL.md` section 6, which
//! read the makers' apps (`PeatsAudio` 1.9.45, `EarFun` Audio 20.1.61) and name the class of each part: official under rule H2.
//! The frames are checked against recordings of both apps' writes (`eq/tests.rs`). No code was copied.
//!
//! A [`Curve`] is in tenths of a dB. Here it takes the steps of the maker's own sliders, whole decibels: -6 to +6 dB, and -10 to
//! +10 dB on the six-band `EarFun` models, whose app has that range. Each step is added to the model's own starting curve, and the master gain is the one the maker's
//! app sends, so nothing is louder than its app makes it. No older curve can be put back: the earbuds do not tell it.

use serde::{Deserialize, Serialize};

use super::Protocol;
use super::models::{Maker, Model};

mod table;

/// The commands that carry a band.
pub const COMMANDS: &[u16] = &[0x0E01, 0x0E02, 0x2095];

/// Where each maker's frames are from (rule H2): a reading of the maker's app that names the class of each part, pinned.
pub const SOURCES: &[(&str, &str)] = &[
    (
        "PeatsAudio 1.9.45 and SOUNDPEATS 2.5.3",
        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundpeats/PROTOCOL.md#L187-L265",
    ),
    (
        "EarFun Audio 20.1.61, `BaseEquailzerProtocol`",
        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/earfun/PROTOCOL.md#L174-L205",
    ),
];

/// The most bands a curve of any model has.
pub const MAX_BANDS: usize = 16;

/// A curve: the gain of each of the model's sliders, in tenths of a dB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Curve {
    len: u8,
    steps: [i8; MAX_BANDS],
}

impl Curve {
    /// The curve of `steps`; `None` for none or for more than [`MAX_BANDS`].
    #[must_use]
    pub fn new(steps: &[i8]) -> Option<Self> {
        let len = u8::try_from(steps.len()).ok().filter(|n| *n > 0)?;
        let mut all = [0; MAX_BANDS];
        all.get_mut(..steps.len())?.copy_from_slice(steps);
        Some(Self { len, steps: all })
    }

    /// The maker's starting curve: every slider in the middle.
    #[must_use]
    pub fn flat(bands: usize) -> Option<Self> {
        Self::new([0; MAX_BANDS].get(..bands)?)
    }

    /// The gains in tenths of a dB, band by band.
    #[must_use]
    pub fn steps(&self) -> &[i8] {
        self.steps.get(..usize::from(self.len)).unwrap_or_default()
    }

    /// The same curve with band `at` at `step` tenths; unchanged where there is no such band.
    #[must_use]
    pub fn with(mut self, at: usize, step: i8) -> Self {
        if at < usize::from(self.len)
            && let Some(band) = self.steps.get_mut(at)
        {
            *band = step;
        }
        self
    }
}

/// How the bands go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// SOUNDPEATS `0E 01`: the number of bands and the band in one byte.
    Peats1,
    /// SOUNDPEATS `0E 02`: a byte for each.
    Peats2,
    /// `EarFun` on Qualcomm: `0E 01`, the band as `A1` and up.
    EarfunIndex,
    /// The same, each band ended with `0D`.
    EarfunIndexCr,
    /// `EarFun`'s own frame `20 95`: a byte for the number of bands and one for the band.
    EarfunCount,
}

/// A slider: its frequency in tenths of a hertz, the frequency and Q as the wire has them, and the gain at the middle in 1/60 dB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Band {
    tenths: u32,
    hz3: u16,
    q: u16,
    base: i16,
}

/// A band that goes with every curve, as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Fixed {
    hz3: u16,
    q: u16,
    gain: i16,
}

/// The equalizer of one model.
#[derive(Debug, PartialEq, Eq)]
pub struct Spec {
    form: Form,
    bands: &'static [Band],
    fixed: &'static [Fixed],
    /// One master gain for every curve, or one for each highest step from `min` to `max`.
    master: &'static [i16],
    min: i8,
    max: i8,
}

/// The firmware codes whose curve the maker's app was recorded writing to a real pair (PairFree `data/soundpeats/test_vectors.json`,
/// `eq_layout`, `docs/soundpeats/PROTOCOL.md` section 11, and for S19 and S22 the "curves `PeatsAudio` sent" of
/// `data/soundpeats/reports/S19_0.2.9_recording.txt` and `S22_0.7.5_recording.txt`). On every other model nobody is known to
/// have tried it.
const RECORDED: &[&str] = &["S19", "S2", "S22", "S5", "S7", "T2"];

impl Spec {
    /// Each slider's frequency, in tenths of a hertz.
    pub fn frequencies(&self) -> impl Iterator<Item = u32> + '_ {
        self.bands.iter().map(|b| b.tenths)
    }

    /// The lowest and the highest step of a slider, in dB.
    #[must_use]
    pub fn range(&self) -> (i8, i8) {
        (self.min, self.max)
    }

    /// Whether `curve` has one whole number of dB for each slider, all in the range.
    #[must_use]
    pub fn takes(&self, curve: &Curve) -> bool {
        curve.steps().len() == self.bands.len()
            && curve.steps().iter().all(|s| {
                s.checked_rem(10) == Some(0)
                    && (self.min..=self.max).contains(&s.checked_div(10).unwrap_or(i8::MAX))
            })
    }

    /// The command and payload of each band, in order; `None` for a curve the model does not take.
    #[must_use]
    pub(super) fn frames(&self, curve: &Curve) -> Option<Vec<(u16, Vec<u8>)>> {
        if !self.takes(curve) {
            return None;
        }
        let master = match self.master {
            [one] => *one,
            many => {
                let peak = curve.steps().iter().copied().max()?.checked_div(10)?;
                let at = i16::from(peak).checked_sub(i16::from(self.min))?;
                *many.get(usize::try_from(at).ok()?)?
            }
        };
        let sliders = self.bands.iter().zip(curve.steps()).map(|(b, step)| {
            // A tenth of a dB is six of the wire's sixtieths.
            let gain = b.base.checked_add(i16::from(*step).checked_mul(6)?)?;
            Some((b.hz3, b.q, gain))
        });
        let fixed = self.fixed.iter().map(|f| Some((f.hz3, f.q, f.gain)));
        // SOUNDPEATS sends the fixed bands first, `EarFun` last.
        let bands: Option<Vec<_>> = match self.form {
            Form::Peats1 | Form::Peats2 => fixed.chain(sliders).collect(),
            Form::EarfunIndex | Form::EarfunIndexCr | Form::EarfunCount => {
                sliders.chain(fixed).collect()
            }
        };
        let bands = bands?;
        let count = u8::try_from(bands.len()).ok()?;
        bands
            .iter()
            .enumerate()
            .map(|(at, (hz3, q, gain))| {
                let at = u8::try_from(at).ok()?;
                let number = at.checked_add(1)?;
                let (command, mut payload) = match self.form {
                    Form::Peats1 => (0x0E01, vec![count.checked_mul(16)?.checked_add(number)?]),
                    Form::Peats2 => (0x0E02, vec![count, number]),
                    Form::EarfunIndex | Form::EarfunIndexCr => {
                        (0x0E01, vec![0xA1_u8.checked_add(at)?])
                    }
                    Form::EarfunCount => (0x2095, vec![count, number]),
                };
                for part in [
                    master.to_be_bytes(),
                    hz3.to_be_bytes(),
                    gain.to_be_bytes(),
                    q.to_be_bytes(),
                ] {
                    payload.extend(part);
                }
                if self.form == Form::EarfunIndexCr {
                    payload.push(0x0D);
                }
                Some((command, payload))
            })
            .collect()
    }
}

/// The equalizer of `model`, which told the firmware code `code`; `None` where no source gives one. SOUNDPEATS goes by the code
/// that the earbuds told, so a name with several codes gets the curve of its own.
#[must_use]
pub fn spec(model: &Model, code: Option<&str>) -> Option<&'static Spec> {
    let (key, list) = match model.maker {
        Maker::Soundpeats | Maker::Truefree if model.protocol == Protocol::Soundpeats => {
            let code = code.filter(|c| model.codes.contains(c))?;
            (code, table::BY_CODE)
        }
        Maker::Earfun => (model.name, table::BY_NAME),
        Maker::Soundpeats
        | Maker::Truefree
        | Maker::OneMore
        | Maker::Technics
        | Maker::Moondrop
        | Maker::Motorola
        | Maker::Baseus
        | Maker::Haylou
        | Maker::Qcy
        | Maker::Tozo
        | Maker::Google
        | Maker::Beats
        | Maker::Jbl
        | Maker::Shokz
        | Maker::Skullcandy => return None,
    };
    list.iter().find(|(k, _)| *k == key).map(|(_, s)| *s)
}

/// Whether nobody is known to have tried a curve on the model with firmware code `code`.
#[must_use]
pub fn untried(code: Option<&str>) -> bool {
    !code.is_some_and(|c| RECORDED.contains(&c))
}

#[cfg(test)]
mod tests;
