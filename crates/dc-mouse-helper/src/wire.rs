//! What the app and this program say to each other: blocks of fixed length, over a pipe.
//!
//! The app says once which mouse it means ([`Hello`]), and gets an [`Answer`]. Then each [`Question`] gets one.

use thiserror::Error;

/// The first byte of a [`Hello`]: another number is another version, which is refused.
///
/// 1 had reports of 64 bytes. 2 has 65.
const VERSION: u8 = 2;
/// The longest name of a USB port ("1-4.2.1").
const PORT: usize = 31;
/// The longest report of these mice, with its number where it has one.
pub const REPORT: usize = 65;

/// How many bytes a [`Hello`] has.
pub const HELLO: usize = 6 + PORT;
/// How many bytes a [`Question`] has.
pub const QUESTION: usize = 1 + REPORT;
/// How many bytes an [`Answer`] has.
pub const ANSWER: usize = 2 + REPORT;

/// These bytes are none of the blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("these bytes mean nothing here")]
pub struct Unknown;

/// Which mouse is meant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    /// The USB vendor and product id.
    pub ids: (u16, u16),
    /// The name the kernel has for the USB port, such as "1-4". It is compared with the ports that are found, and is never a
    /// part of a path.
    port: String,
}

impl Hello {
    /// For the mouse with these ids at this port.
    ///
    /// # Errors
    /// [`Unknown`] when this is no name of a port.
    pub fn new(ids: (u16, u16), port: &str) -> Result<Self, Unknown> {
        let ours = |b: u8| b.is_ascii_digit() || b == b'-' || b == b'.';
        let port = Some(port).filter(|p| (1..=PORT).contains(&p.len()) && p.bytes().all(ours));
        let port = port.ok_or(Unknown)?.to_owned();
        Ok(Self { ids, port })
    }

    /// The name of the port.
    #[must_use]
    pub fn port(&self) -> &str {
        &self.port
    }

    /// Its bytes.
    #[must_use]
    pub fn bytes(&self) -> [u8; HELLO] {
        let ([v0, v1], [p0, p1]) = (self.ids.0.to_be_bytes(), self.ids.1.to_be_bytes());
        let length = u8::try_from(self.port.len()).unwrap_or(0);
        let head = [VERSION, v0, v1, p0, p1, length];
        padded(head.iter().chain(self.port.as_bytes()))
    }

    /// Reads one.
    ///
    /// # Errors
    /// [`Unknown`].
    pub fn read(bytes: &[u8; HELLO]) -> Result<Self, Unknown> {
        let [VERSION, v0, v1, p0, p1, length, port @ ..] = bytes else {
            return Err(Unknown);
        };
        let port = filled(port, *length)?;
        let port = str::from_utf8(port).map_err(|_| Unknown)?;
        let ids = (
            u16::from_be_bytes([*v0, *v1]),
            u16::from_be_bytes([*p0, *p1]),
        );
        Self::new(ids, port)
    }
}

/// A report for the mouse. Whether it may be sent is for the guard to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question(Vec<u8>);

impl Question {
    /// With these bytes, number first where the interface numbers its reports.
    ///
    /// # Errors
    /// [`Unknown`] when there are none, or more than such a mouse takes.
    pub fn new(report: &[u8]) -> Result<Self, Unknown> {
        let fits = (1..=REPORT).contains(&report.len());
        fits.then(|| Self(report.to_vec())).ok_or(Unknown)
    }

    /// The report.
    #[must_use]
    pub fn report(&self) -> &[u8] {
        &self.0
    }

    /// Its bytes.
    #[must_use]
    pub fn bytes(&self) -> [u8; QUESTION] {
        let length = u8::try_from(self.0.len()).unwrap_or(0);
        padded([length].iter().chain(&self.0))
    }

    /// Reads one.
    ///
    /// # Errors
    /// [`Unknown`].
    pub fn read(bytes: &[u8; QUESTION]) -> Result<Self, Unknown> {
        let [length, report @ ..] = bytes;
        Self::new(filled(report, *length)?)
    }
}

/// Why something was not done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The mouse is not at this port.
    #[error("the mouse is not plugged in there")]
    Unplugged,
    /// What is there is not, or not only, what the lists say.
    #[error("this is not a mouse this program may open")]
    NotListed,
    /// The guard does not take the report.
    #[error("this report is not one that may be sent")]
    NotAllowed,
    /// The system reported an error.
    #[error("the system reported an error")]
    Failed,
    /// The bytes meant nothing.
    #[error("this program was asked in a way it does not know")]
    Unknown,
}

impl Refusal {
    const ALL: [(u8, Self); 5] = [
        (1, Self::Unplugged),
        (2, Self::NotListed),
        (3, Self::NotAllowed),
        (4, Self::Failed),
        (5, Self::Unknown),
    ];
}

/// What this program says: the report that answers the question, nothing when none came or none is waited for, or why not.
pub type Answer = Result<Vec<u8>, Refusal>;

