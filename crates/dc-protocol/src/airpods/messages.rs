// Packet layouts from BudsLink (https://github.com/maniacx/BudsLink), airpods/airpodsConfig.js
// (:67-234) and airpods/airpodsSocket.js (:75-213), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. BudsLink credits them to MagicPodsCore and librepods,
// which are the second sources: steam3d/MagicPodsCore (GPL-3.0) at commit
// 31714b419cd9b93368105d0dfb27f4b321a25818 and librepods-org/librepods (GPL-3.0) `docs/AAP
// Definitions.md` at commit 89356c08cea3db0b6b54792d9329d09a87cc85fa, read 2026-12-05; see
// `docs/airpods-id-audit.md`. The ear detection report is from those two and from captures of real
// earbuds in andrewkomkov/GreenPods (MIT) `docs/protocol-research.md` and d4rken-org/capod (GPL-3.0),
// commits in the audit, read 2026-12-21. Only numbers and layouts are taken; the code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The packets of the Apple accessory protocol this app sends and reads. One L2CAP packet is one
//! message; there is no length field and no checksum.

use super::guard::{Refusal, encode};
use super::tune::{Tune, TuneKind};

/// The header of every packet but the handshake.
pub(super) const HEADER: [u8; 4] = [0x04, 0x00, 0x04, 0x00];
/// The opcode of a battery report.
const BATTERY: u8 = 0x04;
/// The opcode of an ear detection report.
const EAR_DETECTION: u8 = 0x06;
/// The opcode of a setting, sent or reported.
pub(super) const SETTING: u8 = 0x09;
/// The setting number of noise control.
pub(super) const NOISE_CONTROL: u8 = 0x0D;
/// The setting number of conversational awareness.
const CONVERSATIONAL_AWARENESS: u8 = 0x28;

/// A request this app sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Opens the session; the device answers nothing else before it.
    Handshake,
    /// Asks for every report: the device sends its current state, then each change.
    Notifications,
    /// Changes the noise control mode.
    SetNoiseControl(NoiseMode),
    /// Changes one of the settings reported when the link opens.
    SetTune(Tune),
}

impl Request {
    /// The packet, from the wire guard.
    ///
    /// # Errors
    /// [`Refusal`] when the guard does not allow it.
    pub fn encode(self) -> Result<Vec<u8>, Refusal> {
        encode(self)
    }
}

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// No noise control.
    Off,
    /// Noise cancelling.
    NoiseCancelling,
    /// Transparency.
    Transparency,
    /// Adaptive: read, never set by this app.
    Adaptive,
}

impl NoiseMode {
    /// The mode number on the wire.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::Off => 0x01,
            Self::NoiseCancelling => 0x02,
            Self::Transparency => 0x03,
            Self::Adaptive => 0x04,
        }
    }

    const fn of(raw: u8) -> Raw<Self> {
        match raw {
            0x01 => Ok(Self::Off),
            0x02 => Ok(Self::NoiseCancelling),
            0x03 => Ok(Self::Transparency),
            0x04 => Ok(Self::Adaptive),
            _ => Err(raw),
        }
    }
}

/// A value that may not be one we know.
pub type Raw<T> = Result<T, u8>;

/// Where one earbud is.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Placement {
    /// In the ear.
    InEar,
    /// Out of the ear and out of the case.
    OutOfEar,
    /// In the case.
    InCase,
    /// Not connected, as in a closed case.
    NotConnected,
}

impl Placement {
    const fn of(raw: u8) -> Raw<Self> {
        match raw {
            0x00 => Ok(Self::InEar),
            0x01 => Ok(Self::OutOfEar),
            0x02 => Ok(Self::InCase),
            0x03 => Ok(Self::NotConnected),
            _ => Err(raw),
        }
    }
}

/// Which part a battery belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Component {
    /// The one battery of headphones or a neckband.
    Single,
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
    /// The case.
    Case,
}

/// The level of one battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// A percentage, 0 to 100.
    Percent(u8),
    /// The device has no level for it: the part is not connected (status `04`, or level `FF`).
    NotReported,
    /// Not a percentage.
    Invalid(u8),
}

