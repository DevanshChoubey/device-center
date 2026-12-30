//! Razer's newer headsets: every answer has the counter of its question, and other programs' answers come, too.

use dc_protocol::headsets::guard::razer::{
    Ask, BALANCE, BATTERY, BLOCK_CALLS, CALL_SOUND, CHARGING, FUNCTION_KEY, LIGHT, LINK, MINUTES,
    NOISE, NOISE_LEVELS, NOISE_MODES, PRESET, SIDETONE, SIDETONE_MAX, SIDETONE_ON, SLEEP, encode,
    has,
};
use dc_protocol::headsets::models::{Extra, Family};
use dc_protocol::headsets::razer::{Reply, reply};
use dc_protocol::headsets::{BatteryReport, Charge, Invalid};

use super::{Battery, Fault, HeadsetSetting, REPLY_SLICES, Talk, with_charging};

/// Between two questions a `BlackShark` V3 needs 0.12 s (openrazer pull request 2794, 3d48ab3, `razerkraken_driver.c`
/// L1842-L1848).
const SPACING_SLICES: u32 = 2;
/// What stands for "not known", and on a Kraken V4 Pro for "no headset".
const NONE: u8 = 0xFF;

impl Talk<'_> {
    /// Sends one question and waits for its own answer.
    fn razer(&mut self, ask: Ask) -> Result<Vec<u8>, Fault> {
        if self.model.family == Family::RazerListening {
            self.pause(SPACING_SLICES)?;
        }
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

    pub(super) fn razer_value(&mut self, id: u8) -> Result<u8, Fault> {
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
        // A `BlackShark` V3 has only the level.
        let on = if has(self.model, SIDETONE_ON) {
            self.razer_known(SIDETONE_ON, "sidetone switch", &[0, 1])?
        } else {
            1
        };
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

    /// The mode and the level of noise control.
    fn razer_noise(&mut self) -> Result<(u8, u8), Fault> {
        let values = self.razer(Ask::read(NOISE))?;
        match values[..] {
            [mode, level, ..] if NOISE_MODES.contains(&mode) && level <= NOISE_LEVELS => {
                Ok((mode, level))
            }
            _ => Err(Fault::Invalid(Invalid {
                what: "noise control",
                raw: u16::from(values.first().copied().unwrap_or(NONE)),
            })),
        }
    }

    pub(super) fn razer_extra(&mut self, what: Extra) -> Result<u8, Fault> {
        if what == Extra::NoiseControl {
            return self.razer_noise().map(|n| n.0);
        }
        if what == Extra::NoiseLevel {
            return self.razer_noise().map(|n| n.1);
        }
        let id = number_of(what).ok_or(Fault::Missing)?;
        let offer = self.model.extra(what).ok_or(Fault::Missing)?;
        self.razer_known(id, what.title(), &offer.all())
    }

    /// Writes once. A missing answer to a change is no failure yet: what is read afterwards counts.
    fn razer_write(&mut self, id: u8, value: u8) -> Result<(), Fault> {
        self.razer_sent(Ask::write(id, value))
    }

    /// What the setting is now.
    fn razer_said(&mut self, setting: HeadsetSetting) -> Result<u8, Fault> {
        match setting {
            HeadsetSetting::Sidetone(_) => self.razer_sidetone(),
            HeadsetSetting::PowerOff(_) => self.razer_power_off(),
            HeadsetSetting::Equalizer(_) => Err(Fault::Missing),
            HeadsetSetting::Extra(what, _) => self.razer_extra(what),
        }
    }

    fn razer_sent(&mut self, ask: Ask) -> Result<(), Fault> {
        match self.razer(ask) {
            Ok(_) | Err(Fault::NoReply) => self.pause(1),
            Err(fault) => Err(fault),
        }
    }

    pub(super) fn razer_change(&mut self, setting: HeadsetSetting) -> Result<u8, Fault> {
        // The headset must answer before anything is written to it. A `BlackShark` V3 is not asked for its battery: that often
        // breaks its radio link.
        if self.model.family == Family::RazerListening {
            self.razer_said(setting)?;
        } else {
            let _there = self.razer_battery()?;
        }
        match setting {
            HeadsetSetting::Sidetone(level) if !has(self.model, SIDETONE_ON) => {
                self.razer_write(SIDETONE, level)?;
                self.razer_sidetone()
            }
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
            HeadsetSetting::Extra(what @ (Extra::NoiseControl | Extra::NoiseLevel), value) => {
                // One block: it is read, and only the one thing in it is changed.
                let (mode, level) = self.razer_noise()?;
                let ask = if what == Extra::NoiseControl {
                    Ask::noise(value, level)
                } else {
                    Ask::noise(mode, value)
                };
                if ask == Ask::noise(value, 0) && value != 0 {
                    // It has no level yet, and which one is right is not known.
                    return Err(Fault::Invalid(Invalid {
                        what: "noise control level",
                        raw: 0,
                    }));
                }
                self.razer_sent(ask)?;
                self.razer_extra(what)
            }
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
        Extra::Balance => Some(BALANCE),
        Extra::CallSound => Some(CALL_SOUND),
        Extra::FunctionKey => Some(FUNCTION_KEY),
        Extra::NoiseFilter
        | Extra::NoiseControl
        | Extra::AmbientLevel
        | Extra::VoiceFocus
        | Extra::NoiseLevel
        | Extra::StartNoise
        | Extra::StartBluetooth
        | Extra::VoicePrompts
        | Extra::VoiceLanguage
        | Extra::PowerSaving
        | Extra::MicrophoneLevel
        | Extra::NoiseGate
        | Extra::StreamMicrophone
        | Extra::StreamChat
        | Extra::StreamGame
        | Extra::StreamAux
        | Extra::StreamMain
        | Extra::CancellingLevel
        | Extra::WearSensor
        | Extra::GameBudsLeftSingle
        | Extra::GameBudsLeftDouble
        | Extra::GameBudsRightSingle
        | Extra::GameBudsRightDouble
        | Extra::LineOut
        | Extra::EarSidetone
        | Extra::MuteLight
        | Extra::ScreenBrightness
        | Extra::ScreenOff
        | Extra::HomeScreen
        | Extra::Surround
        | Extra::LogoLight
        | Extra::SideLight
        | Extra::Band(_)
        | Extra::BluetoothBand(_)
        | Extra::MicrophoneBand(_) => None,
    }
}
