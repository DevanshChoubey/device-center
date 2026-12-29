//! The lights: which ones there are, their brightness and their effect.
//!
//! The arguments of an effect, both ways: profile, light, effect, two bytes whose meaning depends on the effect,
//! number of colours, colours. An answer can hold left-over bytes behind an effect that uses none.

use dc_core::ReadError;
use dc_core::input::{Colour, Light, LightEffect, LightZone};

use super::settings::{Command, SET_BRIGHTNESS, SET_LIGHT};

/// The lights that are asked for, by the mouse's own numbers.
const LEDS: [(LightZone, u8); 4] = [
    (LightZone::Wheel, 0x01),
    (LightZone::Logo, 0x04),
    // The keys of a keyboard, and the panel of number keys on the side of a Naga.
    (LightZone::Keys, 0x05),
    (LightZone::Strip, 0x0A),
];

/// The number by which a mouse with one light takes a change of it. No answer is about it.
pub(super) const ANY_LED: u8 = 0;

const OFF: u8 = 0;
const STATIC: u8 = 1;
const BREATHING: u8 = 2;
const SPECTRUM: u8 = 3;
const WAVE: u8 = 4;
const REACTIVE: u8 = 5;
const RIPPLE: u8 = 6;
const STARLIGHT: u8 = 7;

/// Which way a wave goes: from left to right, and back.
const WAY: u8 = 1;
const BACK: u8 = 2;
/// How fast a wave goes: slowly, the speed that `OpenRazer` always sends and the maker's app calls medium, and fast. A lower number is faster.
const WAVE_SPEEDS: [u8; 3] = [0x4B, 0x28, 0x0F];
/// How long a star stays: long, medium, short.
const STAR_SPEEDS: [u8; 3] = [3, 2, 1];
/// The place of the medium speed in both.
const MEDIUM: u8 = 1;
/// The speed of a ring, medium.
const RIPPLE_SPEED: u8 = 0x28;
/// The effects whose speed can be chosen, where it can.
pub(super) const TIMED: [LightEffect; 3] = [
    LightEffect::Wave,
    LightEffect::WaveBack,
    LightEffect::Starlight,
];

/// What differs between the lights of the models.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Glow {
    /// The byte that stands for colours of its own choice, when it breathes and in its stars. The sources have 0 and 3; each model has the one that was
    /// seen on it, or that is in its firmware.
    pub random: Option<[u8; 2]>,
    /// Whether the speed can be chosen, and is read.
    pub speeds: bool,
}

impl Glow {
    pub(super) const PLAIN: Self = Self {
        random: None,
        speeds: false,
    };
}
/// How long a key stays lit after it was pressed: medium, of 1 to 3.
const REACTIVE_SPEED: u8 = 2;
/// The keys of a keyboard: the only light with these two effects here.
const KEYS_LED: u8 = 5;

/// The mouse's number of a light.
pub(super) fn led(zone: LightZone) -> Option<u8> {
    LEDS.iter().find(|l| l.0 == zone).map(|l| l.1)
}

pub(super) fn is_led(number: u8) -> bool {
    LEDS.iter().any(|l| l.1 == number)
}

/// The byte for a brightness; `None` above 100.
fn level(percent: u8) -> Option<u8> {
    let raw = u16::from(percent).checked_mul(255)?.checked_add(50)?;
    u8::try_from(raw.checked_div(100)?).ok()
}

/// Whether `raw` is the byte of a whole percentage.
pub(super) fn is_level(raw: u8) -> bool {
    level(percent(raw)) == Some(raw)
}

/// A brightness in percent. A light that is on is never 0.
pub(super) fn percent(raw: u8) -> u8 {
    let rounded = u16::from(raw)
        .saturating_mul(100)
        .saturating_add(127)
        .checked_div(255)
        .and_then(|p| u8::try_from(p).ok())
        .unwrap_or(100);
    if raw == 0 { 0 } else { rounded.max(1) }
}

pub(super) fn set_brightness(profile: u8, zone: LightZone, percent: u8) -> Option<Command> {
    let arguments = vec![profile, led(zone)?, level(percent)?];
    Some(Command::new(SET_BRIGHTNESS, 3, arguments))
}

