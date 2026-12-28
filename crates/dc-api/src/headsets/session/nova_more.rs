//! The newer Arctis Nova headsets: what they have beside sidetone and timer.
//!
//! One answer holds several settings, so an answer that came in a round of reading is used again and not asked for twice. Asking a Nova 5
//! often made it crackle (`loteran/Arctis-Sound-Manager` cf5ece8, `devices/nova_5.yaml` L63-L70), so an answer that nothing else needs is
//! asked for once ([`super::asked_once`]).

use dc_protocol::headsets::guard::Request;
use dc_protocol::headsets::guard::nova::{
    self as guard, Ask, Bands, Block, Curve, bands, encode, gain, with_gain,
};
use dc_protocol::headsets::models::{Extra, Family};
use dc_protocol::headsets::told::Told;

use super::{Fault, Features, SAVE_SLICES, Talk};

/// The ten gains of the own preset of a Nova Pro Wireless, and the shares of its line-out, in the answer to `20`
/// (Linux-Arctis-Manager 1ccd4e4, `base_arctis_nova_pro_wireless.yaml` L189-L219).
const GAINS: usize = 7;
const SHARES: usize = 22;
/// The maker's app waits 0.6 s between the name of an equalizer and its bands (the same project, `base_arctis_nova_7_gen2.yaml` L483-L496).
const NAME_SLICES: u32 = 6;

/// Which equalizer a band is of, on a headset with full bands.
const fn curve_of(what: Extra) -> Option<Curve> {
    if matches!(what, Extra::Band(_)) {
        Some(Curve::Dongle)
    } else if matches!(what, Extra::BluetoothBand(_)) {
        Some(Curve::Bluetooth)
    } else if matches!(what, Extra::MicrophoneBand(_)) {
        Some(Curve::Microphone)
    } else {
        None
    }
}

