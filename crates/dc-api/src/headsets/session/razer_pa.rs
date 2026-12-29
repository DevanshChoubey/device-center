//! A Razer headset whose receiver passes questions on only in remote mode. That is a change, small and for a moment: it is
//! switched on before the questions and off again after them, however they end.

use std::cell::Cell;
use std::time::Duration;

use dc_protocol::headsets::guard::razer_pa::{
    Ask, BATTERY, CALLS, CHARGING, FAMILY, FAMILY_ASKED, ORDINARY, PRESET, Pack, SIDETONE,
    SIDETONE_ON, SLEEP, encode, has, list,
};
use dc_protocol::headsets::models::{Extra, Family};
use dc_protocol::headsets::razer_pa::{ESPORTS, is_an_answer, reply};
use dc_protocol::headsets::{Invalid, percent};

use super::{Battery, Fault, Features, HeadsetSetting, REPLY_SLICES, Talk, with_charging};

/// The pause after remote mode is switched on: 0.8 s on a Barracuda X (`leag/razer-barracuda` ba3c537,
/// `docs/PROTOCOL.md`), and 35 and 50 ms on the others.
const MODE_SLICES: u32 = 8;
/// A `BlackShark` V2 Pro loses the first frame after 0.3 s of silence (openrazer pull request 2862, 846cc49,
/// `driver/razerblackshark_driver.c` L97-L235): remote mode is switched on before every question, which gets 0.6 s, three times.
const TRIES: u32 = 3;
const TRY_SLICES: u32 = 6;
/// How a receiver with a checksum says that it took a report, or that it is busy, and how often it is asked
/// (`nightdevx/barracuda-x-battery` 0511a01, `barracuda.py` L174-L194).
const TAKEN: u8 = b'O';
const BUSY: u8 = b'F';
const SENDS: u32 = 5;
const PRESET_TRIES: u32 = 4;
const SAYS_AFTER: Duration = Duration::from_millis(50);

/// Whose the remote mode is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Mode {
    /// Not looked at yet.
    #[default]
    NotKnown,
    /// Off when it was looked at, so we switch it on and off.
    Ours,
    /// On, and no other program was heard: it may be left over from us, from before. It was switched off once.
    LeftOn,
    /// Another program's. It is left alone.
    Theirs,
}

/// What one question says about the mode.
enum Found {
    Off,
    On,
    /// On, and another program asks, too.
    InUse,
}

