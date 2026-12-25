//! The mice that speak the protocol of [`super::mouse`], by the model number they answer.
//!
//! Which: the maker's app names one class of commands for each of its models (`CommonMsPan1080`), read out by
//! ravileal/epomaker-linux 792cf516, `crates/epomaker-registry/data/inventory.json` (`protoFamily`). Of these, the ones
//! whose cable has the id 3151:4026 or 402A, which is the kind with the receivers 402D and 5007. Another class, or
//! another cable, is another chip: not here. 2285 is not in that list; it was read on a real one by
//! `OpenMouse-Project/mouse-protocol` da38edb5, `src/gearhub/index.ts` lines 15 to 18.
//!
//! The highest resolution is the lower one of the maker's record for the model and the one `OpenMouse` gives for its sensor
//! (26000 for a PAW3395, 42000 for a PAW3950). For other sensors only the record is known, and that of 3053 says 3200 for a
//! PAW3395, so theirs are not changed.
//!
//! The highest rate is in the maker's name of the board (`..._1k_8k`: 1000 by cable, 8000 by the receiver). `OpenMouse` read
//! or set 8000 on five of these. One without such a name is set to 1000 at most.

use dc_core::input::LiftOff;

/// What may be changed on a mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Mouse {
    pub(super) id: u32,
    /// The highest resolution; 0 when it is not known well enough.
    pub(super) dpi: u16,
    /// The highest polling rate, in Hz.
    pub(super) rate: u16,
    /// Whether its debounce is in milliseconds. 3441 keeps twice that (epomaker-linux, `crates/pan1080-codec/src/lib.rs`).
    pub(super) debounce: bool,
    /// Its lift-off distances, in the order of their numbers; empty when its sensor's are not known.
    pub(super) heights: &'static [LiftOff],
}

/// The lift-off distances of a PAW3395 (1 and 2 mm): `OpenMouse` (`src/gearhub/index.ts` lines 146 to 157) and
/// d3m3nk0/attack-shark-r2-r3-linux a9e1841 (`r2-linux/docs/pan1080-protocol.md` lines 167 to 180).
const TWO: &[LiftOff] = &[LiftOff::Low, LiftOff::High];
/// The ones of a PAW3950 or 3955 (0.7, 1 and 2 mm), from the same two.
const THREE: &[LiftOff] = &LiftOff::ALL;

/// By the sensor in the maker's record; the one of 2285 is from `OpenMouse`.
const fn heights(id: u32, dpi: u16) -> &'static [LiftOff] {
    match (id, dpi) {
        // The board's name and the record give another sensor, or the record gives none.
        (2261 | 3540 | 3541 | 3766 | 3897, _) => &[],
        (3053, _) | (_, 26_000) => TWO,
        (3806 | 3849, _) | (_, 30_000 | 42_000) => THREE,
        (_, _) => &[],
    }
}

/// Those whose settings were changed on a real one and read back: 1755 and 1851 (`OpenMouse`,
/// `docs/ajazz-aj159-apex.md`, `docs/ajazz-aj179-pro.md`), 1893 (`src/gearhub/index.ts`).
pub(super) const SEEN: [u32; 3] = [1755, 1851, 1893];

const fn mouse(id: u32, dpi: u16, rate: u16) -> Mouse {
    Mouse {
        id,
        dpi,
        rate,
        debounce: id != 3441,
        heights: heights(id, dpi),
    }
}

/// The mouse with this model number.
pub(super) fn find(id: u32) -> Option<Mouse> {
    MICE.iter().find(|m| m.id == id).copied()
}

#[rustfmt::skip]
pub(super) static MICE: &[Mouse] = &[
    mouse(1227, 0, 1000),
    mouse(1352, 26000, 1000),
    mouse(1476, 0, 1000),
    mouse(1643, 26000, 8000),
    mouse(1660, 26000, 8000),
    mouse(1754, 26000, 8000),
    mouse(1755, 42000, 8000),
    mouse(1764, 26000, 8000),
    mouse(1771, 0, 1000),
    mouse(1842, 0, 1000),
    mouse(1851, 26000, 8000),
    mouse(1852, 42000, 8000),
    mouse(1893, 42000, 8000),
    mouse(1904, 0, 1000),
    mouse(1916, 0, 1000),
    mouse(1927, 26000, 8000),
    mouse(1972, 26000, 8000),
    mouse(1976, 26000, 8000),
    mouse(2036, 26000, 8000),
    mouse(2105, 26000, 8000),
    mouse(2251, 0, 1000),
    mouse(2261, 42000, 8000),
    mouse(2280, 0, 1000),
    mouse(2285, 26000, 8000),
    mouse(2346, 0, 1000),
    mouse(2347, 26000, 8000),
    mouse(2460, 0, 1000),
    mouse(2475, 0, 1000),
    mouse(2484, 0, 1000),
    mouse(2492, 26000, 8000),
    mouse(2524, 26000, 8000),
    mouse(2557, 26000, 8000),
    mouse(2682, 0, 1000),
    mouse(2685, 26000, 8000),
    mouse(2843, 30000, 8000),
    mouse(2944, 30000, 8000),
    mouse(2987, 30000, 8000),
    mouse(3009, 42000, 8000),
    mouse(3053, 0, 8000),
    mouse(3109, 42000, 8000),
    mouse(3190, 42000, 8000),
    mouse(3346, 30000, 8000),
    mouse(3426, 26000, 8000),
    mouse(3441, 0, 1000),
    mouse(3540, 26000, 8000),
    mouse(3541, 26000, 8000),
    mouse(3665, 30000, 8000),
    mouse(3766, 42000, 8000),
    mouse(3767, 42000, 8000),
    mouse(3806, 0, 8000),
    mouse(3829, 26000, 1000),
    mouse(3849, 0, 8000),
    mouse(3897, 26000, 8000),
];
