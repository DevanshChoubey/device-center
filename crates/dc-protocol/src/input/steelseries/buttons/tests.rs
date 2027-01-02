//! The buttons of a mouse as it comes are those of steelmc `e957348f`, `aerox/src/protocol.rs` 340-348 (from the firmware,
//! read back on the mouse); the others are built from the layouts in `docs/input-id-audit.md`.

use std::collections::VecDeque;

use dc_core::Timestamp;
use proptest::prelude::*;

use super::*;
use crate::input::keys::{back_up, change, changed, read, restore};
use crate::input::steelseries::{ASLEEP, MODELS, REPORT};

fn known_model(product: u16) -> &'static Model {
    MODELS.iter().find(|m| m.product == product).unwrap()
}

/// A mouse that keeps what is written to it, and answers in order.
struct Mouse {
    product: u16,
    pages: Vec<usize>,
    /// Its buttons.
    fields: Vec<[u8; 5]>,
    /// What it answers that was not read yet.
    answers: VecDeque<Vec<u8>>,
    /// Whether it keeps the bytes behind a change that has fewer.
    leaves_rest: bool,
    /// Whether it does nothing with a change.
    deaf: bool,
    /// How many of the next questions are answered only after the one that follows.
    slow: usize,
    held: Vec<Vec<u8>>,
    written: Vec<Vec<u8>>,
}

impl Mouse {
    fn new(product: u16) -> Self {
        let eight = [
            [1, 0, 0, 0, 0],
            [2, 0, 0, 0, 0],
            [3, 0, 0, 0, 0],
            [4, 0, 0, 0, 0],
            [5, 0, 0, 0, 0],
            [0x30, 0, 0, 0, 0],
            [0x31, 0, 0, 0, 0],
            [0x32, 0, 0, 0, 0],
        ];
        let nine = [1, 2, 3, 0x33, 0x34, 0x30].map(|n| [n, 0, 0, 0, 0]);
        let side = [
            0x20, 0x23, 0x26, 0x2E, 0x1F, 0x22, 0x25, 0x2D, 0x1E, 0x21, 0x24, 0x27,
        ];
        let side = side.map(|k| [0x51, k, 0, 0, 0]);
        let wheel = [[0x31, 0, 0, 0, 0], [0x32, 0, 0, 0, 0]];
        let twenty = [&nine[..], &side, &wheel].concat();
        let (pages, fields) = match product {
            0x1858 | 0x185A => (vec![6, 6, 8], twenty),
            _ => (vec![8], eight.to_vec()),
        };
        Self {
            product,
            pages,
            fields,
            answers: VecDeque::new(),
            leaves_rest: false,
            deaf: false,
            slow: 0,
            held: Vec::new(),
            written: Vec::new(),
        }
    }

    fn take(&mut self, report: &[u8]) {
        assert_eq!(report.len(), REPORT + 1);
        // By its receiver a mouse listens only to commands with this bit.
        let radio = matches!(self.product, 0x1858 | 0x1890);
        assert_eq!(report[1] & 0x40 != 0, radio);
        let (page, data) = if self.pages.len() > 1 {
            (usize::from(report[2]), &report[3..])
        } else {
            (0, &report[2..])
        };
        let (before, rest) = self.pages.split_at(page);
        let (first, count) = (before.iter().sum(), rest[0]);
        let page = self.fields.iter_mut().skip(first).take(count);
        let command = report[1];
        let mut answer = vec![0, command];
        if command & 0x80 != 0 {
            answer.extend((self.product == 0x1880).then_some(0));
            answer.extend(page.flat_map(|field| *field));
        } else {
            self.written.push(report.to_vec());
            answer.push(0);
            for (field, new) in page.zip(data.chunks(5)).filter(|_| !self.deaf) {
                let clears = !self.leaves_rest || new[0] == 0x51;
                field[..if clears { 5 } else { 1 }]
                    .copy_from_slice(&new[..if clears { 5 } else { 1 }]);
            }
        }
        answer.resize(REPORT + 1, 0);
        if self.slow > 0 {
            self.slow = self.slow.saturating_sub(1);
            self.held.push(answer);
        } else {
            self.answers.extend(self.held.drain(..));
            self.answers.push_back(answer);
        }
    }

