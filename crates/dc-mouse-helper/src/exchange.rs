//! One question, from opening the interface to closing it.

use std::time::{Duration, Instant};

use dc_protocol::input::fetched::{Fetch, Fetcher, Fetching};
use dc_protocol::input::guard::Purpose;
use dc_protocol::input::{Channel, Frame};

use crate::makers::Mouse;
use crate::wire::{Answer, Hello, Question, Refusal};

/// More than any report of these mice, so that none is cut.
pub const MAX_REPORT: usize = 256;

/// An open interface. It closes when dropped.
pub trait Node {
    /// Sends a report.
    ///
    /// # Errors
    /// [`Refusal::Unplugged`] or [`Refusal::Failed`].
    fn send(&mut self, report: &[u8]) -> Result<(), Refusal>;

    /// Waits up to `limit` for the next report, of whatever kind, and puts it into `into`. Its length, or `None`.
    ///
    /// # Errors
    /// The same.
    fn next(&mut self, into: &mut [u8], limit: Duration) -> Result<Option<usize>, Refusal>;

    /// Sends a feature report, its number first, 0 where the interface has none.
    ///
    /// # Errors
    /// The same.
    fn set_feature(&mut self, report: &[u8]) -> Result<(), Refusal>;

    /// Gets the feature report whose number is in the first byte of `report` into it. Its length with the number.
    ///
    /// # Errors
    /// The same.
    fn get_feature(&mut self, report: &mut [u8]) -> Result<usize, Refusal>;

    /// Gets the input report whose number is in the first byte of `report` into it, from the device itself and not from what it sends.
    /// Its length.
    ///
    /// # Errors
    /// The same.
    fn get_input(&mut self, report: &mut [u8]) -> Result<usize, Refusal>;
}

/// Finds and opens mice.
pub trait Door {
    /// Whether the mouse that `hello` means is there and may be opened. It is not opened for that.
    ///
    /// # Errors
    /// [`Refusal`].
    fn check(&self, hello: &Hello) -> Result<(), Refusal>;

    /// Opens the mouse that `hello` means, after looking again whether it is one that may be opened.
    ///
    /// # Errors
    /// [`Refusal`].
    fn open(&self, hello: &Hello) -> Result<Box<dyn Node>, Refusal>;
}

/// Asks the mouse one question. The interface is open only in here.
pub(crate) fn exchange(
    door: &dyn Door,
    hello: &Hello,
    mouse: Mouse,
    question: &Question,
    limit: Duration,
) -> Answer {
    // Before anything is opened.
    if !mouse.fits(question.report()) {
        return Err(Refusal::NotAllowed);
    }
    let frame = Frame::new(mouse.model.family, question.report().to_vec());
    let frame = frame.map_err(|_| Refusal::NotAllowed)?;
    // Nothing goes out that no answer could confirm. The guard refuses such a report above, too.
    if frame.command().purpose == Purpose::Unread {
        return Err(Refusal::NotAllowed);
    }
    let mut node = door.open(hello)?;
    // Which of the two ways it is, the list says.
    if let Channel::Numbered(_) | Channel::Feature(_) = mouse.model.channel {
        return features(&mut *node, mouse, &frame, limit);
    }
    node.send(frame.bytes())?;
    match frame.command().purpose {
        // What counts is what is read back afterwards, with a question of its own.
        Purpose::Change { .. } | Purpose::Unread => Ok(Vec::new()),
        Purpose::Ask => match mouse.model.channel {
            Channel::Fetched { how, .. } => fetched(&mut *node, mouse, frame.bytes(), how, limit),
            Channel::Feature(_)
            | Channel::Interrupt { .. }
            | Channel::Both { .. }
            | Channel::Numbered(_)
            | Channel::Commands { .. } => {
                answer(&mut *node, mouse, frame.bytes(), mouse.patience(limit))
            }
        },
    }
}

