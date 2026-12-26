//! Razer's newer headsets: every answer has the counter of its question, and other programs' answers come, too.

use dc_protocol::headsets::guard::razer::{
    Ask, BATTERY, BLOCK_CALLS, CHARGING, LIGHT, LINK, MINUTES, PRESET, SIDETONE, SIDETONE_MAX,
    SIDETONE_ON, SLEEP, encode, has,
};
use dc_protocol::headsets::models::Extra;
use dc_protocol::headsets::razer::{Reply, reply};
use dc_protocol::headsets::{BatteryReport, Charge, Invalid};

use super::{Battery, Fault, HeadsetSetting, REPLY_SLICES, Talk, with_charging};

/// What stands for "not known", and on a Kraken V4 Pro for "no headset".
const NONE: u8 = 0xFF;

impl Talk<'_> {
    /// Sends one question and waits for its own answer.
    fn razer(&mut self, ask: Ask) -> Result<Vec<u8>, Fault> {
        self.tid = self.tid.wrapping_add(1);
        let [counter, _] = self.tid.to_le_bytes();
        let frame = encode(self.model, ask, counter)?;
        self.sent |= ask.set.is_some();
        self.link.write(&frame)?;
        self.hear(REPLY_SLICES, |report| match reply(ask, counter, report) {
            Reply::Answer(values) => Some(Ok(values.to_vec())),
            Reply::Refused => Some(Err(Fault::Declined)),
            Reply::Other => None,
        })
    }

    fn razer_value(&mut self, id: u8) -> Result<u8, Fault> {
        let values = self.razer(Ask::read(id))?;
        values.first().copied().ok_or(Fault::NoReply)
    }

    /// A value that must be one of `known`.
    fn razer_known(&mut self, id: u8, what: &'static str, known: &[u8]) -> Result<u8, Fault> {
        let raw = self.razer_value(id)?;
        if known.contains(&raw) {
            return Ok(raw);
        }
        Err(Fault::Invalid(Invalid {
            what,
            raw: u16::from(raw),
        }))
    }

    /// The battery. The receiver is asked first whether it has a headset, where it can be.
    pub(super) fn razer_battery(&mut self) -> Result<Battery, Fault> {
        let asks_link = has(self.model, LINK);
        if asks_link && self.razer_value(LINK)? == 0 {
            return Err(Fault::Off);
        }
        let level = match self.razer_value(BATTERY)? {
            NONE if asks_link => return Ok(Ok(BatteryReport::NotReported)),
            NONE => return Err(Fault::Off),
            raw @ 0..=100 => Ok(Charge::Percent(raw)),
            raw => Err(Invalid {
                what: "battery level",
                raw: u16::from(raw),
            }),
        };
        let charging = self.razer_value(CHARGING).map(|state| Some(state > 0));
        with_charging(level, charging)
    }

    /// The sidetone level as heard: 0 while it is switched off.
    pub(super) fn razer_sidetone(&mut self) -> Result<u8, Fault> {
        let on = self.razer_known(SIDETONE_ON, "sidetone switch", &[0, 1])?;
        let level = self.razer_value(SIDETONE)?;
        if level > SIDETONE_MAX {
            return Err(Fault::Invalid(Invalid {
                what: "sidetone level",
                raw: u16::from(level),
            }));
        }
        Ok(if on == 1 { level } else { 0 })
    }

    pub(super) fn razer_power_off(&mut self) -> Result<u8, Fault> {
        // Another program may have set a time that is none of the choices.
        let raw = self.razer_value(SLEEP)?;
        if MINUTES.last().is_some_and(|most| raw <= *most) {
            return Ok(raw);
        }
        Err(Fault::Invalid(Invalid {
            what: "power-off timer",
            raw: u16::from(raw),
        }))
    }

    pub(super) fn razer_extra(&mut self, what: Extra) -> Result<u8, Fault> {
        let id = number_of(what).ok_or(Fault::Missing)?;
        let offer = self.model.extra(what).ok_or(Fault::Missing)?;
        self.razer_known(id, what.title(), &offer.all())
    }

    /// Writes once. A missing answer to a change is no failure yet: what is read afterwards counts.
    fn razer_write(&mut self, id: u8, value: u8) -> Result<(), Fault> {
        match self.razer(Ask::write(id, value)) {
            Ok(_) | Err(Fault::NoReply) => self.pause(1),
            Err(fault) => Err(fault),
        }
    }

    pub(super) fn razer_change(&mut self, setting: HeadsetSetting) -> Result<u8, Fault> {
        // The headset must answer before anything is written to it.
        let _there = self.razer_battery()?;
        match setting {
            HeadsetSetting::Sidetone(0) => {
                self.razer_write(SIDETONE_ON, 0)?;
                self.razer_sidetone()
            }
            HeadsetSetting::Sidetone(level) => {
                // The level first, so that a louder one from before is never heard.
                let on = self.razer_known(SIDETONE_ON, "sidetone switch", &[0, 1])?;
                self.razer_write(SIDETONE, level)?;
                if on == 0 && self.razer_value(SIDETONE)? == level {
                    self.razer_write(SIDETONE_ON, 1)?;
                }
                self.razer_sidetone()
            }
            HeadsetSetting::PowerOff(minutes) => {
                self.razer_write(SLEEP, minutes)?;
                self.razer_power_off()
            }
            HeadsetSetting::Equalizer(_) => Err(Fault::Missing),
            HeadsetSetting::Extra(what, value) => {
                self.razer_write(number_of(what).ok_or(Fault::Missing)?, value)?;
                self.razer_extra(what)
            }
        }
    }
}

/// The number that reads a further setting.
const fn number_of(what: Extra) -> Option<u8> {
    match what {
        Extra::Preset => Some(PRESET),
        Extra::BlockCalls => Some(BLOCK_CALLS),
        Extra::DongleLight => Some(LIGHT),
        Extra::NoiseFilter
        | Extra::NoiseControl
        | Extra::AmbientLevel
        | Extra::VoiceFocus
        | Extra::Balance
        | Extra::StartNoise
        | Extra::StartBluetooth
        | Extra::VoicePrompts => None,
    }
}
