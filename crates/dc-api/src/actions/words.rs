//! An action in words, for the pages and `dcx`.

use super::library::{Does, Open};
use super::marked;
use crate::input_devices::{KeyAction, key_action_word};
use dc_core::input_keys::KeyStroke;
use dc_core::pointer::{ClickButton, PointerWork, WheelWay};
use dc_desktop::open::is_a_program;

/// Beside a file that is a program.
pub const RUNS: &str = "This file is a program: opening it runs it.";

/// Under a text that has a new line.
const NEW_LINE: &str = "It has a new line, which presses Enter. In a terminal, that runs what stands before it as a command.";
/// Under keys with Enter among them.
const ENTER: &str =
    "It presses Enter. In a terminal, that runs what stands before it as a command.";
/// Under keys with one that a terminal takes for Enter.
const LIKE_ENTER: &str = "It presses Ctrl + M or Ctrl + J, which a terminal takes for Enter: that runs what stands before it as a command.";

/// Enter and the one of the number pad, then J and M, on the keyboard page.
///
/// derived-doc: USB HID Usage Tables 1.5, section 10 "Keyboard/Keypad Page (0x07)",
/// <https://usb.org/sites/default/files/hut1_5.pdf>, read 2026-12-25.
const ENTERS: [u8; 2] = [0x28, 0x58];
const LETTERS: [u8; 2] = [0x0D, 0x10];
/// Left and right Ctrl, and the keys that make another command of it: Alt and the logo key.
const CTRL: u8 = 0x11;
const OTHERS: u8 = 0xCC;

/// Whether a terminal takes it for Enter: Ctrl with J sends a line feed (0x0A), with M a carriage return (0x0D). They are the
/// places on a US keyboard; with another layout it can be said of a key that sends something else.
fn is_like_enter(key: KeyStroke) -> bool {
    let held = key.modifiers();
    LETTERS.contains(&key.usage()) && held & CTRL != 0 && held & OTHERS == 0
}

fn some(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// What an action does with the pointer: "Clicks with the left button, 2 times".
fn mouse_words(work: PointerWork) -> String {
    let times = |n: u8| some(n.into(), "time", "times");
    match work {
        PointerWork::Click(button, n) => {
            let button = match button {
                ClickButton::Left => "left",
                ClickButton::Middle => "middle",
                ClickButton::Right => "right",
            };
            format!("Clicks with the {button} button, {}", times(n))
        }
        PointerWork::Wheel(way, n) => {
            let way = match way {
                WheelWay::Up => "up",
                WheelWay::Down => "down",
                WheelWay::Left => "to the left",
                WheelWay::Right => "to the right",
            };
            format!("Turns the wheel {way}, {}", times(n))
        }
        PointerWork::Move { right, down } => {
            let way = |n: i16, plus: &str, minus: &str| {
                let words = if n < 0 { minus } else { plus };
                (n != 0).then(|| format!("{} {words}", n.unsigned_abs()))
            };
            let ways = [
                way(right, "to the right", "to the left"),
                way(down, "down", "up"),
            ];
            let ways: Vec<String> = ways.into_iter().flatten().collect();
            format!("Moves the pointer {}", ways.join(" and "))
        }
    }
}

impl Does {
    /// What it does in a line, without what is private in it: a text and what a program is started with are only counted.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::Open(Open::Installed { name, .. }) => format!("Opens {}", name.reveal()),
            Self::Open(Open::Program { program, args }) if args.is_empty() => {
                format!("Opens the program {}", program.reveal())
            }
            Self::Open(Open::Program { program, args }) => format!(
                "Opens the program {} with {}",
                program.reveal(),
                some(args.len(), "argument", "arguments")
            ),
            Self::Open(Open::File(path)) => {
                let name = path.reveal().rsplit(['/', '\\']).next();
                format!("Opens the file {}", name.unwrap_or_default())
            }
            Self::Open(Open::Web(address)) => format!("Opens {}", address.reveal()),
            Self::Text(text) => format!(
                "Types a text of {}",
                some(text.letters(), "letter", "letters")
            ),
            Self::Keys(keys) => format!(
                "Presses {}, {}",
                some(keys.steps.len(), "key", "keys"),
                some(keys.times.into(), "time", "times")
            ),
            Self::Scene(name) => format!("Puts the scene {name} on"),
            Self::Mouse(work) => mouse_words(*work),
        }
    }

    /// Everything it does, in full, with the keys in the words of `dcx`: for the person who reads it before taking it from a
    /// file.
    #[must_use]
    pub fn in_full(&self) -> Vec<String> {
        self.in_full_with(&|key| key_action_word(KeyAction::Key(key)))
    }

    /// What to know of an action that presses Enter: in a terminal, that runs a command. `None` for one that does not.
    #[must_use]
    pub fn about_enter(&self) -> Option<&'static str> {
        match self {
            Self::Text(text) => text.reveal().contains('\n').then_some(NEW_LINE),
            Self::Keys(keys) => {
                let has = |is: &dyn Fn(KeyStroke) -> bool| keys.steps.iter().any(|s| is(s.key));
                if has(&|key| ENTERS.contains(&key.usage())) {
                    Some(ENTER)
                } else {
                    has(&is_like_enter).then_some(LIKE_ENTER)
                }
            }
            Self::Open(_) | Self::Scene(_) | Self::Mouse(_) => None,
        }
    }

    /// How much a text is: "12 letters, presses Enter 1 time". `None` for what types none.
    #[must_use]
    pub fn typed(&self) -> Option<String> {
        let Self::Text(text) = self else { return None };
        let letters = some(text.letters(), "letter", "letters");
        Some(match text.reveal().matches('\n').count() {
            0 => letters,
            n => format!("{letters}, presses Enter {}", some(n, "time", "times")),
        })
    }

    /// The same as [`Self::in_full`], with the words `key_words` has for a key.
    #[must_use]
    pub fn in_full_with(&self, key_words: &dyn Fn(KeyStroke) -> String) -> Vec<String> {
        match self {
            // The id as well: a file can give any name to any program.
            Self::Open(Open::Installed { id, name }) => vec![
                format!("Opens the installed program: {}", name.reveal()),
                format!("Its entry: {}", id.reveal()),
            ],
            Self::Open(Open::Program { program, args }) => {
                let program = format!("Opens the program: {}", program.reveal());
                let args = args.iter().map(|a| format!("Started with: {}", a.reveal()));
                std::iter::once(program).chain(args).collect()
            }
            Self::Open(Open::File(path)) => {
                let line = format!("Opens the file: {}", path.reveal());
                let runs = is_a_program(path.reveal()).then(|| RUNS.to_owned());
                std::iter::once(line).chain(runs).collect()
            }
            Self::Open(Open::Web(address)) => vec![format!("Opens: {}", address.reveal())],
            Self::Text(text) => {
                let head = format!("Types {}:", self.typed().unwrap_or_default());
                let text = marked(text.reveal());
                let lines = text.split('\n').map(str::to_owned);
                // What stands after the last new line, unless that is nothing.
                let lines = lines.filter(|l| !l.is_empty());
                std::iter::once(head).chain(lines).collect()
            }
            Self::Keys(keys) => {
                let head = format!(
                    "Presses {}, {}:",
                    some(keys.steps.len(), "key", "keys"),
                    some(keys.times.into(), "time", "times")
                );
                let steps = keys.steps.iter().map(|step| {
                    let key = key_words(step.key);
                    format!("{key}, then waits {}", seconds(step.wait_ms))
                });
                std::iter::once(head).chain(steps).collect()
            }
            Self::Scene(name) => vec![format!("Puts the scene on: {name}")],
            Self::Mouse(work) => vec![mouse_words(*work)],
        }
    }
}

