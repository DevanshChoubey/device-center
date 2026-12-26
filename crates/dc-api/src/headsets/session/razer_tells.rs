//! A Razer `BlackShark` V2 Pro for `PlayStation`: its dongle stays open and is listened to. Only whether a headset is linked is
//! asked. Its battery comes by itself, when it is switched on and when the level changes; asking for it would need a mode
//! whose command is in the group of the maker's updater.

use std::sync::atomic::Ordering;
use std::time::Duration;

use dc_core::{ReadError, Reading, Timestamp};
use dc_protocol::headsets::guard::razer_pa::{Ask, BATTERY, CHARGING, Pack, encode};
use dc_protocol::headsets::razer_pa::{linked, told};
use dc_transport::hid::HidLink;

use super::super::{HeadsetSnapshot, HeadsetState};
use super::razer_listening::{charging_changed, level_reading};
use super::{Fault, OTHER_REPORTS, REPLY_SLICES, SLICE, Session, Talk};

/// How often the receiver is asked whether a headset is linked.
const ASK_LINK: i64 = 60_000;
/// After a question that was not taken it is sent again after these pauses, and no more (`Sapd/HeadsetControl` 580e62d,
/// `razer_blackshark_v2_pro_ps.hpp` L694-L806).
const AGAIN_AFTER: [Duration; 2] = [Duration::from_millis(20), Duration::from_millis(60)];
const SAYS_AFTER: Duration = Duration::from_millis(5);
/// What stands in the news for a charging state that is not known.
const NOT_KNOWN: u8 = 3;

impl Session<'_> {
    /// One look at the headset. `held` is its open dongle, `asked` when it was asked for its link.
    pub(in crate::headsets) fn overhear(
        &self,
        s: &mut HeadsetSnapshot,
        held: &mut Option<Box<dyn HidLink>>,
        asked: &mut Option<Timestamp>,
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
        let result = self.hear_all(&mut talk, s).and_then(|()| {
            if first || self.is_due(*asked, ASK_LINK) {
                *asked = Some(self.now());
                self.ask_link(&mut talk, s)
            } else {
                Ok(())
            }
        });
        // Only a dongle that cannot be used any more is closed.
        if !matches!(result, Err(Fault::Hid(_))) {
            *held = Some(talk.link);
        }
        if let Err(fault) = result {
            self.give_up(s, &fault);
        }
    }

    /// Whether `every` milliseconds are over since `last`. A clock that was set back counts as over.
    pub(super) fn is_due(&self, last: Option<Timestamp>, every: i64) -> bool {
        last.is_none_or(|last| {
            let since = self.now().as_millis().saturating_sub(last.as_millis());
            !(0..every).contains(&since)
        })
    }

    /// What it told since the last look.
    fn hear_all(&self, talk: &mut Talk<'_>, s: &mut HeadsetSnapshot) -> Result<(), Fault> {
        for _ in 0..OTHER_REPORTS {
            let Some(report) = talk.link.read(Duration::ZERO)? else {
                break;
            };
            self.hear_one(&report, s);
        }
        Ok(())
    }

    fn hear_one(&self, report: &[u8], s: &mut HeadsetSnapshot) {
        let now = self.now();
        match told(report) {
            Some((BATTERY, level @ 0..=100)) => {
                let charging = s
                    .battery()
                    .filter(|_| s.state == HeadsetState::On)
                    .and_then(|b| b.value())
                    .and_then(|b| b.charging);
                s.is_on(now);
                s.set_battery(level_reading(level, charging, now));
            }
            Some((CHARGING, state)) if s.state == HeadsetState::On => {
                charging_changed(s, (state < NOT_KNOWN).then_some(state > 0));
            }
            Some(_) | None => {}
        }
    }

    /// Asks whether a headset is linked. News that comes meanwhile is heard, too.
    fn ask_link(&self, talk: &mut Talk<'_>, s: &mut HeadsetSnapshot) -> Result<(), Fault> {
        let number = talk.ask_for_link()?;
        let mut quiet = 0u32;
        for _ in 0..OTHER_REPORTS {
            if quiet >= REPLY_SLICES {
                break;
            }
            if talk.stop.load(Ordering::Relaxed) {
                return Err(Fault::Refused);
            }
            let Some(report) = talk.link.read(SLICE)? else {
                quiet = quiet.saturating_add(1);
                continue;
            };
            match linked(number, &report) {
                Some(true) => {
                    // The level from before it was away is not the one it has now.
                    if s.state != HeadsetState::On {
                        s.set_battery(Reading::Error(ReadError::NotReported));
                        s.is_on(self.now());
                    }
                    return Ok(());
                }
                Some(false) => return Err(Fault::Off),
                None => self.hear_one(&report, s),
            }
        }
        // It told its battery, so it is there.
        if s.state == HeadsetState::On {
            return Ok(());
        }
        Err(Fault::NoReply)
    }
}

impl Talk<'_> {
    /// Sends the question, and says which number it has: 1 to 127.
    fn ask_for_link(&mut self) -> Result<u8, Fault> {
        self.tid = self.tid.wrapping_add(1);
        let number = self
            .tid
            .checked_rem(127)
            .and_then(|n| u8::try_from(n).ok())
            .unwrap_or(0)
            .saturating_add(1);
        let frame = encode(self.model, Ask::Link, number)?;
        self.link.write(&frame)?;
        for pause in AGAIN_AFTER {
            let said = self.link.input_report(Pack::Checked.report(), SAYS_AFTER)?;
            if !matches!(said.as_deref(), Some([_, b'F', ..])) {
                break;
            }
            std::thread::sleep(pause);
            self.link.write(&frame)?;
        }
        Ok(number)
    }
}
