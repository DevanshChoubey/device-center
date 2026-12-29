//! How a resolution is written, for each sensor.
//!
//! In the first protocol a stage is four bytes: one for each direction, then four bits for each of them, then a check
//! byte. Bits 2 and 3 are the high end of the number, bit 0 doubles, and bit 1 means another range. The PAW3955 has six
//! bytes in a table of its own: two for each direction, a byte that doubles, and the check byte. The second protocol
//! has plain numbers.
//!
//! Sources: ATK HUB as read in `OpenMouse-Project/mouse-protocol` `da38edb5`, `src/atk/index.ts` and
//! `src/bitmouse/index.ts`; `NasirA1991/atk-control` `72a98010`, `atk_control/protocol.py`; `qwerpik/gryzon` `6146f2fa`,
//! `src/proto.rs`, which was written to a PAW3955. Two of them disagree on two sensors:
//! - PAW3395SE: `atk-control` counts it in steps of 50, `OpenMouse` by a list with gaps. A real R1 SE+ settles it: its bytes
//!   12, 25 and 4B are 800, 1600 and 3200 by the list, and 950, 1900 and 3800 without it (`docs/atk-testing.md`).
//! - PAW3955: `atk-control` reads the four bytes, the others the table at 1B00. A real A9 Ultimate+ took it there.
//!
//! For PAW3311 and PAW3315 in the first protocol nothing settles it: there they are not read.

use dc_core::input::{Dpi, Limits};

use super::Sensor;
use super::talk::{check, sums};

/// The codes from 1 to 235 that a PAW3395SE does not have.
const GAPS: [u8; 35] = [
    7, 13, 20, 26, 33, 40, 46, 53, 60, 66, 73, 80, 86, 93, 100, 106, 113, 120, 126, 133, 140, 146,
    153, 160, 166, 173, 180, 186, 193, 200, 206, 213, 220, 226, 233,
];

/// Lowest, highest, and the distance between two.
type Range = (u16, u16, u16);

/// The ranges of `sensor` that can be written, the most useful first; none when how it writes one is not certain.
fn ranges(sensor: Sensor, second: bool) -> &'static [Range] {
    match sensor {
        Sensor::P3395 | Sensor::P3395Ultra => &[(100, 26_000, 50)],
        Sensor::P3950 => &[(50, 30_000, 50)],
        Sensor::Ultra | Sensor::P3955 => &[(50, 30_000, 50), (10, 10_000, 10)],
        Sensor::Om76 => &[(100, 10_000, 10), (100, 30_000, 100), (200, 45_000, 200)],
        Sensor::Core26k => &[(50, 10_000, 50), (100, 26_000, 100)],
        Sensor::Se => &[(200, 10_000, 50), (200, 18_000, 100)],
        Sensor::P3311 if second => &[(200, 15_000, 100)],
        Sensor::P3315 if second => &[(200, 16_000, 100)],
        Sensor::P3311 | Sensor::P3315 | Sensor::Unknown => &[],
    }
}

/// The values `sensor` takes, chosen so that every stage in use is one of them; `None` when none fit.
pub(super) fn limits(
    sensor: Sensor,
    second: bool,
    stages: &[Dpi],
    (fewest, most): (u8, u8),
) -> Option<Limits> {
    let has = |(min, max, step): &&Range| {
        let fits = |v: u16| {
            let steps = v.checked_sub(*min).and_then(|v| v.checked_rem(*step));
            v <= *max && steps == Some(0)
        };
        stages.iter().all(|d| fits(d.x) && fits(d.y))
    };
    let (min, max, step) = *ranges(sensor, second).iter().find(has)?;
    Some(Limits::Dpi {
        min,
        max,
        step,
        stages: most,
        fewest,
    })
}

/// Where the first protocol keeps the stages of `sensor`, and how many bytes each has.
pub(super) fn place(sensor: Sensor) -> Option<(u16, u8)> {
    if sensor == Sensor::P3955 {
        Some((super::AT_WIDE_STAGES, 6))
    } else {
        (!ranges(sensor, false).is_empty()).then_some((super::AT_STAGES, 4))
    }
}