impl Talk<'_> {
    /// Runs `work`, in remote mode where the model needs it. The mode is off again afterwards, also after a failure and when
    /// the app closes: it is switched off also when switching it on failed.
    ///
    /// No receiver here says whether the mode is on, but a headset answers only while it is. So one question comes first: with
    /// an answer the mode is on already. It is left alone when another program is heard, or when we did not leave it on.
    pub(super) fn in_its_mode<T>(
        &mut self,
        features: &mut Features,
        work: impl FnOnce(&mut Self, &mut Features) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        if self.model.family != Family::RazerRemote {
            return work(self, features);
        }
        let asks_link = list(self.model).is_some_and(|l| l.link.is_some());
        // Without its headset, the mode is not touched.
        if asks_link && self.remote_answer(Ask::Link, REPLY_SLICES)? == [0] {
            return Err(Fault::Off);
        }
        let found = self.is_on_already()?;
        features.mode = match (found, features.mode) {
            (Found::Off, _) => Mode::Ours,
            (Found::On, Mode::NotKnown | Mode::Ours) => Mode::LeftOn,
            (Found::On, Mode::LeftOn | Mode::Theirs) | (Found::InUse, _) => Mode::Theirs,
        };
        self.left_on = features.mode == Mode::Theirs;
        if self.left_on {
            return work(self, features);
        }
        let done = self
            .remote_mode(true)
            .and_then(|()| self.pause(if asks_link { MODE_SLICES } else { 1 }))
            .and_then(|()| work(self, features));
        let mut off = self.remote_mode(false);
        if self.wakes_up() {
            // The first one may be lost, as above.
            off = off.and_then(|()| self.remote_mode(false));
        }
        let done = done?;
        off.map(|()| done)
    }

    /// Asks one question without switching the mode on.
    fn is_on_already(&mut self) -> Result<Found, Fault> {
        let ask = Ask::Read(BATTERY);
        let others = Cell::new(false);
        // The first frame of some is lost.
        let tries = if self.wakes_up() { 2 } else { 1 };
        for _ in 0..tries {
            self.remote_send(ask)?;
            let heard = self.hear(TRY_SLICES, |report| {
                if reply(ask, report).is_some() {
                    return Some(Ok(()));
                }
                others.set(others.get() || is_an_answer(report));
                None
            });
            match heard {
                Ok(()) if others.get() => return Ok(Found::InUse),
                Ok(()) => return Ok(Found::On),
                Err(Fault::NoReply) => {}
                Err(fault) => return Err(fault),
            }
        }
        // Somebody else's question was answered: the mode is on, and in use.
        Ok(if others.get() {
            Found::InUse
        } else {
            Found::Off
        })
    }

    /// Whether the first frame after a silence is lost.
    fn wakes_up(&self) -> bool {
        list(self.model).is_some_and(|l| l.pack == Pack::Two)
    }

    fn remote_mode(&mut self, on: bool) -> Result<(), Fault> {
        self.remote_send(Ask::Remote(on))
    }

    /// Sends one frame. Waits for no answer, and does not stop for the end of the app: that would leave the mode on.
    fn remote_send(&mut self, ask: Ask) -> Result<(), Fault> {
        self.tid = self.tid.wrapping_add(1);
        let [number, _] = self.tid.to_le_bytes();
        let frame = encode(self.model, ask, number)?;
        let change = matches!(ask, Ask::Write(..));
        self.sent |= change;
        self.link.write(&frame)?;
        let Some(list) = list(self.model).filter(|l| l.pack == Pack::Checked) else {
            return Ok(());
        };
        for _ in 0..SENDS {
            let said = self.link.input_report(list.pack.report(), SAYS_AFTER)?;
            match said.as_deref() {
                Some([_, TAKEN, ..]) => return Ok(()),
                // It was not taken. A change is not sent again: what is read afterwards counts.
                Some([_, BUSY, ..]) if !change => self.link.write(&frame)?,
                Some(_) | None => {}
            }
        }
        // Its word is missing. An answer, or what is read afterwards, tells.
        Ok(())
    }

    fn remote_answer(&mut self, ask: Ask, slices: u32) -> Result<Vec<u8>, Fault> {
        self.remote_send(ask)?;
        self.hear(slices, |report| reply(ask, report).map(|v| Ok(v.to_vec())))
    }

    /// A value of the headset.
    fn remote_value(&mut self, id: u8) -> Result<u8, Fault> {
        let ask = Ask::Read(id);
        let answer = if self.wakes_up() {
            let mut answer = Err(Fault::NoReply);
            for _ in 0..TRIES {
                self.rouse_remote()?;
                answer = self.remote_answer(ask, TRY_SLICES);
                if answer != Err(Fault::NoReply) {
                    break;
                }
            }
            answer
        } else {
            self.remote_answer(ask, REPLY_SLICES)
        };
        answer?.first().copied().ok_or(Fault::NoReply)
    }

    /// A value up to `most`.
    fn remote_known(&mut self, id: u8, what: &'static str, most: u8) -> Result<u8, Fault> {
        let raw = self.remote_value(id)?;
        if raw <= most {
            return Ok(raw);
        }
        Err(Fault::Invalid(Invalid {
            what,
            raw: u16::from(raw),
        }))
    }

    pub(super) fn remote_battery(&mut self) -> Result<Battery, Fault> {
        let level = percent(self.remote_value(BATTERY)?);
        let charging = self.remote_value(CHARGING).map(|state| Some(state > 0));
        with_charging(level, charging)
    }

    /// The sidetone level as heard: 0 while it is switched off.
    pub(super) fn remote_sidetone(&mut self) -> Result<u8, Fault> {
        let on = !has(self.model, SIDETONE_ON)
            || self.remote_known(SIDETONE_ON, "sidetone switch", 1)? == 1;
        let level = self.remote_known(SIDETONE, "sidetone level", self.model.sidetone_max)?;
        Ok(if on { level } else { 0 })
    }

    pub(super) fn remote_power_off(&mut self) -> Result<u8, Fault> {
        let most = self.model.power_off_choices.last().copied().unwrap_or(0);
        self.remote_known(SLEEP, "power-off timer", most)
    }

    pub(super) fn remote_extra(&mut self, what: Extra) -> Result<u8, Fault> {
        let offer = self.model.extra(what).ok_or(Fault::Missing)?;
        let raw = self.remote_value(number_of(what)?)?;
        // One for esports is shown, and not offered.
        if offer.takes(raw)
            || (what == Extra::Preset && has(self.model, FAMILY) && ESPORTS.contains(&raw))
        {
            return Ok(raw);
        }
        Err(Fault::Invalid(Invalid {
            what: what.title(),
            raw: u16::from(raw),
        }))
    }

    fn remote_said(&mut self, setting: HeadsetSetting) -> Result<u8, Fault> {
        match setting {
            HeadsetSetting::Sidetone(_) => self.remote_sidetone(),
            HeadsetSetting::PowerOff(_) => self.remote_power_off(),
            HeadsetSetting::Equalizer(_) => Err(Fault::Missing),
            HeadsetSetting::Extra(what, _) => self.remote_extra(what),
        }
    }

    /// Before every question to a headset that loses its first frame. Not while the mode is another program's.
    fn rouse_remote(&mut self) -> Result<(), Fault> {
        if self.wakes_up() && !self.left_on {
            self.remote_mode(true)?;
        }
        Ok(())
    }

    /// Sets the preset of a `BlackShark` V2 Pro in the order of Synapse: ask for the family, take the ordinary one, then the
    /// preset. It can end on the last preset of the family; then all of it is sent again, four times at most (openrazer pull
    /// request 2862, 846cc49, `driver/razerblackshark_driver.c`, `blackshark_apply_preset_verified`).
    fn remote_preset(&mut self, value: u8) -> Result<(), Fault> {
        for _ in 0..PRESET_TRIES {
            self.rouse_remote()?;
            self.remote_send(Ask::Read(FAMILY_ASKED))?;
            self.remote_write(FAMILY, ORDINARY)?;
            self.remote_write(PRESET, value)?;
            if self.remote_value(PRESET)? == value {
                break;
            }
        }
        Ok(())
    }

    /// Writes once, and lets the headset take it.
    fn remote_write(&mut self, id: u8, value: u8) -> Result<(), Fault> {
        self.rouse_remote()?;
        self.remote_send(Ask::Write(id, value))?;
        self.pause(1)
    }

    /// Reads the setting, changes it once, and reads it again. What the headset does not say is not changed.
    pub(super) fn remote_change(&mut self, setting: HeadsetSetting) -> Result<u8, Fault> {
        self.remote_said(setting)?;
        match setting {
            HeadsetSetting::Sidetone(0) if has(self.model, SIDETONE_ON) => {
                self.remote_write(SIDETONE_ON, 0)?;
            }
            HeadsetSetting::Sidetone(level) => {
                // The level first, so that a louder one from before is never heard.
                self.remote_write(SIDETONE, level)?;
                if has(self.model, SIDETONE_ON)
                    && self.remote_value(SIDETONE)? == level
                    && self.remote_value(SIDETONE_ON)? == 0
                {
                    self.remote_write(SIDETONE_ON, 1)?;
                }
            }
            HeadsetSetting::PowerOff(minutes) => self.remote_write(SLEEP, minutes)?,
            HeadsetSetting::Equalizer(_) => return Err(Fault::Missing),
            HeadsetSetting::Extra(Extra::Preset, value) if has(self.model, FAMILY) => {
                self.remote_preset(value)?;
            }
            HeadsetSetting::Extra(what, value) => self.remote_write(number_of(what)?, value)?,
        }
        self.remote_said(setting)
    }
}

