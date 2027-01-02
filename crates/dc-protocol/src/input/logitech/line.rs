//! Questions to one device and their answers: what every conversation about its settings and buttons is built on.
//!
//! Such a conversation is a walk over the answers so far; the first question without one is sent next. The same
//! question can be asked again in a later [`Question::round`]: after a change, or to see whether something moved.

use std::collections::BTreeMap;
use std::time::Duration;

use dc_core::ReadError;

use super::wire::{
    DIRECT, Heard, LAST_INDEX, MARK, MacroUse, ONBOARD_PROFILES, ROOT, ROOT_FEATURE, SLOTS, long,
    read, short,
};
use super::{CONNECT_FAILED, READS, RESOURCE_ERROR, UNKNOWN_DEVICE, framed};
use crate::input::guard::{Frame, Purpose, Refused};
use crate::input::{Exchange, Model, Plug};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Question {
    pub(super) feature: u16,
    pub(super) function: u8,
    /// Three bytes make a short report, more a long one.
    pub(super) params: Vec<u8>,
    /// 0 for what is asked once.
    pub(super) round: u8,
}

pub(super) type Reply = Result<Vec<u8>, ReadError>;
/// What the walk needs next, when it cannot go on.
pub(super) type Walk<T> = Result<T, Question>;

/// The questions to one device, and what came.
#[derive(Debug)]
pub(super) struct Line {
    model: &'static Model,
    device: u8,
    answers: BTreeMap<Question, Reply>,
    /// The question that is out, and its report.
    asking: Option<(Question, Vec<u8>)>,
    /// Whether that question changes something.
    changes: bool,
    /// Whether anything went out that changes something.
    changed: bool,
    reads: u8,
    /// Why nothing more is asked.
    gone: Option<ReadError>,
}

pub(super) fn word(params: &[u8], at: usize) -> u16 {
    let byte = |i: usize| params.get(i).copied().unwrap_or(0);
    u16::from_be_bytes([byte(at), byte(at.saturating_add(1))])
}

pub(super) fn first(params: &[u8]) -> u8 {
    params.first().copied().unwrap_or(0)
}

impl Line {
    pub(super) fn new(model: &'static Model, slot: u8) -> Option<Self> {
        let device = match model.plug {
            Plug::Cable | Plug::Bluetooth => (slot == 0).then_some(DIRECT)?,
            Plug::Receiver => SLOTS.contains(&slot).then_some(slot)?,
        };
        Some(Self {
            model,
            device,
            answers: BTreeMap::new(),
            asking: None,
            changes: false,
            changed: false,
            reads: 0,
            gone: None,
        })
    }

    /// The number of the device at its receiver, or [`DIRECT`].
    pub(super) fn device(&self) -> u8 {
        self.device
    }

    /// Whether anything went out that changes something.
    pub(super) fn changed(&self) -> bool {
        self.changed
    }

    /// Whether this function of a feature was answered, whatever it said.
    pub(super) fn has_ended(&self, feature: u16, function: u8) -> bool {
        let same = |q: &&Question| (q.feature, q.function) == (feature, function);
        self.answers.keys().any(|q| same(&q))
    }

    /// Why nothing more is asked.
    pub(super) fn gone(&self) -> Option<&ReadError> {
        self.gone.as_ref()
    }

    pub(super) fn ask(&self, question: Question) -> Walk<Reply> {
        match (self.answers.get(&question), &self.gone) {
            (Some(reply), _) => Ok(reply.clone()),
            (None, Some(gone)) => Ok(Err(gone.clone())),
            (None, None) => Err(question),
        }
    }

    fn lookup(feature: u16) -> Question {
        let [high, low] = feature.to_be_bytes();
        Question {
            feature: ROOT_FEATURE,
            function: 0,
            params: vec![high, low, 0],
            round: 0,
        }
    }

    /// Whether the device speaks HID++ 2.0. A HID++ 1.0 device has none of what is asked here.
    pub(super) fn modern(&self) -> Walk<bool> {
        let ping = self.ask(Question {
            feature: ROOT_FEATURE,
            function: 1,
            params: vec![0, 0, MARK.wrapping_add(self.device)],
            round: 0,
        })?;
        Ok(ping.is_ok_and(|p| first(&p) >= 2))
    }

    /// The index of `feature`; `None` when the device does not have it.
    pub(super) fn index(&self, feature: u16) -> Walk<Result<Option<u8>, ReadError>> {
        let reply = self.ask(Self::lookup(feature))?;
        Ok(reply.map(|p| Some(first(&p)).filter(|i| (1..=LAST_INDEX).contains(i))))
    }

    pub(super) fn has(&self, feature: u16) -> Walk<bool> {
        Ok(matches!(self.index(feature)?, Ok(Some(_))))
    }

    /// The version of `feature`; `None` when the device does not have it.
    pub(super) fn version(&self, feature: u16) -> Walk<Option<u8>> {
        if !self.has(feature)? {
            return Ok(None);
        }
        // Its index, its kind, its version.
        let reply = self.ask(Self::lookup(feature))?;
        Ok(reply.ok().and_then(|p| p.get(2).copied()))
    }

    pub(super) fn call(&self, feature: u16, function: u8, params: Vec<u8>) -> Walk<Reply> {
        self.call_in(0, feature, function, params)
    }

