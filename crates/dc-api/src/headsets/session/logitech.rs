//! Logitech headsets: the lights and the equalizer in the headset.

use dc_protocol::headsets::centurion;
use dc_protocol::headsets::guard::Feature;
use dc_protocol::headsets::guard::logitech::{
    Ask, BANDS, EFFECTS, EQUALIZER, LIGHTS, Zone, encode, function_of, gains, is_known, place_of,
    zones,
};
use dc_protocol::headsets::guard::pro_x_2;
use dc_protocol::headsets::hidpp::{self, Reply};
use dc_protocol::headsets::models::{Extra, Family};

use super::{Fault, Features, Talk};

/// The gain that value 0 is, on both.
const LOWEST: i8 = -12;

fn value_of(gain: i8) -> Result<u8, Fault> {
    let above = gain.checked_sub(LOWEST).and_then(|v| u8::try_from(v).ok());
    above.ok_or(Fault::Missing)
}

fn gain_of(value: u8) -> Result<i8, Fault> {
    let gain = i8::try_from(value).ok().and_then(|v| v.checked_add(LOWEST));
    gain.ok_or(Fault::Missing)
}

impl Talk<'_> {
    /// Asks a HID++ headset, or tells it something, and returns the parameters of its answer.
    fn logitech(&mut self, ask: Ask, feature: Option<Feature>) -> Result<Vec<u8>, Fault> {
        let frame = encode(self.model, ask, feature)?;
        let index = feature.map_or(0, |f| f.index);
        self.sent |= matches!(ask, Ask::SetGains(_) | Ask::Show(..));
        self.link.write(&frame)?;
        self.hear(super::REPLY_SLICES, |report| {
            match hidpp::reply(index, function_of(ask), report) {
                Reply::Answer(parameters) => Some(Ok(parameters.to_vec())),
                Reply::Error(_) => Some(Err(Fault::Declined)),
                Reply::Other => None,
            }
        })
    }

    fn logitech_find(&mut self, id: u16) -> Result<Feature, Fault> {
        let said = self.logitech(Ask::Find(id), None)?;
        hidpp::feature(id, &said).ok_or(Fault::Missing)
    }

    /// Where the equalizer is, when it is the known one, with its frequencies.
    fn logitech_equalizer(&mut self, known: &mut Features) -> Result<Feature, Fault> {
        if let Some(feature) = known.equalizer {
            return Ok(feature);
        }
        let feature = self.logitech_find(EQUALIZER)?;
        if !is_known(&self.logitech(Ask::BandInfo, Some(feature))?) {
            return Err(Fault::Missing);
        }
        let mut hertz = Vec::with_capacity(BANDS);
        for from in [0, 7] {
            let said = self.logitech(Ask::Frequencies(from), Some(feature))?;
            let pairs = said.get(1..).unwrap_or_default().as_chunks::<2>().0;
            hertz.extend(pairs.iter().take(7).map(|pair| u16::from_be_bytes(*pair)));
        }
        hertz.truncate(BANDS);
        known.hertz = <[u16; BANDS]>::try_from(hertz).map_err(|_| Fault::Missing)?;
        known.equalizer = Some(feature);
        Ok(feature)
    }

    fn logitech_gains(&mut self, known: &mut Features) -> Result<[i8; BANDS], Fault> {
        let feature = self.logitech_equalizer(known)?;
        if let Some(gains) = self.said.gains {
            return Ok(gains);
        }
        let said = self.logitech(Ask::Gains, Some(feature))?;
        let said = gains(&said).ok_or(Fault::Missing)?;
        self.said.gains = Some(said);
        Ok(said)
    }

    /// The zones of the lights, when they can say what they show.
    fn logitech_zone(&mut self, known: &mut Features, what: Extra) -> Result<Zone, Fault> {
        let feature = match known.lights {
            Some(feature) => feature,
            None => self.logitech_find(LIGHTS)?,
        };
        if known.lights.is_none() {
            let count = zones(&self.logitech(Ask::LightInfo, Some(feature))?);
            for (number, slot) in (0..count.ok_or(Fault::Missing)?).zip(&mut known.zones) {
                let said = self.logitech(Ask::Zone(number), Some(feature))?;
                let Some((place, effects)) = place_of(&said) else {
                    continue;
                };
                let mut zone = Zone {
                    number,
                    ..Zone::default()
                };
                for effect in 0..effects.min(EFFECTS) {
                    zone.note(&self.logitech(Ask::Effect(number, effect), Some(feature))?);
                }
                *slot = Some((place, zone));
            }
            known.lights = Some(feature);
        }
        let found = known
            .zones
            .iter()
            .flatten()
            .find(|(place, _)| *place == what);
        found.map(|(_, zone)| *zone).ok_or(Fault::Missing)
    }

    fn logitech_light(&mut self, known: &mut Features, what: Extra) -> Result<u8, Fault> {
        let zone = self.logitech_zone(known, what)?;
        let said = self.logitech(Ask::Shown(zone.number), known.lights)?;
        zone.value(&said).ok_or(Fault::Missing)
    }

    /// A further setting of a Logitech headset.
    pub(super) fn logitech_extra(
        &mut self,
        known: &mut Features,
        what: Extra,
    ) -> Result<u8, Fault> {
        let light = what.band().is_none();
        if (light && known.no_lights) || (!light && known.no_equalizer) {
            return Err(Fault::Missing);
        }
        let answer = self.logitech_value(known, what);
        // Which features it has does not change.
        if answer == Err(Fault::Missing) && light && known.lights.is_none() {
            known.no_lights = true;
        } else if answer == Err(Fault::Missing) && !light {
            known.no_equalizer = known.equalizer.is_none();
        }
        answer
    }

    fn logitech_value(&mut self, known: &mut Features, what: Extra) -> Result<u8, Fault> {
        let Some(band) = what.band().map(usize::from) else {
            return self.logitech_light(known, what);
        };
        let gain = if self.model.family == Family::Centurion {
            self.said.hertz = pro_x_2::HERTZ.get(band).copied();
            self.pro_x_2_gains(known)?.get(band).copied()
        } else {
            let gains = self.logitech_gains(known)?;
            self.said.hertz = known.hertz.get(band).copied();
            gains.get(band).copied()
        };
        value_of(gain.ok_or(Fault::Missing)?)
    }

    /// Changes a further setting and returns what the headset then says it has.
    pub(super) fn logitech_change(
        &mut self,
        known: &mut Features,
        what: Extra,
        value: u8,
    ) -> Result<u8, Fault> {
        self.is_on(known)?;
        if self.model.family == Family::Centurion {
            let band = usize::from(what.band().ok_or(Fault::Missing)?);
            let mut gains = self.pro_x_2_gains(known)?;
            *gains.get_mut(band).ok_or(Fault::Missing)? = gain_of(value)?;
            // Now, and then for after it was switched off: what the maker of g-lite did with a real one, and Solaar does.
            for ask in [pro_x_2::Ask::Use(gains), pro_x_2::Ask::Keep(gains)] {
                self.sent = true;
                self.pro_x_2_eq(ask, known.equalizer)?;
            }
            self.said.few_gains = None;
        } else if let Some(band) = what.band() {
            let mut gains = self.logitech_gains(known)?;
            *gains.get_mut(usize::from(band)).ok_or(Fault::Missing)? = gain_of(value)?;
            self.logitech(Ask::SetGains(gains), known.equalizer)?;
            self.said.gains = None;
        } else {
            let zone = self.logitech_zone(known, what)?;
            let show = zone.show(value).ok_or(Fault::Missing)?;
            self.logitech(Ask::Show(zone.number, show), known.lights)?;
        }
        self.pause(1)?;
        self.logitech_extra(known, what)
    }

    /// Asks a PRO X 2 for its equalizer, or tells it one: several frames for one answer.
    fn pro_x_2_eq(
        &mut self,
        ask: pro_x_2::Ask,
        feature: Option<Feature>,
    ) -> Result<Vec<u8>, Fault> {
        let index = match ask {
            pro_x_2::Ask::Find => 0,
            pro_x_2::Ask::Bands | pro_x_2::Ask::Use(_) | pro_x_2::Ask::Keep(_) => {
                feature.map_or(0, |f| f.index)
            }
        };
        for frame in pro_x_2::encode(self.model, ask, feature)? {
            self.link.write(&frame)?;
        }
        self.hear(super::REPLY_SLICES, |report| {
            match centurion::headset(index, pro_x_2::function_of(ask), report) {
                Reply::Answer(parameters) => Some(Ok(parameters.to_vec())),
                Reply::Error(_) => Some(Err(Fault::Declined)),
                Reply::Other => None,
            }
        })
    }

    fn pro_x_2_gains(&mut self, known: &mut Features) -> Result<pro_x_2::Gains, Fault> {
        if known.equalizer.is_none() {
            let said = self.pro_x_2_eq(pro_x_2::Ask::Find, None)?;
            known.equalizer = hidpp::feature(pro_x_2::EQUALIZER, &said);
        }
        if known.equalizer.is_none() {
            return Err(Fault::Missing);
        }
        if let Some(gains) = self.said.few_gains {
            return Ok(gains);
        }
        let said = self.pro_x_2_eq(pro_x_2::Ask::Bands, known.equalizer)?;
        let gains = pro_x_2::gains(&said).ok_or(Fault::Missing)?;
        self.said.few_gains = Some(gains);
        Ok(gains)
    }
}
