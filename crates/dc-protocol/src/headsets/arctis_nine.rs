//! Answers of the `SteelSeries` Arctis 9, from its transmitter.
//!
//! An answer does not name its question, and is filled up with zeros. So each is taken only in its own shape: the versions
//! are 1, 1; the status starts with AA; a sidetone is one of four bytes, and a time two bytes of whole minutes.
//!
//! The battery is a voltage, and the sources that turn it into a percentage do not say how: it is not shown.
//!
//! derived-upstream: milescoviello/steelmc 7f97b20b, `arctis/src/protocol.rs`, read from the transmitter's firmware 1.1 and tried
//! on a real one.

/// The sidetone the maker's app calls off, low, medium and high: -64, -18, -8 and -3 dB as signed bytes (L41).
pub const SIDETONES: [u8; 4] = [0xC0, 0xEE, 0xF8, 0xFD];
/// The longest time until it switches off, in minutes (L50).
const LONGEST: u16 = 90;

/// Whether all after the first `n` bytes is 0.
pub(super) fn alone(bytes: &[u8], n: usize) -> bool {
    bytes.len() > n && bytes.iter().skip(n).all(|b| *b == 0)
}

/// Whether its firmware is the one whose commands are known (`10`, L124). `None` for another report.
#[must_use]
pub fn is_known(bytes: &[u8]) -> Option<bool> {
    // The status starts with one of these two.
    match bytes {
        [0xAA | 0x55, ..] | [] | [_] => None,
        [major, minor, ..] => Some((*major, *minor) == (1, 1)),
    }
}

/// Whether the headset is connected (`20`, L160-L166). The inner `None`: the transmitter is starting. `None` for another
/// report.
#[must_use]
pub fn connected(bytes: &[u8]) -> Option<Option<bool>> {
    match bytes {
        [0xAA, connection, ..] => Some(Some(*connection == 1)),
        [0x55, ..] => Some(None),
        _ => None,
    }
}

/// The sidetone, 0 to 3 (`16`, L128). `None` for another report, and for a level the maker's app does not have.
#[must_use]
pub fn sidetone(bytes: &[u8]) -> Option<u8> {
    let level = bytes.first().filter(|_| alone(bytes, 1))?;
    let at = SIDETONES.iter().position(|s| s == level)?;
    u8::try_from(at).ok()
}

/// The minutes until it switches off, 0 for never (`14`, L126: seconds, high byte first). `None` for another report.
#[must_use]
pub fn power_off(bytes: &[u8]) -> Option<u8> {
    let [high, low, ..] = bytes else {
        return None;
    };
    let seconds = u16::from_be_bytes([*high, *low]);
    let whole = seconds.checked_rem(60)? == 0;
    let minutes = seconds.checked_div(60)?;
    let ours = alone(bytes, 2) && whole && minutes <= LONGEST;
    u8::try_from(minutes).ok().filter(|_| ours)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(start: &[u8]) -> Vec<u8> {
        let mut bytes = start.to_vec();
        bytes.resize(64, 0);
        bytes
    }

    // Made up, in the layouts named above.
    #[test]
    fn each_answer_is_taken_only_in_its_shape() {
        let status = report(&[0xAA, 1, 0x0F, 0x20, 3, 0, 0xF8, 1, 0xEE, 100, 100, 1]);
        let (versions, low, half) = (report(&[1, 1, 2, 0]), report(&[0xEE]), report(&[7, 8]));
        assert_eq!(connected(&status), Some(Some(true)));
        assert_eq!(connected(&report(&[0xAA, 2])), Some(Some(false)));
        assert_eq!(connected(&report(&[0x55])), Some(None));
        assert_eq!(is_known(&versions), Some(true));
        assert_eq!(is_known(&report(&[1, 2])), Some(false));
        assert_eq!(sidetone(&low), Some(1));
        assert_eq!(power_off(&half), Some(30));
        assert_eq!(power_off(&report(&[])), Some(0));
        assert_eq!(power_off(&report(&[0x15, 0x18])), Some(90));
        // What answers something else, a time that is no whole minute, one that is too long, and nothing.
        for other in [&status, &versions, &half] {
            assert_eq!(sidetone(other), None);
        }
        for other in [
            &status,
            &versions,
            &low,
            &report(&[0x15, 0x54]),
            &Vec::new(),
        ] {
            assert_eq!(power_off(other), None);
        }
        assert_eq!(is_known(&status), None);
        assert_eq!(connected(&low), None);
        // A level that was set with another program.
        assert_eq!(sidetone(&report(&[0xF0])), None);
    }
}
