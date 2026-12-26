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

/// What a setting of a model rests on: something official, two separate sources where nothing
/// official exists, or a run on a real device of the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// The maker's own app, its data files, documents, published source code or firmware.
    Official {
        /// The app or document, with its version where the reading gives one.
        app: &'static str,
        /// The place in it: a file, table, class or constant.
        place: &'static str,
        /// The public reading of it, or the data file itself.
        read_in: Source,
    },
    /// Two sources that do not take it from each other.
    Separate([Source; 2]),
    /// Seen working on a real device of this model.
    Seen(Source),
}

impl Basis {
    /// What is missing for this to count for the command `id`, or `None` when it counts. Whether the
    /// sources are really separate is for the audit to say; this checks that they are two repositories.
    #[must_use]
    pub fn lacks(&self, id: u16) -> Option<&'static str> {
        match self {
            Basis::Official { app, place, .. }
                if app.trim().is_empty() || place.trim().is_empty() =>
            {
                Some("an official source needs the app and the place in it")
            }
            Basis::Official { read_in, .. } if !read_in.is_pinned(id) => {
                Some("a public reading of the official source, at a commit, for this command")
            }
            Basis::Separate([one, other]) if !one.is_pinned(id) || !other.is_pinned(id) => {
                Some("two sources, each at a commit, for this command")
            }
            Basis::Separate([one, other]) if one.repository() == other.repository() => {
                Some("two sources that are not the same project")
            }
            Basis::Seen(run) if !run.is_pinned(id) => {
                Some("the run on a real device, at a commit, for this command")
            }
            Basis::Official { .. } | Basis::Separate(_) | Basis::Seen(_) => None,
        }
    }
}

impl Source {
    /// Whether it has a name and gives the command `id` at a commit and on a date.
    fn is_pinned(&self, id: u16) -> bool {
        match self {
            Source::Command {
                name, url, date, ..
            } => !name.is_empty() && at_a_commit(url) && !date.is_empty() && self.agrees_id(id),
            Source::Observed { .. } => self.agrees_id(id),
            Source::GalaxyBudsClient { .. }
            | Source::Gadgetbridge { .. }
            | Source::DerivedDoc { .. } => false,
        }
    }

    /// The project it is from: the start of its URL.
    fn repository(&self) -> &'static str {
        match *self {
            Source::Command { url, .. } | Source::DerivedDoc { url, .. } => {
                url.split("/blob/").next().unwrap_or(url)
            }
            Source::Observed { capture } => capture,
            Source::GalaxyBudsClient { .. } => "GalaxyBudsClient",
            Source::Gadgetbridge { .. } => "Gadgetbridge",
        }
    }
}

/// Whether a URL names a file at a commit id, not at a branch or a tag, which move.
/// A repository with SHA-256 ids has 64 digits.
fn at_a_commit(url: &str) -> bool {
    let Some((commit, file)) = url
        .split_once("/blob/")
        .and_then(|(_, rest)| rest.split_once('/'))
    else {
        return false;
    };
    matches!(commit.len(), 7..=40 | 64)
        && commit.bytes().all(|b| b.is_ascii_hexdigit())
        && !file.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(url: &'static str) -> Source {
        Source::Command {
            name: "a command",
            id: 0x2B04,
            url,
            date: "2026-12-25",
        }
    }

    // The owner's rule of 2026-12-25: one official source, or two separate ones. Neither fails.
    #[test]
    fn a_setting_needs_something_official_two_separate_sources_or_a_run() {
        let one = at("https://github.com/a/one/blob/0123456/app.json#L1");
        let other = at("https://github.com/b/two/blob/0123456/notes.md#L2");
        let official = |app, place, read_in| Basis::Official {
            app,
            place,
            read_in,
        };
        assert_eq!(official("App 1.0", "models.json", one).lacks(0x2B04), None);
        assert_eq!(Basis::Separate([one, other]).lacks(0x2B04), None);
        assert_eq!(Basis::Seen(one).lacks(0x2B04), None);
        let sha256 = at(
            "https://github.com/a/one/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/a.py",
        );
        assert_eq!(Basis::Seen(sha256).lacks(0x2B04), None);
        for basis in [
            official("", "models.json", one),
            official("App 1.0", " ", one),
            Basis::Seen(at("https://github.com/a/one")),
            // A branch or a tag moves; a commit id has 7 to 40 hex digits, or 64 with SHA-256.
            Basis::Seen(at("https://github.com/a/one/blob/main/app.json#L1")),
            Basis::Seen(at("https://github.com/a/one/blob/v1.2.3/app.json#L1")),
            Basis::Seen(at("https://github.com/a/one/blob/abc123/app.json#L1")),
            Basis::Seen(at("https://github.com/a/one/blob/0123456")),
            Basis::Seen(at(
                "https://github.com/a/one/blob/0123456789012345678901234567890123456789a/b.md",
            )),
            official("App 1.0", "models.json", at("https://github.com/a/one")),
            Basis::Separate([one, one]),
            Basis::Separate([one, at("https://github.com/a/one/blob/0123456/b.md#L9")]),
        ] {
            assert!(basis.lacks(0x2B04).is_some(), "{basis:?}");
        }
        assert!(Basis::Separate([one, other]).lacks(0x2B05).is_some());
    }
}
