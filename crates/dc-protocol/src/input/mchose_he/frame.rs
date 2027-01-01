//! The reports: 64 bytes without a number, `55 command 00 sum length place place 00`, then up to 56 bytes of one table. The keyboard answers with `AA` in
//! front and the same head; the answer to a change has the bytes that were sent. The sum is that of all bytes from the length on.

use super::values::{MAP, TABLE, is_sound, is_sound_map};

/// How many bytes of a table one report has.
pub(super) const PIECE: usize = 56;
const HEAD: usize = 8;
const REPORT: usize = HEAD + PIECE;
/// It has four profiles, each with four layers.
pub(super) const PROFILES: u8 = 4;
/// The bytes of one layer; the rest of them is behind the 128 keys.
const LAYER: u16 = 512;
/// The settings of one profile that are no table of keys.
const CONFIG: usize = 64;

/// What is read or written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    /// The firmware.
    Info,
    /// Which profile is in use.
    Profiles,
    /// Settings of a profile, only read: they say whether the keyboard tells how deep keys are.
    Config(u8),
    /// How the keys of a profile react.
    Table(u8),
    /// What the keys did when the keyboard was new.
    Factory,
    /// What the keys do in this layer, counted through all profiles.
    Map(u8),
}

impl Part {
    /// The number of the question, where the part starts, and how long it is.
    fn place(self) -> Option<(u8, u16, usize)> {
        let times = |count: u8, each: u16| u16::from(count).checked_mul(each);
        Some(match self {
            Self::Info => (0x03, 0, PIECE),
            Self::Profiles => (0x04, 0, PIECE),
            Self::Config(profile) if profile < PROFILES => (0x05, times(profile, 64)?, CONFIG),
            Self::Table(profile) if profile < PROFILES => (0xA0, times(profile, 1024)?, TABLE),
            Self::Factory => (0x07, 0, MAP),
            Self::Map(layer) if layer < PROFILES.checked_mul(4)? => {
                (0x08, times(layer, LAYER)?, MAP)
            }
            Self::Config(_) | Self::Table(_) | Self::Map(_) => return None,
        })
    }

    /// Every part there is.
    fn all() -> impl Iterator<Item = Self> {
        let profiles = (0..PROFILES).flat_map(|p| [Self::Config(p), Self::Table(p)]);
        let layers = (0..PROFILES.saturating_mul(4)).map(Self::Map);
        let others = [Self::Info, Self::Profiles, Self::Factory];
        others.into_iter().chain(profiles).chain(layers)
    }
}

/// One report to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Ask {
    /// These bytes of a part: where they start in it, and how many.
    Read(Part, usize, usize),
    /// New bytes for the table of a profile, from there on.
    Write(u8, usize, Vec<u8>),
    /// New bytes for what the keys do in this layer, from there on.
    WriteMap(u8, usize, Vec<u8>),
}

fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum, byte| sum.wrapping_add(*byte))
}

impl Ask {
    /// The number of the command, and where the bytes are, counted from the first of all.
    fn head(&self) -> Option<(u8, u16)> {
        let (part, from) = match self {
            Self::Read(part, from, _) => (*part, *from),
            Self::Write(profile, from, _) => (Part::Table(*profile), *from),
            Self::WriteMap(layer, from, _) => (Part::Map(*layer), *from),
        };
        let (question, start, _) = part.place()?;
        let command = match self {
            Self::Read(..) => question,
            Self::Write(..) => 0xA1,
            Self::WriteMap(..) => 0x09,
        };
        Some((command, start.checked_add(u16::try_from(from).ok()?)?))
    }

    pub(super) fn command(&self) -> Option<u16> {
        self.head().map(|(command, _)| command.into())
    }

    /// The report, with its number, 0, in front.
    pub(super) fn report(&self) -> Option<Vec<u8>> {
        let (command, at) = self.head()?;
        let [low, high] = at.to_le_bytes();
        let (count, data): (usize, &[u8]) = match self {
            Self::Read(_, _, count) => (*count, &[]),
            Self::Write(_, _, data) | Self::WriteMap(_, _, data) => (data.len(), data),
        };
        let length = u8::try_from(count).ok().filter(|_| count <= PIECE)?;
        let sum = sum(&[length, low, high]).wrapping_add(sum(data));
        let mut report = vec![0, 0x55, command, 0, sum, length, low, high, 0];
        report.extend(data);
        report.resize(REPORT.checked_add(1)?, 0);
        Some(report)
    }