/// `None` when the colour is missing or not used, or the effect or its speed cannot be chosen.
pub(super) fn set_light(glow: Glow, profile: u8, zone: LightZone, light: Light) -> Option<Command> {
    if light.effect == LightEffect::BreathingTwo {
        return breathing_two(profile, zone, light);
    }
    let led = led(zone)?;
    let plain = |effect| (6, vec![profile, led, effect]);
    let coloured = |effect, kind, c: Colour| {
        let arguments = vec![profile, led, effect, kind, 0, 1, c.r, c.g, c.b];
        (9, arguments)
    };
    let (length, arguments) = match (light.effect, light.colour, light.speed) {
        (LightEffect::Off, None, None) => plain(OFF),
        (LightEffect::Spectrum, None, None) => plain(SPECTRUM),
        (LightEffect::Static, Some(colour), None) => coloured(STATIC, 0, colour),
        (LightEffect::Breathing, Some(colour), None) => coloured(BREATHING, 1, colour),
        (LightEffect::Wave | LightEffect::WaveBack, None, speed) if led == KEYS_LED => {
            let way = if light.effect == LightEffect::Wave {
                WAY
            } else {
                BACK
            };
            let speed = glow.byte(speed, WAVE_SPEEDS)?;
            (6, vec![profile, led, WAVE, way, speed])
        }
        (LightEffect::BreathingRandom, None, None) => {
            let [breathing, _] = glow.random?;
            (6, vec![profile, led, BREATHING, breathing])
        }
        (LightEffect::Starlight, None, speed) if led == KEYS_LED => {
            let [_, stars] = glow.random?;
            let speed = glow.byte(speed, STAR_SPEEDS)?;
            (6, vec![profile, led, STARLIGHT, stars, speed])
        }
        (LightEffect::Ripple, Some(c), None) if led == KEYS_LED => (
            9,
            vec![profile, led, RIPPLE, 0, RIPPLE_SPEED, 1, c.r, c.g, c.b],
        ),
        (LightEffect::Reactive, Some(c), None) if led == KEYS_LED => (
            9,
            vec![profile, led, REACTIVE, 0, REACTIVE_SPEED, 1, c.r, c.g, c.b],
        ),
        (
            LightEffect::Off
            | LightEffect::Static
            | LightEffect::Breathing
            | LightEffect::Spectrum
            | LightEffect::Wave
            | LightEffect::Reactive
            | LightEffect::BreathingTwo
            | LightEffect::BreathingRandom
            | LightEffect::WaveBack
            | LightEffect::Starlight
            | LightEffect::Ripple
            | LightEffect::Other
            | LightEffect::Unknown(_),
            _,
            _,
        ) => return None,
    };
    Some(Command::new(SET_LIGHT, length, arguments))
}

impl Glow {
    /// The byte for a speed, medium when none is asked for; `None` when it cannot be chosen.
    fn byte(self, speed: Option<u8>, speeds: [u8; 3]) -> Option<u8> {
        if speed.is_some() && !self.speeds {
            return None;
        }
        let place = usize::from(speed.unwrap_or(MEDIUM));
        speeds.get(place).copied()
    }

    /// The speed for a byte, where speeds are read and it is one of those.
    fn speed(self, raw: u8, speeds: [u8; 3]) -> Option<u8> {
        let place = speeds.iter().position(|s| *s == raw);
        place
            .filter(|_| self.speeds)
            .and_then(|p| u8::try_from(p).ok())
    }
}

/// Two colours in turn: the effect with two colours in its command.
fn breathing_two(profile: u8, zone: LightZone, light: Light) -> Option<Command> {
    let (one, other) = (light.colour?, light.second?);
    let mut arguments = vec![profile, led(zone)?, BREATHING, 2, 0, 2];
    for c in [one, other] {
        arguments.extend([c.r, c.g, c.b]);
    }
    let command = Command::new(SET_LIGHT, 12, arguments);
    light.speed.is_none().then_some(command)
}

