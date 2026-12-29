//! Keeping what was changed also without power, on three mice of the first protocol.
//!
//! These mice take a change at once, and write it into their memory only when another profile comes into use. So the mouse is told to use another
//! profile and then the first one again (`0F`, `0E`). `NasirA1991/atk-control` a976598a, `docs/PROTOCOL.md` L91-L106: with that, a DPI of 1200 was still there
//! after the power was off, on a VXE R1 Pro and a MAD R+; `OpenMouse-Project/mouse-protocol` ef29e64d, `docs/atk-testing.md` L366-L371: the same on an A9
//! Ultimate. An F1 Pro Max keeps its changes without it (the same file, L146-L151), so it is not one of them, and neither is any other model.
//!
//! Nothing says afterwards whether it was kept. What can be seen is that the first profile is in use again and that every setting reads as before.
//! Between the two the mouse has another profile. The caller writes a [`Note`] to the disk before anything is sent, and [`back`] is the way back from it.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use super::battery::first_identity;
use super::talk::{Ask, Heard, Pending};
use super::{PROFILES, V1, protocol};
use crate::input::guard::Proof;
use crate::input::{Exchange, Family, Model};

/// The mice that need it, by their two numbers, and who saw it.
const MICE: [((u8, u32), Proof); 3] = [
    // ATK A9 Ultimate.
    ((1, 3), OPENMOUSE),
    // VXE R1 Pro.
    ((2, 8), CONTROL),
    // ATK MAD R+.
    ((2, 54), CONTROL),
];
const CONTROL: Proof = Proof {
    url: "https://github.com/NasirA1991/atk-control/blob/a976598af2d13d278e64f6c38a1022a527a361e8/docs/PROTOCOL.md#L91-L106",
    real: true,
};
const OPENMOUSE: Proof = Proof {
    url: "https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/atk-testing.md#L366-L371",
    real: true,
};

/// The settings and the buttons: everything that is compared.
const MEMORY: u16 = 0xC1;
const PIECE: u8 = 10;

/// What is on the disk while the mouse can have another profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// Which model says so itself: a receiver is shared by many.
    numbers: (u8, u32),
    /// The profile that was in use, from 0.
    from: u8,
    /// The one that is in use for a moment.
    through: u8,
}

/// What the mouse said just before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    note: Note,
    memory: Vec<u8>,
}

impl Seen {
    /// What goes to the disk before [`keep`].
    #[must_use]
    pub fn note(&self) -> Note {
        self.note
    }
}

/// How it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// It did not answer, or something else than it can. Whether anything was sent is in [`Talk::has_sent`].
    Silent,
    /// It is a mouse that does not need this, or another one than before.
    OtherMouse,
    /// It is as it was; only looked at.
    Seen(Seen),
    /// It has the first profile, and every setting is as before.
    Same,
    /// It has the first profile, and something else in it than before.
    NotTheSame,
    /// It has the first profile: it never took another one, or has it back.
    First,
    /// It has a profile that this did not choose.
    Another,
    /// It has the one that this chose.
    Between,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Look,
    Keep,
    Back,
}

/// Where it stands: before anything was sent, after the first of the two, or after the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Before,
    Through,
    Again,
}

/// A conversation about it. It ends by itself.
#[derive(Debug)]
pub struct Talk {
    what: What,
    note: Option<Note>,
    /// What the memory was; empty while that is asked.
    memory: Vec<u8>,
    now: Vec<u8>,
    stage: Stage,
    sent: bool,
    asks: VecDeque<Ask>,
    pending: Option<Pending>,
    numbers: Option<(u8, u32)>,
    end: Option<End>,
}

fn is_one(numbers: (u8, u32)) -> bool {
    MICE.iter().any(|(mouse, _)| *mouse == numbers)
}

/// Whether one of the mice can be behind `model`. Which one it is, only [`look`] says.
#[must_use]
pub fn can_be(model: &Model) -> bool {
    model.family == Family::Atk && protocol(model) == V1
}

/// Asks which mouse it is, which profile it uses and what is in it, and changes nothing. `None` for a model that never needs it.
#[must_use]
pub fn look(model: &Model) -> Option<Talk> {
    can_be(model).then(|| Talk::new(What::Look, None, Vec::new()))
}

/// Goes to the other profile and comes back, when it is still the mouse of [`look`] with the same profile in use.
#[must_use]
pub fn keep(seen: Seen) -> Talk {
    Talk::new(What::Keep, Some(seen.note), seen.memory)
}

/// Puts the first profile back into use, only when the mouse still has the one that [`keep`] chose.
#[must_use]
pub fn back(note: Note) -> Talk {
    Talk::new(What::Back, Some(note), Vec::new())
}

