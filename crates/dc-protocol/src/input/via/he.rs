//! Magnetic keys of Keychron and Lemokey keyboards: how far each is pressed, rapid trigger, and two second jobs.
//!
//! They speak VIA, and a command of their own beside it (`A9`), whose second byte says what is meant. The maker published the firmware:
//! `Keychron/qmk_firmware` 57e682ca, `keyboards/keychron/common/analog_matrix/`. `OpenMouse-Project/keyboard-protocol` 518e27c7,
//! `src/keychron/index.ts`, is a reading of the maker's web app, and has the same bytes. No keyboard was read.
//!
//! Everything about the keys is in one block of bytes, the profile; a keyboard has three and one is in use. A change is taken at once
//! and is lost without power until the whole profile is stored. So the order is: read the whole profile, change the keys, read the whole
//! profile again, and store it only when every byte is what it should be. Calibration is not part of a profile and stays as it is.
//!
//! The reported version selects the wire format. Version 5 uses finer units and a separate profile format.

use dc_core::ReadError;
use dc_core::input_keys::{DepthLimits, KeyPosition, PressDepth};

use super::keymap::Keys;
use super::{Ask, Outcome, Question, boards, version};
use crate::input::Exchange;
use crate::input::keys::{KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged};

mod change;
mod fine;
mod profile;
mod several;

use change::Asked;
use change::plan;
pub(in crate::input) use change::{Change, add_to};
use profile::{Head, Profile, Slot};
pub(in crate::input) use profile::{changed_jobs, depths_of, is_whole};
use several::Several;

/// Profile default and allowed range when the exact v5 layout was read.
pub(in crate::input) fn profile_depth(
    ids: (u16, u16),
    bytes: &[u8],
) -> Option<(PressDepth, DepthLimits)> {
    let (_, global) = fine::copied(bytes)?;
    let limits = fine::write_limits(ids)?;
    let depth = global.depth()?;
    (global.fits(limits.max) && limits.contains(depth)).then_some((depth, limits))
}

pub(in crate::input) fn original_profile_depth(bytes: &[u8]) -> Option<PressDepth> {
    fine::copied(bytes)?.1.depth()
}

/// The version 4 command format.
const VERSION: u8 = 4;
/// The most bytes of a profile in one answer.
const PIECE: u8 = 26;
/// One message has a place for so many rows, and for so many columns.
const ROWS: u8 = 8;
const COLS: u8 = 24;
/// The most a key can be set to, in tenths of a millimetre.
const MOST: u8 = 39;
/// The most profiles, and pairs of keys, a keyboard is believed to have.
const PROFILES: u8 = 8;

/// The most keys that can do several things by depth.
const SEVERALS: u8 = 20;

/// What a key gets for the pair at a place of the profile: rows, columns, and which of the two wins.
type Pair = [u8; 3];

/// What is sent after `A9`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hall {
    Version,
    /// Which profile is in use, how many there are, and how long one is.
    Profiles,
    /// So many bytes of a profile, from this one on.
    Bytes(u8, u16, u8),
    /// How one key reacts, by row and column, or all that have nothing of their own (`None`).
    Set(u8, Option<(u8, u8)>, Slot),
    /// An MKF v5 profile default. No per-key bitmap is permitted.
    SetGlobal(u8, fine::Global),
    /// Whether a press of a key stays until the next one.
    Stays(u8, (u8, u8), bool),
    /// What a key does by depth, at this place of those that have such a thing.
    Several(u8, (u8, u8), u8, Several),
    /// The pair at this place.
    Pair(u8, u8, Pair),
    /// Stores the whole profile.
    Store(u8),
}

impl Hall {
    /// The bytes that name it, with `A9`. The answer starts with the same ones. What a change is about is not among them: the answer
    /// has there whether it was taken.
    pub(super) fn head(self) -> Vec<u8> {
        let command = match self {
            Self::Version => 0x01,
            Self::Profiles => 0x10,
            Self::Bytes(profile, from, count) => {
                let [low, high] = from.to_le_bytes();
                return vec![0xA9, 0x12, profile, low, high, count];
            }
            Self::Set(..) | Self::SetGlobal(..) => 0x14,
            Self::Stays(..) | Self::Several(..) => 0x15,
            Self::Pair(..) => 0x16,
            Self::Store(_) => 0x1F,
        };
        vec![0xA9, command]
    }