/// Whether `a` are the arguments of an effect that [`set_light`] makes.
pub(super) fn may_be_sent(length: u8, a: &[u8]) -> bool {
    let at = |i: usize| a.get(i).copied().unwrap_or(0);
    let end = |n: usize| a.iter().skip(n).all(|b| *b == 0);
    let layout = match (length, at(2)) {
        (6, OFF | SPECTRUM) => end(3),
        (9, STATIC) => (at(3), at(4), at(5)) == (0, 0, 1) && end(9),
        (9, BREATHING) => (at(3), at(4), at(5)) == (1, 0, 1) && end(9),
        (12, BREATHING) => (at(3), at(4), at(5)) == (2, 0, 2) && end(12),
        (6, BREATHING) => [0, 3].contains(&at(3)) && end(4),
        (6, WAVE) => {
            let way = [WAY, BACK].contains(&at(3)) && WAVE_SPEEDS.contains(&at(4));
            at(1) == KEYS_LED && way && end(5)
        }
        (6, STARLIGHT) => {
            let stars = [0, 3].contains(&at(3)) && STAR_SPEEDS.contains(&at(4));
            at(1) == KEYS_LED && stars && end(5)
        }
        (9, RIPPLE) => at(1) == KEYS_LED && (at(3), at(4), at(5)) == (0, RIPPLE_SPEED, 1) && end(9),
        (9, REACTIVE) => {
            at(1) == KEYS_LED && (at(3), at(4), at(5)) == (0, REACTIVE_SPEED, 1) && end(9)
        }
        // An open list: the effects that are not sent.
        _ => false,
    };
    is_led(at(1)) && layout
}

/// What the arguments of an answer say. An effect that cannot be described in full, such as
/// stars in one colour or a picture sent by a program, is an error and not half a value.
pub(super) fn light(glow: Glow, answer: &[u8]) -> Result<Light, ReadError> {
    let at = |i: usize| answer.get(i).copied().ok_or(ReadError::NoReply);
    let id = at(2)?;
    let unknown = ReadError::InvalidValue {
        what: "light effect",
        raw: u32::from(id),
    };
    let colour = Colour {
        r: at(6)?,
        g: at(7)?,
        b: at(8)?,
    };
    let (kind, rate, colours) = (at(3)?, at(4)?, at(5)?);
    // How many there are belongs to the effect: it can be left over from another one.
    let own = |place: usize| glow.random.is_some_and(|r| r.get(place) == Some(&kind));
    if (id, kind, colours) == (BREATHING, 2, 2) {
        let second = Colour {
            r: at(9)?,
            g: at(10)?,
            b: at(11)?,
        };
        return Ok(Light {
            effect: LightEffect::BreathingTwo,
            colour: Some(colour),
            second: Some(second),
            speed: None,
        });
    }
    let (effect, colour) = match (id, kind, colours) {
        (OFF, _, _) => (LightEffect::Off, None),
        (STATIC, _, 1) => (LightEffect::Static, Some(colour)),
        (BREATHING, 1, 1) => (LightEffect::Breathing, Some(colour)),
        (SPECTRUM, _, _) => (LightEffect::Spectrum, None),
        (WAVE, BACK, _) => (LightEffect::WaveBack, None),
        (WAVE, _, _) => (LightEffect::Wave, None),
        (BREATHING, _, 0) if own(0) => (LightEffect::BreathingRandom, None),
        (STARLIGHT, _, 0) if own(1) => (LightEffect::Starlight, None),
        (RIPPLE, _, 1) => (LightEffect::Ripple, Some(colour)),
        (REACTIVE, _, 1) => (LightEffect::Reactive, Some(colour)),
        // An open list: the effects the mouse may have besides.
        _ => return Err(unknown),
    };
    let speed = match id {
        WAVE => glow.speed(rate, WAVE_SPEEDS),
        STARLIGHT => glow.speed(rate, STAR_SPEEDS),
        // An open list: the effects whose speed is not read.
        _ => None,
    };
    Ok(Light {
        effect,
        colour,
        second: None,
        speed,
    })
}