fn memory() -> impl Iterator<Item = Ask> {
    let from = (0..MEMORY).step_by(PIECE.into());
    from.map(|address| {
        let left = MEMORY.saturating_sub(address);
        let length = u8::try_from(left).unwrap_or(PIECE).min(PIECE);
        Ask::Read { address, length }
    })
}

impl Talk {
    fn new(what: What, note: Option<Note>, memory: Vec<u8>) -> Self {
        Self {
            what,
            note,
            memory,
            now: Vec::new(),
            stage: Stage::Before,
            sent: false,
            asks: VecDeque::from([Ask::Profile]),
            pending: Some(Pending::new(Ask::Identity)),
            numbers: None,
            end: None,
        }
    }

    /// What to do next; `None` when it is over.
    pub fn step(&mut self) -> Option<Exchange> {
        while self.end.is_none() {
            if self.pending.is_none() {
                match self.asks.pop_front() {
                    Some(ask) => self.pending = Some(Pending::new(ask)),
                    None => self.all_is_asked(),
                }
                continue;
            }
            let pending = self.pending.as_mut()?;
            if let Some(next) = pending.next() {
                self.sent |= pending.ask().is_change() && next.frame.is_some();
                return Some(next);
            }
            if !pending.ask().is_change() {
                self.end = Some(End::Silent);
            }
            self.pending = None;
        }
        None
    }

    /// The answer of the last exchange; empty when none came.
    pub fn answer(&mut self, report: &[u8]) {
        let Some(pending) = self.pending.as_mut().filter(|p| !p.ask().is_change()) else {
            return;
        };
        match pending.answer(report) {
            Heard::NotYet => {}
            Heard::Value(value) => {
                let asked = pending.ask().clone();
                self.pending = None;
                self.take(&asked, &value);
            }
            Heard::Refused | Heard::Silence => self.end = Some(End::Silent),
        }
    }

    /// Whether the mouse was told to use another profile.
    #[must_use]
    pub fn has_sent(&self) -> bool {
        self.sent
    }

    /// How it ended; [`End::Silent`] when it was broken off.
    #[must_use]
    pub fn end(self) -> End {
        self.end.unwrap_or(End::Silent)
    }

    fn take(&mut self, asked: &Ask, value: &[u8]) {
        if *asked == Ask::Identity {
            let numbers = first_identity(value).map(|i| (i.cid, i.mid));
            let same = self.note.is_none_or(|note| Some(note.numbers) == numbers);
            if !same || !numbers.is_some_and(is_one) {
                self.end = Some(End::OtherMouse);
            }
            self.numbers = numbers;
        } else if *asked == Ask::Profile {
            match value.first() {
                Some(profile) if *profile < PROFILES => self.has(*profile),
                _ => self.end = Some(End::Silent),
            }
        } else if let Ask::Read { length, .. } = asked {
            self.now.extend(value.iter().take(usize::from(*length)));
        }
    }

    /// The mouse says which profile it uses.
    fn has(&mut self, profile: u8) {
        let Some(note) = self.note else {
            // Only looking.
            let numbers = self.numbers.unwrap_or_default();
            let through = u8::from(profile == 0);
            self.note = Some(Note {
                numbers,
                from: profile,
                through,
            });
            self.asks.extend(memory());
            // The person can have pressed the button for the profile meanwhile.
            self.asks.push_back(Ask::Profile);
            return;
        };
        let is_first = profile == note.from;
        let is_between = profile == note.through;
        match (self.what, self.stage) {
            (What::Look, _) if is_first => {}
            (What::Keep, Stage::Before) if is_first => self.go_to(note.through, Stage::Through),
            (What::Keep, Stage::Again) if is_first => {
                self.asks.push_back(Ask::Identity);
                self.asks.extend(memory());
                self.asks.push_back(Ask::Profile);
                self.stage = Stage::Before;
                self.what = What::Look;
            }
            (What::Keep, Stage::Through) | (What::Back, Stage::Before) if is_between => {
                self.go_to(note.from, Stage::Again);
            }
            _ => {
                self.end = Some(if is_first {
                    End::First
                } else if is_between {
                    End::Between
                } else {
                    End::Another
                });
            }
        }
    }

    fn go_to(&mut self, to: u8, stage: Stage) {
        self.stage = stage;
        self.asks.push_back(Ask::SetProfile { to });
        self.asks.push_back(Ask::Profile);
    }

    fn all_is_asked(&mut self) {
        let now = std::mem::take(&mut self.now);
        self.end = Some(match self.note {
            Some(note) if self.memory.is_empty() => End::Seen(Seen { note, memory: now }),
            Some(_) if self.memory == now => End::Same,
            Some(_) => End::NotTheSame,
            None => End::Silent,
        });
    }
}