/// Whether one battery charges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charging {
    /// It charges (`01`).
    Yes,
    /// It does not (`02`).
    No,
    /// The device does not say (`00`, or the part is not connected), or the sources disagree on what
    /// it says (`05`).
    Unknown,
    /// A status we do not know.
    Invalid(u8),
}

/// One battery of a battery report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Which part.
    pub component: Raw<Component>,
    /// Its level.
    pub level: Level,
    /// Whether it charges.
    pub charging: Charging,
}

/// A message from the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The device took the handshake.
    HandshakeAck,
    /// The batteries; `Err` with the packet length when the cells do not add up.
    Battery(Result<Vec<Cell>, usize>),
    /// The noise control mode, after a change or when reports were asked for.
    NoiseControl(Raw<NoiseMode>),
    /// Whether conversational awareness is on. It is sent once, when reports are asked for.
    ConversationalAwareness(Raw<bool>),
    /// Where the two earbuds are, sent on every change. The first is the one in the primary role, not
    /// the left or the right one: the role moves between the earbuds.
    EarDetection([Raw<Placement>; 2]),
    /// One of the settings of [`super::tune`], reported when the link opens.
    Tune(TuneKind, Raw<Tune>),
    /// Anything else. The packet is never kept: some (`1D`) carry serial numbers.
    Other,
}

/// What `packet` says.
#[must_use]
pub fn decode(packet: &[u8]) -> Message {
    match packet {
        [0x01, 0x00, 0x04, 0x00, ..] => Message::HandshakeAck,
        [0x04, 0x00, 0x04, 0x00, BATTERY, 0x00, count, cells @ ..] => {
            Message::Battery(battery(*count, cells).ok_or(packet.len()))
        }
        [
            0x04,
            0x00,
            0x04,
            0x00,
            EAR_DETECTION,
            0x00,
            primary,
            secondary,
        ] => Message::EarDetection([Placement::of(*primary), Placement::of(*secondary)]),
        [
            0x04,
            0x00,
            0x04,
            0x00,
            SETTING,
            0x00,
            NOISE_CONTROL,
            raw,
            0x00,
            0x00,
            0x00,
        ] => Message::NoiseControl(NoiseMode::of(*raw)),
        [
            0x04,
            0x00,
            0x04,
            0x00,
            SETTING,
            0x00,
            CONVERSATIONAL_AWARENESS,
            raw,
            0x00,
            0x00,
            0x00,
        ] => Message::ConversationalAwareness(match raw {
            0x01 => Ok(true),
            0x02 => Ok(false),
            _ => Err(*raw),
        }),
        [
            0x04,
            0x00,
            0x04,
            0x00,
            SETTING,
            0x00,
            id,
            raw,
            0x00,
            0x00,
            0x00,
        ] => TuneKind::from_id(*id).map_or(Message::Other, |kind| {
            Message::Tune(kind, Tune::of(kind, *raw))
        }),
        _ => Message::Other,
    }
}

/// The cells of a battery report: one to three of `[component, 01, level, status, 01]`, and
/// nothing after them.
fn battery(count: u8, cells: &[u8]) -> Option<Vec<Cell>> {
    let count = usize::from(count);
    if !(1..=3).contains(&count) || cells.len() != count.checked_mul(5)? {
        return None;
    }
    let (cells, rest) = cells.as_chunks::<5>();
    if !rest.is_empty() {
        return None;
    }
    cells
        .iter()
        .map(|c| match c {
            [component, 0x01, level, status, 0x01] => Some(cell(*component, *level, *status)),
            _ => None,
        })
        .collect()
}

