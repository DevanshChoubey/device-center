// derived-upstream (facts only, no code): the order of the state and of the write is that of OpenSCQ30, lib/src/devices/soundcore/
// a3936/packets/state_update_packet.rs:97-100, common/structures/custom_hear_id.rs:81-120 and
// common/packet/outbound/set_equalizer_and_custom_hear_id.rs:60-113, commit b9d2bab0ce94dfd4cfe24ecded80b8c50150f817, GPL-3.0.
// observed, second hand: the values are those of the vendor's app in PairFree, data/soundcore/reports/A3936_06.43.txt, commit
// 0ebba7871fb916dfbd3cf61c94c54fe7cfde4951, GPL-3.0.

//! The equalizer write of the Space A40 (`03 87`, 92 bytes), which carries the hearing test (`HearID`) back.
//!
//! The recording has seven of these writes, all to earbuds without a hearing test. The write has a byte for the
//! gender, which no state reports: it is `ff` in all seven, and nothing shows what the vendor's app puts there for a user with
//! a test (`OpenSCQ30` sends 0 to every one). So the body is built only for earbuds that report exactly what those of
//! the recording did. With anything else there the write is refused, and nobody's hearing profile is written over.

use std::fmt;

use super::{EQ_BLOCK_LENGTH, EqChange, EqError, EqFormat, drc_channel};

/// Length of the body: one byte less than the Liberty 4 NC's, which has one more at the end.
const BODY_LENGTH: usize = 92;
/// Where the bytes start in the equalizer block of the state: after the preset and the two channels.
const START: usize = 22;
/// The age, the switch, the two curves, their time, the type and the two custom curves.
const TEST_LENGTH: usize = 47;
/// The gender in every recorded write. The state has no byte for it.
const GENDER: u8 = 0xFF;

/// A curve that is not there: `ff` nine times and a 0, as the earbuds report it and the vendor's app sends it.
const ABSENT: [u8; 10] = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0];

/// What the earbuds of the recording report: no age, `HearID` off, no curves, no time, type 0 and genre 0.
const UNTESTED: HearingBytes = HearingBytes {
    age: 0xFF,
    switch: 0,
    curves: [ABSENT; 2],
    time: [0; 4],
    kind: 0,
    custom: [ABSENT; 2],
    genre: [0; 2],
};

/// The `HearID` bytes of a state, as reported: a write puts them back.
///
/// `Debug` prints only whether there is a hearing test: the bytes are its result.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct HearingBytes {
    age: u8,
    switch: u8,
    curves: [[u8; 10]; 2],
    time: [u8; 4],
    kind: u8,
    custom: [[u8; 10]; 2],
    genre: [u8; 2],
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
    /// The bytes of earbuds without a hearing test, which are the only ones a write is built on.
    #[must_use]
    pub const fn untested() -> Self {
        UNTESTED
    }

    /// Reads them from the equalizer block of a state, which starts at the preset. `None` if `block` is too short.
    #[must_use]
    pub fn decode(block: &[u8]) -> Option<Self> {
        let mut rest = block.get(START..EQ_BLOCK_LENGTH)?;
        let test = Self::take_test(&mut rest)?;
        Some(Self {
            genre: take(&mut rest)?,
            ..test
        })
    }

    /// All but the genre, in the order that the state and the write share.
    fn take_test(rest: &mut &[u8]) -> Option<Self> {
        let [age, switch] = take(rest)?;
        let curves = [take(rest)?, take(rest)?];
        let time = take(rest)?;
        let [kind] = take(rest)?;
        let custom = [take(rest)?, take(rest)?];
        Some(Self {
            age,
            switch,
            curves,
            time,
            kind,
            custom,
            genre: [0; 2],
        })
    }

    /// Whether these are the bytes of the recorded earbuds, which have no hearing test.
    #[must_use]
    pub fn is_untested(&self) -> bool {
        *self == UNTESTED
    }

    /// The body of the set command (`03 87`) for `change`: the preset, the genre, the curve for each earbud, the gender, the
    /// hearing test as reported, and the curve after compression for each earbud.
    ///
    /// # Errors
    /// [`EqError::HearingTest`] when the earbuds report anything but what those of the recording do,
    /// [`EqError::Unknown`] for an unknown preset, [`EqError::OutOfRange`] for a band outside -6..=6 dB.
    pub fn set_body(&self, change: EqChange) -> Result<Vec<u8>, EqError> {
        if !self.is_untested() {
            return Err(EqError::HearingTest);
        }
        let (id, channel) = EqFormat::TWO_CHANNELS.id_and_channel(change)?;
        let compressed = drc_channel(&channel);
        let mut out = Vec::with_capacity(BODY_LENGTH);
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&self.genre);
        out.extend_from_slice(&channel);
        out.extend_from_slice(&channel);
        out.extend_from_slice(&[GENDER, self.age, self.switch]);
        out.extend(self.curves.iter().flatten());
        out.extend_from_slice(&self.time);
        out.push(self.kind);
        out.extend(self.custom.iter().flatten());
        out.extend_from_slice(&compressed);
        out.extend_from_slice(&compressed);
        Ok(out)
    }
}

/// Whether `body` is a write of this kind with no hearing test in it, so that it holds nothing personal.
pub(in crate::soundcore) fn untested_write(body: &[u8]) -> bool {
    let read = || {
        let mut rest = body.get(2..)?;
        let genre = take(&mut rest)?;
        // the two curves
        let _: [u8; 20] = take(&mut rest)?;
        let [gender] = take(&mut rest)?;
        let test = HearingBytes::take_test(&mut rest)?;
        Some((gender, HearingBytes { genre, ..test }))
    };
    body.len() == BODY_LENGTH && read() == Some((GENDER, UNTESTED))
}

/// Where the hearing test is in an equalizer block that has none, but for the genre.
pub(in crate::soundcore) const TEST_IN_BLOCK: std::ops::Range<usize> = START..START + TEST_LENGTH;
