//! What must never be in a report: names, addresses, serial numbers, paths. Most of it cannot get
//! there, as a report is written from closed sets of words and numbers; this is the last look at
//! the few texts that come from elsewhere (a system's error, a reading's reason, a firmware
//! version), and at every byte shown (rule D7).

/// The shortest name looked for in bytes; a shorter one would be found in ordinary numbers.
const MIN_NAME: usize = 3;
/// What stands in the place of what is taken out.
const OUT: &str = "(left out)";

/// Names and addresses to keep out.
#[derive(Debug, Clone, Default)]
pub(crate) struct Personal {
    names: Vec<String>,
}

impl Personal {
    /// The names of the devices given, and the names this computer and its user go by.
    pub(crate) fn new(devices: impl IntoIterator<Item = String>) -> Self {
        let mut names: Vec<String> = devices.into_iter().chain(own_names()).collect();
        // The longest first, so that a name inside another does not leave the rest of it.
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        names.dedup();
        names.retain(|n| n.trim().len() >= MIN_NAME);
        Self { names }
    }

    /// `text` with every known name, Bluetooth address, serial number and path taken out. Of a text
    /// the system wrote only the codes in it are kept: it can hold a name nobody here knows.
    pub(crate) fn clean(&self, text: &str) -> String {
        if let Some((ours, theirs)) = text.split_once(SYSTEM_TEXT) {
            let codes: Vec<&str> = theirs.split_whitespace().filter_map(code).collect();
            let codes = if codes.is_empty() {
                String::new()
            } else {
                format!(" ({})", codes.join(", "))
            };
            return format!("{}the system reported an error{codes}", self.clean(ours));
        }
        self.clean_words(text, |word| is_personal(word) || is_serial(word))
    }

    /// As [`Personal::clean`], for a firmware version, which can look like a serial number.
    pub(crate) fn clean_version(&self, text: &str) -> String {
        self.clean_words(text, is_personal)
    }

    fn clean_words(&self, text: &str, out_with: impl Fn(&str) -> bool) -> String {
        let mut out = text.to_owned();
        for name in &self.names {
            out = replace_ignoring_case(&out, name);
        }
        out.split_inclusive(char::is_whitespace)
            .map(|word| {
                let bare = word.trim_end();
                if out_with(bare) {
                    let space = word.get(bare.len()..).unwrap_or_default();
                    format!("{OUT}{space}")
                } else {
                    word.to_owned()
                }
            })
            .collect()
    }

    /// Whether `bytes` hold a known name, whatever the case of its letters.
    pub(crate) fn in_bytes(&self, bytes: &[u8]) -> bool {
        self.names.iter().any(|name| {
            bytes
                .windows(name.len())
                .any(|w| w.eq_ignore_ascii_case(name.as_bytes()))
        })
    }
}

fn replace_ignoring_case(text: &str, name: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let hit = rest
            .get(..name.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(name));
        let step = if hit { name.len() } else { c.len_utf8() };
        let (this, after) = rest.split_at(step);
        out.push_str(if hit { OUT } else { this });
        rest = after;
    }
    out
}

/// What stands before a system's own text (`TransportError::Os`).
const SYSTEM_TEXT: &str = "Bluetooth stack error: ";

/// The error code or error name a word is, if it is one: `0xE00002BC`, `org.bluez.Error.Failed`.
fn code(word: &str) -> Option<&str> {
    let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let number = word
        .strip_prefix("0x")
        .is_some_and(|digits| digits.len() == 8 && digits.bytes().all(|b| b.is_ascii_hexdigit()));
    let name = ["org.bluez.Error.", "org.freedesktop.DBus.Error."]
        .iter()
        .filter_map(|start| word.strip_prefix(start))
        .any(|rest| rest.len() <= 40 && rest.bytes().all(|b| b.is_ascii_alphabetic() || b == b'.'));
    (number || name).then_some(word)
}

/// Whether a word is, or holds, an address or a path.
fn is_personal(word: &str) -> bool {
    let path = word.contains(":\\")
        || word.contains("\\\\")
        || word.starts_with('/')
        || word.starts_with('~')
        || word.matches('/').count() > 1;
    path || holds_address(word) || word.contains('@')
}

