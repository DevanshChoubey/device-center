// The commands are facts from the public projects cited on each entry, read 2026-12-21 (rule H2:
// two sources that do not depend on each other, one of them a real device). The commands never sent
// are from Omega-Destroyer/PairFree `data/jabra/research/gnp_commands.json` (0ebba78), which lists
// what the vendor's app knows. See `docs/jabra-id-audit.md`.

//! The Jabra wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. It takes a request that is on
//! [`SENT`] with exactly a payload this app builds. The guard knows no models: the session sends a
//! model only what its row allows (`models::Access`).

use thiserror::Error;

use super::extra::Extra;
use super::frame::{Kind, assemble};
use super::messages::{
    AUTO_PAUSE, BATTERY, CONFIG, CURVE, CURVE_ON, DEVICE, EVENT_MASK, EVENTS, FIRMWARE, IDENT,
    LEVEL, MODE, NOISE, PRODUCT, STATUS, WEAR, WIND, curve, gains_fit,
};
use crate::wire::Source;

/// A request we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// Whether it asks or changes.
    pub kind: Kind,
    /// The command byte.
    pub command: u8,
    /// The setting byte after it.
    pub setting: u8,
    /// What it does, in our words.
    pub what: &'static str,
    /// Two sources that do not depend on each other; the first saw it on a real device.
    pub sources: [Source; 2],
}

/// A request that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The command byte.
    pub command: u8,
    /// The setting byte after it; `None` for the whole command.
    pub setting: Option<u8>,
    /// What it does.
    pub name: &'static str,
    /// Why not.
    pub why: &'static str,
}

macro_rules! source {
    ($name:literal, $opcode:literal, $sub:literal, $repo:literal, $file:literal, $line:literal, $at:literal) => {
        Source::DerivedDoc {
            name: $name,
            opcode: $opcode,
            sub: $sub,
            url: concat!("https://github.com/", $repo, $file, "#L", $line),
            at: $at,
            date: "2026-12-21",
        }
    };
}

/// A line of Kindleshard's notes: captures of a real Elite 8 Active and its own reads and writes.
macro_rules! elite8 {
    ($name:literal, $opcode:literal, $sub:literal, $line:literal) => {
        source!(
            $name,
            $opcode,
            $sub,
            "Kindleshard/unofficial-jabra-elite-8-active/blob/cb19218d1bf535a738b22f8545177d3b2dba8793/",
            "jabra-protocol-notes.md",
            $line,
            "a real Elite 8 Active, firmware 4.6.0"
        )
    };
}

/// A line of `PairFree`'s notes: the native code and settings files of the vendor's app.
macro_rules! vendor_app {
    ($name:literal, $opcode:literal, $sub:literal, $line:literal) => {
        source!(
            $name,
            $opcode,
            $sub,
            "Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/",
            "docs/jabra/PROTOCOL.md",
            $line,
            "the vendor's app"
        )
    };
}

/// A line of `PairFree`'s settings table: the forms of the vendor's app, per model.
macro_rules! vendor_form {
    ($name:literal, $opcode:literal, $sub:literal, $line:literal, $at:literal) => {
        source!(
            $name,
            $opcode,
            $sub,
            "Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/",
            "docs/jabra/SETTINGS.md",
            $line,
            $at
        )
    };
}

/// A line of `JabraLibre`'s client, written from captures of a real Elite 10.
macro_rules! elite10 {
    ($name:literal, $opcode:literal, $sub:literal, $line:literal) => {
        source!(
            $name,
            $opcode,
            $sub,
            "pLum0/JabraLibre/blob/0abedd6146280c8ca0376a1b955dc0616bee9066/",
            "app/src/main/java/com/plum0/jabralibre/JabraRfcomm.kt",
            $line,
            "a real Elite 10, firmware 4.6.0"
        )
    };
}