    /// What follows them.
    pub(super) fn rest(self) -> Vec<u8> {
        match self {
            Self::Version | Self::Profiles | Self::Bytes(..) => Vec::new(),
            Self::Set(profile, at, slot) => {
                let [mode, depth, press, release] = slot.fields();
                let mut rest = vec![profile, mode, depth, press, release, u8::from(at.is_none())];
                let mut rows = [[0_u8; 3]; ROWS as usize];
                if let Some((row, col)) = at
                    && let Some(row) = rows.get_mut(usize::from(row))
                    && let Some(byte) = row.get_mut(usize::from(col / 8))
                {
                    *byte = 1 << (col % 8);
                }
                rest.extend(rows.as_flattened());
                rest
            }
            Self::SetGlobal(profile, global) => global.args(profile),
            Self::Stays(profile, (row, col), on) => {
                vec![profile, if on { 3 } else { 0 }, row, col]
            }
            Self::Several(profile, (row, col), place, several) => {
                let mut rest = vec![profile, 1, row, col, place];
                rest.extend(several.message());
                rest
            }
            Self::Pair(profile, place, pair) => {
                let ((row, col), (other_row, other_col)) = profile::keys_of(pair);
                vec![profile, row, col, other_row, other_col, place, pair[2]]
            }
            Self::Store(profile) => vec![profile],
        }
    }

    pub(super) fn changes(self) -> bool {
        match self {
            Self::Version | Self::Profiles | Self::Bytes(..) => false,
            Self::Set(..)
            | Self::SetGlobal(..)
            | Self::Stays(..)
            | Self::Several(..)
            | Self::Pair(..)
            | Self::Store(_) => true,
        }
    }

    /// What has these bytes after `A9`, when it is one that may be sent.
    pub(super) fn of(after: &[u8]) -> Option<Self> {
        let (command, args) = after.split_first()?;
        let [first, second, third, fourth, fifth, sixth, seventh] = *args.first_chunk()?;
        let profile = (first < PROFILES).then_some(first);
        let key = |row, col| (row < ROWS && col < COLS).then_some((row, col));
        match command {
            0x01 => Some(Self::Version),
            0x10 => Some(Self::Profiles),
            0x12 => {
                let fits = (1..=PIECE).contains(&fourth);
                let from = u16::from_le_bytes([second, third]);
                profile
                    .filter(|_| fits)
                    .map(|p| Self::Bytes(p, from, fourth))
            }
            0x14 if let Some(global) = fine::Global::from_args(args) => {
                (first < 3).then_some(Self::SetGlobal(first, global))
            }
            0x14 => {
                let slot = Slot::new([second, third, fourth, fifth]);
                let at = if sixth == 1 {
                    None
                } else {
                    let mut bits = args.get(6..30)?.iter().enumerate();
                    let (at, byte) = bits.find(|(_, b)| **b != 0)?;
                    let bit = u8::try_from(byte.trailing_zeros()).ok()?;
                    let at = u8::try_from(at).ok()?;
                    let col = (at % 3).checked_mul(8)?.checked_add(bit)?;
                    Some(key(at / 3, col)?)
                };
                profile
                    .filter(|_| slot.can_be_set(at.is_none()))
                    .map(|p| Self::Set(p, at, slot))
            }
            0x15 if second == 1 => {
                let several = Several::of_message(args.get(5..)?.first_chunk()?)?;
                // Also not to put one back: a key would stay pressed.
                let fits = several.can_be_written() && fifth < SEVERALS;
                fits.then_some(Self::Several(profile?, key(third, fourth)?, fifth, several))
            }
            0x15 => Some(Self::Stays(profile?, key(third, fourth)?, second == 3)),
            0x16 => {
                let pair = profile::pair(key(second, third)?, key(fourth, fifth)?, seventh)?;
                Some(Self::Pair(profile?, sixth, pair))
            }
            0x1F => profile.map(Self::Store),
            _ => None,
        }
    }
}

/// Whether the keyboard with these ids is one of them, whatever its firmware then says.
pub(in crate::input) fn is(ids: (u16, u16)) -> bool {
    boards::depths(ids).is_some()
}

