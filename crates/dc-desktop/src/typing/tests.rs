use std::cell::{Cell, RefCell};

use dc_core::pointer::{ClickButton, MOST_TIMES};

use super::*;

/// Hands that write down what they do.
#[derive(Default)]
struct Fake {
    log: Vec<String>,
    /// How often the person is still seen holding a key.
    held: usize,
    fail_down: bool,
    stop_after: Option<(usize, Stop)>,
}

impl Hands for Fake {
    type Stroke = String;

    fn letters(&mut self, text: &str) -> Result<Vec<String>, TypeError> {
        let letter = |c: char| c.is_ascii().then(|| c.to_string()).ok_or(TypeError::Layout);
        text.chars().map(letter).collect()
    }

    fn key(&mut self, key: KeyStroke) -> Result<String, TypeError> {
        Ok(format!("{}/{}", key.modifiers(), key.usage()))
    }

    fn pointer(&mut self, step: PointerStep) -> Result<String, TypeError> {
        Ok(format!("{step:?}"))
    }

    fn held(&mut self) -> Result<bool, TypeError> {
        let held = self.held > 0;
        self.held = self.held.saturating_sub(1);
        Ok(held)
    }

    fn down(&mut self, stroke: &String) -> Result<(), TypeError> {
        self.log.push(format!("+{stroke}"));
        if let Some((n, stop)) = &self.stop_after
            && self.log.iter().filter(|l| l.starts_with('+')).count() == *n
        {
            stop.stop();
        }
        if self.fail_down {
            return Err(DesktopError::NoService.into());
        }
        Ok(())
    }

    fn up(&mut self, stroke: &String) -> Result<(), TypeError> {
        self.log.push(format!("-{stroke}"));
        Ok(())
    }
}

/// A clock that goes on only when somebody rests, and so many times longer than asked. No real time decides in these tests.
struct Test {
    now: Cell<Duration>,
    slow: u32,
    /// The rest with this number takes a minute, as when the computer sleeps.
    hangs_at: Option<usize>,
    rests: Cell<usize>,
}

impl Test {
    fn slow(slow: u32) -> Self {
        Self {
            now: Cell::default(),
            slow,
            hangs_at: None,
            rests: Cell::default(),
        }
    }
}

impl Clock for Test {
    fn now(&self) -> Duration {
        self.now.get()
    }

    fn sleep(&self, wait: Duration) {
        self.rests.set(self.rests.get().saturating_add(1));
        let hangs = self.hangs_at == Some(self.rests.get());
        let took = if hangs {
            Duration::from_mins(1)
        } else {
            wait.saturating_mul(self.slow)
        };
        self.now.set(self.now.get().saturating_add(took));
    }
}

fn play(
    hands: &mut Fake,
    job: &Job,
    stop: &Stop,
    tell: &dyn Fn(Stage),
) -> Result<Played, TypeError> {
    play_by(&Test::slow(1), hands, job, stop, tell)
}

fn quiet(_: Stage) {}

fn text(t: &str) -> Job {
    Job::Text(t.to_owned())
}

#[test]
fn a_text_is_typed_letter_by_letter_and_keys_as_often_as_asked() {
    let mut hands = Fake::default();
    let played = play(&mut hands, &text("ab"), &Stop::default(), &quiet);
    assert_eq!(played, Ok(Played { done: 2, of: 2 }));
    assert_eq!(hands.log, ["+a", "-a", "+b", "-b"]);

    let mut hands = Fake::default();
    let copy = KeyStroke::new(1, 6).unwrap();
    let job = Job::Keys(vec![(copy, Duration::ZERO)], 2);
    let played = play(&mut hands, &job, &Stop::default(), &quiet);
    assert_eq!(played, Ok(Played { done: 2, of: 2 }));
    assert_eq!(hands.log, ["+1/6", "-1/6", "+1/6", "-1/6"]);
}

// observed: GNOME Shell 51.0 (Ubuntu 26.10), 2026-12-25: a letter the layout lacks is left out without an error.
#[test]
fn nothing_is_typed_when_one_letter_is_missing() {
    let mut hands = Fake::default();
    let played = play(&mut hands, &text("abcé"), &Stop::default(), &quiet);
    assert_eq!(played, Err(TypeError::Layout));
    assert_eq!(hands.log, [""; 0]);
}

