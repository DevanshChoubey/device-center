//! How the first protocol writes a resolution: a byte and four bits for each direction.
//!
//! Source: `NasirA1991/atk-control` `b4959f86`, `atk_control/protocol.py` (`decode_dpi_axis`, `encode_dpi_axis`);
//! the X1 Pro Max traces of `OpenMouse-Project/mouse-protocol` show the same for its sensor.

use dc_core::input::Dpi;

use super::Sensor;
use super::talk::sums;

/// The lowest resolution offered, and the distance between two.
pub(super) const STEP: u16 = 50;

/// The highest resolution of `sensor`; `None` when how it writes one is not known for certain.
pub(super) fn highest(sensor: Sensor) -> Option<u16> {
    match sensor {
        Sensor::P3395 | Sensor::Core26k => Some(26_000),
        Sensor::P3950 | Sensor::Ultra => Some(30_000),
        Sensor::Se | Sensor::P3955 | Sensor::Stepped | Sensor::Unknown => None,
    }
}

/// One direction of a stage.
fn axis(sensor: Sensor, byte: u8, bits: u8) -> Option<u16> {
    let code = u32::from(byte) | u32::from((bits >> 2) & 3) << 8;
    let base = match sensor {
        Sensor::Ultra if bits & 2 != 0 => 10_050 + code * 50,
        Sensor::Ultra => (code + 1) * 10,
        _ => (code + 1) * 50,
    };
    let value = if bits & 1 == 0 { base } else { base * 2 };
    u16::try_from(value).ok()
}

/// The byte and the four bits of `value`, keeping of `old` what says nothing about the value.
fn coded(sensor: Sensor, value: u16, old: u8) -> Option<(u8, u8)> {
    let (code, kept) = match sensor {
        Sensor::Ultra if value > 10_000 => ((value.checked_sub(10_050)?) / 50, 2),
        Sensor::Ultra => ((value / 10).checked_sub(1)?, 0),
        _ => ((value / 50).checked_sub(1)?, old & 2),
    };
    let [low, high] = code.to_le_bytes();
    (high <= 3).then_some((low, high << 2 | kept))
}

/// The resolution of the four bytes of a stage; `None` when they are not one.
pub(super) fn decode(sensor: Sensor, stage: [u8; 4]) -> Option<Dpi> {
    highest(sensor)?;
    let [x, y, bits, _] = stage;
    if !sums(&stage) {
        return None;
    }
    Some(Dpi {
        x: axis(sensor, x, bits & 0x0F)?,
        y: axis(sensor, y, bits >> 4)?,
    })
}

/// The four bytes of a stage with `dpi`, from the `old` four.
pub(super) fn encode(sensor: Sensor, dpi: Dpi, old: [u8; 4]) -> Option<[u8; 4]> {
    let max = highest(sensor)?;
    let fits = |v: u16| v >= STEP && v <= max && v % STEP == 0;
    if !fits(dpi.x) || !fits(dpi.y) {
        return None;
    }
    let (x, x_bits) = coded(sensor, dpi.x, old[2] & 0x0F)?;
    let (y, y_bits) = coded(sensor, dpi.y, old[2] >> 4)?;
    let bits = y_bits << 4 | x_bits;
    let check = super::V1_SUM.wrapping_sub(x.wrapping_add(y).wrapping_add(bits));
    Some([x, y, bits, check])
}
