// derived-upstream (facts only, no code): the order of the state and of the write is that of OpenSCQ30, lib/src/devices/soundcore/
// a3936/packets/state_update_packet.rs:97-100, common/structures/custom_hear_id.rs:81-120 and
// common/packet/outbound/set_equalizer_and_custom_hear_id.rs:60-113; for the other models a3062, a3035, a3954 and d1202 packets/outbound.rs,
// commit b9d2bab0ce94dfd4cfe24ecded80b8c50150f817, GPL-3.0.
// observed, second hand: the values are those of the vendor's app in PairFree, data/soundcore/reports/A3936_06.43.txt, commit
// 0ebba7871fb916dfbd3cf61c94c54fe7cfde4951, GPL-3.0 (Space A40), and of the real devices in the sources each constant names.

//! The equalizer write that carries the hearing test (`HearID`) back (`03 87`): the Space A40, Liberty 4 Pro, R60i NC, Space One and Space One Pro.
//!
//! The write has two bytes before `HearID` that no state reports in full (on the Space A40 the gender and the age), and nothing shows what the
//! vendor's app puts there for a user with a test. So the body is built only for devices that report exactly what those of the
//! sources did: `HearID` off, no curves, no time and no genre. With anything else the write is refused, and nobody's hearing profile is
//! written over. From the switch to the genre every byte goes back as it was read. The two bytes before the switch are the model's own constants:
//! where the state has one of them with another value, nothing is sent. The two-channel models report only the second, the Space One and the Space One Pro
//! both. The one exception is the first on the Space One Pro ([`HearingWrite::SPACE_ONE_PRO`]).

use std::fmt;

use super::{EqChange, EqError, EqFormat, drc_channel};

/// The longest run of `HearID` bytes: the switch, two curves, the time, the type, two custom curves and the genre.
const MOST: usize = 48;
/// The time, the type and the genre, with the switch.
const FIXED: usize = 8;
/// The bytes of a curve.
const CURVE: usize = 10;

/// A curve that is not there: `ff` nine times and a 0, as earbuds report it and the vendor's app sends it.
const ABSENT: [u8; CURVE] = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0];
/// The same on a Space One Pro and an R60i NC.
const ALL_FF: [u8; CURVE] = [0xff; CURVE];
/// The same on a Liberty 4 Pro.
const ALL_ZERO: [u8; CURVE] = [0; CURVE];

/// The copy of the curve at the end of the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CurveCopy {
    /// After compression.
    Compressed,
    /// The curve itself.
    Same,
    /// The curve itself, with a 0 after each band.
    Spaced,
}

/// How a model's write carries `HearID`, and what a device without a hearing test reports.
#[derive(Debug, PartialEq, Eq)]
pub struct HearingWrite {
    /// The ids and the bands.
    format: &'static EqFormat,
    /// The two bytes before the switch.
    before: [u8; 2],
    /// What the state may have in the byte before the switch. Another value would be changed by the write.
    reported: &'static [u8],
    /// Whether a real one is known to keep its own value in the first of the two bytes, whatever is sent. If not, a state that has the byte must
    /// have what the write sends.
    keeps_first: bool,
    /// The curves that say there is no test.
    curves: &'static [[u8; CURVE]],
    /// The times that say so.
    times: &'static [[u8; 4]],
    /// The types that say so.
    kinds: &'static [u8],
    /// The last band of an own curve, which is not shown. That of a preset is 0.
    last_of_own: u8,
    copy: CurveCopy,
    /// The zeros at the end.
    zeros: usize,
}

