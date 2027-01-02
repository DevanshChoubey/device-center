//! What each setting rests on, and on which mice somebody is known to have changed it (`docs/engineering-rules.md`, H2;
//! owner, 2026-12-25: one official source is enough).
//!
//! The official source is the maker's web app, ATK HUB (`hub.atk.pro`): published readings that name its files, and a
//! recording of the app itself while it changed a mouse. That a model has a setting is in its device lists
//! ([`super::identities`]); how the setting is written belongs to the protocol the app uses for all of them.

use super::series::Series;
use super::{V1, V2};

/// What can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    /// Which profile is used.
    Profile,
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
    /// Whether the sensor sends a position with each report.
    Motion,
    /// Whether it smooths the path.
    Ripple,
    Light,
    /// What a button does to the mouse itself, or another mouse button.
    Buttons,
    /// A key or media key on a button.
    Keys,
    /// How hard the sensor works.
    SensorMode,
    /// The fastest of its modes, which not every mouse has.
    SensorMax,
    /// How far the sensor is turned.
    Rotation,
    /// Whether the radio reaches further.
    Range,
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

const ATLANTIS: u8 = Series::Atlantis.bases();
const PULSAR: u8 = Series::Pulsar.bases();
const M933: u8 = Series::M933.bases();
const OPENMOUSE_SERIES: &str = "ef29e64d2cacd845c9a312715c67a10ecea59a43";
const LAMZU_CFG: &str = "51c087919f731d55ef593b8006030b8aecc97676";
const X2A: &str = "43530a78bbc97c572977a5e21b74474d1cd9253a";

/// The maker's own program beside a real Atlantis Mini: what it showed and what stood at that place in the mouse.
const fn lamzu(place: &'static str) -> Basis {
    Basis::Official {
        place,
        read_in: (
            "OpenMouse-Project/mouse-protocol",
            OPENMOUSE_SERIES,
            "docs/lamzu-atlantis-testing.md, Flash fields",
        ),
    }
}

/// Pulsar's own program: its data file, and what it was seen to write, with buttons changed on a real Xlite V3.
const fn fusion(place: &'static str) -> Basis {
    Basis::Official {
        place,
        read_in: (
            "packerlschupfer/pulsar-mouse-linux",
            "7c7198d4b419eddbb7fef17ce00a9910d9a4998a",
            "src/pulsar_mouse/drivers/nordic.py",
        ),
    }
}

/// Two programs whose authors each changed it on a mouse of their own: an X2H Mini and an X2A Custom.
const fn pulsar(in_cli: &'static str) -> Basis {
    Basis::Separate([
        (
            "OpenMouse-Project/mouse-protocol",
            OPENMOUSE_SERIES,
            "docs/pulsar-x2h-mini-testing.md",
        ),
        ("Royza/Pulsar-X2A-Gnome-Ext", X2A, in_cli),
    ])
}

/// Two programs whose authors each have one; the second found the places by what Redragon's app changed.
const fn redragon(in_map: &'static str) -> Basis {
    Basis::Separate([
        (
            "OpenMouse-Project/mouse-protocol",
            OPENMOUSE_SERIES,
            "docs/redragon-m933-ult.md",
        ),
        (
            "ladishash/m933-configurator",
            "a9fa26b2d005b8135462f0a9328921f15d9eb572",
            in_map,
        ),
    ])
}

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

