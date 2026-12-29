//! The lights in a stored profile: from byte 208 on, four blocks of eleven bytes.
//!
//! The first is the logo and the second the lights that show the DPI, on the two mice where somebody saw which is which;
//! what the last two are the sources do not agree on, so there they stay. A G502 X PLUS has one light, in the second block
//! with the fourth as its twin, and an animation of its own that covers it until byte 252 is 0. Every other mouse keeps
//! what it has (`docs/popular-mice.md`, note 4).

use dc_core::input::{Colour, Light, LightEffect, LightZone};

use super::wire::{BREATHE, CYCLE, OFF, STATIC};

/// Where the blocks begin and end, and how long one is.
const START: usize = 208;
const BYTES: usize = 11;
/// The number of the animation a G502 X PLUS shows instead.
const ANIMATION: usize = 252;
/// How long breathing and the way through all colours take where the profile has none, in milliseconds.
const PERIOD: u16 = 5000;
/// The full brightness, in percent.
const FULL: u8 = 100;

type Block = [u8; BYTES];

/// A light of a mouse: which part, its block, and the block that is always the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Lamp {
    pub(super) zone: LightZone,
    block: usize,
    twin: Option<usize>,
    /// It shows nothing of its block while the animation is on.
    animated: bool,
}

/// What can be chosen for each of them.
pub(super) const EFFECTS: [LightEffect; 4] = [
    LightEffect::Off,
    LightEffect::Static,
    LightEffect::Breathing,
    LightEffect::Spectrum,
];

/// The lights of the mouse that calls itself `name`; none for one of which nobody saw which block is which.
pub(super) fn lamps(name: &str) -> &'static [Lamp] {
    const TWO: &[Lamp] = &[
        Lamp {
            zone: LightZone::Logo,
            block: 0,
            twin: None,
            animated: false,
        },
        Lamp {
            zone: LightZone::Stages,
            block: 1,
            twin: None,
            animated: false,
        },
    ];
    const ONE: &[Lamp] = &[Lamp {
        zone: LightZone::Whole,
        block: 1,
        twin: Some(3),
        animated: true,
    }];
    let name = name.strip_prefix("Logitech ").unwrap_or(name);
    if name.starts_with("G502 X PLUS") {
        ONE
    } else if name.starts_with("G502 HERO") || name.starts_with("G502 LIGHTSPEED") {
        TWO
    } else {
        &[]
    }
}

fn place(block: usize) -> Option<std::ops::Range<usize>> {
    let start = block.checked_mul(BYTES)?.checked_add(START)?;
    Some(start..start.checked_add(BYTES)?)
}

fn block(sector: &[u8], number: usize) -> Option<Block> {
    sector.get(place(number)?)?.first_chunk().copied()
}

/// The bytes for `light` in place of `now`, whose period and brightness stay when it has the same effect. `None` for one
/// these mice do not have, or without the colour it needs.
fn encode(light: Light, now: Block) -> Option<Block> {
    let same = decode(now).effect == light.effect;
    let mut new = [0; BYTES];
    let [high, low] = PERIOD.to_be_bytes();
    // Where the effect keeps its period, with the form and the brightness after it.
    let timed = match light.effect {
        LightEffect::Off => return Some(new),
        LightEffect::Static => {
            new[0] = STATIC;
            None
        }
        LightEffect::Breathing => {
            new[0] = BREATHE;
            Some((4..8, vec![high, low, 0, FULL]))
        }
        LightEffect::Spectrum => {
            new[0] = CYCLE;
            Some((6..9, vec![high, low, FULL]))
        }
        LightEffect::Wave
        | LightEffect::Reactive
        | LightEffect::BreathingTwo
        | LightEffect::BreathingRandom
        | LightEffect::WaveBack
        | LightEffect::Starlight
        | LightEffect::Ripple
        | LightEffect::Other
        | LightEffect::Unknown(_) => return None,
    };
    if light.effect != LightEffect::Spectrum {
        let colour = light.colour?;
        new[1] = colour.r;
        new[2] = colour.g;
        new[3] = colour.b;
    }
    if let Some((place, usual)) = timed {
        let kept = now.get(place.clone()).filter(|_| same);
        new.get_mut(place)?.copy_from_slice(kept.unwrap_or(&usual));
    }
    Some(new)
}

fn decode(block: Block) -> Light {
    let [id, r, g, b, ..] = block;
    let effect = match id {
        OFF => LightEffect::Off,
        STATIC => LightEffect::Static,
        BREATHE => LightEffect::Breathing,
        CYCLE => LightEffect::Spectrum,
        _ => LightEffect::Other,
    };
    let coloured = matches!(effect, LightEffect::Static | LightEffect::Breathing);
    Light {
        effect,
        colour: coloured.then_some(Colour { r, g, b }),
        second: None,
        speed: None,
    }
}

/// What the profile has for this light.
pub(super) fn light(sector: &[u8], lamp: Lamp) -> Option<Light> {
    let light = decode(block(sector, lamp.block)?);
    // The animation is on, whatever the block says.
    let covered = lamp.animated && sector.get(ANIMATION) != Some(&0);
    Some(if covered {
        Light {
            effect: LightEffect::Other,
            colour: None,
            second: None,
            speed: None,
        }
    } else {
        light
    })
}

/// Puts `light` in the profile; `false` when there are no bytes for it, and then nothing is changed.
pub(super) fn set_light(sector: &mut [u8], lamp: Lamp, light: Light) -> bool {
    let new = block(sector, lamp.block).and_then(|now| encode(light, now));
    let Some(new) = new else {
        return false;
    };
    for number in [Some(lamp.block), lamp.twin].into_iter().flatten() {
        if let Some(bytes) = place(number).and_then(|p| sector.get_mut(p)) {
            bytes.copy_from_slice(&new);
        }
    }
    if let Some(animation) = sector.get_mut(ANIMATION).filter(|_| lamp.animated) {
        *animation = 0;
    }
    true
}

