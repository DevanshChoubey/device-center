//! Mice that send no answer by themselves: it is fetched as an input report, one number and one report at a time, so nothing else that the
//! interface sends is read ([`super::Channel::Fetched`]).
//!
//! The first byte of such an answer is a state: 1 ready, 2 busy, 0 nothing yet or, with something behind it, refused. Some of these mice
//! leave the answer to the question before in place until they see the next one, so a "ready" may be old. When it counts differs
//! ([`Fetching`]).

use std::time::Duration;

/// The answer is there.
const READY: u8 = 1;
/// It is not there yet.
const BUSY: u8 = 2;

/// How a mouse hands its answer over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fetching {
    /// A question empties the place where the answer will be. Rapoo's `nRF54` mice (`matheusgomes062/rvt` `e0454e07`,
    /// `docs/PROTOCOL.md` 48-65: "no reply yet", busy or done after each).
    Emptied,
    /// An answer counts only after the mouse was busy: before that it is the one to the question before. A question that never
    /// makes it busy was lost, about four in ten on one mouse (`OpenMouse` `ef29e64d`, `docs/rapoo-vt9-pro-testing.md` 95-110;
    /// `mousectl` `8a8ddd77`, `rapoo_vt3pro.py` 107-150).
    AfterBusy,
    /// The answer can be taken once, and taking it too early loses it (`OpenMouse` `ef29e64d`, `docs/rapoo-mt760.md` 36-45).
    Once,
}

impl Fetching {
    /// The rest between two times that it is looked for.
    #[must_use]
    pub const fn every(self) -> Duration {
        Duration::from_millis(match self {
            Self::Emptied => 6,
            Self::AfterBusy => 4,
            Self::Once => 1,
        })
    }

    /// How often it is looked for at most: about half a second.
    const fn most(self) -> u16 {
        match self {
            Self::Emptied => 80,
            Self::AfterBusy => 120,
            Self::Once => 1,
        }
    }

    /// After how many times without busy the question was lost: a tenth of a second.
    const LOST: u16 = 25;

    /// The longest that all of it takes, without the time that the system needs for each.
    #[must_use]
    pub fn longest(self) -> Duration {
        self.every().saturating_mul(u32::from(self.most()))
    }
}

/// What to do after one report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetch {
    /// Look again after [`Fetching::every`].
    Again,
    /// This is what the mouse says, with the number of the report in front. A refusal is an answer; so is "busy", when it stays that.
    Said(Vec<u8>),
    /// The mouse did not take the question.
    Lost,
}

/// Looks at one report after another until one is the answer.
#[derive(Debug)]
pub struct Fetcher {
    how: Fetching,
    number: u8,
    looks: u16,
    busy: bool,
}

impl Fetcher {
    /// For the question that was just sent in the report `number`.
    #[must_use]
    pub fn new(how: Fetching, number: u8) -> Self {
        Self {
            how,
            number,
            looks: 0,
            busy: false,
        }
    }

    /// What `report` is. Some systems put the number of the report in front and some leave the first byte of the mouse there; no
    /// state is a number of these reports.
    pub fn take(&mut self, report: &[u8]) -> Fetch {
        self.looks = self.looks.saturating_add(1);
        let body = match report.split_first() {
            Some((first, rest)) if *first == self.number => rest,
            _ => report,
        };
        let last = self.looks >= self.how.most();
        let state = body.first().copied();
        let refused = state == Some(0) && body.iter().any(|b| *b != 0);
        if state != Some(READY) {
            self.busy = true;
        }
        let new = self.busy || self.how != Fetching::AfterBusy;
        if refused || (state == Some(READY) && new) || (state == Some(BUSY) && last) {
            let mut said = vec![self.number];
            said.extend_from_slice(body);
            return Fetch::Said(said);
        }
        if last || (!new && self.looks >= Fetching::LOST) {
            return Fetch::Lost;
        }
        Fetch::Again
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(how: Fetching, reports: &[&[u8]]) -> Fetch {
        let mut fetcher = Fetcher::new(how, 6);
        for report in reports {
            let heard = fetcher.take(report);
            if heard != Fetch::Again {
                return heard;
            }
        }
        Fetch::Again
    }

    // observed: `matheusgomes062/rvt` `e0454e07`, `docs/PROTOCOL.md` 48-65 (VT7 MAX, firmware 1.45, Windows 11).
    #[test]
    fn nothing_and_busy_are_no_answer_and_ready_and_refused_are() {
        let ready: &[u8] = &[1, 0, 0, 0, 0x81];
        let all: [&[u8]; 3] = [&[0; 5], &[2, 0, 0, 0, 0], ready];
        let said = Fetch::Said(vec![6, 1, 0, 0, 0, 0x81]);
        assert_eq!(run(Fetching::Emptied, &all), said);
        assert_eq!(run(Fetching::Emptied, &all[..2]), Fetch::Again);
        let refused: &[u8] = &[0, 0xA5, 0xA3, 0];
        let said = Fetch::Said(vec![6, 0, 0xA5, 0xA3, 0]);
        assert_eq!(run(Fetching::Emptied, &[refused]), said);
    }

    #[test]
    fn the_number_in_front_is_taken_as_it_is() {
        let said = Fetch::Said(vec![6, 1, 0]);
        assert_eq!(run(Fetching::Emptied, &[&[6, 1, 0]]), said);
        assert_eq!(run(Fetching::Emptied, &[&[1, 0]]), said);
        assert_eq!(run(Fetching::Emptied, &[&[]]), Fetch::Again);
    }

    // observed: `OpenMouse` `ef29e64d`, `captures/rapoo-vt9-pro/sweep-2026-09-29.txt`: ready without busy is the answer of before.
    #[test]
    fn an_answer_that_was_there_already_is_not_the_one() {
        let (old, new): (&[u8], &[u8]) = (&[1, 1, 0x62], &[1, 0, 0, 0, 0x82]);
        let said = Fetch::Said(vec![6, 1, 0, 0, 0, 0x82]);
        assert_eq!(run(Fetching::AfterBusy, &[old, &[2, 0], new]), said);
        assert_eq!(run(Fetching::AfterBusy, &[old; 24]), Fetch::Again);
        assert_eq!(run(Fetching::AfterBusy, &[old; 25]), Fetch::Lost);
    }

    #[test]
    fn it_ends_and_a_mouse_that_stays_busy_says_so() {
        for (how, most) in [(Fetching::Emptied, 80), (Fetching::AfterBusy, 120)] {
            let busy: &[u8] = &[2, 0];
            let all = vec![busy; most];
            assert_eq!(run(how, &all[1..]), Fetch::Again);
            assert_eq!(run(how, &all), Fetch::Said(vec![6, 2, 0]));
            assert!(how.longest() <= Duration::from_millis(480));
        }
        let nothing: &[u8] = &[0; 33];
        assert_eq!(run(Fetching::Emptied, &[nothing; 80]), Fetch::Lost);
        // Looking twice loses the answer or stalls the mouse.
        assert_eq!(run(Fetching::Once, &[&[2]]), Fetch::Said(vec![6, 2]));
        assert_eq!(run(Fetching::Once, &[&[0]]), Fetch::Lost);
        assert_eq!(
            run(Fetching::Once, &[&[1, 1, 59]]),
            Fetch::Said(vec![6, 1, 1, 59])
        );
    }
}