    fn run(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        for _ in 0..200 {
            let Some(next) = dialog.next() else {
                return dialog.outcome();
            };
            if let Some(frame) = next.frame {
                self.take(frame.bytes());
            }
            dialog.answer(&self.answers.pop_front().unwrap_or_default());
        }
        panic!("it never ends")
    }

    fn read(&mut self) -> KeyReading {
        let model = known_model(self.product);
        let outcome = self.run(read(model, 0, (0, 0)).unwrap());
        let KeyOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}")
        };
        reading
    }

    /// Asks for one change, long after the last.
    fn change(
        &mut self,
        backup: &mut KeyBackup,
        slot: u16,
        new: KeyChange,
    ) -> Result<KeyOutcome, NotChanged> {
        let long = i64::try_from(self.written.len())
            .unwrap()
            .saturating_mul(5_000);
        let now = Timestamp::from_millis(long);
        let model = known_model(self.product);
        let dialog = change(model, 0, backup, KeyPosition(slot), new, now)?;
        Ok(self.run(dialog))
    }
}

fn key(modifiers: u8, usage: u8) -> KeyChange {
    KeyChange::Key(KeyStroke::new(modifiers, usage).unwrap())
}

const ALL: [u16; 6] = [0x1858, 0x185A, 0x1890, 0x1892, 0x1880, 0x1870];

#[test]
fn every_one_is_read_and_only_these() {
    for product in ALL {
        let reading = Mouse::new(product).read();
        let names: Vec<_> = reading.offers.iter().map(|o| o.name.as_str()).collect();
        let does = |name: &str| {
            let at = names.iter().position(|n| *n == name).unwrap();
            reading.map.action(reading.offers[at].position).unwrap()
        };
        assert_eq!(does("Left button"), KeyAction::Mouse(MouseButton::Left));
        assert_eq!(does("DPI button"), KeyAction::Other(OtherAction::Dpi));
        assert_eq!(does("Wheel down"), KeyAction::Mouse(MouseButton::WheelDown));
        if names.len() == 20 {
            // Side button 1 types 1, and 10 types 0.
            let types = |u| KeyAction::Key(KeyStroke::new(0, u).unwrap());
            assert_eq!(does("Side button 1"), types(0x1E));
            assert_eq!(does("Side button 10"), types(0x27));
            assert_eq!(does("Side button 12"), types(0x2E));
            assert_eq!(does("Wheel tilt left"), KeyAction::Other(OtherAction::Tilt));
        }
        let fixed: Vec<_> = reading
            .offers
            .iter()
            .filter(|o| o.read_only.is_some())
            .collect();
        assert_eq!(fixed.len(), 2, "left and right");
        assert!(!reading.kept);
        // derived-doc: docs/input-id-audit.md, "SteelSeries", "Models", 2026-12-24.
        assert_eq!(
            reading.not_tried,
            ![0x1858, 0x185A, 0x1880].contains(&product)
        );
        assert!(back_up(&reading).is_some());
    }
    let with = MODELS.iter().filter(|m| read(m, 0, (0, 0)).is_some());
    // And the two Apex Pro TKL whose keys are in `apex`, and the three keyboards of `analog`.
    assert_eq!(with.count(), ALL.len() + 2 + 3);
}

