//! What each setting rests on, and on which mice somebody is known to have changed it (`docs/engineering-rules.md`, H2;
//! owner, 2026-12-25: one official source is enough).
//!
//! The official source is the maker's web app, ATK HUB (`hub.atk.pro`): published readings that name its files, and a
//! recording of the app itself while it changed a mouse. That a model has a setting is in its device lists
//! ([`super::identities`]); how the setting is written belongs to the protocol the app uses for all of them.

use super::{V1, V2};

/// What can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Rate,
    Stages,
    /// The colours of the stages.
    Colours,
    LiftOff,
    /// The lift-off height on the scale of some sensors.
    Heights,
    Debounce,
    Sleep,
    /// The time after which the radio of an A9 Ultimate+ sleeps.
    RadioSleep,
    Straight,
    Light,
    /// What a button does to the mouse itself, or another mouse button.
    Buttons,
    /// A key or media key on a button.
    Keys,
}

/// A source: the project, its commit, and the place in it.
type Reading = (&'static str, &'static str, &'static str);

/// What says how a setting is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Basis {
    /// The maker's app: its version and the place in it, and who published that.
    Official {
        place: &'static str,
        read_in: Reading,
    },
    /// Two projects that do not take it from each other, one of them with a real mouse.
    Separate([Reading; 2]),
}

const OPENMOUSE: &str = "da38edb512abda0cabde626f6f60c0aab914e8ae";
const CONTROL: &str = "72a98010e2c90a35676a60a78c0e980cfaedf430";
const VXE_CTL: &str = "a3aeeb6de3736f61e420ac7a820b20d277d21a47";
const ATKCTL: &str = "1755d85106630cacc2f6c77a843b5819c4e07c37";
const GRYZON: &str = "6146f2fa72e5c64776144e8a9b79bd96c0b879bb";
const HW_RE: &str = "22f71edeb091cfb566462ca6f1fad12a6fc49678";

/// The app itself, recorded while it changed an R1 Pro.
const fn recorded(place: &'static str) -> Basis {
    Basis::Official {
        place,
        read_in: (
            "OpenMouse-Project/mouse-protocol",
            OPENMOUSE,
            "captures/vxe-r1-pro/receiver-atk-hub.txt",
        ),
    }
}

/// The second protocol in ATK HUB 3.2.27.
const fn bitmouse(place: &'static str) -> Basis {
    Basis::Official {
        place,
        read_in: ("cobanov/atkctl", ATKCTL, "docs/PROTOCOL.md"),
    }
}

