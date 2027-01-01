//! The buttons of a Logitech mouse that report to the app while it runs (feature 1B04).
//!
//! Office mice keep no profiles, so what Logi Options+ does with their buttons it does itself: the mouse tells the
//! program that a button was pressed. Only the diversion that the mouse does not keep is sent (`wire::DIVERT`): it
//! goes back when the mouse is switched off. The left and right button are never diverted, and only a mouse is asked
//! (`dc-api`). While a button is held whose moves are wanted, the mouse also tells how far it moved, and only then:
//! nothing else of what is moved or typed is read.
//!
//! Sources, Logitech's own paper first: `x1b04_specialkeysmsebuttons_v6.pdf` (the commands and their events) and
//! `x1d4b_wireless_device_status_v0.pdf` (the mouse being back), both in mevdschee/logirgb 210216ec
//! `research/drive-download.zip`; beside it pwr-Solaar/Solaar e7304c4c `lib/logitech_receiver/hidpp20.py` and
//! PixlOne/logiops d3a6685e `src/logid/backend/hidpp20/features/ReprogControls.cpp`. Facts only.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::buttons::ButtonMove;

use super::line::{Line, Reply, Walk, first, word};
use super::wire::{
    BUTTONS, CLICKS, DIRECT, DIVERT, DIVERT_WITH_MOVEMENT, GIVE_BACK, GIVE_BACK_WITH_MOVEMENT,
    SPECIAL_BUTTONS, WIRELESS_STATUS,
};
use crate::input::{Exchange, Model};

/// The flags of a button (`getCidInfo`): it may be diverted until the mouse is off; it is no real button.
const DIVERTABLE: u8 = 0x20;
const VIRTUAL: u8 = 0x80;
/// The flag of the second byte: its movement can be told while it is held.
const MOVEMENT: u8 = 0x01;
/// The flags of a button's reporting: to the app; with the movement.
const TO_APP: u8 = 0x01;
const MOVES_TO_APP: u8 = 0x10;

/// A movement this small, in the sensor's own counts, is a press and not a move. It is our own number: nothing of the
/// maker says one.
pub const STILL: i32 = 50;

/// A button that can be given to the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Control {
    /// Its number (`CID`).
    pub cid: u16,
    /// Whether the movement while it is held can be told, so that it can be held and moved.
    pub movement: bool,
}

impl Control {
    /// What the maker calls it (`x1b04_control_ids_list.docx`); `None` when it has no name here.
    #[must_use]
    pub fn name(cid: u16) -> Option<&'static str> {
        Some(match cid {
            0x0052 => "Middle button",
            0x0053 => "Back",
            0x0056 => "Forward",
            0x005B => "Wheel to the left",
            0x005D => "Wheel to the right",
            0x00C3 => "Thumb button",
            0x00C4 => "Button behind the wheel",
            0x00D0 => "Gesture button",
            0x00D7 => "Gesture button (movement only)",
            0x00ED | 0x00FD => "Resolution button",
            _ => return None,
        })
    }
}

/// What is to be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// The buttons are only named.
    List,
    /// These are diverted, each with its movement or without.
    Take(Vec<(u16, bool)>),
    /// These go back to what the mouse does by itself, each with its movement or without.
    GiveBack(Vec<(u16, bool)>),
    /// Whether these are still diverted.
    Look(Vec<(u16, bool)>),
}

/// What came of it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// The buttons that can be diverted.
    pub controls: Vec<Control>,
    /// Which of the buttons asked for the device confirms as diverted now.
    pub taken: Vec<u16>,
    /// Which of them it confirms as not diverted now.
    pub given_back: Vec<u16>,
    /// The index of the feature in this device, for [`event`].
    pub index: Option<u8>,
    /// The index of the feature that says that the mouse is back.
    pub back: Option<u8>,
    /// Why it ended early.
    pub failed: Option<ReadError>,
}

/// The conversation about the buttons of one mouse.
#[derive(Debug)]
pub struct Talk {
    line: Line,
    job: Job,
    report: Report,
    done: bool,
}

impl Talk {
    /// `None` when `slot` is none of `model`.
    #[must_use]
    pub fn new(model: &'static Model, slot: u8, job: Job) -> Option<Self> {
        Some(Self {
            line: Line::new(model, slot)?,
            job,
            report: Report::default(),
            done: false,
        })
    }

