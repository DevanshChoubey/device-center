//! A single read, change or restore on a wired keyboard.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::KeyPosition;

use super::change::back;
use super::values::{Values, codes, reading};
use super::{
    Ask, Change, DONE, Exchange, Model, READS, SENDS, SLOTS, STORES, base, deep, is_known, is_live,
    layout,
};
use crate::input::guard::Frame;
use crate::input::keys::{KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged};

const STALE: NotChanged =
    NotChanged::ReadOnly("the keyboard changed since it was read; read its keys again");

/// What the conversation is for.
#[derive(Debug, Clone)]
enum Job {
    Read,
    Change(Change),
    Restore,
}

/// Where it stands. Each names the question that is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Version,
    Active,
    Base,
    Codes,
    Depths,
    Rapids,
    Jobs,
    Check,
    /// Nothing: whether another program reads the keyboard now. Then nothing is changed.
    Listen,
    Write(usize),
    Reload,
    Loaded,
    Finish,
    Over,
}

/// Reads and changes how the keys react.
#[derive(Debug)]
pub(in crate::input) struct Keys {
    model: &'static Model,
    job: Job,
    backup: Option<KeyBackup>,
    step: Step,
    /// How many reports are still read for the question that is on its way, and how often it can be sent.
    reads: u8,
    sends: u8,
    values: Values,
    firmware: Option<[u8; 3]>,
    staging_dks: bool,
    expected: Option<KeyReading>,
    codes: Vec<u8>,
    asked: Option<Values>,
    writes: Vec<Ask>,
    wrote: bool,
    outcome: Option<KeyOutcome>,
}

impl Keys {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Self {
        Self {
            model,
            job,
            backup: backup.cloned(),
            firmware: None,
            staging_dks: false,
            expected: None,
            step: Step::Version,
            reads: 0,
            sends: SENDS,
            values: Values {
                slot: 0,
                base: Vec::new(),
                depths: Vec::new(),
                rapids: Vec::new(),
                jobs: Vec::new(),
            },
            codes: Vec::new(),
            asked: None,
            writes: Vec::new(),
            wrote: false,
            outcome: None,
        }
    }