/// What the conversation is for.
#[derive(Debug, Clone)]
enum Job {
    /// Only the key map, which `Keys` reads or changes.
    Keys,
    Change(Change),
    Global(Change),
    Restore,
}

/// Where it stands. Each names the question that is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Whether it speaks VIA at all.
    Via,
    Version,
    Profiles,
    FineProfiles,
    Bytes,
    /// The other conversation, about what the keys do.
    Keys,
    Write(usize),
    Store,
    Over,
}

/// Reads and changes a keyboard with magnetic keys: first how they react, then what they do, as any keyboard with VIA.
#[derive(Debug)]
pub(in crate::input) struct Magnetic {
    ids: (u16, u16),
    job: Job,
    /// Of a change or a restore.
    backup: Option<KeyBackup>,
    keys: Keys,
    step: Step,
    question: Option<Question>,
    head: Option<Head>,
    fine: Option<fine::Matrix>,
    fine_asked: Option<Vec<u8>>,
    bytes: Vec<u8>,
    /// The profile before the change, and as it should be then.
    before: Option<Profile>,
    asked: Option<Profile>,
    writes: Vec<Hall>,
    /// What cannot go back.
    left_out: Vec<KeyPosition>,
    wrote: bool,
    /// What the other conversation said, with how the keys react.
    reading: Option<KeyReading>,
    outcome: Option<KeyOutcome>,
}

impl Magnetic {
    fn new(ids: (u16, u16), keys: Keys, job: Job, backup: Option<&KeyBackup>) -> Self {
        Self {
            ids,
            job,
            backup: backup.cloned(),
            keys,
            step: Step::Via,
            question: Some(Question::new(Ask::Version)),
            head: None,
            fine: None,
            fine_asked: None,
            bytes: Vec::new(),
            before: None,
            asked: None,
            writes: Vec::new(),
            left_out: Vec::new(),
            wrote: false,
            reading: None,
            outcome: None,
        }
    }

    pub(in crate::input) fn read(ids: (u16, u16)) -> Self {
        Self::new(ids, Keys::read(ids), Job::Keys, None)
    }

    /// A change of what a key does, which `keys` makes.
    pub(in crate::input) fn with(keys: Keys, backup: &KeyBackup) -> Self {
        Self::new(keys.ids(), keys, Job::Keys, Some(backup))
    }

    /// A change of how keys react.
    pub(in crate::input) fn change(
        ids: (u16, u16),
        backup: &KeyBackup,
        change: Change,
    ) -> Result<Self, NotChanged> {
        let job = if fine::copied(backup.stored()).is_some() {
            change.check_global(ids, backup)?;
            Job::Global(change)
        } else {
            change.check(ids, backup)?;
            Job::Change(change)
        };
        Ok(Self::new(ids, Keys::read(ids), job, Some(backup)))
    }

    pub(in crate::input) fn restore(keys: Keys, backup: &KeyBackup) -> Self {
        Self::new(keys.ids(), keys, Job::Restore, Some(backup))
    }

    fn end(&mut self, outcome: KeyOutcome) {
        self.step = Step::Over;
        self.question = None;
        self.outcome = Some(outcome);
    }

    fn fail(&mut self, error: ReadError) {
        self.end(if self.wrote {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        });
    }

    fn ask(&mut self, step: Step, ask: Hall) {
        self.step = step;
        self.question = Some(Question::new(Ask::Hall(ask)));
    }

    /// The other conversation has its turn.
    fn go_on(&mut self) {
        self.step = Step::Keys;
        self.question = None;
    }

