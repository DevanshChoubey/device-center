//! What happened on every link of every device since the app started, kept for "Check my device".
//!
//! The person who needs a report presses the button after something failed, so the steps are
//! kept as they happen: by the transport (`dc_core::steps`), by the tap on each link
//! (`frames.rs`), which sees every byte, and by the supervisor. Everything is bounded, in memory
//! only, and masked before it is kept; nothing is written or logged.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dc_core::DeviceId;
use dc_core::steps::{LinkEnd, LinkNotes, LinkStep};
use dc_protocol::sony::scrub::Scrubbed;
use dc_transport::{LinkProfile, TransportError};
use tokio::time::Instant;

use super::wire::{self, Family, Role};
use crate::frames::FrameDirection;

/// Devices kept; the one whose last link is the oldest goes first.
const DEVICES: usize = 32;
/// Links kept of one device: the first [`FIRST_LINKS`] and the newest.
const LINKS: usize = 24;
const FIRST_LINKS: usize = 4;
/// Steps kept of one link's open.
const STEPS: usize = 40;
/// Questions kept of one link; later ones are counted.
const QUESTIONS: usize = 60;
/// Messages kept from the start of a link, and as many from its end.
const LINES: usize = 40;
/// Bytes kept of one message, but for one that is known to be numbers ([`wire::Told::whole`]).
const BYTES: usize = 80;

/// A question of the app, or a change it asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Question {
    pub(crate) at: Duration,
    pub(crate) key: u32,
    pub(crate) code: String,
    /// What it asks, in words, if known.
    pub(crate) what: Option<String>,
    /// When its answer came, or, in a family whose answers cannot be told, the next message.
    pub(crate) answered: Option<Duration>,
    /// What the answer said about itself (refused, for example).
    pub(crate) note: Option<String>,
}

/// What is kept of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Content {
    /// A whole message, masked, and how many bytes were cut off.
    Shown { bytes: Vec<u8>, more: usize },
    /// A message left out, by its number and what such a message carries.
    LeftOut { code: String, what: &'static str },
    /// Bytes that are no whole message.
    Unread(usize),
}

/// One line of the exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) at: Duration,
    pub(crate) direction: FrameDirection,
    pub(crate) content: Content,
}

/// What the supervisor said when a session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ended {
    /// The device answered as its family does.
    pub(crate) ready: bool,
    /// The model was known by then.
    pub(crate) named: bool,
}

/// One link: an attempt to open it, and what came of it.
#[derive(Debug, Clone)]
pub(crate) struct LinkLog {
    /// Counts from 1 for a device.
    pub(crate) number: u32,
    pub(crate) started: Instant,
    pub(crate) profile: LinkProfile,
    pub(crate) family: Family,
    pub(crate) steps: Vec<(Duration, LinkStep)>,
    /// Why it did not open.
    pub(crate) failed: Option<(Duration, TransportError)>,
    /// The attempt was given up before it had an answer.
    pub(crate) given_up: bool,
    pub(crate) opened: Option<Duration>,
    pub(crate) first_byte: Option<Duration>,
    pub(crate) last_byte: Option<Duration>,
    pub(crate) received: usize,
    pub(crate) questions: Vec<Question>,
    pub(crate) more_questions: u32,
    pub(crate) first_lines: Vec<Line>,
    pub(crate) last_lines: VecDeque<Line>,
    pub(crate) lines_between: u32,
    /// When it ended, seen on our side, and who closed it as far as our side can tell.
    pub(crate) ended: Option<(Duration, LinkEnd)>,
    pub(crate) session: Option<Ended>,
    /// How long until the next attempt.
    pub(crate) next_try: Option<Duration>,
}

impl LinkLog {
    fn new(number: u32, profile: LinkProfile) -> Self {
        Self {
            number,
            started: Instant::now(),
            profile,
            family: Family::Unknown,
            steps: Vec::new(),
            failed: None,
            given_up: false,
            opened: None,
            first_byte: None,
            last_byte: None,
            received: 0,
            questions: Vec::new(),
            more_questions: 0,
            first_lines: Vec::new(),
            last_lines: VecDeque::new(),
            lines_between: 0,
            ended: None,
            session: None,
            next_try: None,
        }
    }

    /// What ended it: the system's word when it gave one, else what our side saw.
    pub(crate) fn end(&self) -> Option<LinkEnd> {
        let said = self.steps.iter().find_map(|(_, step)| match step {
            LinkStep::Ended(end) if *end != LinkEnd::ByApp => Some(*end),
            LinkStep::Ended(_)
            | LinkStep::DeviceReady
            | LinkStep::AskingDevice
            | LinkStep::ServiceFound { .. }
            | LinkStep::ServiceMissing
            | LinkStep::Opening
            | LinkStep::Opened
            | LinkStep::Status { .. } => None,
        });
        // The app closing a link makes some systems say that it was closed: ours came first.
        match self.ended {
            Some((_, LinkEnd::ByApp)) | None => self.ended.map(|(_, end)| end),
            Some((_, end)) => Some(said.unwrap_or(end)),
        }
    }