    pub(in crate::input) fn read(model: &'static Model) -> Self {
        Self::new(model, Job::Read, None)
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        change: Change,
    ) -> Self {
        Self::new(model, Job::Change(change), Some(backup))
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Self {
        Self::new(model, Job::Restore, Some(backup))
    }

    fn asking(&self) -> Option<Ask> {
        let slot = self.values.slot;
        match self.step {
            Step::Version => Some(Ask::Version),
            Step::Active | Step::Check | Step::Finish => Some(Ask::Active),
            Step::Base => Some(Ask::Base(slot)),
            Step::Codes => Some(Ask::Codes(slot)),
            Step::Depths => Some(Ask::Depths(slot)),
            Step::Rapids => Some(Ask::Rapids(slot)),
            Step::Jobs | Step::Loaded => Some(Ask::Jobs(slot)),
            Step::Write(index) => self.writes.get(index).cloned(),
            Step::Reload => Some(Ask::Reload(slot)),
            Step::Listen | Step::Over => None,
        }
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.reads = 0;
        self.sends = if self.asking().is_some_and(|a| a.changes()) {
            1
        } else {
            SENDS
        };
    }

    fn end(&mut self, outcome: KeyOutcome) {
        self.step = Step::Over;
        self.outcome = Some(outcome);
    }

    fn broken_off(&self, error: ReadError) -> KeyOutcome {
        if self.wrote {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        }
    }

    fn fail(&mut self, error: ReadError) {
        self.end(self.broken_off(error));
    }

    /// Takes in the message of an answer, and goes on.
    fn take(&mut self, message: &[u8]) {
        match self.step {
            Step::Version => match message {
                [major, minor, patch] if is_known([*major, *minor, *patch]) => {
                    self.firmware = Some([*major, *minor, *patch]);
                    self.go_to(Step::Active);
                }
                _ => self.fail(ReadError::ModelNotRecognised),
            },
            Step::Active => match message {
                [slot, ..] if *slot < SLOTS => {
                    self.values.slot = *slot;
                    let other = self.backup.as_ref().is_some_and(|b| b.profile() != *slot);
                    if other {
                        self.end(KeyOutcome::Refused(NotChanged::OtherProfile));
                    } else {
                        self.go_to(Step::Base);
                    }
                }
                _ => self.fail(ReadError::NotReported),
            },
            Step::Base => {
                self.values.base = message.to_vec();
                self.go_to(Step::Codes);
            }
            Step::Codes => match codes(message) {
                Some(codes) => {
                    self.codes = codes;
                    self.go_to(Step::Depths);
                }
                None => self.fail(ReadError::NotReported),
            },
            Step::Depths => {
                self.values.depths = message.to_vec();
                self.go_to(Step::Rapids);
            }
            Step::Rapids => {
                self.values.rapids = message.to_vec();
                self.go_to(Step::Jobs);
            }
            Step::Jobs => {
                self.values.jobs = message.to_vec();
                self.go_to(Step::Check);
            }
            Step::Check | Step::Finish if message.first() != Some(&self.values.slot) => {
                self.switched();
            }
            Step::Check => self.profile_is_read(),
            Step::Write(index) => self.write_answer(index, message),
            Step::Reload => self.go_to(Step::Loaded),
            Step::Loaded => {
                if self.values.jobs == message {
                    self.go_to(Step::Finish);
                } else {
                    self.fail(ReadError::NotReported);
                }
            }
            Step::Finish => self.end(KeyOutcome::Confirmed(self.reading())),
            Step::Listen | Step::Over => {}
        }
    }

    fn switched(&mut self) {
        if self.wrote || matches!(self.job, Job::Read) {
            self.fail(ReadError::NotReported);
        } else {
            self.end(KeyOutcome::Refused(NotChanged::OtherProfile));
        }
    }

    fn write_answer(&mut self, index: usize, message: &[u8]) {
        match self.writes.get(index) {
            Some(Ask::Active) if message.first() != Some(&self.values.slot) => self.switched(),
            Some(Ask::Jobs(_)) if self.values.jobs != message => {
                if self.wrote {
                    self.fail(ReadError::NotReported);
                } else {
                    self.end(KeyOutcome::Refused(STALE));
                }
            }
            _ => self.write(index.saturating_add(1)),
        }
    }

    fn dks(&self) -> bool {
        self.firmware
            .is_some_and(|version| deep::available(self.model, version))
    }

    fn reading(&self) -> KeyReading {
        // Both projects changed single keys of a 60HE+.
        let tried = base(self.model.product) == 0x1320;
        reading(
            layout(self.model),
            tried,
            self.dks(),
            &self.values,
            &self.codes,
        )
    }

    fn profile_is_read(&mut self) {
        if self.values.keys().is_none() {
            // Something is in it that we do not know. It could not be put back.
            return self.fail(ReadError::NotReported);
        }
        if let Some(asked) = &self.asked {
            let wrong: Vec<KeyPosition> = asked
                .differing(&self.values)
                .into_iter()
                .map(Into::into)
                .collect();
            if self.staging_dks && (asked.jobs != self.values.jobs || !wrong.is_empty()) {
                // 34 reads storage. A different list can still be active in RAM.
                self.fail(ReadError::NotReported);
            } else if !wrong.is_empty() {
                self.end(KeyOutcome::Differs(self.reading(), wrong));
            } else if asked.jobs == self.values.jobs {
                self.go_to(Step::Reload);
            } else {
                // Even if the visible actions agree, a preserved entry changed.
                self.fail(ReadError::NotReported);
            }
            return;
        }
        let reading = self.reading();
        if self.expected.as_ref().is_some_and(|expected| {
            expected.layout != reading.layout
                || expected.raw != reading.raw
                || expected.stored != reading.stored
                || expected.jobs != reading.jobs
        }) {
            return self.end(KeyOutcome::Refused(STALE));
        }
        let asked = match (&self.job, &self.backup) {
            (Job::Read, _) => return self.end(KeyOutcome::Read(reading)),
            (Job::Change(change), Some(backup)) => change.plan(&self.values, backup, &reading),
            (Job::Restore, Some(backup)) => match Values::stored(backup.stored()) {
                Some(_) if Some(backup.layout()) != reading.layout => Err(NotChanged::OtherDevice),
                Some(old) => Ok(back(&old, &self.values)),
                None => Err(NotChanged::BadBackup),
            },
            (Job::Change(_) | Job::Restore, None) => Err(NotChanged::BadBackup),
        };
        match asked {
            Err(why) => self.end(KeyOutcome::Refused(why)),
            Ok(asked) => self.start(asked, reading),
        }
    }

    /// Both lists must be safe to send, including on restore. A backup cannot
    /// introduce an unrecognised job, remove a locked one, or target Fn or a hole.
    fn can_replace(&self, asked: &Values, reading: &KeyReading) -> bool {
        let Some(backup) = &self.backup else {
            return false;
        };
        if backup.keys() != reading.raw
            || self.values.writable_jobs(self.dks()).is_none()
            || asked.writable_jobs(self.dks()).is_none()
        {
            return false;
        }
        let Some(original) = Values::stored(backup.stored()) else {
            return false;
        };
        if original.writable_jobs(self.dks()).is_none() {
            return false;
        }
        self.values.compatible_with(asked, &self.codes)
            && original.compatible_with(asked, &self.codes)
    }

    /// Writes what is not as it should be: each list at most once.
    fn start(&mut self, asked: Values, reading: KeyReading) {
        let slot = self.values.slot;
        let jobs = asked.jobs != self.values.jobs;
        if jobs && !self.can_replace(&asked, &reading) {
            return self.end(KeyOutcome::Refused(NotChanged::NoWayBack));
        }
        if jobs {
            self.staging_dks =
                self.values.writable_jobs(false).is_none() || asked.writable_jobs(false).is_none();
            // A mixed restore must check the list and slot before even the
            // first change to actuation or rapid trigger.
            if asked.depths != self.values.depths || asked.rapids != self.values.rapids {
                self.writes.extend([Ask::Jobs(slot), Ask::Active]);
            }
        }
        if asked.depths != self.values.depths {
            self.writes.push(Ask::SetDepths(slot, asked.depths.clone()));
        }
        if asked.rapids != self.values.rapids {
            self.writes.push(Ask::SetRapids(slot, asked.rapids.clone()));
        }
        if jobs {
            // 34 can only read the stored copy. Compare it before staging,
            // then check the active slot again before committing RAM with 35.
            self.writes.push(Ask::Jobs(slot));
            self.writes.push(Ask::Active);
            self.writes.push(Ask::SetJobs(asked.jobs.clone()));
            self.writes.push(Ask::Active);
            self.writes.push(Ask::KeepJobs(slot));
        }
        let cut_off = self.backup.as_ref().is_some_and(KeyBackup::is_cut_off);
        if asked.differing(&self.values).is_empty() && !cut_off {
            return self.end(KeyOutcome::Read(reading));
        }
        self.asked = Some(asked);
        self.go_to(Step::Listen);
        self.reads = READS;
    }

    fn write(&mut self, index: usize) {
        self.go_to(if index < self.writes.len() {
            Step::Write(index)
        } else {
            Step::Depths
        });
    }

    /// Nothing more comes for this question.
    fn is_silent(&mut self) {
        if let Step::Write(index) = self.step
            && self
                .writes
                .get(index)
                .is_some_and(|ask| ask.message().is_some())
        {
            // A change has no answer. What is read afterwards says what became of it.
            self.write(index.saturating_add(1));
        } else {
            self.fail(ReadError::NoReply);
        }
    }
}

impl KeyDialog for Keys {
    fn require_reading(&mut self, current: &KeyReading) {
        self.expected = Some(current.clone());
    }