/// One direction of a stage of four bytes.
fn axis(sensor: Sensor, byte: u8, bits: u8) -> Option<u16> {
    let code = u32::from(byte) | u32::from((bits >> 2) & 3) << 8;
    if sensor == Sensor::Se {
        let gaps = GAPS.iter().filter(|g| **g < byte).count();
        let known = (1..=235).contains(&byte) && !GAPS.contains(&byte) && bits & !2 == 0;
        let step = usize::from(byte).checked_sub(gaps).filter(|_| known)?;
        let value = u16::try_from(step).ok()?.checked_mul(50)?;
        return value.checked_mul(if bits & 2 == 0 { 1 } else { 2 });
    }
    // From which value the codes count, and how far apart two of them are.
    let fine = matches!(sensor, Sensor::Ultra | Sensor::Om76);
    let (start, step) = match (fine, bits & 2 != 0) {
        // `m933-configurator` `a9fa26b2`, `configurator/M933.cs`, `DecodeDpi`; `OpenMouse` `ef29e64d`, `docs/redragon-m933-ult.md`.
        (true, true) if sensor == Sensor::Om76 => (0, 100),
        (true, true) => (10_050, 50),
        (true, false) => (10, 10),
        (false, false) => (50, 50),
        // A bit nobody knows here: it is not read as if it were not set.
        (false, true) => return None,
    };
    let base = code.checked_mul(step)?.checked_add(start)?;
    let times = if bits & 1 == 0 { 1 } else { 2 };
    u16::try_from(base.checked_mul(times)?).ok()
}

/// The byte and the four bits of `value`.
fn coded(sensor: Sensor, value: u16) -> Option<(u8, u8)> {
    if sensor == Sensor::Se {
        let double = value > 10_000;
        let step = usize::from((if double { value / 2 } else { value }) / 50);
        let mut codes = (1..=235_u8).filter(|c| !GAPS.contains(c));
        return Some((codes.nth(step.checked_sub(1)?)?, u8::from(double) << 1));
    }
    if sensor == Sensor::Om76 && value > 10_000 {
        let double = value > 30_000;
        let code = if double { value / 200 } else { value / 100 };
        let [low, high] = code.to_le_bytes();
        return (high <= 3).then_some((low, high << 2 | if double { 3 } else { 2 }));
    }
    let fine = matches!(sensor, Sensor::Ultra | Sensor::Om76);
    let (code, range) = match (fine, value > 10_000) {
        (true, true) => (value.checked_sub(10_050)? / 50, 2),
        (true, false) => ((value / 10).checked_sub(1)?, 0),
        (false, _) => ((value / 50).checked_sub(1)?, 0),
    };
    let [low, high] = code.to_le_bytes();
    (high <= 3).then_some((low, high << 2 | range))
}

/// The resolution of the bytes of a stage; `None` when they are not one.
pub(super) fn decode(sensor: Sensor, stage: &[u8]) -> Option<Dpi> {
    if !sums(stage) {
        return None;
    }
    match (sensor, stage) {
        (Sensor::P3955, [a, b, c, d, doubled, _]) => {
            let axis = |low: u8, high: u8, bit: u8| {
                let value = u16::from_le_bytes([low, high]).checked_add(1)?;
                value.checked_mul(if doubled & bit == 0 { 1 } else { 2 })
            };
            (doubled & !0x11 == 0).then_some(())?;
            Some(Dpi {
                x: axis(*a, *b, 1)?,
                y: axis(*c, *d, 0x10)?,
            })
        }
        (Sensor::P3955, _) => None,
        (_, [x, y, bits, _]) if place(sensor).is_some() => Some(Dpi {
            x: axis(sensor, *x, bits & 0x0F)?,
            y: axis(sensor, *y, bits >> 4)?,
        }),
        _ => None,
    }
}

/// The bytes of a stage with `dpi`; `None` when they would not be read back as exactly that.
pub(super) fn encode(sensor: Sensor, dpi: Dpi) -> Option<Vec<u8>> {
    let mut stage = if sensor == Sensor::P3955 {
        let [a, b] = dpi.x.checked_sub(1)?.to_le_bytes();
        let [c, d] = dpi.y.checked_sub(1)?.to_le_bytes();
        vec![a, b, c, d, 0]
    } else {
        let (x, x_bits) = coded(sensor, dpi.x)?;
        let (y, y_bits) = coded(sensor, dpi.y)?;
        vec![x, y, y_bits << 4 | x_bits]
    };
    stage.push(check(&stage));
    (decode(sensor, &stage) == Some(dpi)).then_some(stage)
}
