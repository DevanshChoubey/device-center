//! The devices a headset is paired with (`0xC028` read), for multipoint.
//!
//! The reply is `packets, index, count` and then, for each device, `flags, address (6), length,
//! name`. Written from facts in a capture (B172) and a real Headphone (1) (B170); no code taken
//! (`docs/nothing-id-audit.md`, "Paired devices"). The addresses are skipped and never kept.

use serde::{Deserialize, Serialize};

/// A device the headset is paired with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Host {
    /// The name the headset keeps for it. Untrusted text.
    pub name: String,
    /// Whether it is the device that asked: this computer.
    pub this_computer: bool,
    /// Whether it is connected; `None` where the sources disagree on what the device says.
    pub connected: Option<bool>,
}

/// The paired devices the headset listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hosts {
    /// The devices, in the headset's order.
    pub list: Vec<Host>,
    /// Whether the headset has more than the ones listed here.
    pub more: bool,
}

/// Whether the low half of the flags says "connected" on the model `id`.
///
/// It does on a Headphone (1). On a CMF Buds Pro 2 a phone that was off had it set too, so there
/// it says nothing.
// derived-doc: marc-alexis-com/nothing-toolbox `docs/PROTOCOL.md` L102 (B170), commit eaa27f1;
// arslanovngc/nada `VERIFIED.md` L66 (B172), commit 415eb84; both read 2026-12-21.
#[must_use]
pub const fn low_flags_mean_connected(id: u16) -> bool {
    id == 0xB170
}

/// One device as it is on the wire: its flags and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawHost {
    /// The flags byte.
    pub flags: u8,
    /// The name.
    pub name: String,
}

/// Reads the first packet: the devices, and whether more packets follow. `None` when it does not
/// have the layout.
pub(super) fn parse(payload: &[u8]) -> Option<(Vec<RawHost>, bool)> {
    let ([packets, _, count], mut rest) = payload.split_first_chunk::<3>()?;
    let mut list = Vec::with_capacity(usize::from(*count));
    for _ in 0..*count {
        let ([flags, _, _, _, _, _, _, len], after) = rest.split_first_chunk::<8>()?;
        // The top bit says the name was cut short.
        let (name, after) = after.split_at_checked(usize::from(len & 0x7F))?;
        list.push(RawHost {
            flags: *flags,
            name: String::from_utf8_lossy(name).into_owned(),
        });
        rest = after;
    }
    Some((list, *packets > 1))
}

/// The devices as they read on the model `id`.
#[must_use]
pub fn named(id: u16, list: Vec<RawHost>, more: bool) -> Hosts {
    let list = list
        .into_iter()
        .map(|raw| {
            let this_computer = raw.flags & 0xF0 != 0;
            let connected = if this_computer {
                Some(true)
            } else {
                low_flags_mean_connected(id).then_some(raw.flags & 0x0F != 0)
            };
            Host {
                name: raw.name,
                this_computer,
                connected,
            }
        })
        .collect();
    Hosts { list, more }
}

#[cfg(test)]
mod tests {
    use super::*;

    // provenance: observed by a third party (derived-doc): the layout, flags and names of
    // arslanovngc/nada `crates/protocol/src/command.rs` L420-421 (a B172), commit 415eb84. The
    // addresses here are fictional.
    const LIST: &[u8] = b"\x01\x00\x02\
        \x11\x02\x00\x00\x00\x00\x02\x09My laptop\
        \x01\x03\x00\x00\x00\x00\x02\x05Phone";

    fn host(name: &str, this_computer: bool, connected: Option<bool>) -> Host {
        Host {
            name: name.to_owned(),
            this_computer,
            connected,
        }
    }

    #[test]
    fn a_list_is_read_without_its_addresses() {
        let (list, more) = parse(LIST).unwrap();
        assert!(!more);
        // The phone was off, and its flags are 01: on this model that decides nothing.
        assert_eq!(
            named(0xB172, list.clone(), more).list,
            [
                host("My laptop", true, Some(true)),
                host("Phone", false, None),
            ]
        );
        // provenance: derived-doc: on a B170 the low half is "connected", nothing-toolbox
        // `docs/PROTOCOL.md` L102.
        assert_eq!(
            named(0xB170, list, more).list.last(),
            Some(&host("Phone", false, Some(true)))
        );
    }

    // provenance: derived-doc: the first byte is the number of packets and bit 7 of the length
    // marks a name cut short (nothing-toolbox, the same line). The rest are shape rules.
    #[test]
    fn a_list_cut_short_says_so_or_is_not_read() {
        let mut long = LIST.to_vec();
        long[0] = 2;
        long[10] |= 0x80;
        let (list, more) = parse(&long).unwrap();
        assert!(more);
        assert_eq!(list.first().map(|h| h.name.as_str()), Some("My laptop"));
        assert_eq!(parse(&LIST[..LIST.len() - 1]), None);
        assert_eq!(parse(&[1, 0]), None);
        assert_eq!(parse(&[1, 0, 0]), Some((Vec::new(), false)));
    }
}