const fn cell(component: u8, level: u8, status: u8) -> Cell {
    let component = match component {
        0x01 => Ok(Component::Single),
        0x02 => Ok(Component::Right),
        0x04 => Ok(Component::Left),
        0x08 => Ok(Component::Case),
        _ => Err(component),
    };
    if status == 0x04 || level == 0xFF {
        return Cell {
            component,
            level: Level::NotReported,
            charging: Charging::Unknown,
        };
    }
    Cell {
        component,
        level: if level <= 100 {
            Level::Percent(level)
        } else {
            Level::Invalid(level)
        },
        charging: match status {
            // 05: "optimized charging" in capod, but a recording shows the level falling under it.
            0x00 | 0x05 => Charging::Unknown,
            0x01 => Charging::Yes,
            0x02 => Charging::No,
            _ => Charging::Invalid(status),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    // derived-doc: librepods docs/AAP Definitions.md L71 (an AirPods Pro 2 battery report). That
    // document's own byte table names the first cell left, against its component table (L56-L58)
    // and MagicPodsCore AapBatteryType.h:12-13; `02` is the right earbud here.
    #[test]
    fn a_battery_report_of_three_cells() {
        let m = decode(&hex(
            "04 00 04 00 04 00 03 02 01 64 02 01 04 01 63 01 01 08 01 11 02 01",
        ));
        let cells = vec![
            Cell {
                component: Ok(Component::Right),
                level: Level::Percent(100),
                charging: Charging::No,
            },
            Cell {
                component: Ok(Component::Left),
                level: Level::Percent(99),
                charging: Charging::Yes,
            },
            Cell {
                component: Ok(Component::Case),
                level: Level::Percent(17),
                charging: Charging::No,
            },
        ];
        assert_eq!(m, Message::Battery(Ok(cells)));
    }

    #[test]
    fn a_part_not_connected_has_no_level() {
        let m = decode(&hex("04 00 04 00 04 00 02 01 01 ff 04 01 08 01 32 04 01"));
        let Message::Battery(Ok(cells)) = m else {
            panic!("{m:?}")
        };
        assert_eq!(cells[0].level, Level::NotReported);
        assert_eq!(cells[1].level, Level::NotReported);
        assert_eq!(cells[0].component, Ok(Component::Single));
    }

    #[test]
    fn levels_and_statuses_we_do_not_know_are_invalid() {
        let m = decode(&hex("04 00 04 00 04 00 01 01 01 7f 03 01"));
        let Message::Battery(Ok(cells)) = m else {
            panic!("{m:?}")
        };
        assert_eq!(cells[0].level, Level::Invalid(0x7F));
        assert_eq!(cells[0].charging, Charging::Invalid(3));
        let m = decode(&hex("04 00 04 00 04 00 01 10 01 32 00 01"));
        assert!(
            matches!(m, Message::Battery(Ok(c)) if c[0].component == Err(0x10)
            && c[0].charging == Charging::Unknown)
        );
    }

    #[test]
    fn a_battery_report_that_does_not_add_up_is_an_error() {
        for bad in [
            "04 00 04 00 04 00 00",
            "04 00 04 00 04 00 04 01 01 32 02 01",
            "04 00 04 00 04 00 01 01 01 32 02",
            "04 00 04 00 04 00 01 01 01 32 02 01 00",
            "04 00 04 00 04 00 01 01 00 32 02 01",
        ] {
            let p = hex(bad);
            assert_eq!(decode(&p), Message::Battery(Err(p.len())), "{bad}");
        }
    }

    // derived-doc: librepods docs/AAP Definitions.md L98-L106, MagicPodsCore AapAncMode.h:14-17.
    #[test]
    fn noise_control_and_conversational_awareness() {
        assert_eq!(
            decode(&hex("04 00 04 00 09 00 0d 03 00 00 00")),
            Message::NoiseControl(Ok(NoiseMode::Transparency))
        );
        assert_eq!(
            decode(&hex("04 00 04 00 09 00 0d 05 00 00 00")),
            Message::NoiseControl(Err(5))
        );
        // librepods docs/AAP Definitions.md L154
        assert_eq!(
            decode(&hex("04 00 04 00 09 00 28 01 00 00 00")),
            Message::ConversationalAwareness(Ok(true))
        );
        assert_eq!(
            decode(&hex("04 00 04 00 09 00 28 02 00 00 00")),
            Message::ConversationalAwareness(Ok(false))
        );
        // Another length is not the setting.
        assert_eq!(
            decode(&hex("04 00 04 00 09 00 0d 03 00 00")),
            Message::Other
        );
    }

    // derived-doc: librepods docs/control_commands.md L134-L148; MagicPodsCore AapCmdSettings.h.
    #[test]
    fn the_settings_reported_when_the_link_opens() {
        use super::super::tune::SwipeLength;
        for (packet, kind, value) in [
            (
                "04 00 04 00 09 00 26 01 00 00 00",
                TuneKind::PersonalizedVolume,
                Ok(Tune::PersonalizedVolume(true)),
            ),
            (
                "04 00 04 00 09 00 25 02 00 00 00",
                TuneKind::VolumeSwipe,
                Ok(Tune::VolumeSwipe(false)),
            ),
            (
                "04 00 04 00 09 00 23 00 00 00 00",
                TuneKind::VolumeSwipeLength,
                Ok(Tune::VolumeSwipeLength(SwipeLength::Default)),
            ),
            (
                "04 00 04 00 09 00 23 07 00 00 00",
                TuneKind::VolumeSwipeLength,
                Err(7),
            ),
        ] {
            assert_eq!(decode(&hex(packet)), Message::Tune(kind, value), "{packet}");
        }
        // A setting that is not one of them.
        assert_eq!(
            decode(&hex("04 00 04 00 09 00 1b 01 00 00 00")),
            Message::Other
        );
    }

    #[test]
    fn the_handshake_answer_and_everything_else() {
        assert_eq!(decode(&hex("01 00 04 00")), Message::HandshakeAck);
        assert_eq!(decode(&hex("04 00 04 00 1d 00 41 00")), Message::Other);
        // An ear detection report of another length is not one.
        assert_eq!(decode(&hex("04 00 04 00 06 00 00")), Message::Other);
        assert_eq!(decode(&hex("04 00 04 00 06 00 00 01 00")), Message::Other);
        assert_eq!(decode(&[]), Message::Other);
    }

    // provenance: observed (upstream captures of real earbuds): 00 01, 01 00 and 00 00 from AirPods
    // Pro 3 in GreenPods docs/protocol-research.md:1030-1063 at cd171e5; 01 02 from AirPods Pro 2
    // USB-C and 02 03 from AirPods Pro in CAPod AirPodsPro2UsbcAapSessionTest.kt:216 and
    // AirPodsProAapSessionTest.kt:205 at 1c2bb94. 04 is in no source.
    #[test]
    fn ear_detection_is_two_placements_in_role_order() {
        use Placement::{InCase, InEar, NotConnected, OutOfEar};
        for (packet, placements) in [
            ("04 00 04 00 06 00 00 00", [Ok(InEar), Ok(InEar)]),
            ("04 00 04 00 06 00 00 01", [Ok(InEar), Ok(OutOfEar)]),
            ("04 00 04 00 06 00 01 00", [Ok(OutOfEar), Ok(InEar)]),
            ("04 00 04 00 06 00 01 02", [Ok(OutOfEar), Ok(InCase)]),
            ("04 00 04 00 06 00 02 03", [Ok(InCase), Ok(NotConnected)]),
            ("04 00 04 00 06 00 00 04", [Ok(InEar), Err(4)]),
        ] {
            assert_eq!(decode(&hex(packet)), Message::EarDetection(placements));
        }
    }

    // provenance: observed, AirPods Pro 3, Linux: LinuxPods docs/protocol/aap/battery.md (9b46bf0) saw
    // the level fall from 99% to 96% under status 05, so it does not show charging. capod
    // AapPodState.kt:74 and :113-117 (1c2bb94) and librepods Packets.kt:45 (89356c0) name it optimized
    // charging. The sources disagree: the level is kept and nothing is claimed about charging.
    #[test]
    fn status_05_keeps_the_level_and_claims_no_charging() {
        let m = decode(&hex("04 00 04 00 04 00 01 08 01 50 05 01"));
        assert!(matches!(m, Message::Battery(Ok(c))
            if c[0].charging == Charging::Unknown && c[0].level == Level::Percent(80)));
    }

    #[test]
    fn mode_bytes_round_trip() {
        for m in [
            NoiseMode::Off,
            NoiseMode::NoiseCancelling,
            NoiseMode::Transparency,
            NoiseMode::Adaptive,
        ] {
            assert_eq!(NoiseMode::of(m.byte()), Ok(m));
        }
    }
}