// derived-upstream: ratcommander-linux 28793474, docs/HARDWARE-RESULTS.md 16-17 and 39-42: button 12 set to F8 on a real
// Aerox 9 Wireless, by cable and by receiver, read back, and put back.
#[test]
fn a_button_is_changed_read_back_and_put_back() {
    for (product, command) in [(0x185A, 0x2A), (0x1858, 0x6A)] {
        let mut mouse = Mouse::new(product);
        let first = mouse.fields.clone();
        let mut backup = back_up(&mouse.read()).unwrap();
        let outcome = mouse.change(&mut backup, 9, key(0, 0x41)).unwrap();
        let KeyOutcome::Confirmed(reading) = outcome else {
            panic!("{outcome:?}")
        };
        // Only its page was written, with its other buttons as they were.
        assert_eq!(mouse.written.len(), 1);
        let mut expected = vec![0, command, 1];
        expected.extend(first[6..9].concat());
        expected.extend([0x51, 0x41, 0, 0, 0]);
        expected.extend(first[10..12].concat());
        expected.resize(REPORT + 1, 0);
        assert_eq!(mouse.written[0], expected);
        let was = changed(&backup, &reading).unwrap();
        assert_eq!(was.len(), 1);
        assert_eq!(
            was[0].action,
            KeyAction::Key(KeyStroke::new(0, 0x2E).unwrap())
        );
        let back = mouse.change(&mut backup, 9, KeyChange::Original).unwrap();
        assert!(matches!(back, KeyOutcome::Confirmed(_)));
        assert_eq!(mouse.fields, first);
    }
}

#[test]
fn every_kind_of_change_fits_and_is_understood() {
    for (new, field) in [
        (KeyChange::Off, [0, 0, 0, 0, 0]),
        (KeyChange::Mouse(MouseButton::Back), [4, 0, 0, 0, 0]),
        (KeyChange::Mouse(MouseButton::WheelUp), [0x31, 0, 0, 0, 0]),
        (KeyChange::Media(MediaKey::Mute), [0x61, 0xE2, 0, 0, 0]),
        // derived-upstream: ratcommander-linux src/aerocommand/writer.py 47-54: the modifiers first.
        (key(0b11, 0x3F), [0x51, 0xE0, 0xE1, 0x3F, 0]),
        (key(0b100, 0), [0x51, 0xE2, 0, 0, 0]),
    ] {
        for product in ALL {
            let mut mouse = Mouse::new(product);
            let mut backup = back_up(&mouse.read()).unwrap();
            let outcome = mouse.change(&mut backup, 4, new).unwrap();
            assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
            assert_eq!(mouse.fields[4], field);
        }
    }
    // Four modifiers and a key do not fit.
    let mut mouse = Mouse::new(0x1880);
    let mut backup = back_up(&mouse.read()).unwrap();
    let outcome = mouse.change(&mut backup, 4, key(0x0F, 4));
    assert_eq!(outcome, Err(NotChanged::NotPossible));
    assert_eq!(mouse.written.len(), 0);
}

// derived-upstream: ratcommander-linux 28793474, src/aerocommand/readback.py 13: the firmware does not clear the bytes
// after a code that is no key.
#[test]
fn bytes_that_mean_nothing_are_no_difference() {
    let mut mouse = Mouse::new(0x1858);
    mouse.leaves_rest = true;
    let mut backup = back_up(&mouse.read()).unwrap();
    let outcome = mouse.change(&mut backup, 9, KeyChange::Off).unwrap();
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!(mouse.fields[9], [0, 0x2E, 0, 0, 0]);
    // They do not go back when another button of the page is changed.
    mouse.change(&mut backup, 8, KeyChange::Off).unwrap();
    assert_eq!(mouse.written[1][3 + 15..3 + 20], [0; 5]);
}