/// `0.05 s`, without zeros at the end.
#[must_use]
pub fn seconds(ms: u32) -> String {
    let (whole, rest) = (ms.div_euclid(1_000), ms.rem_euclid(1_000));
    let text = format!("{whole}.{rest:03}");
    format!("{} s", text.trim_end_matches('0').trim_end_matches('.'))
}

#[cfg(test)]
mod tests {
    use super::super::{Private, Sequence, Step};
    use super::*;

    #[test]
    fn a_line_never_has_the_text_or_the_arguments() {
        let secret = || Private::new("hunter2".to_owned());
        let program = Does::Open(Open::Program {
            program: Private::new("nautilus".to_owned()),
            args: vec![secret()],
        });
        assert_eq!(
            program.summary(),
            "Opens the program nautilus with 1 argument"
        );
        assert_eq!(Does::Text(secret()).summary(), "Types a text of 7 letters");
        let file = Does::Open(Open::File(Private::new("/home/priya/list.ods".to_owned())));
        assert_eq!(file.summary(), "Opens the file list.ods");
        // In full it has all of it.
        assert_eq!(program.in_full()[1], "Started with: hunter2");
    }

    #[test]
    fn what_the_mouse_does_is_told_in_words() {
        for (work, words) in [
            (
                PointerWork::Click(ClickButton::Left, 2),
                "Clicks with the left button, 2 times",
            ),
            (
                PointerWork::Wheel(WheelWay::Down, 1),
                "Turns the wheel down, 1 time",
            ),
            (
                PointerWork::Move {
                    right: -120,
                    down: 0,
                },
                "Moves the pointer 120 to the left",
            ),
            (
                PointerWork::Move { right: 3, down: -4 },
                "Moves the pointer 3 to the right and 4 up",
            ),
        ] {
            assert_eq!(Does::Mouse(work).summary(), words);
            assert_eq!(Does::Mouse(work).in_full(), [words]);
        }
    }

    #[test]
    fn keys_are_told_with_their_waits() {
        let step = |held, usage, wait_ms| Step {
            key: KeyStroke::new(held, usage).unwrap(),
            wait_ms,
        };
        let keys = Does::Keys(Sequence {
            steps: vec![step(8, 0x15, 500), step(0, 0x28, 50)],
            times: 1,
        });
        assert_eq!(keys.summary(), "Presses 2 keys, 1 time");
        assert_eq!(keys.in_full()[2], "enter, then waits 0.05 s");
        assert_eq!(
            (seconds(0), seconds(2_000), seconds(230)),
            ("0 s".into(), "2 s".into(), "0.23 s".into())
        );
    }
}