    /// What to send next; `None` when it is over.
    #[expect(
        clippy::should_implement_trait,
        reason = "the same shape as a conversation"
    )]
    pub fn next(&mut self) -> Option<Exchange> {
        if let Some(waiting) = self.line.waiting() {
            return Some(waiting);
        }
        if self.done {
            return None;
        }
        let mut report = Report::default();
        match self.walk(&mut report) {
            Ok(()) => {
                // Why the line gave up says more than what was then not found.
                report.failed = self.line.gone().cloned().or(report.failed);
                self.report = report;
                self.done = true;
                None
            }
            Err(question) => {
                let next = self.line.send_buttons(question);
                if next.is_none() {
                    // A question that may not be sent ends it; nothing is half done after that.
                    report.failed = Some(ReadError::NotReported);
                    self.report = report;
                    self.done = true;
                }
                next
            }
        }
    }

    /// Takes in what came.
    pub fn answer(&mut self, bytes: &[u8]) {
        self.line.answer(bytes);
    }

    /// What came of it; what has no answer is not in it.
    #[must_use]
    pub fn report(&self) -> &Report {
        &self.report
    }

    fn index_of(&self, feature: u16) -> Walk<Option<u8>> {
        Ok(self.line.index(feature)?.ok().flatten())
    }

    fn walk(&self, out: &mut Report) -> Walk<()> {
        if !self.line.modern()? {
            out.failed = Some(ReadError::NotReported);
            return Ok(());
        }
        let Some(index) = self.index_of(SPECIAL_BUTTONS)? else {
            out.failed = Some(ReadError::NotReported);
            return Ok(());
        };
        out.index = Some(index);
        out.back = self.index_of(WIRELESS_STATUS)?;
        match &self.job {
            Job::List => self.list(out),
            Job::Take(wanted) => self.take(wanted, out),
            Job::GiveBack(wanted) => self.give_back(wanted, out),
            Job::Look(wanted) => {
                for (cid, movement) in wanted {
                    if self
                        .reporting(0, *cid)?
                        .is_some_and(|f| diverted(f, *movement))
                    {
                        out.taken.push(*cid);
                    }
                }
                Ok(())
            }
        }
    }

    fn list(&self, out: &mut Report) -> Walk<()> {
        let count = self.line.call(SPECIAL_BUTTONS, 0, vec![0; 3])?;
        let count = count.as_ref().map_or(0, |p| first(p).min(BUTTONS));
        for at in 0..count {
            let reply = self.line.call(SPECIAL_BUTTONS, 1, vec![at, 0, 0])?;
            let Ok(p) = reply else { continue };
            let (cid, flags) = (word(&p, 0), byte(&p, 4));
            if flags & DIVERTABLE == 0 || flags & VIRTUAL != 0 || CLICKS.contains(&cid) || cid == 0
            {
                continue;
            }
            out.controls.push(Control {
                cid,
                movement: byte(&p, 8) & MOVEMENT != 0,
            });
        }
        Ok(())
    }

    /// The flags of the reporting of `cid`, asked in `round`.
    fn reporting(&self, round: u8, cid: u16) -> Walk<Option<u8>> {
        let [high, low] = cid.to_be_bytes();
        let reply: Reply = self
            .line
            .call_in(round, SPECIAL_BUTTONS, 2, vec![high, low, 0])?;
        Ok(reply
            .ok()
            .filter(|p| word(p, 0) == cid)
            .map(|p| byte(&p, 2)))
    }

    /// Sends the change of one button, then asks how it is now.
    fn change(&self, cid: u16, flags: u8) -> Walk<Option<u8>> {
        let [high, low] = cid.to_be_bytes();
        let params = vec![high, low, flags, 0, 0];
        let reply = self.line.call_in(1, SPECIAL_BUTTONS, 3, params)?;
        if reply.is_err() {
            return Ok(None);
        }
        self.reporting(2, cid)
    }

    fn take(&self, wanted: &[(u16, bool)], out: &mut Report) -> Walk<()> {
        self.list(out)?;
        for &(cid, movement) in wanted {
            // Only what the mouse itself says it can do.
            let can = out
                .controls
                .iter()
                .any(|c| c.cid == cid && (c.movement || !movement));
            if !can {
                continue;
            }
            let flags = if movement {
                DIVERT_WITH_MOVEMENT
            } else {
                DIVERT
            };
            if self
                .change(cid, flags)?
                .is_some_and(|f| diverted(f, movement))
            {
                out.taken.push(cid);
            }
        }
        Ok(())
    }

    fn give_back(&self, wanted: &[(u16, bool)], out: &mut Report) -> Walk<()> {
        for &(cid, movement) in wanted {
            let flags = if movement {
                GIVE_BACK_WITH_MOVEMENT
            } else {
                GIVE_BACK
            };
            let now = self.change(cid, flags)?;
            if now.is_some_and(|f| f & (TO_APP | MOVES_TO_APP) == 0) {
                out.given_back.push(cid);
            }
        }
        Ok(())
    }
}