/// Every request we send.
pub static SENT: &[Sent] = &[
    Sent {
        kind: Kind::Read,
        command: IDENT,
        setting: PRODUCT,
        what: "ask the product id",
        sources: [
            elite8!("IDENT 11", 0x02, 0x11, "124"),
            vendor_app!("product id 02/11", 0x02, 0x11, "193"),
        ],
    },
    Sent {
        kind: Kind::Read,
        command: IDENT,
        setting: FIRMWARE,
        what: "ask the firmware version",
        sources: [
            elite8!("IDENT 03", 0x02, 0x03, "123"),
            vendor_app!("firmware 02/03", 0x02, 0x03, "193"),
        ],
    },
    Sent {
        kind: Kind::Write,
        command: DEVICE,
        setting: EVENTS,
        what: "ask for events (batteries, link between the earbuds, changed settings)",
        sources: [
            elite8!("event subscription 0d 4c", 0x0D, 0x4C, "251"),
            elite10!("0d4c 00000296", 0x0D, 0x4C, "263"),
        ],
    },
    Sent {
        kind: Kind::Read,
        command: STATUS,
        setting: BATTERY,
        what: "ask the battery levels",
        sources: [
            elite8!("STATUS 02", 0x12, 0x02, "209"),
            elite10!("TOPIC_BATTERY", 0x12, 0x02, "284"),
        ],
    },
    Sent {
        kind: Kind::Read,
        command: CONFIG,
        setting: NOISE,
        what: "ask the noise mode, or the HearThrough level",
        sources: [
            elite8!("Read current mode", 0x13, 0xBE, "132"),
            elite10!("TOPIC_MODE", 0x13, 0xBE, "278"),
        ],
    },
    Sent {
        kind: Kind::Write,
        command: CONFIG,
        setting: NOISE,
        what: "change the noise mode, or the HearThrough level",
        sources: [
            elite8!("Set mode", 0x13, 0xBE, "133"),
            elite10!("setMode", 0x13, 0xBE, "271"),
        ],
    },
    Sent {
        kind: Kind::Read,
        command: CONFIG,
        setting: CURVE,
        what: "ask the equalizer curve",
        sources: [
            elite8!("READ 13 7d 00", 0x13, 0x7D, "165"),
            vendor_app!("13/7D", 0x13, 0x7D, "90"),
        ],
    },
    Sent {
        kind: Kind::Write,
        command: CONFIG,
        setting: CURVE,
        what: "change the equalizer curve",
        sources: [
            elite8!("WRITE 13 7d", 0x13, 0x7D, "166"),
            vendor_app!("7D count parameter master_gain", 0x13, 0x7D, "95"),
        ],
    },
    Sent {
        kind: Kind::Write,
        command: CONFIG,
        setting: CURVE_ON,
        what: "turn the equalizer on",
        sources: [
            elite8!("WRITE 13 7e 01", 0x13, 0x7E, "164"),
            vendor_app!("enable byte 13/7E", 0x13, 0x7E, "210"),
        ],
    },
    Sent {
        kind: Kind::Read,
        command: CONFIG,
        setting: WEAR,
        what: "ask in-ear detection",
        sources: [
            elite8!("In-ear detection 13 92", 0x13, 0x92, "272"),
            vendor_form!(
                "Head_detection",
                0x13,
                0x92,
                "81",
                "the vendor's app, Elite 8 Active"
            ),
        ],
    },
    Sent {
        kind: Kind::Read,
        command: CONFIG,
        setting: AUTO_PAUSE,
        what: "ask whether music pauses when an earbud is taken out",
        sources: [
            elite8!("Auto-pause music 8e", 0x13, 0x8E, "339-346"),
            vendor_form!(
                "Auto_pause_resume_music",
                0x13,
                0x8E,
                "56",
                "the vendor's app, Elite 8 Active"
            ),
        ],
    },
    Sent {
        kind: Kind::Write,
        command: CONFIG,
        setting: AUTO_PAUSE,
        what: "change whether music pauses when an earbud is taken out",
        sources: [
            elite8!("Auto-pause music 8e", 0x13, 0x8E, "339-346"),
            vendor_form!(
                "Auto_pause_resume_music",
                0x13,
                0x8E,
                "56",
                "the vendor's app, Elite 8 Active"
            ),
        ],
    },
    // The settings form of the vendor's app has another address for this one (08); on a real pair the app itself wrote it to 04, which decides
    // (`docs/jabra-id-audit.md`, "Frames").
    Sent {
        kind: Kind::Write,
        command: CONFIG,
        setting: WEAR,
        what: "change in-ear detection",
        sources: [
            elite8!("In-ear detection, write 13 92 VV", 0x13, 0x92, "272-280"),
            vendor_form!(
                "Head_detection",
                0x13,
                0x92,
                "81",
                "the vendor's app, Elite 8 Active"
            ),
        ],
    },
    // The form of the first Elite 8 Active is older than this setting; that of its successor has it. The app wrote it to a real first one.
    Sent {
        kind: Kind::Read,
        command: CONFIG,
        setting: WIND,
        what: "ask whether wind noise is reduced",
        sources: [
            elite8!("Reduce wind, read 13 ef 00", 0x13, 0xEF, "259-264"),
            vendor_form!(
                "wind_noise_reduction",
                0x13,
                0xEF,
                "209",
                "the vendor's app, Elite 8 Active Gen 2"
            ),
        ],
    },
    Sent {
        kind: Kind::Write,
        command: CONFIG,
        setting: WIND,
        what: "change whether wind noise is reduced",
        sources: [
            elite8!("Reduce wind, write 13 ef 00 VV", 0x13, 0xEF, "259-264"),
            vendor_form!(
                "wind_noise_reduction",
                0x13,
                0xEF,
                "209",
                "the vendor's app, Elite 8 Active Gen 2"
            ),
        ],
    },
];