/// One entry for everything that can be changed. A test fails for a setting without one.
pub(super) static BASES: &[(u8, Part, Basis)] = &[
    (
        V1,
        Part::Rate,
        recorded("ATK HUB, polling rate to 500 and 1000 Hz"),
    ),
    (
        V1,
        Part::Stages,
        recorded("ATK HUB, DPI 4 to 1500 and back"),
    ),
    (
        V1,
        Part::Colours,
        recorded("ATK HUB, DPI 4 to other colours and back"),
    ),
    (V1, Part::LiftOff, recorded("ATK HUB, LOD to 2 mm and 1 mm")),
    (
        V1,
        Part::Heights,
        Basis::Separate([
            ("qwerpik/gryzon", GRYZON, "src/models.rs, lift_off"),
            (
                "OpenMouse-Project/mouse-protocol",
                OPENMOUSE,
                "src/drivers/atk/hid.ts, liftOffScale",
            ),
        ]),
    ),
    (
        V1,
        Part::RadioSleep,
        Basis::Separate([
            ("qwerpik/gryzon", GRYZON, "src/mouse.rs, Change::Sleep"),
            (
                "OpenMouse-Project/mouse-protocol",
                OPENMOUSE,
                "docs/zaopin-testing.md, Unknowns",
            ),
        ]),
    ),
    (
        V1,
        Part::Debounce,
        recorded("ATK HUB, debounce to 20, 4 and 0 ms"),
    ),
    (
        V1,
        Part::Sleep,
        recorded("ATK HUB, sleep timer to 30 min and 1 min"),
    ),
    (
        V1,
        Part::Straight,
        Basis::Official {
            place: "ATK HUB 3.2.35, filter-*.js, class CompxMouse, byte 175",
            read_in: ("Konzumik/vxe-ctl", VXE_CTL, "ref/PROTOCOL.md"),
        },
    ),
    (
        V1,
        Part::Light,
        Basis::Separate([
            (
                "OpenMouse-Project/mouse-protocol",
                OPENMOUSE,
                "docs/vxe-r1-pro-testing.md, DPI lighting",
            ),
            (
                "NasirA1991/atk-control",
                CONTROL,
                "atk_control/controller.py, set_led_mode",
            ),
        ]),
    ),
    (
        V1,
        Part::Buttons,
        Basis::Official {
            place: "ATK HUB 3.2.35, filter-*.js, class CompxMouse, button classes",
            read_in: ("Konzumik/vxe-ctl", VXE_CTL, "ref/PROTOCOL.md"),
        },
    ),
    (
        V1,
        Part::Keys,
        Basis::Official {
            place: "ATK HUB 3.2.35, filter-*.js, class CompxMouse, bytes 256 + 32i",
            read_in: ("Konzumik/vxe-ctl", VXE_CTL, "ref/PROTOCOL.md"),
        },
    ),
    (V2, Part::Rate, bitmouse("ATK Hub 3.2.27, bitmouse, 0x01")),
    (V2, Part::Stages, bitmouse("ATK Hub 3.2.27, bitmouse, 0x02")),
    (
        V2,
        Part::LiftOff,
        bitmouse("ATK Hub 3.2.27, bitmouse, 0x03"),
    ),
    (
        V2,
        Part::Heights,
        bitmouse("ATK Hub 3.2.27, bitmouse, 0x03, levels 1 to 11"),
    ),
    (
        V2,
        Part::Straight,
        bitmouse("ATK Hub 3.2.27, bitmouse, 0x0B"),
    ),
    (V2, Part::Sleep, bitmouse("ATK Hub 3.2.27, bitmouse, 0x15")),
    (
        V2,
        Part::Debounce,
        bitmouse("ATK Hub 3.2.27, bitmouse, 0x16"),
    ),
    (
        V2,
        Part::Buttons,
        Basis::Separate([
            (
                "randalthor17/hw-re-docs",
                HW_RE,
                "atk-vxe-r1-nk/PROTOCOL.md, Buttons",
            ),
            (
                "NasirA1991/atk-control",
                CONTROL,
                "atk_control/controller.py, V2_BUTTON_ACTIONS",
            ),
        ]),
    ),
    (
        V2,
        Part::Keys,
        Basis::Separate([
            (
                "randalthor17/hw-re-docs",
                HW_RE,
                "atk-vxe-r1-nk/PROTOCOL.md, Buttons",
            ),
            (
                "yusgsysh/atk-hub",
                "ce39b0c85864c9d829387854121f43f52ab300ae",
                "protocol/v2_settings.go, KeyboardAction",
            ),
        ]),
    ),
];

/// Whether a source says how `part` is written in `protocol`. Without one it is not offered.
pub(super) fn is_based(protocol: u8, part: Part) -> bool {
    BASES.iter().any(|b| (b.0, b.1) == (protocol, part))
}

use Part::{
    Buttons, Colours, Debounce, Heights, Keys, LiftOff, Light, RadioSleep, Rate, Sleep, Stages,
    Straight,
};

const ALL_BUT_KEYS: &[Part] = &[
    Rate, Stages, Colours, LiftOff, Debounce, Sleep, Straight, Light, Buttons,
];
const NO_LIGHT_OR_BUTTONS: &[Part] = &[Rate, Stages, LiftOff, Debounce, Sleep, Straight];

