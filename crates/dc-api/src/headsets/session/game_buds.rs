//! One read-modify-write of the Arctis `GameBuds` button table.
//! GG 123 packets 84, 527 and 535 (Arctis-Sound-Manager #337, comment 6730712435).
//! There is no sequence number. Never use the Nova cache or a C9 echo to confirm a change.

use dc_protocol::headsets::guard::game_buds::Buttons;

use super::super::game_buds::REFRESH;
use super::super::gone;
use super::{
    ApiError, BatteryReport, Extra, Fault, HeadsetSetting, HeadsetSnapshot, OTHER_REPORTS,
    Ordering, Reading, Request, SLICE, Session, Talk, WriteOutcome, WriteState, fail, nova_pro,
};

const CHANGED: &str = "The GameBuds button table changed since it was shown. Nothing was sent. Check again in about a minute.";
const DIFFERENT: &str = "The GameBuds reported unexpected changes to the button table. No further changes were sent. Check all assignments in about a minute.";

fn both_off(report: &[u8]) -> bool {
    report.len() == 64 && nova_pro::buds(report) == Some([Ok(BatteryReport::HeadsetOff); 2])
}

impl Talk<'_> {
    /// Demand a quiet interval. Discard unsolicited replies before each pair of reads.
    /// Between and immediately after the two replies, an extra B0 makes the pair ambiguous.
    fn quiet_buttons(&mut self, draining: bool) -> Result<(), Fault> {
        for _ in 0..OTHER_REPORTS {
            if self.stop.load(Ordering::Relaxed) {
                return Err(Fault::Refused);
            }
            match self.link.read(SLICE)? {
                None => return Ok(()),
                Some(report) if !draining && report.first() == Some(&0xB0) => {
                    // An extra status invalidates the pair, but can still tell us a bud left.
                    if both_off(&report) {
                        return Err(Fault::Off);
                    }
                    self.said.heard.push(report);
                    return Err(Fault::Declined);
                }
                Some(_) => {}
            }
        }
        Err(Fault::NoReply)
    }

    fn ask_buttons(&mut self) -> Result<Buttons, Fault> {
        let model = self.model;
        let buttons = self.ask(Request::Status, None, |report| {
            if report.first() != Some(&0xB0) {
                return None;
            }
            if both_off(report) {
                return Some(Err(Fault::Off));
            }
            Some(Buttons::read(model, report).ok_or(Fault::NoReply))
        })?;
        self.quiet_buttons(false)?;
        Ok(buttons)
    }

    fn stable_buttons(&mut self) -> Result<Buttons, Fault> {
        self.quiet_buttons(true)?;
        let first = self.ask_buttons()?;
        let second = self.ask_buttons()?;
        (first == second).then_some(second).ok_or(Fault::Declined)
    }

    fn remap(&mut self, shown: &Buttons, what: Extra, value: u8) -> Result<Buttons, Fault> {
        let before = self.stable_buttons()?;
        if before != *shown {
            return Err(Fault::Declined);
        }
        if before.value(what) == Some(value) {
            return Ok(before);
        }
        let (frame, expected) = before.change(what, value).map_err(|_| Fault::Missing)?;
        if self.stop.load(Ordering::Relaxed) {
            return Err(Fault::Refused);
        }
        self.sent = true;
        self.link.write(&frame)?;
        let after = self.stable_buttons()?;
        if expected.matches(&after) {
            Ok(after)
        } else if after == before {
            Err(Fault::NoReply)
        } else {
            Err(Fault::ChangedMore { put_back: false })
        }
    }
}

impl Session<'_> {
    pub(in crate::headsets) fn change_button(
        &self,
        s: &mut HeadsetSnapshot,
        shown: &Buttons,
        what: Extra,
        value: u8,
    ) -> Result<WriteOutcome, ApiError> {
        let mut sent = false;
        let result = self.open().and_then(|mut talk| {
            let result = talk.remap(shown, what, value);
            sent = talk.sent;
            // One earbud going away invalidates its own battery even while the other is on.
            if let Some(report) = talk.said.heard.last()
                && report.len() == 64
                && let Some(parts) = nova_pro::buds(report)
                && parts.contains(&Ok(BatteryReport::NotReported))
            {
                let now = self.now();
                s.set_batteries(
                    parts
                        .into_iter()
                        .map(|part| super::battery_reading(part, now)),
                );
            }
            result
        });
        let fault = match result {
            Ok(confirmed) => {
                s.show_buttons(self.dongle.model, Some(confirmed), self.now());
                return Ok(WriteOutcome::Confirmed);
            }
            Err(fault) => fault,
        };

        // The table is indivisible. No row can stay live on an uncertain outcome.
        let now = self.now();
        if let Some(reading) = HeadsetSetting::Extra(what, value).reading_of(s) {
            if sent {
                fail(reading, value);
            } else if let Reading::Value { value: state, .. } = reading {
                *state = WriteState::Confirmed(*state.shown());
            }
        }
        s.lock_buttons(REFRESH);
        for row in s
            .extras
            .iter_mut()
            .filter(|e| e.offer.what.game_buds_button())
        {
            gone(&mut row.reading, now);
        }
        if matches!(fault, Fault::Off | Fault::Hid(_)) {
            self.give_up(s, &fault);
        }
        match fault {
            Fault::ChangedMore { .. } => Err(ApiError::Refused { reason: DIFFERENT }),
            Fault::Refused => Err(ApiError::Shutdown),
            Fault::Missing => Err(ApiError::Refused {
                reason: "This GameBuds assignment could not be restored safely.",
            }),
            Fault::Hid(_) if !sent && s.state == super::HeadsetState::NoAccess => {
                Err(ApiError::Refused {
                    reason: s.no_access,
                })
            }
            Fault::Off | Fault::Hid(_) if !sent => Err(ApiError::NotConnected),
            Fault::Declined if !sent => Err(ApiError::Refused { reason: CHANGED }),
            Fault::NoReply | Fault::Invalid(_) if !sent => {
                Err(ApiError::Refused { reason: REFRESH })
            }
            Fault::Off | Fault::Hid(_) | Fault::NoReply | Fault::Invalid(_) | Fault::Declined => {
                Ok(WriteOutcome::NotConfirmed)
            }
        }
    }
}