    /// Whether it is open now, as far as our side has seen.
    pub(crate) fn is_open(&self) -> bool {
        self.opened.is_some() && self.ended.is_none()
    }

    /// Whether nothing more will come of it.
    pub(crate) fn is_over(&self) -> bool {
        self.failed.is_some() || self.given_up || self.ended.is_some()
    }

    fn line(&mut self, line: Line) {
        // Loose bytes that follow each other are one line.
        if let Content::Unread(more) = line.content {
            let last = self.last_lines.back_mut().or(self.first_lines.last_mut());
            if let Some(last) = last
                && last.direction == line.direction
                && let Content::Unread(count) = &mut last.content
            {
                *count = count.saturating_add(more);
                return;
            }
        }
        if self.first_lines.len() < LINES {
            self.first_lines.push(line);
            return;
        }
        if self.last_lines.len() >= LINES {
            self.last_lines.pop_front();
            self.lines_between = self.lines_between.saturating_add(1);
        }
        self.last_lines.push_back(line);
    }

    fn told(&mut self, at: Duration, direction: FrameDirection, told: &wire::Told) {
        match (direction, told.role) {
            (FrameDirection::ToDevice, Role::Asks) => {
                if self.questions.len() >= QUESTIONS {
                    self.more_questions = self.more_questions.saturating_add(1);
                    return;
                }
                self.questions.push(Question {
                    at,
                    key: told.key,
                    code: told.code.clone(),
                    what: wire::asked(self.family, told),
                    answered: None,
                    note: None,
                });
            }
            (FrameDirection::FromDevice, _) if !wire::pairs(self.family) => self.anything(at),
            (FrameDirection::FromDevice, Role::Answers) => {
                // The oldest of the same question waits longest.
                let waiting = self
                    .questions
                    .iter_mut()
                    .find(|q| q.key == told.key && q.answered.is_none());
                if let Some(question) = waiting {
                    question.answered = Some(at);
                    question.note.clone_from(&told.note);
                }
            }
            (FrameDirection::FromDevice, Role::Asks | Role::Tells)
            | (FrameDirection::ToDevice, Role::Answers | Role::Tells) => {}
        }
    }

    /// The device sent something: all that can be told for a family whose answers are not known.
    fn anything(&mut self, at: Duration) {
        for question in &mut self.questions {
            question.answered.get_or_insert(at);
        }
    }
}

/// What is kept of one device.
#[derive(Debug, Clone, Default)]
pub(crate) struct DeviceLog {
    pub(crate) links: Vec<LinkLog>,
    /// Links that were let go to keep the rest bounded.
    pub(crate) gone: u32,
    count: u32,
    /// Why no further link is opened, once the app stopped trying.
    pub(crate) stopped: Option<&'static str>,
}

/// See the module documentation.
#[derive(Debug, Default)]
pub(crate) struct Journal {
    devices: Mutex<BTreeMap<DeviceId, DeviceLog>>,
}

impl Journal {
    fn devices(&self) -> MutexGuard<'_, BTreeMap<DeviceId, DeviceLog>> {
        self.devices.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is kept of `device` now.
    pub(crate) fn of(&self, device: DeviceId) -> DeviceLog {
        self.devices().get(&device).cloned().unwrap_or_default()
    }

    /// A link to `device` starts to open.
    pub(crate) fn opening(self: &Arc<Self>, device: DeviceId, profile: LinkProfile) -> Pen {
        let mut devices = self.devices();
        if devices.len() >= DEVICES && !devices.contains_key(&device) {
            let oldest = devices
                .iter()
                .min_by_key(|(_, log)| log.links.last().map(|l| l.started))
                .map(|(id, _)| *id);
            if let Some(oldest) = oldest {
                devices.remove(&oldest);
            }
        }
        let log = devices.entry(device).or_default();
        log.stopped = None;
        log.count = log.count.saturating_add(1);
        if log.links.len() >= LINKS {
            log.links.remove(FIRST_LINKS);
            log.gone = log.gone.saturating_add(1);
        }
        log.links.push(LinkLog::new(log.count, profile));
        Pen {
            journal: Arc::clone(self),
            device,
            number: log.count,
        }
    }

    /// Takes the messages kept of the last link of `device`.
    #[cfg(test)]
    pub(crate) fn take_lines(&self, device: DeviceId) -> Vec<Line> {
        let mut lines = Vec::new();
        self.last(device, |link| {
            lines.append(&mut link.first_lines);
            lines.extend(link.last_lines.drain(..));
        });
        lines
    }

    fn last(&self, device: DeviceId, f: impl FnOnce(&mut LinkLog)) {
        if let Some(link) = self
            .devices()
            .get_mut(&device)
            .and_then(|log| log.links.last_mut())
        {
            f(link);
        }
    }

    /// The session on the last link of `device` ended.
    pub(crate) fn session_ended(&self, device: DeviceId, ended: Ended) {
        self.last(device, |link| link.session = Some(ended));
    }

    /// The next attempt starts in `wait`.
    pub(crate) fn next_try(&self, device: DeviceId, wait: Duration) {
        self.last(device, |link| link.next_try = Some(wait));
    }