/// The bytes of an answer.
#[must_use]
pub fn answer_bytes(answer: &Answer) -> [u8; ANSWER] {
    match answer {
        Ok(report) => {
            let length = u8::try_from(report.len()).unwrap_or(0);
            padded([0, length].iter().chain(report))
        }
        Err(why) => {
            let number = Refusal::ALL.iter().find(|(_, r)| r == why);
            padded([number.map_or(5, |n| n.0)].iter())
        }
    }
}

/// Reads an answer.
///
/// # Errors
/// [`Unknown`].
pub fn read_answer(bytes: &[u8; ANSWER]) -> Result<Answer, Unknown> {
    let [state, length, report @ ..] = bytes;
    if *state == 0 {
        return Ok(Ok(filled(report, *length)?.to_vec()));
    }
    let why = Refusal::ALL.iter().find(|(n, _)| n == state);
    why.map(|(_, why)| Err(*why)).ok_or(Unknown)
}

/// `bytes` with zeros after them.
fn padded<'a, const N: usize>(bytes: impl Iterator<Item = &'a u8>) -> [u8; N] {
    let mut out = [0; N];
    for (to, from) in out.iter_mut().zip(bytes) {
        *to = *from;
    }
    out
}

/// The first `length` bytes, when there are only zeros after them.
fn filled(bytes: &[u8], length: u8) -> Result<&[u8], Unknown> {
    let (used, rest) = bytes.split_at_checked(length.into()).ok_or(Unknown)?;
    rest.iter().all(|b| *b == 0).then_some(used).ok_or(Unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_back() {
        let hello = Hello::new((0x373B, 0x101B), "1-4.2").unwrap();
        assert_eq!(Hello::read(&hello.bytes()), Ok(hello));
        let question = Question::new(&[8; 17]).unwrap();
        assert_eq!(Question::read(&question.bytes()), Ok(question));
        let refused = Refusal::ALL.map(|(_, why)| Err(why));
        let answers = [Ok(Vec::new()), Ok(vec![8; REPORT])];
        for answer in answers.into_iter().chain(refused) {
            assert_eq!(read_answer(&answer_bytes(&answer)), Ok(answer));
        }
    }

    #[test]
    fn a_port_is_no_path_and_no_length_is_believed() {
        for wrong in [
            "",
            "../1-4",
            "1-4/..",
            "/dev/hidraw0",
            "usb1",
            "1 4",
            "1-4\0",
        ] {
            assert_eq!(Hello::new((1, 2), wrong), Err(Unknown), "{wrong:?}");
        }
        assert_eq!(Hello::new((1, 2), &"1".repeat(32)), Err(Unknown));
        let good = Hello::new((1, 2), "1-4").unwrap().bytes();
        let changed = |at: usize, to: u8| {
            let mut bytes = good;
            bytes[at] = to;
            Hello::read(&bytes)
        };
        assert!(changed(0, VERSION).is_ok());
        // Another version, a length of nothing, one past the end, one that leaves something over, and no text.
        for (at, to) in [
            (0, 1),
            (0, 3),
            (5, 0),
            (5, 32),
            (5, 255),
            (5, 2),
            (6, b'/'),
            (6, 0xFF),
        ] {
            assert_eq!(changed(at, to), Err(Unknown), "{at} {to}");
        }
        let mut question = Question::new(&[8; 17]).unwrap().bytes();
        for length in [0, 16, 66, 255] {
            question[0] = length;
            assert_eq!(Question::read(&question), Err(Unknown), "{length}");
        }
        assert_eq!(read_answer(&[9; ANSWER]), Err(Unknown));
        assert_eq!(Question::new(&[8; REPORT + 1]), Err(Unknown));
    }

    use proptest::prelude::*;

    proptest! {
        #[test]
        fn whatever_comes_is_read_or_refused(all in proptest::collection::vec(any::<u8>(), ANSWER)) {
            let hello = Hello::read(all[..HELLO].try_into().unwrap());
            prop_assert!(hello.is_err_and(|e| e == Unknown) || all[0] == VERSION);
            if let Ok(question) = Question::read(all[..QUESTION].try_into().unwrap()) {
                prop_assert!((1..=REPORT).contains(&question.report().len()));
            }
            if let Ok(Ok(report)) = read_answer(&all.try_into().unwrap()) {
                prop_assert!(report.len() <= REPORT);
            }
        }

        // A version and a length that are right, and then anything.
        #[test]
        fn a_port_is_only_ever_digits_dots_and_dashes(length in 0..40u8, port in "[0-9.\\-/a\0]{0,31}") {
            let head = [VERSION, 0x37, 0x3B, 0x10, 0x1B, length];
            let bytes = padded(head.iter().chain(port.as_bytes()));
            if let Ok(hello) = Hello::read(&bytes) {
                // Zeros at the end are what every block is filled up with.
                let port = port.trim_end_matches('\0');
                prop_assert_eq!(hello.port(), port);
                prop_assert!(!port.contains(['/', 'a', '\0']));
            }
        }
    }
}
