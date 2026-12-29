//! A Razer `BlackShark` V3 X: its answers are fetched from a feature report.

use std::sync::atomic::Ordering;
use std::time::Duration;

use dc_protocol::headsets::guard::razer_x::{Ask, BANDS, GAIN, HERTZ, SIDETONE_MAX, encode, gains};
use dc_protocol::headsets::models::Extra;
use dc_protocol::headsets::razer::{XReply, x_reply};
use dc_protocol::headsets::{BatteryReport, Invalid, percent};

use super::{Battery, Fault, Features, HeadsetSetting, Talk, with_charging};

/// The pause before the answer is fetched, and how often it is (openrazer pull request 2899, 4afe386,
/// `driver/razerblackshark_driver.c` L123-L205).
const WAIT: Duration = Duration::from_millis(50);
const TRIES: u32 = 4;
/// After a change the old value is read for a quarter of a second (the same file, L73-L78).
const SETTLE_SLICES: u32 = 3;

/// A gain in dB as its setting counts it, and the other way round.
pub(super) fn value_of(gain: i8) -> Option<u8> {
    u8::try_from(gain.checked_add(GAIN)?).ok()
}
pub(super) fn gain_of(value: u8) -> Option<i8> {
    i8::try_from(value).ok()?.checked_sub(GAIN)
}

impl Talk<'_> {
    /// Asks and fetches the answer: what follows the command.
    fn razer_x(&mut self, ask: Ask) -> Result<Vec<u8>, Fault> {
        // A question that never ran is asked again. A change is sent once: what is read afterwards counts.
        for _ in 0..TRIES {
            self.tid = self.tid.wrapping_add(1);
            let [counter, _] = self.tid.to_le_bytes();
            self.link.set_feature(&encode(self.model, ask, counter)?)?;
            for _ in 0..TRIES {
                if self.stop.load(Ordering::Relaxed) {
                    return Err(Fault::Refused);
                }
                let Some(report) = self.link.feature_report(REPORT, WAIT)? else {
                    continue;
                };
                match x_reply(ask, counter, &report) {
                    XReply::Answer(values) => return Ok(values.to_vec()),
                    XReply::NeverRan => break,
                    XReply::Other => {}
                }
            }
        }
        Err(Fault::NoReply)
    }

    /// The byte of the answer at `at`, counted from the first after the command. A headset that is off says `FF` for all.
    fn razer_x_value(&mut self, ask: Ask, at: usize) -> Result<u8, Fault> {
        let values = self.razer_x(ask)?;
        match values.get(at) {
            Some(0xFF) => Err(Fault::Off),
            Some(value) => Ok(*value),
            None => Err(Fault::NoReply),
        }
    }

    pub(super) fn razer_x_battery(&mut self) -> Result<Battery, Fault> {
        let level = percent(self.razer_x_value(Ask::Battery, 1)?);
        let charging = self
            .razer_x_value(Ask::Charging, 1)
            .map(|state| Some(state > 0));
        with_charging(level, charging)
    }

    pub(super) fn razer_x_sidetone(&mut self) -> Result<u8, Fault> {
        let level = self.razer_x_value(Ask::Sidetone, 2)?;
        up_to(level, SIDETONE_MAX, "sidetone level")
    }

    /// The timer in minutes; it is told in seconds.
    pub(super) fn razer_x_power_off(&mut self) -> Result<u8, Fault> {
        let values = self.razer_x(Ask::Sleep)?;
        let [high, low, ..] = values[..] else {
            return Err(Fault::NoReply);
        };
        let seconds = u16::from_be_bytes([high, low]);
        if seconds == u16::MAX {
            return Err(Fault::Off);
        }
        let whole = seconds.checked_rem(60) == Some(0);
        seconds
            .checked_div(60)
            .filter(|_| whole)
            .and_then(|m| u8::try_from(m).ok())
            .ok_or(Fault::Invalid(Invalid {
                what: "power-off timer",
                raw: seconds,
            }))
    }

    /// The gains of the equalizer. All come in one answer, so they are asked for once.
    pub(super) fn razer_x_gains(&mut self) -> Result<[i8; BANDS], Fault> {
        if let Some(gains) = self.said.gains {
            return Ok(gains);
        }
        let values = self.razer_x(Ask::Bands)?;
        if values.iter().take(12).all(|v| *v == 0xFF) {
            return Err(Fault::Off);
        }
        let said = gains(&values).ok_or(Fault::Missing)?;
        self.said.gains = Some(said);
        Ok(said)
    }

    pub(super) fn razer_x_extra(&mut self, what: Extra) -> Result<u8, Fault> {
        if let Extra::Band(band) = what {
            let band = usize::from(band);
            self.said.hertz = HERTZ.get(band).copied();
            let gain = self.razer_x_gains()?.get(band).copied();
            return gain.and_then(value_of).ok_or(Fault::Missing);
        }
        let ask = if what == Extra::PowerSaving {
            Ask::PowerSaving
        } else if what == Extra::NoiseFilter {
            Ask::NoiseFilter
        } else {
            return Err(Fault::Missing);
        };
        let state = self.razer_x_value(ask, 1)?;
        up_to(state, 1, what.title())
    }

    /// Sends a change once, and waits until the headset says what it has.
    fn razer_x_send(&mut self, ask: Ask) -> Result<(), Fault> {
        self.tid = self.tid.wrapping_add(1);
        let [counter, _] = self.tid.to_le_bytes();
        let frame = encode(self.model, ask, counter)?;
        self.sent = true;
        self.link.set_feature(&frame)?;
        self.pause(SETTLE_SLICES)
    }

    /// Sends all ten gains.
    pub(super) fn send_shark(&mut self, gains: [i8; BANDS]) -> Result<(), Fault> {
        self.said.gains = None;
        self.razer_x_send(Ask::SetBands(gains))
    }

    pub(super) fn razer_x_change(
        &mut self,
        known: &mut Features,
        setting: HeadsetSetting,
    ) -> Result<u8, Fault> {
        // The headset must answer before anything is written to it.
        match self.razer_x_battery()? {
            Ok(BatteryReport::HeadsetOff) => return Err(Fault::Off),
            Ok(BatteryReport::Level { .. } | BatteryReport::NotReported) | Err(_) => {}
        }
        let ask = match setting {
            HeadsetSetting::Sidetone(level) => Ask::SetSidetone(level),
            HeadsetSetting::PowerOff(minutes) => Ask::SetSleep(minutes),
            HeadsetSetting::Extra(Extra::PowerSaving, on) => Ask::SetPowerSaving(on == 1),
            HeadsetSetting::Extra(Extra::NoiseFilter, on) => Ask::SetNoiseFilter(on == 1),
            HeadsetSetting::Extra(what @ Extra::Band(_), value) => {
                return self.change_band(known, what, value);
            }
            HeadsetSetting::Equalizer(_) | HeadsetSetting::Extra(..) => {
                return Err(Fault::Missing);
            }
        };
        self.razer_x_send(ask)?;
        match setting {
            HeadsetSetting::Sidetone(_) => self.razer_x_sidetone(),
            HeadsetSetting::PowerOff(_) => self.razer_x_power_off(),
            HeadsetSetting::Equalizer(_) => Err(Fault::Missing),
            HeadsetSetting::Extra(what, _) => self.razer_x_extra(what),
        }
    }
}

use dc_protocol::headsets::guard::razer_x::REPORT;

fn up_to(value: u8, most: u8, what: &'static str) -> Result<u8, Fault> {
    if value <= most {
        return Ok(value);
    }
    Err(Fault::Invalid(Invalid {
        what,
        raw: u16::from(value),
    }))
}
