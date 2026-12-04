//! Wire safety: the shape every brand's send-guard shares.
//!
//! Every protocol has a production allowlist of what it sends (each entry with its BudsLink name
//! and a second source) and a denylist of commands it must never send. This module
//! holds the one type both brands use for that second source, so that each brand's guard test can
//! check the same rule: **no id is sent on one source alone** (`docs/engineering-rules.md`, "Wire
//! safety"). In v0.1.3 BudsLink was the only source for the Galaxy equalizer id, and it was Samsung's
//! RF test-mode command.

/// Commit of `Freeyourgadget/Gadgetbridge` the Sony second sources and denylist were read at
/// (Codeberg, 2026-11-29; the GitHub mirror stopped on 2024-12-23). Gadgetbridge is AGPL-3.0: only
/// names and values are taken, no code.
pub const GADGETBRIDGE_COMMIT: &str = "e5507037086e5dd7388a47f731f8ed80f03a1823";

/// Commit of `timschneeb/GalaxyBudsClient` the Galaxy second sources and denylist were read at
/// (2026-12-01).
pub const GALAXY_BUDS_CLIENT_COMMIT: &str = "da9da2783f865b97c560e78c5153bc0228c72674";

/// The second source of a sent id. BudsLink is the first (its name is on the entry);
/// this is one that agrees with it on the same value, or a capture from a real device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `GalaxyBudsClient` `MsgIds` (`SppMessageEnums.cs`): the name and its decimal value.
    GalaxyBudsClient {
        /// The enum name, copied exactly.
        name: &'static str,
        /// The value of the name, as written upstream (decimal).
        value: u16,
    },
    /// Gadgetbridge's Sony protocol (`PayloadTypeV1.java`, `PayloadTypeV2.java`,
    /// `SonyProtocolImplV1.java`, `SonyProtocolImplV2.java`).
    Gadgetbridge {
        /// The enum name, copied exactly (`PayloadTypeV1.EQUALIZER_GET`).
        name: &'static str,
        /// The opcode byte of that name.
        opcode: u8,
        /// The inquired type or sub-id byte Gadgetbridge puts after the opcode, when its request
        /// builder shows one. `None`: Gadgetbridge names the opcode but never builds the request,
        /// so it does not confirm the sub-id (the entry's `note` says so).
        sub: Option<u8>,
        /// The Gadgetbridge request builder that shows the sub-id, if any.
        builder: &'static str,
    },
    /// A document read on a date (`derived-doc`): a client's source file, named with the URL and
    /// the lines where it shows the opcode and sub-id. Used where the second source is a vendor
    /// derived table (mos9527/SonyHeadphonesClient `libmdr`) or a Gadgetbridge file at a given
    /// line, not a request builder in the Gadgetbridge sense above.
    DerivedDoc {
        /// The identifier as written upstream (`BATTERY_WITH_THRESHOLD = 0x08`).
        name: &'static str,
        /// The opcode byte of that name.
        opcode: u8,
        /// The inquired type or sub-id byte it carries.
        sub: u8,
        /// The URL of the file at a pinned commit, with a line anchor.
        url: &'static str,
        /// The files and lines read, including any further client that agrees.
        at: &'static str,
        /// The date it was read.
        date: &'static str,
    },
    /// Another client's source or notes, read on a date (`derived-doc`), for a protocol whose
    /// commands are 16-bit ids with no sub-id (Nothing). Checked with [`Source::agrees_id`].
    Command {
        /// The identifier or row as written there.
        name: &'static str,
        /// The command id it names.
        id: u16,
        /// The URL of the file at a pinned commit, with a line anchor.
        url: &'static str,
        /// The date it was read.
        date: &'static str,
    },
    /// A capture from a real device (rule on `observed`): the committed file that holds it.
    Observed {
        /// Path of the committed capture, relative to the repository root.
        capture: &'static str,
    },
}

impl Source {
    /// Whether this source names the same opcode as `opcode` (and, when it carries one, the same
    /// sub-id as `sub`). A Galaxy source carries no sub-id.
    #[must_use]
    pub fn agrees(&self, opcode: u8, sub: Option<u8>) -> bool {
        match *self {
            Source::GalaxyBudsClient { value, .. } => value == u16::from(opcode),
            Source::Gadgetbridge {
                opcode: theirs,
                sub: their_sub,
                ..
            } => theirs == opcode && their_sub.is_none_or(|s| Some(s) == sub),
            Source::DerivedDoc {
                opcode: theirs,
                sub: their_sub,
                ..
            } => theirs == opcode && Some(their_sub) == sub,
            // A 16-bit command id says nothing about an opcode byte: see `agrees_id`.
            Source::Command { .. } => false,
            Source::Observed { capture } => !capture.is_empty(),
        }
    }

    /// Whether this source names the same 16-bit command id. Only [`Source::Command`] and a
    /// capture can.
    #[must_use]
    pub fn agrees_id(&self, id: u16) -> bool {
        match *self {
            Source::Command { id: theirs, .. } => theirs == id,
            Source::Observed { capture } => !capture.is_empty(),
            Source::GalaxyBudsClient { .. }
            | Source::Gadgetbridge { .. }
            | Source::DerivedDoc { .. } => false,
        }
    }

    /// The source's name, for messages.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match *self {
            Source::GalaxyBudsClient { name, .. }
            | Source::Gadgetbridge { name, .. }
            | Source::DerivedDoc { name, .. }
            | Source::Command { name, .. } => name,
            Source::Observed { capture } => capture,
        }
    }
}
