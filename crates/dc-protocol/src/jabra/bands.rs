// Facts (what a preset of the vendor's app is, and that the app takes the limits of the earbuds) from Omega-Destroyer/PairFree
// (GPL-3.0), `docs/jabra/PROTOCOL.md` L96-L110 and L155-L161, commit 67877f47, read 2026-12-29. No code or file taken.

//! The bands of an equalizer that says them itself: the earbuds of [`super::gaia`]. The others have five known ones
//! ([`super::messages::GAIN_LIMITS`]).

use super::messages::{EqPreset, Equalizer};

/// How many bands there are. The presets of the vendor's app have five numbers, so another count is not read.
pub const COUNT: usize = 5;
/// The most decibels a band may say. More is no equalizer we know, and more likely another unit than a real limit.
const MOST: u8 = 12;
/// Sixtieths in a decibel.
const SIXTIETHS: i16 = 60;

/// Five bands, low to high, as the earbuds report them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Bands {
    hertz: [u16; COUNT],
    highest: [u8; COUNT],
}

impl Bands {
    /// The bands with these centres and highest gains (decibels). `None` when they are no equalizer we can offer: the centres
    /// rise, and every gain is known and not beyond [`MOST`].
    #[must_use]
    pub fn new(hertz: [u16; COUNT], highest: [u8; COUNT]) -> Option<Self> {
        let rises = hertz.first() != Some(&0) && hertz.is_sorted_by(|low, high| low < high);
        (rises && highest.iter().all(|g| (1..=MOST).contains(g))).then_some(Self { hertz, highest })
    }

    /// The centre of each band.
    #[must_use]
    pub const fn hertz(self) -> [u16; COUNT] {
        self.hertz
    }

    /// The most each band can be raised or lowered, in sixtieths of a decibel.
    #[must_use]
    pub fn limits(self) -> [i16; COUNT] {
        self.highest
            .map(|decibels| i16::from(decibels).saturating_mul(SIXTIETHS))
    }

    /// Whether every gain is inside the limits.
    #[must_use]
    pub fn fits(self, gains: [i16; COUNT]) -> bool {
        gains
            .into_iter()
            .zip(self.limits())
            .all(|(gain, limit)| gain.unsigned_abs() <= limit.unsigned_abs())
    }

    /// The gains of a preset: the app's part of each band's highest gain, cut off towards 0.
    #[must_use]
    pub fn preset(self, preset: EqPreset) -> [i16; COUNT] {
        let mut gains = self.limits();
        for (gain, percent) in gains.iter_mut().zip(percent(preset)) {
            *gain = gain.saturating_mul(percent) / 100;
        }
        gains
    }

    /// The preset with these gains, or the gains.
    #[must_use]
    pub fn curve(self, gains: [i16; COUNT]) -> Equalizer {
        EqPreset::ALL
            .into_iter()
            .find(|p| self.preset(*p) == gains)
            .map_or(Equalizer::Custom(gains), Equalizer::Preset)
    }

    /// The gains of a curve.
    #[must_use]
    pub fn gains(self, curve: Equalizer) -> [i16; COUNT] {
        match curve {
            Equalizer::Preset(preset) => self.preset(preset),
            Equalizer::Custom(gains) => gains,
        }
    }
}

/// What a preset is, as a part of each band's highest gain.
const fn percent(preset: EqPreset) -> [i16; COUNT] {
    match preset {
        EqPreset::Neutral => [0, 0, 0, 0, 0],
        EqPreset::BassBoost => [60, -33, 0, 0, 0],
        EqPreset::Smooth => [0, 33, 0, -33, 0],
        EqPreset::Speech => [-60, 0, 0, 17, -20],
        EqPreset::TrebleBoost => [-20, -33, 0, 33, 40],
        EqPreset::Energize => [40, 0, -33, -17, 30],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERTZ: [u16; 5] = [60, 250, 1000, 4000, 8000];

    // provenance: derived-doc, PairFree 67877f47 JabraGaiaSessionTest L112-L117: 6 dB each way, "Bass boost" is 216 and -118, and 7 dB is
    // refused. PROTOCOL.md L108: another limit for each band.
    #[test]
    fn a_preset_is_a_part_of_what_the_earbuds_allow() {
        let six = Bands::new(HERTZ, [6; 5]).unwrap();
        assert_eq!(six.preset(EqPreset::BassBoost), [216, -118, 0, 0, 0]);
        assert_eq!(six.preset(EqPreset::Energize), [144, 0, -118, -61, 108]);
        assert_eq!(six.limits(), [360; 5]);
        assert!(six.fits([360, -360, 0, 0, 0]));
        assert!(!six.fits([420, 0, 0, 0, 0]) && !six.fits([0, 0, 0, 0, -361]));
        assert!(!six.fits([i16::MIN, 0, 0, 0, 0]));
        let mixed = Bands::new(HERTZ, [12, 6, 3, 3, 10]).unwrap();
        assert_eq!(
            mixed.preset(EqPreset::TrebleBoost),
            [-144, -118, 0, 59, 240]
        );
        for preset in EqPreset::ALL {
            for bands in [six, mixed] {
                assert!(bands.fits(bands.preset(preset)));
                let curve = bands.curve(bands.preset(preset));
                assert_eq!(curve, Equalizer::Preset(preset));
                assert_eq!(bands.gains(curve), bands.preset(preset));
            }
        }
        let own = [1, 2, 3, 4, 5];
        assert_eq!(six.curve(own), Equalizer::Custom(own));
        assert_eq!(six.gains(Equalizer::Custom(own)), own);
    }

    // our rule: what we cannot place is not offered
    #[test]
    fn strange_bands_are_none() {
        for highest in [[6, 6, 6, 6, 0], [13, 6, 6, 6, 6], [30, 24, 24, 24, 40]] {
            assert_eq!(Bands::new(HERTZ, highest), None, "{highest:?}");
        }
        for hertz in [
            [0, 250, 1000, 4000, 8000],
            [60, 60, 1000, 4000, 8000],
            [8000, 4000, 1000, 250, 60],
        ] {
            assert_eq!(Bands::new(hertz, [6; 5]), None, "{hertz:?}");
        }
    }
}