    fn after(&mut self, outcome: &Outcome) {
        let values = match outcome {
            Outcome::Values(values) => Some(values.as_slice()),
            Outcome::Refused | Outcome::Silent => None,
        };
        let no_answer = match outcome {
            Outcome::Silent => ReadError::NoReply,
            Outcome::Values(_) | Outcome::Refused => ReadError::NotReported,
        };
        match self.step {
            Step::Via if version(outcome).is_some() => self.ask(Step::Version, Hall::Version),
            Step::Version if values.and_then(<[u8]>::first) == Some(&VERSION) => {
                self.ask(Step::Profiles, Hall::Profiles);
            }
            Step::Version if values.and_then(<[u8]>::first) == Some(&fine::VERSION) => {
                self.ask(Step::FineProfiles, Hall::Profiles);
            }
            // It does not speak VIA, which the other conversation finds out again and says; or it has another firmware, and then only what
            // every keyboard with VIA has.
            Step::Via | Step::Version => self.go_on(),
            Step::Profiles => match (values, boards::find(self.ids)) {
                (Some(values), Some(board)) => {
                    self.head = Head::of(values, (board.rows, board.cols));
                    if self.head.is_some() {
                        self.read_bytes();
                    } else {
                        // It has another number of keys than this keyboard should have, or another profile.
                        self.fail(ReadError::ModelNotRecognised);
                    }
                }
                _ => self.fail(no_answer),
            },
            Step::FineProfiles => {
                self.fine = values
                    .zip(boards::find(self.ids))
                    .and_then(|(values, board)| {
                        fine::Matrix::of(values, &board, fine::write_limits(self.ids).is_some())
                    });
                if self.fine.is_some() {
                    self.read_bytes();
                } else {
                    self.go_on();
                }
            }
            Step::Bytes => match values {
                Some(values) => {
                    let left = self.left();
                    let taken = values.iter().take(left.min(usize::from(PIECE)));
                    self.bytes.extend(taken);
                    self.piece();
                }
                None if self.fine.is_some() && !self.wrote => self.go_on(),
                None => self.fail(no_answer),
            },
            Step::Write(index) => {
                // Whatever it says to a change, only the profile counts.
                self.write(index.saturating_add(1));
            }
            Step::Store if values.and_then(<[u8]>::first) == Some(&0) => self.stored(),
            Step::Store => self.fail(no_answer),
            Step::Keys | Step::Over => {}
        }
    }

    fn read_bytes(&mut self) {
        self.bytes.clear();
        self.piece();
    }

    fn left(&self) -> usize {
        let all = self.byte_window().map_or(0, |(_, size)| usize::from(size));
        all.saturating_sub(self.bytes.len())
    }

    fn byte_window(&self) -> Option<(u8, u16)> {
        self.head
            .map(|head| (head.profile, head.size))
            .or_else(|| self.fine.map(|matrix| (matrix.profile, matrix.size)))
    }

    /// The next part of the profile.
    fn piece(&mut self) {
        let left = self.left();
        let Some((profile, _)) = self.byte_window() else {
            return self.fail(ReadError::NotReported);
        };
        if left == 0 {
            if let Some(head) = self.head {
                return self.profile_is_read(head);
            }
            if let Some(matrix) = self.fine {
                if self.wrote {
                    return self.compare_fine(matrix);
                }
                if matrix.writes()
                    && self
                        .backup
                        .as_ref()
                        .is_some_and(|b| b.profile() != matrix.profile)
                {
                    return self.end(KeyOutcome::Refused(NotChanged::OtherProfile));
                }
            }
            return self.go_on();
        }
        let from = u16::try_from(self.bytes.len()).unwrap_or(u16::MAX);
        let count = u8::try_from(left).unwrap_or(PIECE).min(PIECE);
        self.ask(Step::Bytes, Hall::Bytes(profile, from, count));
    }

    fn profile_is_read(&mut self, head: Head) {
        let Some(profile) = Profile::new(head, std::mem::take(&mut self.bytes)) else {
            return self.fail(ReadError::InvalidValue {
                what: "depth of all keys",
                raw: 0,
            });
        };
        if self.wrote {
            return self.compare(&profile);
        }
        let other = |b: &KeyBackup| b.profile() != head.profile;
        if self.backup.as_ref().is_some_and(other) {
            return self.end(KeyOutcome::Refused(NotChanged::OtherProfile));
        }
        self.before = Some(profile);
        self.go_on();
    }

