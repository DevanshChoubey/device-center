// Facts (the layout of the dual connection device list, its states and flags) from a private source,
// cited by key as `derived-private: PN-OPPO-415`, PN-OPPO-416, PN-OPPO-417; no code copied. The same
// entry layout is in Omega-Destroyer/PairFree `docs/oneplus/CATALOG_MAPPING.md:49` (GPL-3.0, 46e760b)
// and BudsLink (https://github.com/maniacx/BudsLink) opoBuds/opoBudsSocket.js
// `_parseMultiConnectInfo` :1000-1065, commit c7d169b, read 2026-12-17.

//! The other devices OPPO-family earbuds list for dual connection (`0x8112`, and push `0x0204`
//! code `06`).
//!
//! The list is a count, then per device `<address, 6 bytes> <len> <state> <flags> <name length>
//! <name>`, where `len` counts the state, the flags, the name length and the name (PN-OPPO-415).
//! The reply puts a zero status before the count; the push puts its event code there.
//!
//! Each address is skipped and never kept: no front end needs it, and only `dc-transport` and
//! `dc-api` may hold one. A name is personal data too, so [`Host`]'s `Debug` prints none.
//!
//! The decoding is exact: an entry whose `len` is not that of its name, or bytes after the last
//! entry, make the whole list invalid, so the scrubber can say where every name and address lies.

use std::fmt;
use std::ops::Range;

use super::messages::MessageError;

/// Bytes of an address in an entry.
const ADDRESS: usize = 6;
/// Bytes `len` counts besides the name: the state, the flags and the name length.
const FIXED: u8 = 3;

/// Whether a listed device is connected, as the earbuds report it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum HostState {
    /// `02` (PN-OPPO-416; `PairFree` `docs/oneplus/CATALOG_MAPPING.md:49`).
    Connected,
    /// `00`: listed, not connected (PN-OPPO-416).
    NotConnected,
    /// Any other byte. The sources disagree on `01` (BudsLink counts it as connected, `PairFree`
    /// calls it connecting), and only `PairFree` names `04` (disconnecting), so neither is named here.
    Unknown(u8),
}

impl HostState {
    /// The state a byte reports.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0x02 => Self::Connected,
            0x00 => Self::NotConnected,
            raw => Self::Unknown(raw),
        }
    }
}

/// One other device the earbuds list. The address is not kept.
#[derive(Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Host {
    /// The name the earbuds hold for it (bytes that are not UTF-8 show as `�`).
    pub name: String,
    /// Whether it is connected.
    pub state: HostState,
    /// Flag bit 0: the device asking, this computer (PN-OPPO-417; `PairFree`
    /// `docs/oneplus/CATALOG_MAPPING.md:49`; BudsLink `isCurrent`, opoBudsSocket.js:1043).
    pub this_device: bool,
    /// Flag bit 1: the main audio device (PN-OPPO-417; BudsLink `isMainAudio`, :1044).
    pub main_audio: bool,
    /// Flag bit 2: it plays audio (PN-OPPO-417; BudsLink `isAudioActive`, :1045).
    pub playing: bool,
}

/// No name: it is personal data (rule D7).
impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Host")
            .field("name", &"<redacted>")
            .field("state", &self.state)
            .field("this_device", &self.this_device)
            .field("main_audio", &self.main_audio)
            .field("playing", &self.playing)
            .finish()
    }
}

/// Where one entry's address and name lie.
struct Spans {
    address: Range<usize>,
    name: Range<usize>,
}

/// Walks the list in `bytes` (from its count on), whose first byte sits at `offset` of the payload.
fn walk(command: u16, bytes: &[u8], offset: usize) -> Result<Vec<(Host, Spans)>, MessageError> {
    let short = MessageError::TooShort { command };
    let [count, after_count @ ..] = bytes else {
        return Err(short);
    };
    let mut rest: &[u8] = after_count;
    let mut at = offset.saturating_add(1);
    let mut list = Vec::with_capacity(usize::from(*count));
    for _ in 0..*count {
        let (_, after) = rest.split_at_checked(ADDRESS).ok_or(short)?;
        let &[len, state, flags, name_len, ref after @ ..] = after else {
            return Err(short);
        };
        if usize::from(len) != usize::from(FIXED).saturating_add(usize::from(name_len)) {
            return Err(MessageError::Invalid {
                command,
                what: "dual connection entry length",
                raw: u32::from(len),
            });
        }
        let (name, after) = after.split_at_checked(usize::from(name_len)).ok_or(short)?;
        let address = at..at.saturating_add(ADDRESS);
        let name_at = address.end.saturating_add(4);
        let spans = Spans {
            address,
            name: name_at..name_at.saturating_add(name.len()),
        };
        at = spans.name.end;
        rest = after;
        list.push((
            Host {
                name: String::from_utf8_lossy(name).into_owned(),
                state: HostState::from_byte(state),
                this_device: flags & 0x01 != 0,
                main_audio: flags & 0x02 != 0,
                playing: flags & 0x04 != 0,
            },
            spans,
        ));
    }
    if !rest.is_empty() {
        return Err(MessageError::Invalid {
            command,
            what: "dual connection list length",
            raw: u32::try_from(rest.len()).unwrap_or(u32::MAX),
        });
    }
    Ok(list)
}

/// The devices of a list, from its count on (after the reply's zero status or the push's event
/// code).
///
/// # Errors
/// [`MessageError::TooShort`] when the list is cut short; [`MessageError::Invalid`] for an entry
/// whose `len` is not its name's plus three, or bytes after the last entry.
pub(crate) fn hosts(command: u16, bytes: &[u8]) -> Result<Vec<Host>, MessageError> {
    walk(command, bytes, 0).map(|list| list.into_iter().map(|(host, _)| host).collect())
}

/// Where each entry's address and name lie in a whole payload whose list starts at `offset` (1: after
/// the reply's status or the push's code), for the scrubber, as (address, name) per entry: `None`
/// unless [`hosts`] takes the list, so a span is never a guess.
pub(crate) fn personal_spans(
    command: u16,
    payload: &[u8],
    offset: usize,
) -> Option<Vec<(Range<usize>, Range<usize>)>> {
    let list = walk(command, payload.get(offset..)?, offset).ok()?;
    Some(
        list.into_iter()
            .map(|(_, spans)| (spans.address, spans.name))
            .collect(),
    )
}

#[cfg(test)]
mod tests;
