//! The conversation with the program that started this one.

use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

use crate::exchange::{Door, exchange};
use crate::makers;
use crate::wire::{Answer, HELLO, Hello, QUESTION, Question, Refusal, answer_bytes};

/// How long it waits.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// For the answer of the mouse.
    pub answer: Duration,
    /// For the next question.
    pub idle: Duration,
    /// In all.
    pub whole: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            answer: Duration::from_millis(500),
            idle: Duration::from_secs(10),
            whole: Duration::from_mins(1),
        }
    }
}

/// The most questions, so that answers nobody takes never fill the pipe.
const MOST: usize = 500;

/// Answers questions until the other end closes, says nothing any more, or says something that means nothing.
pub fn serve(mut from: impl Read + AsFd, mut to: impl Write, door: &dyn Door, limits: Limits) {
    let Some(end) = Instant::now().checked_add(limits.whole) else {
        return;
    };
    let mut say = |answer: Answer| {
        let all = to.write_all(&answer_bytes(&answer));
        all.and_then(|()| to.flush()).is_ok()
    };
    let Some(hello) = block::<HELLO>(&mut from, end, limits.idle) else {
        return;
    };
    let Ok(hello) = Hello::read(&hello) else {
        say(Err(Refusal::Unknown));
        return;
    };
    let Some(mouse) = makers::mouse(hello.ids) else {
        say(Err(Refusal::NotListed));
        return;
    };
    // Whether it is there and may be opened at all. Nothing is sent.
    let there = door.check(&hello).map(|()| Vec::new());
    let refused = there.is_err();
    if !say(there) || refused {
        return;
    }
    for _ in 0..MOST {
        let Some(question) = block::<QUESTION>(&mut from, end, limits.idle) else {
            return;
        };
        let question = Question::read(&question).map_err(|_| Refusal::Unknown);
        let known = question.is_ok();
        let answer = question.and_then(|q| exchange(door, &hello, mouse, &q, limits.answer));
        if !say(answer) || !known {
            return;
        }
    }
}

/// The next `N` bytes. `None` when the other end closed, or they did not come in time.
fn block<const N: usize>(
    from: &mut (impl Read + AsFd),
    end: Instant,
    idle: Duration,
) -> Option<[u8; N]> {
    let end = end.min(Instant::now().checked_add(idle)?);
    let mut bytes = [0; N];
    let mut read = 0;
    while read < N {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() || !readable(from, left)? {
            return None;
        }
        match from.read(bytes.get_mut(read..)?) {
            Ok(0) => return None,
            Ok(n) => read = read.checked_add(n)?,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    Some(bytes)
}

/// Whether something can be read from it within `limit`. `None` when that cannot be told.
pub(crate) fn readable(from: &impl AsFd, limit: Duration) -> Option<bool> {
    let end = Instant::now().checked_add(limit)?;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let left = Timespec::try_from(left).ok()?;
        let mut all = [PollFd::new(from, PollFlags::IN)];
        match poll(&mut all, Some(&left)) {
            Ok(n) => return Some(n > 0),
            Err(Errno::INTR) => {}
            Err(_) => return None,
        }
    }
}