const fn all(command: u8, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent {
        command,
        setting: None,
        name,
        why,
    }
}

const fn never(command: u8, setting: u8, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent {
        command,
        setting: Some(setting),
        name,
        why,
    }
}

const FIRMWARE_WHY: &str = "can leave the earbuds unusable";
const TEST_WHY: &str = "a factory test, not a setting";
const PAIRING_WHY: &str = "changes the earbuds' connections or deletes a pairing";
const RESET_WHY: &str = "deletes settings on the earbuds";

/// Every request we know and must never send, whether it asks or changes.
pub static NEVER_SENT: &[NeverSent] = &[
    all(0x03, "file access", FIRMWARE_WHY),
    all(
        0x04,
        "hardware tests (tones, radio, memory, reset)",
        TEST_WHY,
    ),
    all(0x06, "debug data", TEST_WHY),
    all(0x07, "firmware update", FIRMWARE_WHY),
    all(
        0x0C,
        "production tests (power off, pairing reset)",
        TEST_WHY,
    ),
    all(0x0F, "firmware update blocks", FIRMWARE_WHY),
    all(0x10, "factory setup", TEST_WHY),
    all(0x17, "automatic tests", TEST_WHY),
    all(0x19, "flash memory", FIRMWARE_WHY),
    never(
        0x02,
        0x17,
        "rename",
        "the name is how this app knows the model",
    ),
    never(0x0B, 0x00, "debug", TEST_WHY),
    never(0x0D, 0x05, "disconnect", PAIRING_WHY),
    never(0x0D, 0x0E, "pairing mode", PAIRING_WHY),
    never(
        0x0D,
        0x11,
        "configuration mode",
        "the earbuds leave their normal work until it ends",
    ),
    never(0x0D, 0x12, "end of configuration mode", "belongs to 0D/11"),
    never(0x0D, 0x13, "factory reset", RESET_WHY),
    never(0x0D, 0x17, "factory reset without restart", RESET_WHY),
    never(0x0D, 0x25, "disconnect a device", PAIRING_WHY),
    never(
        0x0D,
        0x28,
        "list of paired devices",
        "holds other people's addresses",
    ),
    never(0x0D, 0x2A, "delete a paired device", PAIRING_WHY),
    never(0x0D, 0x30, "pair with an address", PAIRING_WHY),
    never(0x0D, 0x33, "change a paired device", PAIRING_WHY),
    never(0x0D, 0x59, "play a tone", TEST_WHY),
    never(0x0D, 0x69, "firmware update mode", FIRMWARE_WHY),
    never(0x0D, 0x6C, "delete every pairing", PAIRING_WHY),
    never(0x0D, 0x70, "power mode", "can turn the earbuds off"),
    never(0x12, 0x22, "remove a paired device", PAIRING_WHY),
    never(0x13, 0x08, "voice language", "needs configuration mode"),
    never(0x13, 0x11, "factory reset", RESET_WHY),
    never(0x13, 0x1F, "test sequence", TEST_WHY),
    never(
        0x13,
        0x56,
        "rename",
        "the name is how this app knows the model",
    ),
    never(
        0x13,
        0x9A,
        "button layout",
        "one source only for these models",
    ),
    never(0x13, 0xAE, "debug", TEST_WHY),
    never(0x13, 0xD5, "debug features", TEST_WHY),
    never(0x15, 0x37, "delete every pairing", PAIRING_WHY),
];

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The request is on [`NEVER_SENT`].
    #[error("{0} is never sent")]
    NeverSent(&'static str),
    /// The request is not on [`SENT`].
    #[error("request {0:#04x} {1:#04x} is not one this app sends")]
    NotListed(u8, u8),
    /// The payload is not one this app builds for the request.
    #[error("payload of request {0:#04x} {1:#04x} is not one this app sends")]
    Payload(u8, u8),
}