/// The number of a further setting.
fn number_of(what: Extra) -> Result<u8, Fault> {
    if what == Extra::Preset {
        Ok(PRESET)
    } else if what == Extra::BlockCalls {
        Ok(CALLS)
    } else {
        Err(Fault::Missing)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    use dc_protocol::headsets::guard::Frame;
    use dc_protocol::headsets::models::find;
    use dc_transport::hid::{HidError, HidLink};

    use super::*;

    /// A receiver that never answers. The app closes when it gets its third frame.
    struct Closing {
        frames: Arc<Mutex<Vec<Vec<u8>>>>,
        stop: Arc<AtomicBool>,
        /// The frame whose write fails.
        breaks_at: usize,
    }

    impl HidLink for Closing {
        fn write(&mut self, frame: &Frame) -> Result<(), HidError> {
            let mut frames = self.frames.lock().unwrap();
            frames.push(frame.bytes().to_vec());
            if frames.len() == 3 {
                self.stop.store(true, Ordering::Relaxed);
            }
            if frames.len() == self.breaks_at {
                return Err(HidError::Os("made up".to_owned()));
            }
            Ok(())
        }
        fn read(&mut self, _: Duration) -> Result<Option<Vec<u8>>, HidError> {
            Ok(None)
        }
        fn set_feature(&mut self, _: &Frame) -> Result<(), HidError> {
            Err(HidError::NotTheListedInterface)
        }
        fn feature_report(&mut self, _: u8, _: Duration) -> Result<Option<Vec<u8>>, HidError> {
            Err(HidError::NotTheListedInterface)
        }
        fn input_report(&mut self, _: u8, _: Duration) -> Result<Option<Vec<u8>>, HidError> {
            Err(HidError::NotTheListedInterface)
        }
    }

    /// The frames a Barracuda (053C) got, and how the reading ended.
    fn ends(breaks_at: usize, stops: bool) -> (Vec<Vec<u8>>, Result<Battery, Fault>) {
        let frames = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let mut talk = Talk {
            link: Box::new(Closing {
                frames: Arc::clone(&frames),
                stop: Arc::clone(&stop),
                breaks_at,
            }),
            model: find(0x1532, 0x053C).unwrap(),
            stop: &stop,
            sent: false,
            kept: false,
            tid: 0,
            noise: None,
            left_on: false,
            said: super::super::Said::default(),
        };
        let ended = talk.in_its_mode(&mut Features::default(), |talk, _| {
            if stops {
                // The second question closes the app.
                let _ = talk.remote_value(BATTERY);
            }
            talk.remote_battery()
        });
        let frames = frames.lock().unwrap().clone();
        (frames, ended)
    }

    // `01 80 07 50 41 0E 08 02 E1 00` (derived-upstream: `TarikTopalovic/razer-barracuda-2.4-linux` cc57a8c, `FINDINGS.txt`).
    const OFF: [u8; 10] = [1, 0x80, 7, 0x50, 0x41, 0x0E, 8, 2, 0xE1, 0];

    #[test]
    fn remote_mode_is_off_again_when_the_app_closes_or_a_frame_fails() {
        for (breaks_at, stops) in [(0, true), (0, false), (2, false), (3, false)] {
            let (frames, ended) = ends(breaks_at, stops);
            assert!(ended.is_err());
            assert_eq!(frames.last().unwrap()[..10], OFF, "{breaks_at} {stops}");
        }
    }
}