    /// The other conversation is over.
    fn keys_are(&mut self) {
        let mut outcome = self.keys.outcome();
        let whole = matches!(outcome, KeyOutcome::Read(_) | KeyOutcome::Confirmed(_));
        let changed = matches!(outcome, KeyOutcome::Confirmed(_));
        if let KeyOutcome::Read(reading)
        | KeyOutcome::Confirmed(reading)
        | KeyOutcome::Differs(reading, _)
        | KeyOutcome::OtherChanged(reading, _) = &mut outcome
        {
            if let Some(before) = &self.before {
                before.tell(self.ids, reading);
            } else if let Some((matrix, board)) = self.fine.zip(boards::find(self.ids)) {
                if self.left() == 0 {
                    reading.depths = matrix.depths(&board, &self.bytes).unwrap_or_default();
                }
                if self.left() == 0
                    && matrix.writes()
                    && let Some(copy) = fine::copy(matrix.profile, &self.bytes)
                {
                    reading.map.profile = matrix.profile;
                    reading.stored = copy;
                    reading.depths_not_tried = true;
                }
            }
            self.reading = Some(reading.clone());
        }
        if whole && let Job::Global(change) = self.job {
            return self.write_fine(change, outcome);
        }
        let plan = match &self.job {
            Job::Keys | Job::Global(_) => None,
            _ if !whole => None,
            Job::Change(change) => Some(self.plan_change(*change)),
            Job::Restore => self.plan_restore(),
        };
        match plan {
            None => self.end(outcome),
            Some(Err(why)) => self.end(KeyOutcome::Refused(why)),
            Some(Ok(asked)) => {
                self.wrote |= changed;
                (self.writes, self.left_out) = (asked.writes, asked.left_out);
                self.asked = Some(asked.profile);
                let cut_off = self.backup.as_ref().is_some_and(KeyBackup::is_cut_off);
                if self.writes.is_empty() && !cut_off {
                    self.over(outcome);
                } else {
                    self.write(0);
                }
            }
        }
    }

    fn write_fine(&mut self, change: Change, outcome: KeyOutcome) {
        let command = self.fine_command(change);
        let (matrix, current, to) = match command {
            Ok(command) => command,
            Err(why) => return self.end(KeyOutcome::Refused(why)),
        };
        let cut_off = self.backup.as_ref().is_some_and(KeyBackup::is_cut_off);
        if current == to && !cut_off {
            return self.over(outcome);
        }
        self.fine_asked = fine::expected(&self.bytes, to.actuation());
        if current != to {
            self.writes.push(Hall::SetGlobal(matrix.profile, to));
        }
        self.write(0);
    }

    fn fine_command(
        &self,
        change: Change,
    ) -> Result<(fine::Matrix, fine::Global, fine::Global), NotChanged> {
        let matrix = self.fine.filter(|m| m.writes() && self.left() == 0);
        let matrix = matrix.ok_or(NotChanged::NoWayBack)?;
        let backup = self.backup.as_ref().ok_or(NotChanged::BadBackup)?;
        let read = self.reading.as_ref().ok_or(NotChanged::Model)?;
        if Some(backup.layout()) != read.layout {
            return Err(NotChanged::OtherDevice);
        }
        let original = change.check_global(self.ids, backup)?;
        let limits = fine::write_limits(self.ids).ok_or(NotChanged::Model)?;
        let current = fine::global(&self.bytes).filter(|global| global.fits(limits.max));
        let current = current.ok_or(NotChanged::NoWayBack)?;
        let actuation = change.global_actuation(original)?;
        Ok((matrix, current, current.with_actuation(actuation)))
    }

    fn compare_fine(&mut self, matrix: fine::Matrix) {
        if self.fine_asked.as_ref() != Some(&self.bytes) {
            return self.fail(ReadError::NotReported);
        }
        let Some(reading) = &mut self.reading else {
            return self.fail(ReadError::NotReported);
        };
        let Some(copy) = fine::copy(matrix.profile, &self.bytes) else {
            return self.fail(ReadError::NotReported);
        };
        if let Some(board) = boards::find(self.ids) {
            reading.depths = matrix.depths(&board, &self.bytes).unwrap_or_default();
        }
        reading.stored = copy;
        self.ask(Step::Store, Hall::Store(matrix.profile));
    }

    fn plan_change(&self, change: Change) -> Result<Asked, NotChanged> {
        let before = self.before.as_ref().ok_or(NotChanged::Model)?;
        let backup = self.backup.as_ref().ok_or(NotChanged::BadBackup)?;
        let reading = self.reading.as_ref().ok_or(NotChanged::Model)?;
        change.plan(self.ids, before, backup, reading)
    }

