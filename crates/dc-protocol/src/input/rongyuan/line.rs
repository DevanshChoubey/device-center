//! The way of one report to a keyboard or mouse, and of its answer back: straight on a cable, or through the receiver.

use std::time::Duration;

use super::wire::{FETCH, KEYBOARD, MOUSE, SELECT, STATUS, packet};
use super::{NEXT, POLL, POLLS, Status, status};
use crate::input::{Kind, Model, Plug};

/// Brings one report to the keyboard or mouse and its answer back.
#[derive(Debug)]
pub(super) struct Line {
    pub(super) model: &'static Model,
    step: LineStep,
    polls: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineStep {
    /// Asking a keyboard on its cable.
    Cable,
    /// Waiting until the receiver takes a command.
    Ready,
    /// Picking the device.
    Select,
    /// Sending the question.
    Ask,
    /// Waiting for the answer.
    Wait,
    /// Fetching it.
    Fetch,
}

/// What came of a question.
pub(super) enum Heard {
    /// Nothing yet.
    Nothing,
    /// This.
    Answer(Vec<u8>),
    /// The receiver does not reach the device.
    Away,
}

impl Line {
    pub(super) fn new(model: &'static Model) -> Self {
        let mut line = Self {
            model,
            step: LineStep::Cable,
            polls: 0,
        };
        line.restart();
        line
    }

    /// How the receiver calls the device.
    fn place(&self) -> u8 {
        if self.model.kind == Kind::Mouse {
            MOUSE
        } else {
            KEYBOARD
        }
    }

    fn reaches(&self, state: Status) -> bool {
        let device = if self.model.kind == Kind::Mouse {
            state.mouse
        } else {
            state.keyboard
        };
        device.is_some_and(|d| d.online)
    }

    pub(super) fn restart(&mut self) {
        self.go_to(match self.model.plug {
            Plug::Cable => LineStep::Cable,
            // None of them is listed on Bluetooth.
            Plug::Receiver | Plug::Bluetooth => LineStep::Ready,
        });
    }

    fn go_to(&mut self, step: LineStep) {
        self.step = step;
        self.polls = 0;
    }

    /// Whether the next report of [`Self::next`] is the one it is given.
    pub(super) fn is_due(&self) -> bool {
        matches!(self.step, LineStep::Cable | LineStep::Ask)
    }

    /// The next report on the way of `report`, the wait after it, and whether an answer is read.
    pub(super) fn next(&mut self, report: Vec<u8>, again: bool) -> (Vec<u8>, Duration, bool) {
        match self.step {
            LineStep::Cable => {
                let wait = if again { POLL } else { self.model.wait };
                (report, wait, true)
            }
            LineStep::Ready | LineStep::Wait => {
                self.polls = self.polls.saturating_add(1);
                (packet(STATUS, 0), POLL, true)
            }
            LineStep::Select => {
                self.go_to(LineStep::Ask);
                (packet(SELECT, self.place()), NEXT, false)
            }
            LineStep::Ask => {
                self.go_to(LineStep::Wait);
                (report, POLL, false)
            }
            LineStep::Fetch => (packet(FETCH, 0), NEXT, true),
        }
    }

    pub(super) fn hear(&mut self, report: &[u8]) -> Heard {
        match self.step {
            LineStep::Cable | LineStep::Fetch => {
                self.restart();
                Heard::Answer(report.to_vec())
            }
            LineStep::Ready | LineStep::Wait => {
                let state = status(report);
                if state.is_some_and(|s| !self.reaches(s)) {
                    return Heard::Away;
                }
                let waiting = self.step == LineStep::Wait;
                match state {
                    Some(s) if waiting && s.waiting => self.go_to(LineStep::Fetch),
                    Some(s) if !waiting && s.ready => self.go_to(LineStep::Select),
                    Some(_) | None if self.polls >= POLLS => {
                        self.restart();
                        return Heard::Answer(Vec::new());
                    }
                    Some(_) | None => {}
                }
                Heard::Nothing
            }
            LineStep::Select | LineStep::Ask => Heard::Nothing,
        }
    }
}
