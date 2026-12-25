//! An action in words, for the pages and `dcx`.

use super::library::{Does, Open};
use crate::input_devices::{KeyAction, key_action_word};
use dc_core::input_keys::KeyStroke;

fn some(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl Does {
    /// What it does in a line, without what is private in it: a text and what a program is started with are only counted.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::Open(Open::Installed { name, .. }) => format!("Opens {}", name.reveal()),
            Self::Open(Open::Program { program, .. }) => {
                format!("Opens the program {}", program.reveal())
            }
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
        }
    }

    /// Everything it does, in full, with the keys in the words of `dcx`: for the person who reads it before taking it from a
    /// file.
    #[must_use]
    pub fn in_full(&self) -> Vec<String> {
        self.in_full_with(&|key| key_action_word(KeyAction::Key(key)))
    }

    /// The same, with the words `key_words` has for a key.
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
            Self::Open(Open::File(path)) => vec![format!("Opens the file: {}", path.reveal())],
            Self::Open(Open::Web(address)) => vec![format!("Opens: {}", address.reveal())],
            Self::Text(text) => {
                let head = format!("Types {}:", some(text.letters(), "letter", "letters"));
                let lines = text.reveal().split('\n').map(str::to_owned);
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
        assert_eq!(program.summary(), "Opens the program nautilus");
        assert_eq!(Does::Text(secret()).summary(), "Types a text of 7 letters");
        let file = Does::Open(Open::File(Private::new("/home/priya/list.ods".to_owned())));
        assert_eq!(file.summary(), "Opens the file list.ods");
        // In full it has all of it.
        assert_eq!(program.in_full()[1], "Started with: hunter2");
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