/// The frame of a request, if it may be sent. `payload` starts with the setting byte.
///
/// # Errors
/// [`Refusal`] for anything that is not a request we send.
pub fn encode(sequence: u8, kind: Kind, command: u8, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
    let setting = payload.first().copied();
    if let Some(never) = NEVER_SENT
        .iter()
        .find(|n| n.command == command && (n.setting.is_none() || n.setting == setting))
    {
        return Err(Refusal::NeverSent(never.name));
    }
    let shown = setting.unwrap_or_default();
    let extra = setting.filter(|_| command == CONFIG).and_then(Extra::of);
    let extra = extra.filter(|_| matches!(kind, Kind::Read | Kind::Write));
    let listed = SENT
        .iter()
        .any(|s| s.kind == kind && s.command == command && Some(s.setting) == setting);
    if !listed && extra.is_none() {
        return Err(Refusal::NotListed(command, shown));
    }
    if !extra.map_or_else(
        || may_carry(kind, command, payload),
        |extra| extra_may_carry(extra, kind, payload),
    ) {
        return Err(Refusal::Payload(command, shown));
    }
    assemble(sequence, kind, command, payload).ok_or(Refusal::Payload(command, shown))
}

/// Whether this asks for `extra`, or sets it to one of its values. What each rests on is beside it
/// ([`Extra::rests_on`]).
fn extra_may_carry(extra: Extra, kind: Kind, payload: &[u8]) -> bool {
    match kind {
        Kind::Read => payload.len() == 1,
        Kind::Write => {
            let kept = payload.get(1..).unwrap_or_default();
            (0..extra.places()).any(|place| extra.change(place, kept).as_deref() == Some(payload))
        }
        Kind::Event | Kind::Reply => false,
    }
}

/// The gains in the bands of a curve that is written: each band is its centre, gain and width.
fn gains_of(bands: &[u8]) -> Option<[i16; 5]> {
    let (bands, []) = bands.as_chunks::<6>() else {
        return None;
    };
    let gains = bands
        .iter()
        .map(|[_, _, high, low, _, _]| i16::from_be_bytes([*high, *low]));
    gains.collect::<Vec<_>>().try_into().ok()
}