/// All bytes of a profile that [`set_light`] can change.
fn bytes(lamps: &[Lamp]) -> impl Iterator<Item = usize> + '_ {
    let blocks = lamps.iter().flat_map(|l| [Some(l.block), l.twin]).flatten();
    let animation = lamps.iter().any(|l| l.animated).then_some(ANIMATION);
    blocks.filter_map(place).flatten().chain(animation)
}

/// Puts the lights of `copy` in `new`.
pub(super) fn put_back(lamps: &[Lamp], copy: &[u8], new: &mut [u8]) {
    for at in bytes(lamps) {
        if let (Some(was), Some(is)) = (copy.get(at), new.get_mut(at)) {
            *is = *was;
        }
    }
}

/// The lights that differ.
pub(super) fn differ<'a>(
    lamps: &'a [Lamp],
    copy: &'a [u8],
    now: &'a [u8],
) -> impl Iterator<Item = LightZone> + 'a {
    let one = |lamp: &&Lamp| {
        let mut all = bytes(std::slice::from_ref(*lamp));
        all.any(|at| copy.get(at) != now.get(at))
    };
    lamps.iter().filter(one).map(|l| l.zone)
}

#[cfg(test)]
mod tests {
    use super::super::sector::tests::profile;
    use super::*;

    const RED: Colour = Colour { r: 255, g: 0, b: 0 };

    fn of(effect: LightEffect, colour: Option<Colour>) -> Light {
        Light {
            effect,
            colour,
            second: None,
            speed: None,
        }
    }

    // derived-upstream: compact161/g502-onboard-editor a040e788, README.md lines 118 to 146 (the bytes of each effect, seen
    // on a real G502 X PLUS), and Blue-Sky-Bandit/mousey 19c6dbe4, STATUS.md lines 269 to 273 (G502 HERO).
    #[test]
    fn each_effect_has_the_bytes_the_sources_saw() {
        let empty = [0xFF; BYTES];
        for (light, bytes) in [
            (of(LightEffect::Off, None), [0; 11]),
            (
                of(LightEffect::Static, Some(RED)),
                [1, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            ),
            (
                of(LightEffect::Breathing, Some(RED)),
                [0x0A, 255, 0, 0, 0x13, 0x88, 0, 100, 0, 0, 0],
            ),
            (
                of(LightEffect::Spectrum, None),
                [3, 0, 0, 0, 0, 0, 0x13, 0x88, 100, 0, 0],
            ),
        ] {
            assert_eq!(encode(light, empty), Some(bytes));
            assert_eq!(decode(bytes), light);
        }
        assert_eq!(encode(of(LightEffect::Static, None), empty), None);
        assert_eq!(encode(of(LightEffect::Wave, None), empty), None);
        // The makers' own effect of a G502 X PLUS.
        let own = [0x0F, 0, 0, 0, 0, 0, 0, 0, 0x64, 0, 0];
        assert_eq!(decode(own).effect, LightEffect::Other);
    }

    #[test]
    fn another_colour_keeps_the_period_and_the_brightness() {
        let now = [0x0A, 1, 2, 3, 0x0B, 0xB8, 2, 40, 0, 0, 0];
        let new = encode(of(LightEffect::Breathing, Some(RED)), now);
        assert_eq!(new, Some([0x0A, 255, 0, 0, 0x0B, 0xB8, 2, 40, 0, 0, 0]));
    }

    #[test]
    fn a_change_touches_its_blocks_alone_and_goes_back() {
        for (name, changed, zone) in [
            (
                "G502 X PLUS",
                (219..230).chain(241..253).collect::<Vec<usize>>(),
                LightZone::Whole,
            ),
            (
                "G502 HERO Gaming Mouse",
                (208..219).collect(),
                LightZone::Logo,
            ),
            (
                "G502 LIGHTSPEED Wireless Gaming Mouse",
                (219..230).collect(),
                LightZone::Stages,
            ),
        ] {
            let lamps = lamps(name);
            let lamp = *lamps.iter().find(|l| l.zone == zone).unwrap();
            let before = profile();
            let mut after = before.clone();
            let red = of(LightEffect::Static, Some(RED));
            assert!(set_light(&mut after, lamp, red));
            assert_eq!(light(&after, lamp), Some(red), "{name}");
            for (at, (was, is)) in before.iter().zip(&after).enumerate() {
                assert!(was == is || changed.contains(&at), "{at}");
            }
            assert_eq!(differ(lamps, &before, &after).collect::<Vec<_>>(), [zone]);
            put_back(lamps, &before, &mut after);
            assert_eq!(after, before);
            // Nothing is put in place of something that has no bytes.
            assert!(!set_light(&mut after, lamp, of(LightEffect::Wave, None)));
            assert_eq!(after, before);
        }
        for name in ["G Pro Wireless Gaming Mouse", "G502 X LIGHTSPEED", "G502 X"] {
            assert_eq!(lamps(name), [], "{name}");
        }
    }

    #[test]
    fn an_animation_covers_the_light_of_the_x_plus() {
        let lamp = lamps("G502 X PLUS")[0];
        let mut sector = profile();
        assert_eq!(light(&sector, lamp).unwrap().effect, LightEffect::Other);
        sector[219..230].copy_from_slice(&[1, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(light(&sector, lamp).unwrap().effect, LightEffect::Other);
        sector[252] = 0;
        assert_eq!(light(&sector, lamp).unwrap().effect, LightEffect::Static);
    }
}
