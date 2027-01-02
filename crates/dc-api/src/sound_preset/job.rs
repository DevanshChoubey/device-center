//! The steps of a change, one request at a time.

use std::time::Duration;

use super::Offer;
use crate::{ApiError, EqPreset, Equalizer, Setting, WriteOutcome};

/// How long after the curve was confirmed the slot is loaded again. A WH-1000XM4 went back to its
/// stored Manual values about 2 s after a curve it did not keep (`docs/sound-presets.md`).
pub const CHECK_AFTER: Duration = Duration::from_secs(3);

/// What to do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Send this setting, then call [`Job::answered`].
    Send(Setting),
    /// Wait this long, then call [`Job::waited`].
    Wait(Duration),
    /// It is over.
    Done(End),
}

/// How a change ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// The headphones reported the new values, also after loading the slot again.
    Kept,
    /// They report something else, or did not confirm.
    NotKept,
    /// The values are in the slot, but the preset used before was not chosen again.
    KeptNotSelected,
    /// The request was refused.
    Refused(ApiError),
}

/// Why a change was not begun. Nothing was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The slot is not in use, or not read: what would be replaced is not known.
    SlotNotShown,
    /// The slot has other values than the ones the person was shown.
    Changed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The curve was sent.
    Curve,
    /// Waiting before the slot is loaded again.
    Pause,
    /// The slot was chosen again, which makes the headphones load what they stored.
    Reload,
    /// The preset used before was chosen again.
    Before,
}

/// One change of the slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    slot: EqPreset,
    bands: [i8; 6],
    before: Option<EqPreset>,
    step: Step,
}

impl Job {
    /// Puts `bands` in the slot of `offer`, then chooses `before`, if given. `now` is what the
    /// headphones report; `shown` is what the person was told is replaced. Returns the first
    /// request.
    ///
    /// # Errors
    /// [`Refused`]; nothing is to be sent then.
    pub fn begin(
        offer: &Offer,
        now: Option<Equalizer>,
        shown: [i8; 6],
        bands: [i8; 6],
        before: Option<EqPreset>,
    ) -> Result<(Self, Setting), Refused> {
        let now = now
            .filter(|now| now.preset == offer.slot)
            .ok_or(Refused::SlotNotShown)?;
        if now.bands != shown {
            return Err(Refused::Changed);
        }
        let job = Self {
            slot: offer.slot,
            bands,
            before: before.filter(|b| *b != offer.slot),
            step: Step::Curve,
        };
        Ok((job, Setting::EqBands(bands)))
    }

    /// Whether the headphones confirmed the curve and it is being checked.
    #[must_use]
    pub fn checking(&self) -> bool {
        match self.step {
            Step::Curve => false,
            Step::Pause | Step::Reload | Step::Before => true,
        }
    }

    fn in_slot(&self, now: Option<Equalizer>) -> bool {
        now == Some(Equalizer {
            preset: self.slot,
            bands: self.bands,
        })
    }

    /// The request was answered; `now` is what the headphones report since.
    pub fn answered(
        &mut self,
        answer: Result<WriteOutcome, ApiError>,
        now: Option<Equalizer>,
    ) -> Next {
        let confirmed = match answer {
            Ok(WriteOutcome::Confirmed) => true,
            Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed) => false,
            // The curve is in the slot already when only the preset used before is refused.
            Err(_) if self.step == Step::Before => false,
            Err(error) => return Next::Done(End::Refused(error)),
        };
        match self.step {
            Step::Curve if confirmed && self.in_slot(now) => {
                self.step = Step::Pause;
                Next::Wait(CHECK_AFTER)
            }
            Step::Reload if confirmed && self.in_slot(now) => match self.before {
                Some(before) => {
                    self.step = Step::Before;
                    Next::Send(Setting::EqPreset(before))
                }
                None => Next::Done(End::Kept),
            },
            Step::Before if confirmed => Next::Done(End::Kept),
            Step::Before => Next::Done(End::KeptNotSelected),
            Step::Curve | Step::Pause | Step::Reload => Next::Done(End::NotKept),
        }
    }

    /// The wait is over; `now` is what the headphones report. Nothing more is sent when somebody
    /// changed the equalizer meanwhile.
    pub fn waited(&mut self, now: Option<Equalizer>) -> Next {
        if self.step == Step::Pause && self.in_slot(now) {
            self.step = Step::Reload;
            Next::Send(Setting::EqPreset(self.slot))
        } else {
            Next::Done(End::NotKept)
        }
    }
}
