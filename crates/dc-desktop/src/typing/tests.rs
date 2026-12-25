use std::cell::RefCell;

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
    let began = Instant::now();
    assert_eq!(
        play(&mut hands, &job, &stop, &quiet),
        Ok(Played { done: 1, of: 3 })
    );
    assert!(began.elapsed() < Duration::from_secs(2));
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

/// The time to let go of Shift is not taken from the time to type.
#[test]
fn a_wait_for_held_keys_cuts_nothing_off() {
    let mut hands = Fake {
        // About 0.4 s.
        held: 40,
        ..Fake::default()
    };
    let letters = "a".repeat(20);
    let longest = Duration::from_millis(500);
    let played = play_within(
        longest,
        &mut hands,
        &text(&letters),
        &Stop::default(),
        &quiet,
    );
    assert_eq!(played, Ok(Played { done: 20, of: 20 }));
}

#[test]
fn what_cannot_be_played_in_time_is_not_begun() {
    let longest = Duration::from_millis(100);
    let key = KeyStroke::new(0, 4).unwrap();
    let waits = |times| Job::Keys(vec![(key, Duration::from_millis(30))], times);
    let play =
        |hands: &mut Fake, job: &Job| play_within(longest, hands, job, &Stop::default(), &quiet);
    let mut hands = Fake::default();
    assert_eq!(play(&mut hands, &waits(3)), Err(TypeError::TooLong));
    assert_eq!(
        play(&mut hands, &text(&"a".repeat(8))),
        Err(TypeError::TooLong)
    );
    assert_eq!(hands.log, [""; 0]);
    assert!(play(&mut hands, &waits(2)).is_ok());
}
