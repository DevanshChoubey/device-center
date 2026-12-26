//! A Razer `BlackShark` V3 or V3 Pro: asked once, and then listened to.
//!
//! Asking for its battery every two seconds broke the radio link of a real one and restarted the headset (openrazer pull
//! request 2794, 3d48ab3, `driver/razerkraken_driver.c` L1749-L1752, L1857-L1870). It tells its battery by itself, so its
//! dongle stays open, and is asked only at the start and when the headset comes back.

use std::time::Duration;

use dc_core::{Reading, Timestamp};
use dc_protocol::headsets::guard::razer::{BATTERY, CHARGING, LINK, wake};
use dc_protocol::headsets::razer::news;
use dc_protocol::headsets::{BatteryReport, Charge};
use dc_transport::hid::HidLink;

use super::super::{HeadsetSnapshot, HeadsetState, battery_reading, update};
use super::{Fault, NOT_THERE, OTHER_REPORTS, Session, Talk};
use crate::headsets::NO_TIMER;

/// The pause after the headset came back, before it is asked (the same file, L2452-L2470: 0.6 s).
const BACK_SLICES: u32 = 6;

impl Session<'_> {
    /// One look at the headset. `held` is its open dongle, from the first one on.
    pub(in crate::headsets) fn listen(
        &self,
        s: &mut HeadsetSnapshot,
        held: &mut Option<Box<dyn HidLink>>,
    ) {
        let first = held.is_none();
        let talk = match held.take() {
            Some(link) => Ok(self.talk(link)),
            None => self.open(),
        };
        let mut talk = match talk {
            Ok(talk) => talk,
            Err(fault) => return self.give_up(s, &fault),
        };
        let result = if first {
            talk.rouse().and_then(|()| self.ask_once(&mut talk, s))
        } else {
            self.hear_news(&mut talk, s)
        };
        // Only a dongle that cannot be used any more is closed: a headset that is off says itself when it is back.
        if !matches!(result, Err(Fault::Hid(_))) {
            *held = Some(talk.link);
        }
        if let Err(fault) = result {
            self.give_up(s, &fault);
        }
    }

    /// Everything the headset has, once.
    fn ask_once(&self, talk: &mut Talk<'_>, s: &mut HeadsetSnapshot) -> Result<(), Fault> {
        let battery = talk.razer_battery_of_v3()?;
        let now = self.now();
        s.is_on(now);
        s.set_battery(battery_reading(Ok(battery), now));
        let answer = talk.razer_sidetone();
        self.settle(&mut s.sidetone, answer, NOT_THERE)?;
        let answer = talk.razer_power_off();
        self.settle(&mut s.power_off, answer, NO_TIMER)?;
        for extra in &mut s.extras {
            let answer = talk.razer_extra(extra.offer.what);
            self.settle(&mut extra.reading, answer, NOT_THERE)?;
        }
        Ok(())
    }

    /// What the headset said since the last look. Nothing is sent, unless it says that it is back.
    fn hear_news(&self, talk: &mut Talk<'_>, s: &mut HeadsetSnapshot) -> Result<(), Fault> {
        for _ in 0..OTHER_REPORTS {
            let Some(report) = talk.link.read(Duration::ZERO)? else {
                return Ok(());
            };
            match news(&report) {
                Some((LINK, 1)) => {
                    talk.pause(BACK_SLICES)?;
                    return self.ask_once(talk, s);
                }
                Some((LINK, 0)) => return Err(Fault::Off),
                // It is back, and only this says so.
                Some((BATTERY, 0..=100)) if s.state != HeadsetState::On => {
                    return self.ask_once(talk, s);
                }
                Some((BATTERY, level @ 0..=100)) => {
                    let now = self.now();
                    s.is_on(now);
                    let charging = s.battery().and_then(|b| b.value()).and_then(|b| b.charging);
                    s.set_battery(level_reading(level, charging, now));
                }
                Some((CHARGING, state)) => charging_changed(s, state > 0),
                Some(_) | None => {}
            }
        }
        Ok(())
    }
}

fn level_reading(
    level: u8,
    charging: Option<bool>,
    now: Timestamp,
) -> Reading<crate::peripherals::PeripheralBattery> {
    let charge = Charge::Percent(level);
    battery_reading(Ok(BatteryReport::Level { charge, charging }), now)
}

/// The level is still the one from before, with its own time.
fn charging_changed(s: &mut HeadsetSnapshot, charging: bool) {
    for battery in &mut s.peripheral.batteries {
        update(&mut battery.reading, |old| match old {
            Reading::Value {
                mut value,
                freshness,
            } => {
                value.charging = Some(charging);
                Reading::Value { value, freshness }
            }
            Reading::Error(_) | Reading::Unsupported { .. } => old,
        });
    }
}

impl Talk<'_> {
    /// Sends the frames without which the receiver drops questions.
    fn rouse(&mut self) -> Result<(), Fault> {
        for frame in wake(self.model)? {
            self.link.write(&frame)?;
        }
        Ok(())
    }

    /// The battery, asked for once. One that is not ready says `FF`, or nothing; it then tells it by itself.
    fn razer_battery_of_v3(&mut self) -> Result<BatteryReport, Fault> {
        let level = self.razer_value(BATTERY)?;
        let charging = match self.razer_value(CHARGING) {
            Ok(state) => Some(state > 0),
            Err(Fault::NoReply) => None,
            Err(fault) => return Err(fault),
        };
        Ok(if level <= 100 {
            BatteryReport::Level {
                charge: Charge::Percent(level),
                charging,
            }
        } else {
            BatteryReport::NotReported
        })
    }
}