/// The first protocol in ATK HUB 3.2.35, `filter-*.js`, class `CompxMouse`; `place` is where in it.
const fn compx(place: &'static str) -> Basis {
    Basis::Official {
        place,
        read_in: ("Konzumik/vxe-ctl", VXE_CTL, "ref/PROTOCOL.md"),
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
        Part::Motion,
        recorded("ATK HUB, movement sync on and off, byte 171"),
    ),
    (
        V1,
        Part::Ripple,
        recorded("ATK HUB, ripple control on and off, byte 177"),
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
    (
        V1,
        Part::SensorMode,
        compx("ATK HUB 3.2.35, filter-*.js, class CompxMouse, byte 185"),
    ),
    (
        V1,
        Part::SensorMax,
        compx("ATK HUB 3.2.35, filter-*.js, class CompxMouse, byte 185, 2 is MAX"),
    ),
    (
        V1,
        Part::Rotation,
        compx("ATK HUB 3.2.35, filter-*.js, class CompxMouse, bytes 189 and 191"),
    ),
    (
        V1,
        Part::Range,
        compx("ATK HUB 3.2.35, filter-*.js, class CompxMouse, commands 0x16 and 0x17"),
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
    (V2, Part::Motion, bitmouse("ATK Hub 3.2.27, bitmouse, 0x0D")),
    (V2, Part::Ripple, bitmouse("ATK Hub 3.2.27, bitmouse, 0x0C")),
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
    (
        ATLANTIS,
        Part::Rate,
        lamzu("mouse drive beta 1.0.0.4, polling rate"),
    ),
    (
        ATLANTIS,
        Part::Stages,
        lamzu("mouse drive beta 1.0.0.4, DPI stages"),
    ),
    (
        ATLANTIS,
        Part::LiftOff,
        lamzu("mouse drive beta 1.0.0.4, lift-off"),
    ),
    (
        ATLANTIS,
        Part::Debounce,
        lamzu("mouse drive beta 1.0.0.4, debounce"),
    ),
    (
        ATLANTIS,
        Part::Sleep,
        lamzu("mouse drive beta 1.0.0.4, sleep at 1 minute and 10 seconds"),
    ),
    (
        ATLANTIS,
        Part::Straight,
        lamzu("mouse drive beta 1.0.0.4, angle snapping"),
    ),
    (
        ATLANTIS,
        Part::Motion,
        lamzu("mouse drive beta 1.0.0.4, motion sync"),
    ),
    (
        ATLANTIS,
        Part::Ripple,
        Basis::Separate([
            (
                "OpenMouse-Project/mouse-protocol",
                OPENMOUSE_SERIES,
                "docs/lamzu-atlantis-testing.md, Flash fields",
            ),
            (
                "LeadSun/lamzu-cfg",
                LAMZU_CFG,
                "src/atlantis.rs, RIPPLE_CONTROL",
            ),
        ]),
    ),
    (
        ATLANTIS,
        Part::Buttons,
        Basis::Separate([
            (
                "DenzoNL/lamzuctl",
                "88559734f3a59c9a44b6708cdd4e79cd6695d382",
                "PROTOCOL.md, Function Types (from Ka enum), 96 KeyFunction",
            ),
            (
                "LeadSun/lamzu-cfg",
                LAMZU_CFG,
                "src/atlantis.rs, action_from_raw",
            ),
        ]),
    ),
    (
        ATLANTIS,
        Part::Keys,
        Basis::Separate([
            (
                "DenzoNL/lamzuctl",
                "88559734f3a59c9a44b6708cdd4e79cd6695d382",
                "PROTOCOL.md, Function Types (from Ka enum), 256 ShortcutKey",
            ),
            ("LeadSun/lamzu-cfg", LAMZU_CFG, "src/atlantis.rs, COMBOS"),
        ]),
    ),
    (
        PULSAR,
        Part::Buttons,
        fusion("Pulsar Fusion 1.3.3, Cfg.ini KM, rcKey1-5, slots from 0x60"),
    ),
    (
        PULSAR,
        Part::Keys,
        fusion("Pulsar Fusion 1.3.3, ShortcutKey records from 0x100"),
    ),
    (
        V1,
        Part::Profile,
        Basis::Separate([
            (
                "NasirA1991/atk-control",
                "a976598af2d13d278e64f6c38a1022a527a361e8",
                "atk_control/protocol.py, command 0x0F",
            ),
            (
                "azaek/hrtz",
                "5bd271814ede92d9fd8dcde4f75433a0e755601a",
                "docs/PROTOCOL.md, ATK",
            ),
        ]),
    ),
    (
        ATLANTIS,
        Part::Profile,
        Basis::Separate([
            (
                "DenzoNL/lamzuctl",
                "d16e85ae5c76af596c123ba99b288505a99a5950",
                "PROTOCOL.md 14, 14 get profile, 15 set profile",
            ),
            (
                "OpenMouse-Project/mouse-protocol",
                OPENMOUSE_SERIES,
                "docs/lamzu-atlantis-testing.md, Onboard profiles",
            ),
        ]),
    ),
    (
        PULSAR,
        Part::Profile,
        fusion("Pulsar Fusion 1.3.3, profile commands 0x0E and 0x0F, four profiles"),
    ),
    (PULSAR, Part::Rate, pulsar("pulsar_battery/cli.py, polling")),
    (
        PULSAR,
        Part::Stages,
        pulsar("pulsar_battery/cli.py, DPI stages"),
    ),
    (PULSAR, Part::LiftOff, pulsar("pulsar_battery/cli.py, lod")),
    (
        PULSAR,
        Part::Debounce,
        pulsar("pulsar_battery/cli.py, debounce"),
    ),
    (
        PULSAR,
        Part::Straight,
        pulsar("pulsar_battery/cli.py, angle-snap"),
    ),
    (
        PULSAR,
        Part::Motion,
        pulsar("pulsar_battery/cli.py, motion-sync"),
    ),
    (
        PULSAR,
        Part::Ripple,
        pulsar("pulsar_battery/cli.py, ripple"),
    ),
    (M933, Part::Rate, redragon("configurator/M933.cs, Map.Rate")),
    (
        M933,
        Part::Stages,
        redragon("configurator/M933.cs, Map.DpiTable"),
    ),
    (
        M933,
        Part::LiftOff,
        redragon("configurator/M933.cs, Map.Lod"),
    ),
    (
        M933,
        Part::Debounce,
        redragon("configurator/M933.cs, Map.Debounce"),
    ),
    (
        M933,
        Part::Sleep,
        redragon("configurator/M933.cs, Map.Sleep"),
    ),
    (
        M933,
        Part::Straight,
        redragon("configurator/M933.cs, Map.AngleSnap"),
    ),
    (
        M933,
        Part::Motion,
        redragon("configurator/M933.cs, Map.MotionSync"),
    ),
    (
        M933,
        Part::Ripple,
        redragon("configurator/M933.cs, Map.Ripple"),
    ),
    (
        PULSAR,
        Part::Sleep,
        Basis::Official {
            place: "Pulsar Fusion 1.3.3, Auto Sleep at 10 seconds, 2 and 10 minutes",
            read_in: (
                "packerlschupfer/pulsar-mouse-linux",
                "7c7198d4b419eddbb7fef17ce00a9910d9a4998a",
                "src/pulsar_mouse/drivers/nordic.py, ADDR_AUTOSLEEP",
            ),
        },
    ),
];

/// Whether a source says how `part` is written in the list `of`: one of the two protocols, or a series of another maker.
/// Without one it is not offered.
pub(super) fn is_based(of: u8, part: Part) -> bool {
    BASES.iter().any(|b| (b.0, b.1) == (of, part))
}

use Part::{
    Buttons, Colours, Debounce, Heights, Keys, LiftOff, Light, Motion, Profile, RadioSleep, Range,
    Rate, Ripple, Rotation, SensorMax, SensorMode, Sleep, Stages, Straight,
};

const R1_PRO: &[Part] = &[
    Profile, Rate, Stages, Colours, LiftOff, Debounce, Sleep, Straight, Motion, Ripple, Light,
    Buttons, SensorMode,
];
const EVERYTHING_BUT_KEYS: &[Part] = &[
    Profile, Rate, Stages, Colours, LiftOff, Debounce, Sleep, Straight, Motion, Ripple, Light,
    Buttons, SensorMode, SensorMax, Rotation, Range,
];
const NO_LIGHT_OR_BUTTONS: &[Part] = &[
    Rate, Stages, LiftOff, Debounce, Sleep, Straight, Motion, Ripple,
];
const SERIES: &[Part] = NO_LIGHT_OR_BUTTONS;
/// The same, and the profile switched and back.
const SERIES_AND_PROFILE: &[Part] = &[
    Rate, Stages, LiftOff, Debounce, Sleep, Straight, Motion, Ripple, Profile,
];

/// Second protocol, CID, MID, and what an owner is known to have changed on such a mouse and read back.
///
/// Sources: `atk-control` `docs/PROTOCOL.md`, "Hardware evidence" and "Model notes"; `OpenMouse` `docs/atk-testing.md` and
/// `docs/vxe-r1-pro*-testing.md`; `gryzon` `README.md`; `hw-re-docs` `atk-vxe-r1-nk/PROTOCOL.md`. Only what they name.
#[rustfmt::skip]
static TRIED: &[(bool, u8, u32, &[Part])] = &[
    // Motion sync and ripple control: the same, `OpenMouse` at `ef29e64d` for 1,3 and 2,39.
    // A9 Ultimate, A9 Ultra Max 2.0 Tri-Mode, A9 Ultimate+.
    (false, 1, 3, &[Profile, Rate, Stages, Colours, Heights, Straight, Ripple, Light, Buttons, Rotation]),
    (false, 1, 37, &[Rate, Stages, Debounce, Sleep, Straight, Motion, Ripple, Buttons]),
    (false, 1, 53, &[Rate, Stages, Heights, Debounce, RadioSleep, Straight, Buttons, Keys]),
    // R1 Pro, R1 Pro Max.
    (false, 2, 8, R1_PRO),
    (false, 2, 27, &[Rate, Stages, Colours, LiftOff, Debounce, Sleep, Straight, Motion, Ripple, Light]),
    // R1 SE+, two of them.
    (false, 2, 31, &[Rate, Stages]),
    (false, 2, 32, &[Rate, Stages, Colours, LiftOff, Debounce, Sleep, Straight, Motion, Ripple, Light]),
    // F1 Pro Max (`OpenMouse` at `ef29e64d`, `docs/atk-testing.md` L100-L155), X1 Pro Max, MAD R+, R1 NK, A9 Plus NK. The mode, the angle and the range of
    // the MAD R+: `atk-control` `a976598a`, `docs/PROTOCOL.md` and `docs/audit/ultra-long-range-hardware.md`.
    (false, 2, 37, EVERYTHING_BUT_KEYS),
    (false, 2, 39, NO_LIGHT_OR_BUTTONS),
    (false, 2, 54, EVERYTHING_BUT_KEYS),
    (false, 2, 67, &[Rate, Stages, Light, Buttons]),
    (false, 2, 83, &[Rate, Stages, LiftOff, Debounce, Sleep, Straight, Motion, Ripple, SensorMode]),
    // A Pulsar Xlite V3 by its receiver: `pulsar-mouse-linux` `7c7198d4`, `nordic.py`, "Status".
    (false, 6, 7, &[Buttons, Keys]),
    // Pulsar X2H Mini: `OpenMouse` `ef29e64d`, `docs/pulsar-x2h-mini-testing.md`.
    (false, 6, 0x0D, &[Rate, Stages, LiftOff, Debounce, Straight, Motion, Ripple]),
    // Redragon M933-ULT, by its cable and behind its receiver: `docs/redragon-m933-ult.md`.
    (false, 23, 0, SERIES),
    (false, 23, 47, SERIES),
    // Lamzu Atlantis OG V2, Atlantis Mini, Thorn, Maya: `docs/lamzu-atlantis-testing.md`, `-thorn-`, `-maya-`.
    (false, 11, 1, &[Rate, Stages, LiftOff]),
    (false, 11, 2, SERIES_AND_PROFILE),
    (false, 11, 3, &[Rate]),
    (false, 11, 4, &[Rate, Stages, LiftOff, Debounce, Motion]),
    // R1 NK, R1 S NK, R1 SE+, A9 Plus 3.0.
    (true, 2, 8, &[Rate, Stages, LiftOff, Debounce, Sleep, Straight, Motion, Ripple, Buttons, Keys]),
    (true, 2, 9, &[Rate, Stages, LiftOff, Debounce, Sleep, Straight, Motion, Ripple, Buttons]),
    (true, 2, 22, &[Rate, Stages, Buttons]),
    (true, 2, 34, &[Rate, Stages, Heights, Debounce, Sleep, Motion, Ripple, Buttons]),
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

    const PARTS: [Part; 19] = [
        Profile, Rate, Stages, Colours, LiftOff, Heights, Debounce, Sleep, RadioSleep, Straight,
        Light, Buttons, Keys, Motion, Ripple, SensorMode, SensorMax, Rotation, Range,
    ];
    /// What only the first protocol has here.
    const FIRST: [Part; 7] = [
        Light, Colours, RadioSleep, SensorMode, SensorMax, Rotation, Range,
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
        for protocol in [V1, V2, ATLANTIS, PULSAR, M933] {
            for part in PARTS {
                let of = |b: &&(u8, Part, Basis)| (b.0, b.1) == (protocol, part);
                let bases: Vec<_> = BASES.iter().filter(of).collect();
                // The second protocol's mice with a light were never seen: none is offered there. It has one time to sleep.
                // The mice of Lamzu and Pulsar have no light or heights here, and no two sources say the M933's buttons.
                let of_series = [ATLANTIS, PULSAR, M933].contains(&protocol);
                let none = if of_series {
                    FIRST.contains(&part)
                        || part == Heights
                        || protocol == M933 && [Buttons, Keys, Profile].contains(&part)
                } else {
                    protocol == V2 && (FIRST.contains(&part) || part == Profile)
                };
                let expected = usize::from(!none);
                assert_eq!(bases.len(), expected, "{protocol} {part:?}");
                match bases.first().map(|b| b.2) {
                    Some(Basis::Official { place, read_in }) => {
                        let app = ["ATK H", "mouse drive", "Pulsar Fusion"];
                        assert!(app.iter().any(|a| place.starts_with(a)), "{place}");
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
            let all = ROWS.iter().chain(super::super::series::ROWS);
            assert!(all.filter(listed).count() == 1, "{second} {cid},{mid}");
            assert_ne!(parts.len(), 0);
        }
        assert!(!is_tried(true, (2, 67), Rate));
        assert!(!is_tried(false, (2, 8), Keys));
    }
}