    /// Asks in a round of its own.
    pub(super) fn call_in(
        &self,
        round: u8,
        feature: u16,
        function: u8,
        params: Vec<u8>,
    ) -> Walk<Reply> {
        self.ask(Question {
            feature,
            function,
            params,
            round,
        })
    }

    /// The report of a question whose feature was looked up.
    fn report(&self, question: &Question) -> Option<Vec<u8>> {
        let index = if question.feature == ROOT_FEATURE {
            ROOT
        } else {
            let found = self.answers.get(&Self::lookup(question.feature))?;
            first(found.as_ref().ok()?)
        };
        Some(match *question.params {
            [a, b, c] => short(self.device, index, question.function, [a, b, c]),
            _ => long(self.device, index, question.function, &question.params),
        })
    }

    /// The answer of a question that is out, when there is one, is to be waited for.
    pub(super) fn waiting(&self) -> Option<Exchange> {
        self.asking.as_ref().map(|_| Exchange {
            frame: None,
            wait: Duration::ZERO,
            read: true,
        })
    }

    /// Sends what the walk needs next.
    pub(super) fn send(&mut self, question: Question) -> Option<Exchange> {
        self.send_as(question, None)
    }

    /// The same; what is about a sector for macros goes out only with what allows it.
    pub(super) fn send_as(
        &mut self,
        question: Question,
        may: Option<&MacroUse>,
    ) -> Option<Exchange> {
        self.send_if(question, |feature, report| match may {
            Some(may) => Frame::logitech_macro(report, may),
            None => Frame::logitech(feature, report),
        })
    }

    /// The same; also what is about the keys a keyboard keeps, and its computers.
    pub(super) fn send_extra(&mut self, question: Question) -> Option<Exchange> {
        self.send_if(question, |feature, report| {
            Frame::logitech(feature, report.clone())
                .or_else(|_| Frame::logitech_extra(feature, report))
        })
    }

    /// The same for what is about the buttons of a mouse, which nothing else may send.
    pub(super) fn send_buttons(&mut self, question: Question) -> Option<Exchange> {
        self.send_if(question, |feature, report| {
            // The ping is the one of everything else.
            Frame::logitech(feature, report.clone())
                .or_else(|_| Frame::logitech_buttons(feature, report))
        })
    }

    /// The same; also the way to another computer.
    pub(super) fn send_leaving(&mut self, question: Question) -> Option<Exchange> {
        self.send_if(question, |feature, report| {
            Frame::logitech(feature, report.clone())
                .or_else(|_| Frame::logitech_extra(feature, report.clone()))
                .or_else(|_| Frame::logitech_leaving(feature, report))
        })
    }

    fn send_if(
        &mut self,
        question: Question,
        check: impl FnOnce(u16, Vec<u8>) -> Result<Frame, Refused>,
    ) -> Option<Exchange> {
        let report = framed(self.model, self.report(&question)?);
        let frame = check(question.feature, report.clone()).ok()?;
        self.changes = match frame.command().purpose {
            Purpose::Ask => false,
            Purpose::Change { .. } | Purpose::Unread => true,
        };
        self.changed |= self.changes;
        self.asking = Some((question, report));
        Some(Exchange {
            frame: Some(frame),
            wait: self.model.wait,
            read: true,
        })
    }

    fn take(&mut self, reply: Reply) {
        if let Some((question, _)) = self.asking.take() {
            self.answers.insert(question, reply);
        }
        self.reads = 0;
    }

    /// Nothing usable will come any more.
    fn leave(&mut self, why: ReadError) {
        self.gone = Some(why.clone());
        self.take(Err(why));
    }

    /// No answer came. A write to the memory of the device is never sent twice, but what became of it is still
    /// asked; anything else ends the conversation.
    fn silent(&mut self) {
        let stores = |q: &Question| q.feature == ONBOARD_PROFILES && self.changes;
        if self.asking.as_ref().is_some_and(|(q, _)| stores(q)) {
            self.take(Err(ReadError::NoReply));
        } else {
            self.leave(ReadError::NoReply);
        }
    }

    pub(super) fn answer(&mut self, bytes: &[u8]) {
        let Some((question, report)) = &self.asking else {
            return;
        };
        if bytes.is_empty() {
            self.silent();
            return;
        }
        let (Some(&index), Some(&byte)) = (report.get(2), report.get(3)) else {
            return;
        };
        // A ping gives its mark back, or it answers another one.
        let ping = (question.feature == ROOT_FEATURE && question.function == 1)
            .then(|| MARK.wrapping_add(self.device));
        match read(bytes, self.device, index, byte) {
            Heard::Params(p) if ping.is_none_or(|mark| p.get(2) == Some(&mark)) => {
                let params = p.to_vec();
                self.take(Ok(params));
            }
            Heard::Error10(CONNECT_FAILED | UNKNOWN_DEVICE | RESOURCE_ERROR) => {
                self.leave(ReadError::NotConnected);
            }
            Heard::Error10(_) | Heard::Error20 => self.take(Err(ReadError::NotReported)),
            Heard::Params(_) | Heard::Other => {
                self.reads = self.reads.saturating_add(1);
                if self.reads >= READS {
                    self.silent();
                }
            }
        }
    }
}