    fn next(&mut self) -> Option<Exchange> {
        loop {
            if self.step == Step::Over {
                return None;
            }
            if self.reads > 0 {
                self.reads = self.reads.saturating_sub(1);
                return Some(Exchange {
                    frame: None,
                    wait: Duration::ZERO,
                    read: true,
                });
            }
            if self.step == Step::Listen {
                self.write(0);
            }
            let ask = self.asking()?;
            let Some(sends) = self.sends.checked_sub(1) else {
                self.is_silent();
                continue;
            };
            self.sends = sends;
            let bytes = ask.report().unwrap_or_default();
            let Ok(frame) = Frame::wooting(self.model, self.firmware, bytes) else {
                self.fail(ReadError::FeatureNotOnModel);
                continue;
            };
            // A change has none, but another program's can come.
            let has_answer = ask.message().is_none();
            self.wrote |= ask.changes();
            self.reads = if has_answer { READS } else { 0 };
            return Some(Exchange {
                frame: Some(frame),
                wait: if ask.changes() {
                    STORES
                } else {
                    Duration::ZERO
                },
                read: true,
            });
        }
    }

    fn answer(&mut self, report: &[u8]) {
        if self.step == Step::Over {
            return;
        }
        if is_live(report) {
            // Another program asks how deep every key is, and gets it told here, too. Nothing of it is looked at, and nothing is sent any more.
            return self.fail(ReadError::ControlChannelBusy);
        }
        if report.is_empty() {
            // Nothing came in time, so nothing more is on its way.
            self.reads = 0;
            return;
        }
        let Some(ask) = self.asking() else { return };
        let [number, 0xD1, 0xDA, command, status, low, high, rest @ ..] = report else {
            return;
        };
        if ask.message().is_some() || *command != ask.command().0 {
            return;
        }
        let length = usize::from(u16::from_le_bytes([*low, *high]));
        // Some platforms pad every packet to the largest report. The ID, not
        // the buffer size, bounds the body after the six-byte header.
        if !super::REPORTS
            .iter()
            .any(|(id, size)| id == number && length <= size.saturating_sub(6))
        {
            return self.fail(ReadError::NotReported);
        }
        match (*status, rest.get(..length)) {
            (DONE, Some(message)) => {
                let message = message.to_vec();
                self.take(&message);
            }
            _ => self.fail(ReadError::NotReported),
        }
    }

    fn is_in_a_round(&self) -> bool {
        self.wrote && self.step != Step::Over
    }

    fn outcome(&self) -> KeyOutcome {
        let unfinished = || self.broken_off(ReadError::NotReadYet);
        self.outcome.clone().unwrap_or_else(unfinished)
    }
}
