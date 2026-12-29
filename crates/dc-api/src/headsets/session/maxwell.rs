//! The Audeze Maxwell: its replies are asked for, not sent by themselves.

use std::sync::atomic::Ordering;
use std::time::Duration;

use dc_protocol::headsets::guard::maxwell::{Ask, PROMPTS_MAX, SIDETONE_MAX, encode};
use dc_protocol::headsets::maxwell::{Answer, REPLY_REPORT, Stream, answer, limiter};
use dc_protocol::headsets::models::Extra;
use dc_protocol::headsets::{BatteryReport, Invalid};

use super::{Battery, Fault, HeadsetSetting, Talk};

/// The pause before each time the reply is asked for, and how often it is: the maker's app does 50 ms and
/// 25 times (`HeadsetControl` 580e62d `audeze_maxwell_device.hpp`).
const WAIT: Duration = Duration::from_millis(50);
const READS: u32 = 25;
/// Reports that can still be waiting from before: after a reset the dongle may repeat a whole queue of old ones
/// (audezectl f6dc2c5 `docs/PROTOCOL.md` L141, `crates/core/src/device.rs` L169).
const STALE: u32 = 64;
/// The pause between writing sidetone's level and its switch: the two without one crashed a real
/// Maxwell's firmware (`HeadsetControl` 88630ad).
const BETWEEN: Duration = Duration::from_millis(200);

