// Facts (the layout of the `0x8100` reply and the bit numbers) from a private source, cited by key as
// `derived-private: PN-OPPO-245`, PN-OPPO-247; no code copied. Public second source for the reading order and
// bits 7, 38, 47 and 49: OP22007/Sony-Sound-Studio src-tauri/src/oneplus.rs (MIT), commit c089ec8,
// :221-224 (`capability`), :259, :422-425, :1195, read 2026-12-17. The reading order also matches
// hakimifr/realme-buds realmebuds/parsing.py:204-211 (GPL-3.0), commit b8122f9.

//! The command bitmap: what the earbuds say they accept, in the reply to the handshake (`0x0100`).
//!
//! The reply is a zero status, then bytes read least significant bit first: bit `n` is bit
//! `n % 8` of byte `n / 8`. A set bit enables a fixed group of commands; a bit past the end is off
//! (PN-OPPO-245). The bitmap is device state: it is valid for the link it was read on only, and a
//! link where it was not read has none ([`Capabilities::from_reply`] gives `None`), never a guess.
//! This is the only decoder of it: the write gates and both sessions use it.

/// Bit 3: the gesture table, read and changed (`0x0108`, `0x0401`; PN-OPPO-248). Also
/// Omega-Destroyer/PairFree `docs/oneplus/CAPABILITIES.md:10` (46e760b) and utkarshhxd/realme-buds-control
/// `buds/protocol.py:108` (e095201).
pub const GESTURES: u16 = 3;
/// Bit 5: find my earbuds (`0x0400`; derived-private: PN-OPPO-421). Also
/// utkarshhxd/realme-buds-control `buds/protocol.py:108` (e095201) and Omega-Destroyer/PairFree
/// `docs/oneplus/CAPABILITIES.md:12` (46e760b).
pub const FIND: u16 = 5;
/// Bit 7: feature switch changes (`0x0403`). The switch read `0x010D` is always enabled
/// (derived-private: PN-OPPO-410).
pub const SWITCH_SET: u16 = 7;
/// Bit 29: the dual connection device list and unpairing a device (`0x0112`, `0x040B`;
/// derived-private: PN-OPPO-418). Also utkarshhxd/realme-buds-control `buds/protocol.py:113`
/// (e095201) and Omega-Destroyer/PairFree `docs/oneplus/CAPABILITIES.md:36` (46e760b). Only the
/// list is sent; `0x040B` never is.
pub const DUAL_HOSTS: u16 = 29;
/// Bit 34: custom equalizer curves, read and changed (`0x0122`, `0x0418`; derived-private:
/// PN-OPPO-369). Also Omega-Destroyer/PairFree `docs/oneplus/PROTOCOL.md:117` (46e760b) and
/// utkarshhxd/realme-buds-control `buds/protocol.py:115` (e095201).
pub const CUSTOM_EQ: u16 = 34;
/// Bit 38: the one bass level, and a change of it or of one of three (`0x0124`, `0x041B`).
pub const BASS_LEVEL: u16 = 38;
/// Bit 54: the three bass levels (`0x012C`). utkarshhxd/realme-buds-control `buds/protocol.py:117` (e095201) and
/// TheMridul/LeyMelody `core/tests/bitmap_table.json:59` (4f88c54).
pub const BASS_TONES: u16 = 54;
/// Bit 43: the earbuds make the 3D effect themselves (`0xEF03`, `0x041E`).
pub const BUDS_RENDER_3D: u16 = 43;
/// Bit 47: 3D audio by type (`0x0422`, `0x012A`) in place of switch `1B`.
pub const SPATIAL_TYPE: u16 = 47;
/// Bit 41: `0xEF01` in the private notes (PN-OPPO-247), but `0x0423` in Sony-Sound-Studio's notes
/// (`docs/research/oneplus-heymelody.md:116`, c089ec8). Disputed: game mode is changed only where it
/// is clear too.
pub const GAME_SOUND_DISPUTED: u16 = 41;
/// Bit 49: game sound (`0x0423`, `0x012B`); where it is set, the source turns game mode with `28`.
pub const GAME_SOUND: u16 = 49;

/// The commands every bitmap enables (derived-private: PN-OPPO-410).
const ALWAYS: [u16; 11] = [
    0x0100, 0x0101, 0x0102, 0x0103, 0x0104, 0x0106, 0x010B, 0x010D, 0x0F00, 0x0F03, 0x0F04,
];

/// The bits that enable the commands this app sends, and which of them each enables. The other
/// bits enable nothing this app sends (derived-private: PN-OPPO-410; Omega-Destroyer/PairFree
/// `docs/oneplus/CAPABILITIES.md`, 46e760b).
const BITS: [(u16, &[u16]); 12] = [
    (0, &[0x0105]),
    (GESTURES, &[0x0108, 0x0401]),
    (FIND, &[0x0400]),
    (SWITCH_SET, &[0x0403]),
    (8, &[0x010C, 0x0404]),
    (10, &[0x0406, 0x010F]),
    (22, &[0x0205]),
    (DUAL_HOSTS, &[0x0112]),
    (CUSTOM_EQ, &[0x0122]),
    (BASS_LEVEL, &[0x0124, 0x041B]),
    (BASS_TONES, &[0x012C]),
    (56, &[0x012F]),
];

/// The bits of one `0x8100` reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    bytes: Vec<u8>,
}

impl Capabilities {
    /// The bitmap of a `0x8100` payload; `None` when the payload is empty or its status is not
    /// zero.
    #[must_use]
    pub fn from_reply(payload: &[u8]) -> Option<Capabilities> {
        match payload {
            [0x00, rest @ ..] => Some(Capabilities {
                bytes: rest.to_vec(),
            }),
            _ => None,
        }
    }

    /// Whether the bitmap has the byte that holds bit `bit`: a reply of the status alone carries no
    /// bitmap, so it says nothing about any bit.
    #[must_use]
    pub fn covers(&self, bit: u16) -> bool {
        self.bytes.len() > usize::from(bit / 8)
    }

    /// Whether bit `bit` is set; a bit past the end is off.
    #[must_use]
    pub fn has_bit(&self, bit: u16) -> bool {
        self.bytes
            .get(usize::from(bit / 8))
            .is_some_and(|byte| byte >> (bit % 8) & 1 == 1)
    }

    /// Whether the bitmap enables `command`. Only the commands this app sends are known: any other
    /// is not enabled. A reply of the status alone enables only what is always enabled; the caller
    /// that reads such a reply as no bitmap asks [`Self::covers`] first.
    #[must_use]
    pub fn allows(&self, command: u16) -> bool {
        ALWAYS.contains(&command)
            || BITS
                .iter()
                .any(|(bit, enabled)| enabled.contains(&command) && self.has_bit(*bit))
    }
}

#[cfg(test)]
mod tests;