impl HearingWrite {
    /// The Space A40: 92 bytes. The recording has seven of these writes, all to earbuds without a hearing test, with `ff` for the gender.
    pub const SPACE_A40: Self = Self {
        format: &EqFormat::TWO_CHANNELS,
        before: [0xFF, 0xFF],
        reported: &[0xFF],
        keeps_first: false,
        curves: &[ABSENT],
        times: &[[0; 4]],
        kinds: &[0],
        last_of_own: 120,
        copy: CurveCopy::Compressed,
        zeros: 0,
    };
    /// The Liberty 4 Pro: 114 bytes. Two writes of the vendor's app are recorded (`SoundcoreNext` `core/data/a3954-eq-presets.json`, c1bf3e6), with
    /// `ff ff` before the switch. Its owner set two presets and an own curve from a state with 0 there (`a3954-settings/issues/04` and `05`), and the notes do
    /// not say what the earbuds reported in that byte afterwards. So a state with 0 is not written to, and every state we know of has 0.
    pub const LIBERTY_4_PRO: Self = Self {
        curves: &[ALL_ZERO, ABSENT],
        copy: CurveCopy::Spaced,
        zeros: 2,
        ..Self::SPACE_A40
    };
    /// The R60i NC: 114 bytes. `r60i-control` `docs/protocol.md:423-444` and `:479` (2719f54) set presets and an own curve on a real one. It reported `ff`
    /// before the switch and 0 after the write (`:259-261`), so a state with `ff` there is not written to: no source has a write that keeps it.
    pub const R60I_NC: Self = Self {
        format: &EqFormat::MAYBE_HEAR_ID,
        before: [0, 0],
        reported: &[0],
        curves: &[ABSENT, ALL_FF],
        times: &[[0; 4], [0xFF, 0, 0, 0]],
        kinds: &[0, 0xFF],
        ..Self::LIBERTY_4_PRO
    };
    /// The Space One Pro: 53 bytes. `SoundcoreNext` `core/data/a3062-eq-custom.json` and `a3062-eq-presets.json` have the state before and after a write to
    /// a real one: nothing but the preset and the bands differs. An own curve ends in 0 there; `OpenSCQ30` has 120, and the real one decides.
    /// Byte 35 of the state, the first of the two before the switch, was `1e` before the write of 0 in `a3062-eq-custom.json` and `1e` after it: the
    /// headphones keep their own, so it is not compared.
    pub const SPACE_ONE_PRO: Self = Self {
        format: &EqFormat::ONE_CHANNEL_HEAR_ID,
        before: [0, 0],
        reported: &[0],
        keeps_first: true,
        curves: &[ALL_FF, ABSENT],
        last_of_own: 0,
        copy: CurveCopy::Same,
        zeros: 1,
        ..Self::SPACE_A40
    };
    /// The Space One: 53 bytes. `HeadphoneCatalyst` `Sources/SoundcoreDriver.swift:141-152` (943c229), whose author chose presets on a real one.
    /// It sends `ff ff` before the switch. Both published states have another value in the first, byte 35: `OpenSCQ30`'s `a3035.rs` (b9d2bab, firmware
    /// 06.87), with nothing else that differs, and its issue 206 (06.90). No source says what the byte is after a write, so such a state is not written to.
    pub const SPACE_ONE: Self = Self {
        format: &EqFormat::ONE_CHANNEL_HEAR_ID,
        zeros: 1,
        ..Self::SPACE_A40
    };

    /// Where the switch is, from the preset.
    const fn switch(&self) -> usize {
        match self.format.hear_id {
            Some(at) => at.switch,
            None => 0,
        }
    }

    /// Where the first of the two bytes before the switch is, from the preset. `None` where the state has only the second: the curves end before that.
    const fn first_at(&self) -> Option<usize> {
        let curves = self.format.channels.saturating_mul(CURVE).saturating_add(2);
        let first = self.switch().saturating_sub(2);
        if first < curves { None } else { Some(first) }
    }

    /// The `HearID` bytes from the switch to the genre.
    const fn length(&self) -> usize {
        FIXED.saturating_add(self.format.channels.saturating_mul(CURVE).saturating_mul(2))
    }

    /// The bytes of `HearID` and the one before it in an equalizer block, but for the genre.
    pub(in crate::soundcore) const fn in_block(&self) -> std::ops::Range<usize> {
        let switch = self.switch();
        switch.saturating_sub(1)..switch.saturating_add(self.length()).saturating_sub(2)
    }
}

/// The `HearID` bytes of a state, as reported: a write puts them back.
///
/// `Debug` prints only whether there is a hearing test: the bytes are its result.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct HearingBytes {
    write: &'static HearingWrite,
    /// The byte before that one, if the state has it: the first byte after the curves that is not `age`.
    first: Option<u8>,
    /// The byte before the switch.
    age: u8,
    /// From the switch to the genre; 0 after the model's length.
    bytes: [u8; MOST],
}

impl fmt::Debug for HearingBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HearingBytes")
            .field("untested", &self.is_untested())
            .finish_non_exhaustive()
    }
}

/// Takes the next `N` bytes off the front.
fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (head, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*head)
}

impl HearingBytes {
    /// The bytes of a device without a hearing test, which are the only ones a write is built on.
    #[must_use]
    pub fn untested(write: &'static HearingWrite) -> Self {
        let mut out = vec![0];
        let absent = write.curves.first().unwrap_or(&ABSENT);
        out.extend((0..write.format.channels).flat_map(|_| *absent));
        out.extend([0; 5]);
        out.extend((0..write.format.channels).flat_map(|_| *absent));
        let mut bytes = [0; MOST];
        for (to, from) in bytes.iter_mut().zip(out) {
            *to = from;
        }
        Self {
            write,
            first: write.first_at().map(|_| write.before[0]),
            age: write.reported.first().copied().unwrap_or_default(),
            bytes,
        }
    }

    /// Reads them from the equalizer block of a state, which starts at the preset. `None` if `block` is too short.
    #[must_use]
    pub fn decode(write: &'static HearingWrite, block: &[u8]) -> Option<Self> {
        let switch = write.switch();
        let read = block.get(switch..switch.checked_add(write.length())?)?;
        let mut bytes = [0; MOST];
        bytes.get_mut(..read.len())?.copy_from_slice(read);
        let first = match write.first_at() {
            Some(at) => Some(*block.get(at)?),
            None => None,
        };
        Some(Self {
            write,
            first,
            age: *block.get(switch.checked_sub(1)?)?,
            bytes,
        })
    }