impl Talk<'_> {
    /// Whether it is one of these headsets.
    pub(super) fn is_nova(&self) -> bool {
        matches!(
            self.model.family,
            Family::NovaPro | Family::NovaPercent | Family::NovaFive
        )
    }

    /// The answer that has `block`, from this round or asked for now.
    fn nova_block(&mut self, block: Block) -> Result<Vec<u8>, Fault> {
        let five = self.model.family == Family::NovaFive;
        let (command, number) = match block {
            Block::Status => (0xB0, None),
            Block::Audio => (0x20, None),
            Block::Power => (0xA0, None),
            Block::Screen => (0x80, None),
            Block::Curve(Curve::Dongle) if five => (0x20, None),
            Block::Curve(_) if five => (0x22, None),
            Block::Curve(curve) => (0x32, Some(curve.number())),
        };
        let pro = self.model.family == Family::NovaPro;
        let is_it = move |r: &[u8]| match (pro, r) {
            (true, [6, c, ..]) | (false, [c, ..]) if *c != command => false,
            (true, [6, _, ..]) => true,
            (false, [_, n, ..]) => number.is_none_or(|number| number == *n),
            _ => false,
        };
        if let Some(known) = self.said.heard.iter().find(|r| is_it(r)) {
            return Ok(known.clone());
        }
        let key = (command, number);
        if self.said.silent.contains(&key) {
            return Err(Fault::NoReply);
        }
        let frame = match (block, command) {
            (Block::Status, _) => super::encode(self.model, Request::Status, None)?,
            (_, 0x20) => super::encode(self.model, Request::Sidetone, None)?,
            (Block::Power, _) => super::encode(self.model, Request::PowerOff, None)?,
            (Block::Curve(curve), _) => encode(self.model, &Ask::Curve(curve))?,
            (Block::Screen | Block::Audio, _) => encode(self.model, &Ask::Screen)?,
        };
        self.link.write(&frame)?;
        let answer = self.hear(super::REPLY_SLICES, |r| is_it(r).then(|| Ok(r.to_vec())));
        if answer == Err(Fault::NoReply) {
            self.said.silent.push(key);
        }
        answer
    }

    /// `request` had no answer: the settings that are in the same one do not ask again in this round.
    pub(super) fn note_silence(&mut self, request: Request) {
        let command = match request {
            Request::Status => 0xB0,
            Request::Sidetone => 0x20,
            Request::PowerOff if self.model.family == Family::NovaPro => 0xB0,
            Request::PowerOff => 0xA0,
            Request::Charging
            | Request::Connection
            | Request::SetSidetone(_)
            | Request::SetPowerOff(_)
            | Request::Save
            | Request::FindFeature(_) => return,
        };
        self.said.silent.push((command, None));
    }

    /// The ten bands of an equalizer.
    fn nova_bands(&mut self, curve: Curve) -> Result<Bands, Fault> {
        let answer = self.nova_block(Block::Curve(curve))?;
        bands(self.model, curve, &answer).ok_or(Fault::Missing)
    }

    /// `N` bytes of the sound settings of a Nova Pro Wireless, none above `most`.
    fn nova_part<const N: usize>(&mut self, from: usize, most: u8) -> Result<[u8; N], Fault> {
        let answer = self.nova_block(Block::Audio)?;
        let part = answer.get(from..).and_then(|rest| rest.get(..N));
        let part = part.and_then(|p| <[u8; N]>::try_from(p).ok());
        let part = part.ok_or(Fault::NoReply)?;
        match part.iter().find(|v| **v > most) {
            Some(raw) => Err(super::out_of_range("sound setting", *raw)),
            None => Ok(part),
        }
    }

    /// The four shares of the line-out: the computer, a byte that means nothing, what is plugged in, the microphone.
    fn shares(&mut self) -> Result<[u8; 3], Fault> {
        let [computer, _, aux, microphone] = self.nova_part::<4>(SHARES, 100)?;
        Ok([computer, aux, microphone])
    }

    /// What it only tells.
    pub(super) fn nova_told(&mut self, what: Told) -> Result<u8, Fault> {
        let answer = self.nova_block(Block::Status)?;
        what.read(self.model, &answer).ok_or(Fault::NoReply)
    }

    /// One further setting, and of a band its frequency.
    pub(super) fn nova_extra(&mut self, what: Extra) -> Result<u8, Fault> {
        if let Some(setting) = guard::setting(self.model, what) {
            let answer = self.nova_block(setting.block)?;
            let raw = *answer.get(setting.at).ok_or(Fault::NoReply)?;
            return self.a_value(what, raw);
        }
        if let Some(share) = share_of(what) {
            return self.shares()?.get(share).copied().ok_or(Fault::Missing);
        }
        let band = what.band().ok_or(Fault::Missing)?;
        if self.model.family == Family::NovaPro {
            let gains = self.nova_part::<10>(GAINS, 40)?;
            return gains.get(usize::from(band)).copied().ok_or(Fault::Missing);
        }
        let curve = curve_of(what).ok_or(Fault::Missing)?;
        let bands = self.nova_bands(curve)?;
        let (value, hertz) = gain(self.model, &bands, band).ok_or(Fault::Missing)?;
        self.said.hertz = Some(hertz).filter(|h| *h <= 20_000);
        Ok(value)
    }

    /// `raw`, when the setting can have it at all: a level may be one that is not offered.
    fn a_value(&self, what: Extra, raw: u8) -> Result<u8, Fault> {
        let offer = self.model.extra(what).ok_or(Fault::Missing)?;
        let silent = what == Extra::MicrophoneLevel && raw == 0;
        if silent || offer.takes(raw) {
            Ok(raw)
        } else {
            Err(super::out_of_range(what.title(), raw))
        }
    }

    fn nova_send(&mut self, ask: &Ask) -> Result<(), Fault> {
        let frame = encode(self.model, ask)?;
        self.sent = true;
        self.said.heard.clear();
        self.link.write(&frame)?;
        Ok(())
    }

    /// Changes a further setting and returns what the headset then says it has.
    pub(super) fn nova_change(
        &mut self,
        features: &mut Features,
        what: Extra,
        value: u8,
    ) -> Result<u8, Fault> {
        self.is_on(features)?;
        let says = match (curve_of(what), what.band()) {
            (Some(curve), Some(band)) if self.model.family != Family::NovaPro => {
                self.change_curve(features, curve, band, value)?
            }
            _ => {
                let ask = self.nova_ask(what, value)?;
                self.nova_send(&ask)?;
                self.pause(1)?;
                self.is_on(features)?;
                self.nova_extra(what)?
            }
        };
        // A Nova 5 and a Nova 3 keep it by themselves, as SteelSeries' description has no command for it.
        if says != value || self.model.family == Family::NovaFive {
            return Ok(says);
        }
        if what.band().is_some() {
            // Not after each step of a slider.
            features.unsaved = true;
            return Ok(says);
        }
        self.send(Request::Save, None)?;
        self.pause(SAVE_SLICES)?;
        features.unsaved = false;
        Ok(says)
    }

    /// The report for a setting that shares its report with nothing, or whose others are read and go back as they are.
    fn nova_ask(&mut self, what: Extra, value: u8) -> Result<Ask, Fault> {
        if let Some(share) = share_of(what) {
            let mut shares = self.shares()?;
            *shares.get_mut(share).ok_or(Fault::Missing)? = value;
            return Ok(Ask::Stream(shares));
        }
        let Some(band) = what.band() else {
            return Ok(Ask::Set(what, value));
        };
        let mut gains = self.nova_part::<10>(GAINS, 40)?;
        *gains.get_mut(usize::from(band)).ok_or(Fault::Missing)? = value;
        Ok(Ask::Gains(gains))
    }

    /// Changes one gain of an equalizer with full bands. Everything else in it goes back byte for byte, and must be the same afterwards.
    fn change_curve(
        &mut self,
        features: &mut Features,
        curve: Curve,
        band: u8,
        value: u8,
    ) -> Result<u8, Fault> {
        let before = self.nova_bands(curve)?;
        let wanted = with_gain(self.model, before, band, value).ok_or(Fault::Missing)?;
        let named = self.model.family == Family::NovaPercent;
        if named {
            self.nova_send(&Ask::Name(curve))?;
            self.pause(NAME_SLICES)?;
        }
        self.nova_send(&Ask::Bands(curve, wanted))?;
        if named {
            self.pause(1)?;
            self.nova_send(&Ask::Apply)?;
        }
        self.pause(1)?;
        self.is_on(features)?;
        let after = self.nova_bands(curve)?;
        let (says, _) = gain(self.model, &after, band).ok_or(Fault::Missing)?;
        // The gain is right and something else is not: that was not asked for, so it does not count.
        if says == value && after != wanted {
            return Err(Fault::NoReply);
        }
        Ok(says)
    }
}

/// Which share of the line-out it is.
const fn share_of(what: Extra) -> Option<usize> {
    if matches!(what, Extra::StreamMain) {
        Some(0)
    } else if matches!(what, Extra::StreamAux) {
        Some(1)
    } else if matches!(what, Extra::StreamMicrophone) {
        Some(2)
    } else {
        None
    }
}