    /// No further link is opened, for the reason `why`.
    pub(crate) fn stopped(&self, device: DeviceId, why: &'static str) {
        if let Some(log) = self.devices().get_mut(&device) {
            log.stopped = Some(why);
        }
    }
}

/// Writes about one link.
#[derive(Debug, Clone)]
pub(crate) struct Pen {
    journal: Arc<Journal>,
    device: DeviceId,
    number: u32,
}

impl Pen {
    /// Changes the link, if it is still kept; `at` is the time since it began.
    fn write(&self, f: impl FnOnce(&mut LinkLog, Duration)) {
        let mut devices = self.journal.devices();
        let link = devices
            .get_mut(&self.device)
            .and_then(|log| log.links.iter_mut().rev().find(|l| l.number == self.number));
        if let Some(link) = link {
            let at = link.started.elapsed();
            f(link, at);
        }
    }

    /// The notes the transport writes its steps in.
    pub(crate) fn notes(&self) -> LinkNotes {
        let pen = self.clone();
        LinkNotes::new(move |step| {
            pen.write(|link, at| {
                if link.steps.len() < STEPS {
                    link.steps.push((at, step));
                }
            });
        })
    }

    /// The open ended.
    pub(crate) fn opened(&self, family: Family, failed: Option<&TransportError>) {
        self.write(|link, at| {
            link.family = family;
            match failed {
                Some(error) => link.failed = Some((at, error.clone())),
                None => link.opened = Some(at),
            }
        });
    }

    /// The attempt was dropped before it had an answer.
    pub(crate) fn given_up(&self) {
        self.write(|link, _| {
            if link.opened.is_none() && link.failed.is_none() {
                link.given_up = true;
            }
        });
    }

    /// Bytes came from the device, whatever they are.
    fn received(&self, count: usize) {
        self.write(|link, at| {
            if count > 0 {
                link.first_byte.get_or_insert(at);
                link.last_byte = Some(at);
                link.received = link.received.saturating_add(count);
            }
        });
    }

    /// One direction of the link ended, closed by `end`. The first one counts.
    pub(crate) fn ended(&self, end: LinkEnd) {
        self.write(|link, at| {
            link.ended.get_or_insert((at, end));
        });
    }
}

/// Masks and reads one direction of one link.
#[derive(Clone)]
pub(crate) struct Reader<S> {
    pen: Pen,
    family: Family,
    masker: S,
}

/// What masks a stream (`frames.rs` has one for each family).
pub(crate) trait Masker {
    /// Takes the next bytes.
    fn mask(&mut self, bytes: &[u8]) -> Scrubbed;
    /// Ends the stream.
    fn end(&mut self) -> Scrubbed;
    /// Whether masked bytes still hold a name or an address it knows.
    fn knows(&self, bytes: &[u8]) -> bool;
}

impl<S: Masker> Reader<S> {
    pub(crate) fn new(pen: Pen, family: Family, masker: S) -> Self {
        Self {
            pen,
            family,
            masker,
        }
    }

    pub(crate) fn pen(&self) -> &Pen {
        &self.pen
    }

    /// The next chunk of this direction.
    pub(crate) fn read(&mut self, direction: FrameDirection, chunk: &[u8]) {
        if direction == FrameDirection::FromDevice {
            self.pen.received(chunk.len());
        }
        if wire::whole_chunks(self.family) {
            let masked = self.masker.mask(chunk);
            self.keep(direction, &masked);
            return;
        }
        // Byte by byte, so that each whole message comes out on its own and loose bytes next to
        // one do not hide it.
        for byte in chunk {
            let masked = self.masker.mask(&[*byte]);
            self.keep(direction, &masked);
        }
    }

    /// The direction ended.
    pub(crate) fn end(&mut self, direction: FrameDirection) {
        let rest = self.masker.end();
        self.keep_unread(direction, rest.bytes.len());
    }

    fn keep(&self, direction: FrameDirection, masked: &Scrubbed) {
        let bytes = masked.bytes.as_slice();
        if bytes.is_empty() {
            return;
        }
        // Whatever the masker could not vouch for is only counted.
        let told = (masked.unmasked == 0 && !self.masker.knows(bytes))
            .then(|| wire::tell(self.family, direction, bytes))
            .flatten();
        let Some(told) = told else {
            self.keep_unread(direction, bytes.len());
            return;
        };
        let content = if let Some(what) = told.left_out {
            Content::LeftOut {
                code: told.code.clone(),
                what,
            }
        } else {
            let kept = if told.whole { bytes.len() } else { BYTES };
            Content::Shown {
                bytes: bytes.iter().take(kept).copied().collect(),
                more: bytes.len().saturating_sub(kept),
            }
        };
        self.pen.write(|link, at| {
            link.told(at, direction, &told);
            link.line(Line {
                at,
                direction,
                content,
            });
        });
    }

    fn keep_unread(&self, direction: FrameDirection, count: usize) {
        if count == 0 {
            return;
        }
        self.pen.write(|link, at| {
            if direction == FrameDirection::FromDevice && !wire::pairs(self.family) {
                link.anything(at);
            }
            link.line(Line {
                at,
                direction,
                content: Content::Unread(count),
            });
        });
    }
}