    /// `None` when neither has anything to go back to.
    fn plan_restore(&self) -> Option<Result<Asked, NotChanged>> {
        let backup = self.backup.as_ref()?;
        let old = Profile::stored(backup.stored())?;
        let before = self.before.as_ref()?;
        Some(Ok(plan(&old, before)))
    }

    fn write(&mut self, index: usize) {
        self.wrote = true;
        match self.writes.get(index) {
            Some(write) => self.ask(Step::Write(index), *write),
            None => self.read_bytes(),
        }
    }

    /// The profile was read after the change.
    fn compare(&mut self, now: &Profile) {
        let wrong = self.asked.as_ref().map(|asked| asked.differing(now));
        if let Some(reading) = &mut self.reading {
            now.tell(self.ids, reading);
        }
        match (wrong, self.reading.clone(), self.head) {
            // Nothing is stored that is not what was asked for.
            (Some(Some(wrong)), Some(reading), _) => {
                self.end(KeyOutcome::Differs(reading, wrong));
            }
            (Some(None), Some(_), Some(head)) => self.ask(Step::Store, Hall::Store(head.profile)),
            _ => self.fail(ReadError::NotReported),
        }
    }

    fn stored(&mut self) {
        match self.reading.clone() {
            Some(reading) => self.over(KeyOutcome::Confirmed(reading)),
            None => self.fail(ReadError::NotReported),
        }
    }

    /// Everything that can be is as it was asked for.
    fn over(&mut self, outcome: KeyOutcome) {
        let left = std::mem::take(&mut self.left_out);
        match outcome {
            KeyOutcome::Read(reading) | KeyOutcome::Confirmed(reading) if !left.is_empty() => {
                self.end(KeyOutcome::Differs(reading, left));
            }
            KeyOutcome::Read(_)
            | KeyOutcome::Confirmed(_)
            | KeyOutcome::NotRead(_)
            | KeyOutcome::Refused(_)
            | KeyOutcome::Differs(..)
            | KeyOutcome::OtherChanged(..)
            | KeyOutcome::NotConfirmed(_) => self.end(outcome),
        }
    }
}

impl KeyDialog for Magnetic {
    fn next(&mut self) -> Option<Exchange> {
        loop {
            match self.step {
                Step::Over => return None,
                Step::Keys => {
                    if let Some(exchange) = self.keys.next() {
                        return Some(exchange);
                    }
                    self.keys_are();
                }
                Step::Via
                | Step::Version
                | Step::Profiles
                | Step::FineProfiles
                | Step::Bytes
                | Step::Write(_)
                | Step::Store => {
                    if let Some(exchange) = self.question.as_mut()?.next() {
                        return Some(exchange);
                    }
                    self.after(&Outcome::Silent);
                }
            }
        }
    }

    fn answer(&mut self, report: &[u8]) {
        if self.step == Step::Keys {
            return self.keys.answer(report);
        }
        let outcome = self.question.as_mut().and_then(|q| q.answer(report));
        if let Some(outcome) = outcome {
            self.after(&outcome);
        }
    }

    /// From the first write of a change until the profile is stored. A silent keyboard ends it.
    fn is_in_a_round(&self) -> bool {
        self.wrote && matches!(self.step, Step::Write(_) | Step::Bytes | Step::Store)
    }

    fn outcome(&self) -> KeyOutcome {
        match &self.outcome {
            Some(outcome) => outcome.clone(),
            None if self.wrote => KeyOutcome::NotConfirmed(ReadError::NotReadYet),
            // It can have been broken off after a key was changed.
            None if self.step == Step::Keys => match self.keys.outcome() {
                KeyOutcome::NotConfirmed(error) => KeyOutcome::NotConfirmed(error),
                KeyOutcome::Read(_)
                | KeyOutcome::NotRead(_)
                | KeyOutcome::Refused(_)
                | KeyOutcome::Confirmed(_)
                | KeyOutcome::Differs(..)
                | KeyOutcome::OtherChanged(..) => KeyOutcome::NotRead(ReadError::NotReadYet),
            },
            None => KeyOutcome::NotRead(ReadError::NotReadYet),
        }
    }
}

#[cfg(test)]
mod tests;