#[test]
fn a_stop_ends_it_with_every_key_let_go() {
    let stop = Stop::default();
    let mut hands = Fake {
        stop_after: Some((2, stop.clone())),
        ..Fake::default()
    };
    let played = play(&mut hands, &text("abcdef"), &stop, &quiet);
    assert_eq!(played, Ok(Played { done: 2, of: 6 }));
    assert_eq!(hands.log, ["+a", "-a", "+b", "-b"]);
    // Asked before it began: nothing at all.
    let mut hands = Fake::default();
    let played = play(&mut hands, &text("ab"), &stop, &quiet);
    assert_eq!(played, Ok(Played { done: 0, of: 2 }));
    assert_eq!(hands.log, [""; 0]);
}

#[test]
fn a_long_wait_does_not_hold_up_a_stop() {
    let stop = Stop::default();
    let mut hands = Fake {
        stop_after: Some((1, stop.clone())),
        ..Fake::default()
    };
    let key = KeyStroke::new(0, 4).unwrap();
    let job = Job::Keys(vec![(key, Duration::from_secs(5)); 3], 1);
    let clock = Test::slow(1);
    let played = play_by(&clock, &mut hands, &job, &stop, &quiet);
    assert_eq!(played, Ok(Played { done: 1, of: 3 }));
    assert!(clock.now() < Duration::from_millis(100));
}

#[test]
fn a_key_that_fails_is_let_go_all_the_same() {
    let mut hands = Fake {
        fail_down: true,
        ..Fake::default()
    };
    let played = play(&mut hands, &text("ab"), &Stop::default(), &quiet);
    assert_eq!(played, Err(DesktopError::NoService.into()));
    assert_eq!(hands.log, ["+a", "-a"]);
}

// observed: GNOME Shell 51.0 (Ubuntu 26.10), 2026-12-25: with Shift held by the person, "abc" came out as "ABC".
#[test]
fn it_waits_until_shift_is_let_go_and_says_so() {
    let told = RefCell::new(Vec::new());
    let mut hands = Fake {
        held: 3,
        ..Fake::default()
    };
    let tell = |stage| told.borrow_mut().push(stage);
    let played = play(&mut hands, &text("a"), &Stop::default(), &tell);
    assert_eq!(played, Ok(Played { done: 1, of: 1 }));
    assert_eq!(*told.borrow(), [Stage::LetGo, Stage::Typing]);
}

#[test]
fn a_job_never_shows_what_it_types() {
    let key = KeyStroke::new(0, 0x1E).unwrap();
    let said = format!(
        "{:?} {:?}",
        text("hunter2"),
        Job::Keys(vec![(key, DOWN)], 1)
    );
    assert_eq!(said, "<a text> <keys>");
}

/// The longest text there can be, after a wait for Shift, on a computer that rests ten times longer than it is asked to.
// observed: GitHub's macOS computers, 2026-12-25: a text of 20 letters was cut after 7.
#[test]
fn a_text_that_has_begun_is_finished_also_by_a_slow_computer() {
    for slow in [1, 10] {
        let mut hands = Fake {
            held: 30,
            ..Fake::default()
        };
        let clock = Test::slow(slow);
        let job = text(&"a".repeat(2_000));
        let played = play_by(&clock, &mut hands, &job, &Stop::default(), &quiet);
        let all = 2_000;
        assert_eq!(played, Ok(Played { done: all, of: all }), "{slow} times");
    }
}

#[test]
fn a_hang_ends_it_with_every_key_let_go_and_is_told() {
    let mut hands = Fake::default();
    let clock = Test {
        // Two rests for each letter: while the key is down, and after it.
        hangs_at: Some(5),
        ..Test::slow(1)
    };
    let played = play_by(
        &clock,
        &mut hands,
        &text("abcdef"),
        &Stop::default(),
        &quiet,
    );
    assert_eq!(played, Err(TypeError::Hung(Played { done: 3, of: 6 })));
    assert_eq!(hands.log, ["+a", "-a", "+b", "-b", "+c", "-c"]);
    // So slow that it would take most of an hour.
    let clock = Test::slow(100);
    let job = text(&"a".repeat(2_000));
    let played = play_by(&clock, &mut hands, &job, &Stop::default(), &quiet);
    assert!(matches!(played, Err(TypeError::Hung(p)) if p.done > 0 && p.done < 2_000));
}