    /// Whether they were read for a model with this write.
    #[must_use]
    pub fn is_for(&self, write: &HearingWrite) -> bool {
        self.write == write
    }

    /// The switch, the curves, the time, the type, the custom curves and the genre.
    fn parts(&self) -> Option<Parts<'_>> {
        let curves = self.write.format.channels.checked_mul(CURVE)?;
        let mut rest = self.bytes.get(..self.write.length())?;
        let [switch] = take(&mut rest)?;
        let (first, mut rest) = rest.split_at_checked(curves)?;
        let time = take(&mut rest)?;
        let [kind] = take(&mut rest)?;
        let (custom, mut rest) = rest.split_at_checked(curves)?;
        let genre = take(&mut rest)?;
        Some(Parts {
            switch,
            first,
            time,
            kind,
            custom,
            genre,
        })
    }

    /// Whether these are the bytes of a device of the sources, which had no hearing test.
    #[must_use]
    pub fn is_untested(&self) -> bool {
        let w = self.write;
        self.parts().is_some_and(|p| {
            let absent = |c: &[u8]| w.curves.iter().any(|known| known == c);
            p.switch == 0
                && w.reported.contains(&self.age)
                && (w.keeps_first || self.first.is_none_or(|first| first == w.before[0]))
                && w.times.contains(&p.time)
                && w.kinds.contains(&p.kind)
                && p.genre == [0; 2]
                && p.first
                    .chunks(CURVE)
                    .chain(p.custom.chunks(CURVE))
                    .all(absent)
        })
    }

    /// The body of the set command (`03 87`) for `change`: the preset, the genre, the curve for each earbud, two bytes, the
    /// hearing test as reported, and the curve for each earbud again, in the form of the model.
    ///
    /// # Errors
    /// [`EqError::HearingTest`] when the device reports anything but what those of the sources do,
    /// [`EqError::Unknown`] for an unknown preset, [`EqError::OutOfRange`] for a band outside -6..=6 dB.
    pub fn set_body(&self, change: EqChange) -> Result<Vec<u8>, EqError> {
        let w = self.write;
        let parts = self
            .parts()
            .filter(|_| self.is_untested())
            .ok_or(EqError::HearingTest)?;
        let (id, mut channel) = w.format.id_and_channel(change)?;
        if let (EqChange::Custom(_), Some(last)) = (change, channel.last_mut()) {
            *last = w.last_of_own;
        }
        let both = |curve: Vec<u8>| curve.repeat(w.format.channels);
        let mut out = id.to_le_bytes().to_vec();
        out.extend(parts.genre);
        out.extend(both(channel.to_vec()));
        out.extend(w.before);
        out.push(parts.switch);
        out.extend(parts.first);
        out.extend(parts.time);
        out.push(parts.kind);
        out.extend(parts.custom);
        out.extend(both(match w.copy {
            CurveCopy::Compressed => drc_channel(&channel).to_vec(),
            CurveCopy::Same => channel.to_vec(),
            CurveCopy::Spaced => channel.iter().flat_map(|band| [*band, 0]).collect(),
        }));
        out.extend(std::iter::repeat_n(0, w.zeros));
        Ok(out)
    }
}

struct Parts<'a> {
    switch: u8,
    first: &'a [u8],
    time: [u8; 4],
    kind: u8,
    custom: &'a [u8],
    genre: [u8; 2],
}

/// The writes of [`HearingWrite`]s have three lengths. Whether `body` is one of them with no hearing test in it, so that it holds nothing
/// personal.
pub(in crate::soundcore) fn untested_write(body: &[u8]) -> bool {
    [
        &HearingWrite::SPACE_A40,
        &HearingWrite::LIBERTY_4_PRO,
        &HearingWrite::R60I_NC,
        &HearingWrite::SPACE_ONE_PRO,
        &HearingWrite::SPACE_ONE,
    ]
    .into_iter()
    .any(|w| is_untested_write(w, body).unwrap_or(false))
}

fn is_untested_write(w: &'static HearingWrite, body: &[u8]) -> Option<bool> {
    let curves = w.format.channels.checked_mul(CURVE)?;
    let copies = match w.copy {
        CurveCopy::Compressed | CurveCopy::Same => curves,
        CurveCopy::Spaced => curves.checked_mul(2)?,
    };
    // the preset and the genre, the curves, the two bytes
    let test = curves.checked_add(6)?;
    let end = test.checked_add(w.length().checked_sub(2)?)?;
    if body.len() != end.checked_add(copies)?.checked_add(w.zeros)? {
        return Some(false);
    }
    let mut bytes = [0; MOST];
    let read = [body.get(test..end)?, body.get(2..4)?].concat();
    bytes.get_mut(..read.len())?.copy_from_slice(&read);
    let sent = HearingBytes {
        write: w,
        first: None,
        age: *w.reported.first()?,
        bytes,
    };
    Some(body.get(test.checked_sub(2)?..test)? == w.before && sent.is_untested())
}
