//! The later Logitech headsets: G522, G325 and PRO X 3 LIGHTSPEED. Their battery is asked as that of a PRO X 2.

use dc_protocol::headsets::centurion;
use dc_protocol::headsets::guard::addressed::{
    Ask, Bands, EQUALIZER, FROM_VERSION, GAIN, NOISE, Times, encode, gains_of, is_known_range,
    sidetone,
};
use dc_protocol::headsets::guard::{FEATURE_TIMER, FEATURE_VOICE, Feature};
use dc_protocol::headsets::hidpp::{self, Reply};
use dc_protocol::headsets::models::Extra;

use super::{Fault, Features, HeadsetSetting, Talk, first, out_of_range};

impl Talk<'_> {
    /// Asks the headset, or tells it something, and returns the parameters of its answer.
    fn later(&mut self, ask: Ask, feature: Option<Feature>) -> Result<Vec<u8>, Fault> {
        let frame = encode(self.model, ask, feature)?;
        let index = feature.map_or(0, |f| f.index);
        let (_, function) = ask.command();
        self.sent |= ask.changes();
        self.link.write(&frame)?;
        self.hear(super::REPLY_SLICES, |report| {
            match centurion::headset(index, function, report) {
                Reply::Answer(parameters) => Some(Ok(parameters.to_vec())),
                Reply::Error(_) => Some(Err(Fault::Declined)),
                Reply::Other => None,
            }
        })
    }

    /// `None` when the headset does not have it.
    fn later_find(&mut self, id: u16) -> Result<Option<Feature>, Fault> {
        let said = self.later(Ask::Find(id), None)?;
        Ok(hidpp::feature(id, &said))
    }

    /// Looks for the sidetone and the timer.
    pub(super) fn later_settings(&mut self, known: &mut Features) -> Result<(), Fault> {
        if self.model.sidetone.is_change() {
            let voice = self.later_find(FEATURE_VOICE)?;
            known.sidetone = voice.filter(|f| f.version >= FROM_VERSION);
            known.timer = self.later_find(FEATURE_TIMER)?;
        }
        Ok(())
    }

    /// The number of the microphone, and the level.
    fn later_voice(&mut self, known: &Features) -> Result<(u8, u8), Fault> {
        let feature = known.sidetone.ok_or(Fault::Missing)?;
        let said = self.later(Ask::Sidetone, Some(feature))?;
        let (microphone, level) = sidetone(&said).ok_or(Fault::Missing)?;
        if level > self.model.sidetone_max {
            return Err(out_of_range("sidetone level", level));
        }
        Ok((microphone, level))
    }

    pub(super) fn later_sidetone(&mut self, known: &Features) -> Result<u8, Fault> {
        self.later_voice(known).map(|(_, level)| level)
    }

    fn later_times(&mut self, known: &Features) -> Result<Times, Fault> {
        let feature = known.timer.ok_or(Fault::Missing)?;
        let said = self.later(Ask::Times, Some(feature))?;
        Times::read(&said).ok_or(Fault::Missing)
    }

    pub(super) fn later_power_off(&mut self, known: &Features) -> Result<u8, Fault> {
        self.later_times(known).map(Times::minutes)
    }

    /// Changes the sidetone or the timer. What is set already is not sent: the headset refuses that.
    pub(super) fn later_set(
        &mut self,
        known: &mut Features,
        setting: HeadsetSetting,
    ) -> Result<(), Fault> {
        self.is_on(known)?;
        match setting {
            HeadsetSetting::Sidetone(level) => {
                let (microphone, now) = self.later_voice(known)?;
                if now != level {
                    self.later(Ask::SetSidetone { microphone, level }, known.sidetone)?;
                }
            }
            HeadsetSetting::PowerOff(minutes) => {
                let times = self.later_times(known)?;
                if times.minutes() != minutes {
                    self.later(Ask::SetTimes(times.with(minutes)), known.timer)?;
                }
            }
            HeadsetSetting::Equalizer(_) | HeadsetSetting::Extra(..) => return Err(Fault::Missing),
        }
        Ok(())
    }

    /// The bands, when the first equalizer is in use and its gains have the known range.
    pub(super) fn later_bands(&mut self, known: &mut Features) -> Result<Bands, Fault> {
        if let Some(bands) = self.said.bands {
            return Ok(bands);
        }
        if known.no_equalizer {
            return Err(Fault::Missing);
        }
        if known.equalizer.is_none() {
            let found = self.later_find(EQUALIZER)?;
            let found = found.filter(|f| f.version >= FROM_VERSION);
            if let Some(feature) = found
                && is_known_range(&self.later(Ask::Range, Some(feature))?)
            {
                known.equalizer = found;
            }
            known.no_equalizer = known.equalizer.is_none();
        }
        let feature = Some(known.equalizer.ok_or(Fault::Missing)?);
        // It has places for more, which the sources do not write to in the same way.
        if first(&self.later(Ask::InUse, feature)?)? != 0 {
            return Err(Fault::Missing);
        }
        let bands = Bands::read(&self.later(Ask::Bands, feature)?).ok_or(Fault::Missing)?;
        self.said.bands = Some(bands);
        Ok(bands)
    }

    /// Sends all ten bands.
    pub(super) fn send_later(&mut self, known: &Features, bands: Bands) -> Result<(), Fault> {
        self.said.bands = None;
        self.later(Ask::SetBands(bands), known.equalizer)?;
        self.pause(1)
    }

    /// Where the gain of the microphone is, when the headset takes at least the range that is offered.
    fn later_gain(&mut self, known: &mut Features) -> Result<(Feature, i8), Fault> {
        let (low, high) = gains_of(self.model).ok_or(Fault::Missing)?;
        if known.gain.is_none() {
            let feature = self.later_find(GAIN)?.ok_or(Fault::Missing)?;
            let range = self.later(Ask::GainRange, Some(feature))?;
            let [lowest, highest, ..] = *range else {
                return Err(Fault::Missing);
            };
            if lowest.cast_signed() > low || highest.cast_signed() < high {
                return Err(Fault::Missing);
            }
            known.gain = Some(feature);
        }
        Ok((known.gain.ok_or(Fault::Missing)?, low))
    }

    /// A further setting.
    pub(super) fn later_extra(&mut self, known: &mut Features, what: Extra) -> Result<u8, Fault> {
        if let Some(band) = what.band().map(usize::from) {
            let bands = self.later_bands(known)?;
            self.said.hertz = bands.hertz(band);
            return bands.gain(band).ok_or(Fault::Missing);
        }
        if what == Extra::NoiseFilter {
            if known.noise.is_none() {
                known.noise = self.later_find(NOISE)?;
            }
            let feature = Some(known.noise.ok_or(Fault::Missing)?);
            return match first(&self.later(Ask::Noise, feature)?)? {
                on @ 0..=1 => Ok(on),
                other => Err(out_of_range("noise filter", other)),
            };
        }
        if what != Extra::MicrophoneLevel {
            return Err(Fault::Missing);
        }
        let (feature, low) = self.later_gain(known)?;
        let gain = first(&self.later(Ask::Gain, Some(feature))?)?;
        let above = i16::from(gain.cast_signed()).checked_sub(i16::from(low));
        let above = above.and_then(|v| u8::try_from(v).ok());
        above.ok_or(out_of_range("microphone level", gain))
    }

    /// Changes a further setting and returns what the headset then says it has.
    pub(super) fn later_change(
        &mut self,
        known: &mut Features,
        what: Extra,
        value: u8,
    ) -> Result<u8, Fault> {
        self.is_on(known)?;
        if self.later_extra(known, what)? == value {
            return Ok(value);
        }
        if what.band().is_some() {
            return self.change_band(known, what, value);
        }
        if what == Extra::NoiseFilter {
            self.later(Ask::SetNoise(value == 1), known.noise)?;
        } else {
            let (feature, low) = self.later_gain(known)?;
            let gain = low.checked_add_unsigned(value).ok_or(Fault::Missing)?;
            self.later(Ask::SetGain(gain), Some(feature))?;
        }
        self.pause(1)?;
        self.later_extra(known, what)
    }
}