fn byte(params: &[u8], at: usize) -> u8 {
    params.get(at).copied().unwrap_or(0)
}

fn diverted(flags: u8, movement: bool) -> bool {
    flags & TO_APP != 0 && (!movement || flags & MOVES_TO_APP != 0)
}

/// How long a report is waited for while nothing else is to be done.
pub const LISTEN: Duration = Duration::from_millis(100);

/// What a mouse said by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// These of the diverted buttons are held now; none when all are let go.
    Held(Vec<u16>),
    /// How far it moved while one is held whose movement is told.
    Moved {
        /// To the right when above 0.
        dx: i16,
        /// Down when above 0.
        dy: i16,
    },
    /// It is back after being off or away, and has its own buttons again.
    Back,
}

/// What `report` says of the mouse in `slot`; `None` when it says nothing of its buttons, or is an answer to a question.
#[must_use]
pub fn event(model: &Model, slot: u8, report: &[u8], index: u8, back: Option<u8>) -> Option<Event> {
    let device = match model.plug {
        crate::input::Plug::Cable | crate::input::Plug::Bluetooth => DIRECT,
        crate::input::Plug::Receiver => slot,
    };
    let length = match report.first()? {
        0x10 => 7,
        0x11 => 20,
        _ => return None,
    };
    let from = *report.get(1)?;
    let ours = from == device || (device == DIRECT && from == 0);
    if report.len() != length || !ours {
        return None;
    }
    let (&[at, function], params) = report.get(2..)?.split_first_chunk()?;
    // What a device says by itself carries no software id: an answer to somebody's question does.
    if function & 0x0F != 0 {
        return None;
    }
    let number = function >> 4;
    if at == index && number == 0 {
        let held = params.as_chunks::<2>().0.iter().take(4);
        let held = held.map(|c| u16::from_be_bytes(*c)).filter(|c| *c != 0);
        return Some(Event::Held(held.collect()));
    }
    if at == index && number == 1 {
        let &[a, b, c, d, ..] = params else {
            return None;
        };
        return Some(Event::Moved {
            dx: i16::from_be_bytes([a, b]),
            dy: i16::from_be_bytes([c, d]),
        });
    }
    // The wireless status: 1 is that it was connected again.
    (Some(at) == back && number == 0 && params.first() == Some(&1)).then_some(Event::Back)
}

/// Turns what a mouse says into what the person did.
#[derive(Debug, Default)]
pub struct Presses {
    /// The held buttons in the order they went down; the movement so far of one whose movement counts.
    held: Vec<(u16, Option<(i32, i32)>)>,
}

impl Presses {
    /// Forgets what is held, for after a break in which it may have been let go.
    pub fn forget(&mut self) {
        self.held.clear();
    }

    /// Takes in one event; `counts` says of which buttons the movement counts. A press without movement counts when it
    /// goes down; one with movement when it is let go.
    pub fn take(&mut self, event: &Event, counts: impl Fn(u16) -> bool) -> Vec<(u16, ButtonMove)> {
        let mut out = Vec::new();
        match event {
            Event::Held(now) => {
                self.held.retain(|(cid, moved)| {
                    let still = now.contains(cid);
                    if !still && let Some((x, y)) = *moved {
                        out.push((*cid, direction(x, y)));
                    }
                    still
                });
                for &cid in now {
                    if self.held.iter().any(|h| h.0 == cid) {
                        continue;
                    }
                    let moved = counts(cid).then_some((0, 0));
                    if moved.is_none() {
                        out.push((cid, ButtonMove::Press));
                    }
                    self.held.push((cid, moved));
                }
            }
            Event::Moved { dx, dy } => {
                if let Some(moved) = self.held.iter_mut().find_map(|h| h.1.as_mut()) {
                    moved.0 = moved.0.saturating_add(i32::from(*dx));
                    moved.1 = moved.1.saturating_add(i32::from(*dy));
                }
            }
            Event::Back => self.forget(),
        }
        out
    }
}

/// The way a movement of `x` to the right and `y` down went.
fn direction(x: i32, y: i32) -> ButtonMove {
    let (across, along) = (x.unsigned_abs(), y.unsigned_abs());
    if across < STILL.unsigned_abs() && along < STILL.unsigned_abs() {
        ButtonMove::Press
    } else if across >= along {
        if x < 0 {
            ButtonMove::Left
        } else {
            ButtonMove::Right
        }
    } else if y < 0 {
        ButtonMove::Up
    } else {
        ButtonMove::Down
    }
}

#[cfg(test)]
mod tests;