/// Second protocol, CID, MID, and what an owner is known to have changed on such a mouse and read back.
///
/// Sources: `atk-control` `docs/PROTOCOL.md`, "Hardware evidence" and "Model notes"; `OpenMouse` `docs/atk-testing.md` and
/// `docs/vxe-r1-pro*-testing.md`; `gryzon` `README.md`; `hw-re-docs` `atk-vxe-r1-nk/PROTOCOL.md`. Only what they name.
#[rustfmt::skip]
static TRIED: &[(bool, u8, u32, &[Part])] = &[
    // A9 Ultimate, A9 Ultra Max 2.0 Tri-Mode, A9 Ultimate+.
    (false, 1, 3, &[Rate, Stages, Colours, Heights, Straight, Light, Buttons]),
    (false, 1, 37, &[Rate, Stages, Debounce, Sleep, Straight, Buttons]),
    (false, 1, 53, &[Rate, Stages, Heights, Debounce, RadioSleep, Straight, Buttons, Keys]),
    // R1 Pro, R1 Pro Max.
    (false, 2, 8, ALL_BUT_KEYS),
    (false, 2, 27, &[Rate, Stages, Colours, LiftOff, Debounce, Sleep, Straight, Light]),
    // R1 SE+, two of them.
    (false, 2, 31, &[Rate, Stages]),
    (false, 2, 32, &[Rate, Stages, Colours, LiftOff, Debounce, Sleep, Straight, Light]),
    // X1 Pro Max, MAD R+, R1 NK, A9 Plus NK.
    (false, 2, 39, NO_LIGHT_OR_BUTTONS),
    (false, 2, 54, ALL_BUT_KEYS),
    (false, 2, 67, &[Rate, Stages, Light, Buttons]),
    (false, 2, 83, NO_LIGHT_OR_BUTTONS),
    // R1 NK, R1 S NK, R1 SE+, A9 Plus 3.0.
    (true, 2, 8, &[Rate, Stages, LiftOff, Debounce, Sleep, Straight, Buttons, Keys]),
    (true, 2, 9, &[Rate, Stages, LiftOff, Debounce, Sleep, Straight, Buttons]),
    (true, 2, 22, &[Rate, Stages, Buttons]),
    (true, 2, 34, &[Rate, Stages, Heights, Debounce, Sleep, Buttons]),
];

/// Whether somebody is known to have changed `part` on the mouse with these numbers.
pub(super) fn is_tried(second: bool, (cid, mid): (u8, u32), part: Part) -> bool {
    let mut all = TRIED.iter();
    let mouse = all.find(|t| (t.0, t.1, t.2) == (second, cid, mid));
    mouse.is_some_and(|t| t.3.contains(&part))
}

#[cfg(test)]
mod tests {
    use super::super::identities::ROWS;
    use super::*;

    const PARTS: [Part; 12] = [
        Rate, Stages, Colours, LiftOff, Heights, Debounce, Sleep, RadioSleep, Straight, Light,
        Buttons, Keys,
    ];

    #[test]
    fn everything_that_can_be_changed_names_what_it_rests_on() {
        let pinned = |(project, commit, place): Reading| {
            let id = commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit());
            assert!(
                project.contains('/') && id && !place.is_empty(),
                "{project}"
            );
        };
        for protocol in [V1, V2] {
            for part in PARTS {
                let of = |b: &&(u8, Part, Basis)| (b.0, b.1) == (protocol, part);
                let bases: Vec<_> = BASES.iter().filter(of).collect();
                // The second protocol's mice with a light were never seen: none is offered there. It has one time to sleep.
                let none = protocol == V2 && [Light, Colours, RadioSleep].contains(&part);
                let expected = usize::from(!none);
                assert_eq!(bases.len(), expected, "{protocol} {part:?}");
                match bases.first().map(|b| b.2) {
                    Some(Basis::Official { place, read_in }) => {
                        assert!(place.starts_with("ATK H"), "{place}");
                        pinned(read_in);
                    }
                    Some(Basis::Separate([one, other])) => {
                        assert_ne!(one.0, other.0);
                        pinned(one);
                        pinned(other);
                    }
                    None => {}
                }
            }
        }
    }

    #[test]
    fn what_was_tried_is_of_listed_mice() {
        for (second, cid, mid, parts) in TRIED {
            let listed =
                |r: &&super::super::identities::Row| (r.0, r.1, r.2) == (*second, *cid, *mid);
            assert!(ROWS.iter().any(|r| listed(&r)), "{second} {cid},{mid}");
            assert_ne!(parts.len(), 0);
        }
        assert!(!is_tried(true, (2, 67), Rate));
        assert!(!is_tried(false, (2, 8), Keys));
    }
}