    /// Whether it changes something.
    pub(super) fn changes(&self) -> bool {
        matches!(self, Self::Write(..) | Self::WriteMap(..))
    }

    /// The questions for a whole part.
    pub(super) fn whole(part: Part) -> Vec<Self> {
        let length = part.place().map_or(0, |(_, _, length)| length);
        let of = |from: usize| Self::Read(part, from, PIECE.min(length.saturating_sub(from)));
        (0..length).step_by(PIECE).map(of).collect()
    }

    /// The changes that make the table of a profile `new` from `old`: the pieces that differ. Each has 56 bytes; the last one starts so that it ends with the
    /// table, as that of the maker's app.
    pub(super) fn writes(profile: u8, old: &[u8], new: &[u8]) -> Vec<Self> {
        Self::pieces(old, new)
            .map(|(from, piece)| Self::Write(profile, from, piece))
            .collect()
    }

    /// The same for what the keys do in one layer.
    pub(super) fn map_writes(layer: u8, old: &[u8], new: &[u8]) -> Vec<Self> {
        Self::pieces(old, new)
            .map(|(from, piece)| Self::WriteMap(layer, from, piece))
            .collect()
    }

    fn pieces<'a>(old: &'a [u8], new: &'a [u8]) -> impl Iterator<Item = (usize, Vec<u8>)> + 'a {
        let pieces = (0..new.len()).step_by(PIECE).filter_map(|from| {
            let from = from.min(new.len().checked_sub(PIECE)?);
            let range = from..from.checked_add(PIECE)?;
            let piece = new.get(range.clone())?;
            (piece != old.get(range)?).then(|| (from, piece.to_vec()))
        });
        pieces
    }

    /// What has this report, when it is one that may be sent.
    pub(super) fn of(report: &[u8]) -> Option<Self> {
        let [0, 0x55, command, 0, _, count, low, high, 0, data @ ..] = report else {
            return None;
        };
        let (count, at) = (usize::from(*count), u16::from_le_bytes([*low, *high]));
        let mut asks = Part::all().filter_map(|part| {
            let (question, start, length) = part.place()?;
            let from = usize::from(at.checked_sub(start)?);
            let piece = || {
                let last = length.checked_sub(PIECE)?;
                let whole = count == PIECE && from <= last && (from % PIECE == 0 || from == last);
                whole.then(|| data.get(..count)).flatten()
            };
            if let (0xA1, Part::Table(profile)) = (*command, part) {
                let data = piece()?;
                return is_sound(from, data).then(|| Self::Write(profile, from, data.to_vec()));
            }
            if let (0x09, Part::Map(layer)) = (*command, part) {
                let data = piece()?;
                return is_sound_map(from, data)
                    .then(|| Self::WriteMap(layer, from, data.to_vec()));
            }
            let ask = Self::Read(part, from, count);
            (*command == question && Self::whole(part).contains(&ask)).then_some(ask)
        });
        asks.next()
            .filter(|ask| ask.report().as_deref() == Some(report))
    }
}

/// What came.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Heard<'a> {
    /// The answer to what was asked: the bytes of it.
    Answer(&'a [u8]),
    /// The answer to something else.
    Another,
    /// Which key moves, and how far: not to be looked at.
    Live,
    /// Nothing that is known. Not to be looked at either.
    Unknown,
}

/// Looks at a report that came after `ask`. Of one that is no answer only the first byte is looked at.
pub(super) fn heard<'a>(ask: Option<&Ask>, report: &'a [u8]) -> Heard<'a> {
    let head = match report {
        [0, 0xAA, head @ ..] => head,
        [0, 0xA0, ..] => return Heard::Live,
        _ => return Heard::Unknown,
    };
    let answer = || -> Option<&'a [u8]> {
        let ask = ask?;
        let (asked, at) = ask.head()?;
        let [command, _, check, count, low, high, _, data @ ..] = head else {
            return None;
        };
        let data = data.get(..usize::from(*count))?;
        let sound = sum(&[*count, *low, *high]).wrapping_add(sum(data)) == *check;
        let whole = match ask {
            // Only the first answer was seen shorter than asked for.
            Ask::Read(Part::Info, _, wanted) => data.len() <= *wanted,
            Ask::Read(_, _, wanted) => data.len() == *wanted,
            Ask::Write(_, _, sent) | Ask::WriteMap(_, _, sent) => sent == data,
        };
        let same = *command == asked && u16::from_le_bytes([*low, *high]) == at;
        (sound && whole && same).then_some(data)
    };
    answer().map_or(Heard::Another, Heard::Answer)
}