/// Whether this is a payload this app builds.
fn may_carry(kind: Kind, command: u8, payload: &[u8]) -> bool {
    match (kind, command, payload) {
        (Kind::Read, IDENT, [PRODUCT | FIRMWARE])
        | (Kind::Read, STATUS, [BATTERY])
        | (Kind::Read, CONFIG, [NOISE, MODE | LEVEL] | [CURVE | WIND, 0] | [WEAR | AUTO_PAUSE])
        | (
            Kind::Write,
            CONFIG,
            [NOISE, MODE, 1 | 2 | 4]
            | [NOISE, LEVEL, 0..=4]
            | [CURVE_ON, 1]
            | [AUTO_PAUSE | WIND, 0, 0 | 1]
            | [WEAR, 0 | 1],
        ) => true,
        (Kind::Write, DEVICE, [EVENTS, mask @ ..]) => mask == EVENT_MASK,
        // The bands of these earbuds, with gains inside the limits.
        (Kind::Write, CONFIG, [CURVE, _, _, _, _, bands @ ..]) => {
            let gains = gains_of(bands);
            gains.is_some_and(|g| gains_fit(g) && curve(g) == payload)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::super::messages::EqPreset;
    use super::*;

    const KINDS: [Kind; 4] = [Kind::Event, Kind::Read, Kind::Write, Kind::Reply];

    // Rule H2.
    #[test]
    fn every_sent_id_has_two_sources_that_agree() {
        for s in SENT {
            for source in s.sources {
                assert!(source.agrees(s.command, Some(s.setting)), "{}", s.what);
                let Source::DerivedDoc { url, date, .. } = source else {
                    panic!("{} has no pinned source", s.what);
                };
                assert!(url.contains("/blob/") && url.contains("#L"));
                assert_eq!(date, "2026-12-21");
            }
            let [
                Source::DerivedDoc { url: a, .. },
                Source::DerivedDoc { url: b, .. },
            ] = s.sources
            else {
                panic!("{} has no pinned source", s.what);
            };
            assert!(a.contains("Kindleshard/") && !b.contains("Kindleshard/"));
        }
    }

    // Typed out, so a change to the lists cannot move with the test. What each one was seen to do:
    // docs/jabra-id-audit.md.
    #[test]
    fn only_these_short_payloads_pass() {
        let mut passed = Vec::new();
        for kind in KINDS {
            for command in 0..=u8::MAX {
                assert!(encode(1, kind, command, &[]).is_err());
                for a in 0..=u8::MAX {
                    if encode(1, kind, command, &[a]).is_ok() {
                        passed.push((kind, command, vec![a]));
                    }
                    for b in 0..=u8::MAX {
                        if encode(1, kind, command, &[a, b]).is_ok() {
                            passed.push((kind, command, vec![a, b]));
                        }
                    }
                }
            }
        }
        assert_eq!(
            passed,
            [
                (Kind::Read, 0x02, vec![0x03]),
                (Kind::Read, 0x02, vec![0x11]),
                (Kind::Read, 0x12, vec![0x02]),
                (Kind::Read, 0x13, vec![0x15]),
                (Kind::Read, 0x13, vec![0x1E]),
                (Kind::Read, 0x13, vec![0x3A]),
                (Kind::Read, 0x13, vec![0x76]),
                (Kind::Read, 0x13, vec![0x7C]),
                (Kind::Read, 0x13, vec![0x7D, 0x00]),
                (Kind::Read, 0x13, vec![0x8E]),
                (Kind::Read, 0x13, vec![0x8F]),
                (Kind::Read, 0x13, vec![0x90]),
                (Kind::Read, 0x13, vec![0x91]),
                (Kind::Read, 0x13, vec![0x92]),
                (Kind::Read, 0x13, vec![0xBE, 0x01]),
                (Kind::Read, 0x13, vec![0xBE, 0x02]),
                (Kind::Read, 0x13, vec![0xBF]),
                (Kind::Read, 0x13, vec![0xEF, 0x00]),
                (Kind::Read, 0x13, vec![0xF0]),
                (Kind::Read, 0x13, vec![0xF1]),
                (Kind::Write, 0x13, vec![0x15, 0x00]),
                (Kind::Write, 0x13, vec![0x15, 0x01]),
                (Kind::Write, 0x13, vec![0x15, 0x02]),
                (Kind::Write, 0x13, vec![0x1E, 0x00]),
                (Kind::Write, 0x13, vec![0x1E, 0x14]),
                (Kind::Write, 0x13, vec![0x3A, 0x00]),
                (Kind::Write, 0x13, vec![0x3A, 0x01]),
                (Kind::Write, 0x13, vec![0x3A, 0x02]),
                (Kind::Write, 0x13, vec![0x76, 0x01]),
                (Kind::Write, 0x13, vec![0x76, 0x02]),
                (Kind::Write, 0x13, vec![0x7E, 0x01]),
                (Kind::Write, 0x13, vec![0x90, 0x00]),
                (Kind::Write, 0x13, vec![0x90, 0x03]),
                (Kind::Write, 0x13, vec![0x90, 0x06]),
                (Kind::Write, 0x13, vec![0x90, 0x0C]),
                (Kind::Write, 0x13, vec![0x90, 0x18]),
                (Kind::Write, 0x13, vec![0x92, 0x00]),
                (Kind::Write, 0x13, vec![0x92, 0x01]),
                (Kind::Write, 0x13, vec![0xF0, 0x00]),
                (Kind::Write, 0x13, vec![0xF0, 0x01]),
                (Kind::Write, 0x13, vec![0xF1, 0x00]),
                (Kind::Write, 0x13, vec![0xF1, 0x01]),
            ]
        );
    }

    #[test]
    fn longer_changes_pass_only_as_listed() {
        let write = |command, payload: &[u8]| encode(1, Kind::Write, command, payload);
        let mut passed = Vec::new();
        for control in 0..=u8::MAX {
            for value in 0..=u8::MAX {
                if write(CONFIG, &[NOISE, control, value]).is_ok() {
                    passed.push((control, value));
                }
            }
        }
        assert_eq!(
            passed,
            [
                (1, 1),
                (1, 2),
                (1, 4),
                (2, 0),
                (2, 1),
                (2, 2),
                (2, 3),
                (2, 4)
            ]
        );
        // the pause has a byte of 0 before the value
        for (slot, value) in [(0, 2), (1, 0), (1, 1)] {
            assert!(write(CONFIG, &[0x8E, slot, value]).is_err());
        }
        assert!(write(CONFIG, &[0x8E, 1]).is_err());
        assert!(write(CONFIG, &[0x8E, 0, 0]).is_ok());
        assert!(write(CONFIG, &[0x8E, 0, 1]).is_ok());
        // wind has that byte too, and in-ear detection has none
        for payload in [&[0xEF, 0, 0][..], &[0xEF, 0, 1], &[0x92, 0], &[0x92, 1]] {
            assert!(write(CONFIG, payload).is_ok(), "{payload:02x?}");
        }
        for payload in [
            &[0xEF, 0, 2][..],
            &[0xEF, 1, 1],
            &[0xEF, 1],
            &[0x92, 2],
            &[0x92, 0, 1],
        ] {
            assert!(write(CONFIG, payload).is_err(), "{payload:02x?}");
        }
        // Auto-answer, sidetone and the sleep timer were on no list until 2026-12-28. The vendor's app was recorded writing them
        // to a real pair (`Extra`), in another form than this, which stays refused.
        for setting in [0x91, 0x90] {
            assert!(write(CONFIG, &[setting, 0, 1]).is_err());
        }
        assert!(write(CONFIG, &[0x8F, 1, 1]).is_err());
        assert!(
            write(CONFIG, &[0x7C, 0, 1]).is_err(),
            "a level the app has not"
        );
        assert!(write(DEVICE, &[EVENTS, 0, 0, 2, 0x96]).is_ok());
        assert!(write(DEVICE, &[EVENTS, 0xFF, 0xFF, 0xFF, 0xFF]).is_err());
        for preset in EqPreset::ALL {
            let mut payload = curve(preset.gains());
            assert!(write(CONFIG, &payload).is_ok());
            // Another gain in the first band.
            payload[7] = 0x7F;
            assert_eq!(
                write(CONFIG, &payload),
                Err(Refusal::Payload(CONFIG, CURVE))
            );
        }
    }

    // `GAIN_LIMITS`: nothing beyond the limit of a band.
    #[test]
    fn own_gains_pass_only_inside_the_limits() {
        let write = |payload: &[u8]| encode(1, Kind::Write, CONFIG, payload);
        for (band, limit) in (0..).zip(super::super::messages::GAIN_LIMITS) {
            let mut gains = [0_i16; 5];
            for (gain, fits) in [
                (limit, true),
                (-limit, true),
                (limit + 1, false),
                (-limit - 1, false),
            ] {
                gains[band] = gain;
                assert_eq!(write(&curve(gains)).is_ok(), fits, "{band} {gain}");
            }
        }
    }

    #[test]
    fn dangerous_requests_are_refused_by_name() {
        for kind in KINDS {
            for (command, payload, name) in [
                (0x0D, &[0x13][..], "factory reset"),
                (0x0D, &[0x6C], "delete every pairing"),
                (0x0F, &[0x02, 1, 2], "firmware update blocks"),
                (0x07, &[], "firmware update"),
                (0x13, &[0x56, 0x41], "rename"),
            ] {
                assert_eq!(
                    encode(1, kind, command, payload),
                    Err(Refusal::NeverSent(name))
                );
            }
        }
        for n in NEVER_SENT {
            assert!(
                !SENT
                    .iter()
                    .any(|s| s.command == n.command && n.setting.is_none_or(|x| x == s.setting)),
                "{} is on both lists",
                n.name
            );
        }
    }
}