#[test]
fn left_and_right_are_never_changed_and_a_click_must_be_left() {
    let mut mouse = Mouse::new(0x1880);
    let mut backup = back_up(&mouse.read()).unwrap();
    for slot in [0, 1] {
        let refused = mouse.change(&mut backup, slot, KeyChange::Off);
        assert!(matches!(refused, Err(NotChanged::ReadOnly(_))));
    }
    assert_eq!(
        mouse.change(&mut backup, 8, KeyChange::Off),
        Err(NotChanged::NoSuchKey)
    );
    // Another program gave the left click to the back button only.
    mouse.fields[0] = [2, 0, 0, 0, 0];
    mouse.fields[3] = [1, 0, 0, 0, 0];
    let outcome = mouse.change(&mut backup, 3, KeyChange::Off).unwrap();
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::LeftClick));
    let now = Timestamp::from_millis(9_000_000);
    let outcome = mouse.run(restore(known_model(0x1880), 0, &mut backup, now).unwrap());
    assert!(!matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!(mouse.written.len(), 0);
}

#[test]
fn everything_is_put_back_one_page_at_a_time() {
    let mut mouse = Mouse::new(0x185A);
    let first = mouse.fields.clone();
    let mut backup = back_up(&mouse.read()).unwrap();
    for slot in [2, 7, 8, 19] {
        mouse.fields[slot] = [0x61, 0xCD, 0, 0, 0];
    }
    let now = Timestamp::from_millis(0);
    let outcome = mouse.run(restore(known_model(0x185A), 0, &mut backup, now).unwrap());
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!(mouse.fields, first);
    assert_eq!(mouse.written.len(), 3);
}

#[test]
fn a_mouse_that_does_not_take_it_differs() {
    let mut mouse = Mouse::new(0x1892);
    mouse.deaf = true;
    let mut backup = back_up(&mouse.read()).unwrap();
    let outcome = mouse.change(&mut backup, 3, KeyChange::Off).unwrap();
    let KeyOutcome::Differs(_, places) = outcome else {
        panic!("{outcome:?}")
    };
    assert_eq!(places, [KeyPosition(3)]);
    assert_eq!(mouse.written.len(), 1, "sent once");
}

#[test]
fn a_late_answer_is_not_taken_for_the_next_page() {
    let mut mouse = Mouse::new(0x1858);
    // The first question is answered only after it was asked again, and so twice.
    mouse.slow = 1;
    let late = mouse.read();
    assert_eq!(late, Mouse::new(0x1858).read());
}

#[test]
fn a_mouse_that_sleeps_or_says_something_unknown_is_not_written() {
    let model = known_model(0x1858);
    let mut dialog = read(model, 0, (0, 0)).unwrap();
    let mut asked = 0;
    while let Some(next) = dialog.next() {
        asked = usize::from(next.frame.is_some()).saturating_add(asked);
        dialog.answer(&if next.frame.is_some() {
            packet(&ASLEEP)
        } else {
            Vec::new()
        });
    }
    assert_eq!(asked, usize::from(SENDS));
    assert_eq!(dialog.outcome(), KeyOutcome::NotRead(ReadError::NoReply));

    let mut mouse = Mouse::new(0x1858);
    let mut backup = back_up(&mouse.read()).unwrap();
    mouse.fields[17] = [0x77, 1, 0, 0, 0];
    let outcome = mouse.change(&mut backup, 9, KeyChange::Off).unwrap();
    assert!(matches!(
        outcome,
        KeyOutcome::NotRead(ReadError::InvalidValue { raw: 0x77, .. })
    ));
    assert_eq!(mouse.written.len(), 0);
}