#[test]
fn what_cannot_be_played_in_time_is_not_begun() {
    let key = KeyStroke::new(0, 4).unwrap();
    let waits = |times| Job::Keys(vec![(key, Duration::from_millis(4_990)); 2], times);
    let mut hands = Fake::default();
    let played = play(&mut hands, &waits(4), &Stop::default(), &quiet);
    assert_eq!(played, Err(TypeError::TooLong));
    let long = text(&"a".repeat(3_000));
    let played = play(&mut hands, &long, &Stop::default(), &quiet);
    assert_eq!(played, Err(TypeError::TooLong));
    assert_eq!(hands.log, [""; 0]);
    assert!(play(&mut hands, &waits(3), &Stop::default(), &quiet).is_ok());
}

fn clicks(times: u8) -> Job {
    Job::Pointer(PointerWork::Click(ClickButton::Left, times))
}

#[test]
fn a_click_is_done_as_often_as_asked_and_let_go_each_time() {
    let mut hands = Fake::default();
    let played = play(&mut hands, &clicks(2), &Stop::default(), &quiet);
    assert_eq!(played, Ok(Played { done: 2, of: 2 }));
    let one = ["+Click(Left)", "-Click(Left)"];
    assert_eq!(hands.log, [one, one].concat());
    // One that is too much, or nothing, does nothing.
    for job in [
        clicks(0),
        clicks(21),
        Job::Pointer(PointerWork::Move { right: 0, down: 0 }),
    ] {
        let mut hands = Fake::default();
        let played = play(&mut hands, &job, &Stop::default(), &quiet);
        assert!(played.is_err() && hands.log.is_empty());
    }
}

#[test]
fn the_pointer_keeps_the_same_rules_as_the_keys() {
    let stop = Stop::default();
    let mut hands = Fake {
        stop_after: Some((3, stop.clone())),
        ..Fake::default()
    };
    let played = play(&mut hands, &clicks(20), &stop, &quiet);
    assert_eq!(played, Ok(Played { done: 3, of: 20 }));
    assert_eq!(hands.log.last().unwrap(), "-Click(Left)");
    // A click with Ctrl held would be another one: it waits, and gives up.
    let mut hands = Fake {
        held: usize::MAX,
        ..Fake::default()
    };
    let played = play(&mut hands, &clicks(1), &Stop::default(), &quiet);
    assert_eq!((played, hands.log), (Err(TypeError::Held), Vec::new()));
    // A button that did not go down for certain is let go all the same.
    let mut hands = Fake {
        fail_down: true,
        ..Fake::default()
    };
    assert!(play(&mut hands, &clicks(5), &Stop::default(), &quiet).is_err());
    assert_eq!(hands.log, ["+Click(Left)", "-Click(Left)"]);
}

#[test]
fn the_pointer_has_a_leave_of_its_own() {
    assert_eq!(clicks(1).uses(), Use::Pointer);
    assert_eq!(text("a").uses(), Use::Keys);
    // The most of it is far from the longest that an action may take.
    assert!(AFTER_CLICK.saturating_mul(MOST_TIMES.into()) < LONGEST);
}

/// A clock that breaks at its first rest, which is while a key or button is down.
struct Breaks;

impl Clock for Breaks {
    fn now(&self) -> Duration {
        Duration::ZERO
    }

    #[expect(clippy::panic, reason = "what the test is about")]
    fn sleep(&self, _: Duration) {
        panic!("made up");
    }
}

#[test]
fn a_crash_in_the_middle_lets_the_button_and_the_key_go() {
    for (job, last) in [(clicks(2), "-Click(Left)"), (text("ab"), "-a")] {
        let mut hands = Fake::default();
        let plays = std::panic::AssertUnwindSafe(|| {
            play_by(&Breaks, &mut hands, &job, &Stop::default(), &quiet)
        });
        assert!(std::panic::catch_unwind(plays).is_err());
        assert_eq!(hands.log.len(), 2);
        assert_eq!(hands.log[1], last);
    }
}

#[test]
fn a_stop_in_the_middle_of_a_click_lets_the_button_go() {
    for n in 1..=3 {
        let stop = Stop::default();
        // Asked while the button is down.
        let mut hands = Fake {
            stop_after: Some((n, stop.clone())),
            ..Fake::default()
        };
        let played = play(&mut hands, &clicks(20), &stop, &quiet);
        assert_eq!(played, Ok(Played { done: n, of: 20 }));
        let count = |sign| hands.log.iter().filter(|l| l.starts_with(sign)).count();
        assert_eq!((count('+'), count('-')), (n, n));
    }
}