impl Talk<'_> {
    /// Drops what the dongle still holds, so that an old answer cannot be taken for the new one.
    fn forget(&mut self) -> Result<(), Fault> {
        for _ in 0..STALE {
            match self.link.input_report(REPLY_REPORT, Duration::ZERO)? {
                Some(r) if r.get(1).is_some_and(|fresh| *fresh > 0) => {}
                Some(_) | None => break,
            }
        }
        Ok(())
    }

    /// Sends one request and waits for its answer.
    fn race(&mut self, ask: Ask) -> Result<Answer, Fault> {
        let frame = encode(self.model, ask)?;
        self.forget()?;
        self.sent |= matches!(
            ask,
            Ask::SetSidetoneLevel(_)
                | Ask::SetSidetoneOn(_)
                | Ask::SetPowerOff(_)
                | Ask::SetPreset(_)
                | Ask::SetNoiseFilter(_)
                | Ask::SetPrompts(_)
        );
        self.link.write(&frame)?;
        let mut stream = Stream::default();
        for _ in 0..READS {
            if self.stop.load(Ordering::Relaxed) {
                return Err(Fault::Refused);
            }
            if let Some(report) = self.link.input_report(REPLY_REPORT, WAIT)? {
                stream.push(ask.route(), &report);
            }
            while let Some(message) = stream.take() {
                match answer(ask, &message) {
                    Some(Ok(Answer::Refused)) => return Err(Fault::Declined),
                    Some(said) => return said.map_err(Fault::Invalid),
                    None => {}
                }
            }
        }
        Err(Fault::NoReply)
    }

    /// The level. A headset that is off does not answer; a dongle that still answers for itself says
    /// that the headset is what is silent. An error is not taken for "off": no source says what it means.
    pub(super) fn maxwell_battery(&mut self) -> Result<Battery, Fault> {
        match self.race(Ask::Battery) {
            Ok(Answer::Battery(Some(charge))) => Ok(Ok(BatteryReport::Level {
                charge,
                charging: None,
            })),
            Ok(Answer::Battery(None)) => Ok(Ok(BatteryReport::NotReported)),
            Ok(_) => Err(Fault::NoReply),
            Err(Fault::Invalid(invalid)) => Ok(Err(invalid)),
            Err(Fault::NoReply) => match self.race(Ask::Dongle) {
                Ok(_) => Err(Fault::Off),
                Err(fault) => Err(fault),
            },
            Err(fault) => Err(fault),
        }
    }

    /// The headset must answer in the expected form before anything is written.
    fn maxwell_is_on(&mut self) -> Result<(), Fault> {
        match self.maxwell_battery()? {
            Ok(BatteryReport::Level { .. } | BatteryReport::NotReported) | Err(_) => Ok(()),
            Ok(BatteryReport::HeadsetOff) => Err(Fault::Off),
        }
    }

    fn value(&mut self, ask: Ask) -> Result<u8, Fault> {
        match self.race(ask)? {
            Answer::Value(value) | Answer::Minutes(value) => Ok(value),
            Answer::Battery(_) | Answer::Dongle | Answer::Done | Answer::Refused => {
                Err(Fault::NoReply)
            }
        }
    }

    /// The sidetone level as heard: 0 while it is switched off, whatever level is kept.
    pub(super) fn maxwell_sidetone(&mut self) -> Result<u8, Fault> {
        let on = self.sidetone_on()?;
        let level = self.value(Ask::SidetoneLevel)?;
        if level > SIDETONE_MAX {
            return Err(Fault::Invalid(Invalid {
                what: "sidetone level",
                raw: u16::from(level),
            }));
        }
        Ok(if on { level } else { 0 })
    }

    fn sidetone_on(&mut self) -> Result<bool, Fault> {
        match self.value(Ask::SidetoneOn)? {
            0 => Ok(false),
            1 => Ok(true),
            raw => Err(Fault::Invalid(Invalid {
                what: "sidetone switch",
                raw: u16::from(raw),
            })),
        }
    }

    pub(super) fn maxwell_power_off(&mut self) -> Result<u8, Fault> {
        self.value(Ask::PowerOff)
    }

    /// The equalizer preset, 1 to 10.
    pub(super) fn maxwell_preset(&mut self) -> Result<u8, Fault> {
        match self.value(Ask::Preset)? {
            number @ 1..=10 => Ok(number),
            raw => Err(Fault::Invalid(Invalid {
                what: "equalizer preset",
                raw: u16::from(raw),
            })),
        }
    }

    /// A further setting.
    pub(super) fn maxwell_extra(&mut self, what: Extra) -> Result<u8, Fault> {
        if what == Extra::NoiseFilter {
            return self.maxwell_filter();
        }
        if what != Extra::VoicePrompts {
            return Err(Fault::Missing);
        }
        match self.value(Ask::Prompts)? {
            level @ 0..=PROMPTS_MAX => Ok(level),
            raw => Err(Fault::Invalid(Invalid {
                what: "loudness of the voice prompts",
                raw: u16::from(raw),
            })),
        }
    }

    /// The noise filter of the microphone, 0 to 2.
    fn maxwell_filter(&mut self) -> Result<u8, Fault> {
        match self.value(Ask::NoiseFilter)? {
            level @ 0..=2 => Ok(level),
            raw => Err(Fault::Invalid(Invalid {
                what: "noise filter",
                raw: u16::from(raw),
            })),
        }
    }

    pub(super) fn maxwell_limiter(&mut self) -> Result<bool, Fault> {
        let raw = self.value(Ask::Limiter)?;
        limiter(raw).map_err(Fault::Invalid)
    }

    /// The switch turns over on any write, and writing the level is reported to switch sidetone on (audezectl
    /// f6dc2c5 `docs/PROTOCOL.md` L227-L232). So the switch is written only when it has to change, and to switch
    /// on, the level goes first: the one kept in the headset may be louder than the one asked for.
    fn change_sidetone(&mut self, level: u8) -> Result<u8, Fault> {
        let on = self.sidetone_on()?;
        if level > 0 {
            self.race(Ask::SetSidetoneLevel(level))?;
            if !on {
                self.link.input_report(REPLY_REPORT, BETWEEN)?;
                if !self.sidetone_on()? {
                    if self.value(Ask::SidetoneLevel)? != level {
                        return Ok(0);
                    }
                    self.race(Ask::SetSidetoneOn(true))?;
                }
            }
        } else if on {
            self.race(Ask::SetSidetoneOn(false))?;
        }
        self.maxwell_sidetone()
    }

    /// Writes once, waits for the headset to take it, and reads the value back.
    pub(super) fn maxwell_change(&mut self, setting: HeadsetSetting) -> Result<u8, Fault> {
        self.maxwell_is_on()?;
        match setting {
            HeadsetSetting::Sidetone(level) => self.change_sidetone(level),
            HeadsetSetting::PowerOff(minutes) => {
                self.race(Ask::SetPowerOff(minutes))?;
                self.maxwell_power_off()
            }
            HeadsetSetting::Equalizer(number) => {
                self.race(Ask::SetPreset(number))?;
                self.maxwell_preset()
            }
            HeadsetSetting::Extra(what, level) => {
                let ask = if what == Extra::NoiseFilter {
                    Ask::SetNoiseFilter(level)
                } else if what == Extra::VoicePrompts {
                    Ask::SetPrompts(level)
                } else {
                    return Err(Fault::Missing);
                };
                self.race(ask)?;
                self.maxwell_extra(what)
            }
        }
    }
}