#[test]
fn the_guard_takes_only_whole_pages_with_a_click() {
    let passes = |bytes: &[u8]| Frame::new(Family::SteelSeries, packet(bytes)).is_ok();
    let eight = Mouse::new(0x1880).fields.concat();
    let twenty = Mouse::new(0x1858).fields.concat();
    for command in [0x2A, 0x6A] {
        let with = |start: &[u8], data: &[u8]| passes(&[&[command], start, data].concat());
        assert!(with(&[], &eight));
        assert!(with(&[0], &twenty[..30]) && with(&[1], &twenty[30..60]));
        assert!(with(&[2], &twenty[60..]));
        // The page of one mouse is not taken for that of another.
        assert!(!with(&[1], &twenty[30..61]));
        // No such page, a page that goes on, no left click, and a kind of action that is not known.
        assert!(!with(&[3], &twenty[60..]));
        assert!(!with(&[2], &[&twenty[60..], &[9]].concat()));
        let mut none = eight.clone();
        none[0] = 2;
        assert!(!with(&[], &none));
        let mut rest = eight.clone();
        rest[26] = 4;
        assert!(!with(&[], &rest));
        let mut odd = eight.clone();
        odd[20] = 0x40;
        assert!(!with(&[], &odd));
    }
    for command in [0xAA, 0xEA] {
        assert!(passes(&[command]) && passes(&[command, 1]) && passes(&[command, 2]));
        assert!(!passes(&[command, 3]) && !passes(&[command, 1, 1]));
    }
}

#[test]
fn a_backup_is_a_whole_map_of_its_own_model() {
    let mut mouse = Mouse::new(0x1858);
    let backup = back_up(&mouse.read()).unwrap();
    let text = serde_json::to_string(&backup).unwrap();
    assert_eq!(serde_json::from_str::<KeyBackup>(&text).unwrap(), backup);
    // The same mouse by cable takes it, another one does not.
    let now = Timestamp::from_millis(0);
    assert!(restore(known_model(0x185A), 0, &mut backup.clone(), now).is_ok());
    let other = restore(known_model(0x1890), 0, &mut backup.clone(), now);
    assert!(matches!(other, Err(NotChanged::OtherDevice)));
    let without = text.replacen("[1,0,0,0,0,0,0]", "[2,0,0,0,0,0,0]", 1);
    assert_ne!(without, text);
    assert!(serde_json::from_str::<KeyBackup>(&without).is_err());
}

proptest! {
    #[test]
    fn any_answers_end_it_and_write_at_most_once(
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..70), 0..60),
    ) {
        for product in ALL {
            let mut backup = back_up(&Mouse::new(product).read()).unwrap();
            let now = Timestamp::from_millis(0);
            let model = known_model(product);
            let mut dialog =
                change(model, 0, &mut backup, KeyPosition(3), KeyChange::Off, now).unwrap();
            let mut answers = answers.iter();
            let mut written = Vec::new();
            for _ in 0..300 {
                let Some(next) = dialog.next() else { break };
                written.extend(next.frame.filter(|f| f.bytes()[1] & 0x80 == 0));
                dialog.answer(answers.next().map_or(&[], Vec::as_slice));
            }
            prop_assert!(dialog.next().is_none(), "it never ends");
            prop_assert!(written.len() <= 1);
        }
    }
}

#[test]
fn the_only_right_click_stays_wherever_it_sits() {
    let mut mouse = Mouse::new(0x1880);
    // Another program gave the right click to the back button only.
    mouse.fields[1] = [3, 0, 0, 0, 0];
    mouse.fields[3] = [2, 0, 0, 0, 0];
    let mut backup = back_up(&mouse.read()).unwrap();
    let outcome = mouse.change(&mut backup, 3, KeyChange::Off).unwrap();
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.written.len(), 0);
}

#[test]
fn what_a_button_refuses_has_no_chip() {
    let reading = Mouse::new(0x1880).read();
    let refused = crate::input::clicks::refused::of(known_model(0x1880), &reading, 3);
    assert_eq!(refused, Vec::<String>::new());
}

#[test]
fn a_right_click_on_the_dpi_button_does_not_count() {
    let mut mouse = Mouse::new(0x1880);
    mouse.fields[1] = [3, 0, 0, 0, 0];
    mouse.fields[3] = [2, 0, 0, 0, 0];
    mouse.fields[5] = [2, 0, 0, 0, 0];
    let mut backup = back_up(&mouse.read()).unwrap();
    let outcome = mouse.change(&mut backup, 3, KeyChange::Off).unwrap();
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.written.len(), 0);
}