/// A question in feature reports: one is set, and after the time that the mouse needs, the one with the same number and
/// length is fetched, once. The mouse sends nothing by itself that way, and what it types meanwhile is not read: nothing
/// here asks for an input report. A change is set and that is all; these mice need no more to take it.
fn features(node: &mut dyn Node, mouse: Mouse, frame: &Frame, limit: Duration) -> Answer {
    let began = Instant::now();
    let numbered = matches!(mouse.model.channel, Channel::Numbered(_));
    let mut report = if numbered { Vec::new() } else { vec![0] };
    report.extend_from_slice(frame.bytes());
    node.set_feature(&report)?;
    if let Purpose::Change { .. } = frame.command().purpose {
        return Ok(Vec::new());
    }
    // The system can hold a call for seconds, and nothing ends it: what comes after that is not waited for or not taken.
    if began.elapsed() > limit {
        return Ok(Vec::new());
    }
    std::thread::sleep(mouse.model.wait);
    let mut got = vec![0; report.len()];
    if let (Some(to), Some(number)) = (got.first_mut(), report.first()) {
        *to = *number;
    }
    let length = node.get_feature(&mut got)?;
    let in_time = began.elapsed() <= limit.saturating_add(mouse.model.wait);
    let whole = length == report.len() && got.first() == report.first();
    let said = got
        .get(usize::from(!numbered)..)
        .filter(|_| in_time && whole);
    let said = said.filter(|said| mouse.answers_feature(frame.bytes(), said));
    let said = said.map_or_default(<[u8]>::to_vec);
    wipe(&mut got);
    Ok(said)
}

/// The input report with the number of `asked`, fetched until it is the answer. What the mouse types meanwhile is not read: nothing here
/// asks for the next report of the interface.
fn fetched(
    node: &mut dyn Node,
    mouse: Mouse,
    asked: &[u8],
    how: Fetching,
    limit: Duration,
) -> Answer {
    let end = Instant::now().checked_add(limit.saturating_add(mouse.model.wait));
    std::thread::sleep(mouse.model.wait);
    let mut fetcher = Fetcher::new(how, asked.first().copied().unwrap_or(0));
    let mut report = vec![0; asked.len()];
    let said = loop {
        wipe(&mut report);
        if let (Some(to), Some(number)) = (report.first_mut(), asked.first()) {
            *to = *number;
        }
        let length = node.get_input(&mut report)?;
        let next = report.get(..length).map(|r| fetcher.take(r));
        match next {
            Some(Fetch::Said(said)) => break said,
            Some(Fetch::Again) if end.is_some_and(|e| Instant::now() < e) => {
                std::thread::sleep(how.every());
            }
            Some(Fetch::Again | Fetch::Lost) | None => break Vec::new(),
        }
    };
    wipe(&mut report);
    Ok(Some(said)
        .filter(|s| mouse.is_fetched_answer(asked, s))
        .unwrap_or_default())
}

/// The report that answers `asked`; empty when none came in time. All others are overwritten, unread but for their number.
fn answer(node: &mut dyn Node, mouse: Mouse, asked: &[u8], limit: Duration) -> Answer {
    let mut report = [0; MAX_REPORT];
    let end = Instant::now().checked_add(limit);
    let left = || {
        end.map_or(Duration::ZERO, |e| {
            e.saturating_duration_since(Instant::now())
        })
    };
    let mut found = Ok(Vec::new());
    while !left().is_zero() {
        match node.next(&mut report, left()) {
            Ok(Some(length)) => {
                let ours = report.first().is_some_and(|n| mouse.answers_with(*n));
                let read = report.get(..length).filter(|_| ours);
                let read = read
                    .filter(|r| mouse.is_answer(asked, r))
                    .map(<[u8]>::to_vec);
                wipe(&mut report);
                if let Some(read) = read {
                    found = Ok(read);
                    break;
                }
            }
            Ok(None) => break,
            Err(why) => {
                found = Err(why);
                break;
            }
        }
    }
    wipe(&mut report);
    found
}

/// Overwrites it, also where nothing reads it afterwards.
fn wipe(report: &mut [u8]) {
    report.fill(0);
    std::hint::black_box(report);
}