/// Six pairs of hexadecimal digits with the same sign between them, or twelve digits in a row.
fn holds_address(word: &str) -> bool {
    let bytes = word.as_bytes();
    let pairs = bytes.windows(17).any(|w| {
        let sign = w.get(2).copied().unwrap_or_default();
        matches!(sign, b':' | b'-' | b'_' | b'.')
            && w.iter().enumerate().all(|(i, b)| {
                if i % 3 == 2 {
                    *b == sign
                } else {
                    b.is_ascii_hexdigit()
                }
            })
    });
    pairs
        || bytes
            .windows(12)
            .any(|w| w.iter().all(u8::is_ascii_hexdigit))
}

/// Ten or more letters and digits in a row, with some of each in it: how serial numbers look.
fn is_serial(word: &str) -> bool {
    word.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| part.len() >= 10 && !part.starts_with("0x"))
        .any(|part| {
            part.chars().filter(char::is_ascii_digit).count() >= 4
                && part.chars().any(|c| c.is_ascii_alphabetic())
        })
}

/// What this computer and its user are called, as far as the system says without being asked twice.
fn own_names() -> Vec<String> {
    let mut names: Vec<String> = ["USER", "LOGNAME", "USERNAME", "COMPUTERNAME", "HOSTNAME"]
        .iter()
        .filter_map(|key| std::env::var(key).ok())
        .collect();
    let home = std::env::home_dir();
    let home = home.as_deref().and_then(std::path::Path::file_name);
    names.extend(home.and_then(|n| n.to_str()).map(str::to_owned));
    #[cfg(unix)]
    {
        let host = rustix::system::uname();
        let host = host.nodename().to_string_lossy();
        names.extend(host.split('.').next().map(str::to_owned));
    }
    // Names every computer may have say nothing about a person, and are ordinary words.
    names.retain(|n| !["root", "user", "admin", "home", "localhost"].contains(&n.as_str()));
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_addresses_paths_and_serial_numbers_are_taken_out() {
        let personal = Personal::new(["Min's Buds".to_owned(), "Al".to_owned()]);
        for (text, clean) in [
            ("cannot reach MIN'S BUDS now", "cannot reach (left out) now"),
            ("no 02:00:00:00:0A:01 here", "no (left out) here"),
            ("dev_02_00_00_00_0A_01", "(left out)"),
            ("at 0200000A01FF.", "at (left out)"),
            ("/org/bluez/hci0 failed", "(left out) failed"),
            ("C:\\Users\\min\\x failed", "(left out) failed"),
            ("serial R3CT10ABCDE1", "serial (left out)"),
            ("write to min@example.org", "write to (left out)"),
        ] {
            assert_eq!(personal.clean(text), clean);
        }
        for kept in [
            "0xE00002BC",
            "version 143.143.101",
            "another app or the system is using it",
            "the device's own answer and/or a report",
        ] {
            assert_eq!(personal.clean(kept), kept);
        }
        assert_eq!(personal.clean("R510XXU0AWA1"), OUT);
        assert_eq!(personal.clean_version("R510XXU0AWA1"), "R510XXU0AWA1");
    }

    #[test]
    fn of_a_systems_text_only_the_codes_stay() {
        let error = |text: &str| dc_transport::TransportError::Os(text.to_owned()).to_string();
        let personal = Personal::default();
        for (text, clean) in [
            ("macOS Bluetooth error 0xE00002BC", " (0xE00002BC)"),
            (
                "org.bluez.Error.Failed: Anna's phone",
                " (org.bluez.Error.Failed)",
            ),
            ("Anna's phone said no", ""),
        ] {
            let clean = format!("the system reported an error{clean}");
            assert_eq!(personal.clean(&error(text)), clean);
        }
    }

    #[test]
    fn names_are_found_in_bytes_and_short_ones_are_not_looked_for() {
        let personal = Personal::new(["Min's Buds".to_owned(), "Al".to_owned()]);
        assert!(personal.in_bytes(b"\x01min's buds\x00"));
        assert!(!personal.in_bytes(b"\x01Al\x00"));
    }
}
