//! The L7 and A7 V2 families: numbered feature reports, every byte after the number inverted.
//!
//! derived-upstream: alexfrih/mchose-linux `9d6ee203` `PROTOCOL.md`, OpenMouse-Project/mouse-protocol `da38edb5`
//! `src/mchose/index.ts`; the reply bytes of the tests are of an L7 Pro+ (the latter's `captures/`).

use std::time::Duration;

/// The number of the short report, and its length without the number.
pub const SHORT: (u8, usize) = (0x11, 20);
/// The same of the long one.
pub const LONG: (u8, usize) = (0x12, 64);
/// The reports the interface must have.
pub const REPORTS: &[(u8, usize)] = &[SHORT, LONG];
/// How long the device needs before a question can be read.
pub const WAIT: Duration = Duration::from_millis(90);
/// How long a written configuration needs.
pub const SETTLE: Duration = Duration::from_millis(500);

/// Reading the battery.
pub const BATTERY: u16 = 0x1106;
/// Reading the configuration.
pub const CONFIG: u16 = 0x1267;
/// Writing it.
pub const WRITE: u16 = 0x1257;

/// The bytes of the configuration.
pub const BLOCK: usize = 63;
/// The stages there are.
pub const STAGES: usize = 6;
/// The rates, by their number.
pub const RATES: [u16; 6] = [125, 500, 1000, 2000, 4000, 8000];
/// The longest wait for a key press.
pub const MOST_DEBOUNCE: u8 = 20;

/// A question: `command` is the report number and the command byte.
#[must_use]
pub fn question(command: u16) -> Vec<u8> {
    let [number, byte] = command.to_be_bytes();
    let length = if number == SHORT.0 { SHORT.1 } else { LONG.1 };
    let mut report = vec![0xFF; length.saturating_add(1)];
    if let [first, second, ..] = report.as_mut_slice() {
        (*first, *second) = (number, !byte);
    }
    report
}

/// The report that writes `block`.
#[must_use]
pub fn write(block: &[u8; BLOCK]) -> Vec<u8> {
    let mut report = question(WRITE);
    for (to, from) in report.iter_mut().skip(2).zip(block) {
        *to = !from;
    }
    report
}

/// What follows the command in the answer to `command`, not inverted any more; `None` when the report answers
/// something else, or is what a device says that has nothing to say.
#[must_use]
pub fn answer(command: u16, report: &[u8]) -> Option<Vec<u8>> {
    let [number, byte] = command.to_be_bytes();
    match report {
        [n, echo, rest @ ..] if *n == number && *echo == !byte => {
            Some(rest.iter().map(|b| !b).collect())
        }
        _ => None,
    }
}

/// What the battery answer says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Power {
    /// The mouse's own product id, through a receiver too.
    pub product: u16,
    /// Whether the receiver reaches it. A cable has no such flag.
    pub linked: bool,
    /// In percent; `None` when it says none.
    pub percent: Option<u8>,
    /// Whether it charges.
    pub charging: Option<bool>,
}

/// Reads the answer to [`BATTERY`]: ids, firmware, flags, level and charging.
#[must_use]
pub fn power(data: &[u8]) -> Option<Power> {
    let [v0, v1, p0, p1, _, _, _, _, flags, level, charging, ..] = data else {
        return None;
    };
    if !super::VENDORS.contains(&u16::from_le_bytes([*v0, *v1])) {
        return None;
    }
    let product = u16::from_le_bytes([*p0, *p1]);
    // Bit 3 is the link (seen on an L7 Pro+ receiver). One project reads bit 4 for the A7 V2: either is taken.
    let link = if super::models::is_l7(product) {
        0x08
    } else {
        0x18
    };
    Some(Power {
        product,
        linked: flags & link != 0,
        percent: (1..=100).contains(level).then_some(*level),
        charging: match charging {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        },
    })
}

/// The configuration in an answer to [`CONFIG`]; `None` when it does not look like one.
#[must_use]
pub fn block(data: &[u8]) -> Option<[u8; BLOCK]> {
    let block: [u8; BLOCK] = data.get(..BLOCK)?.try_into().ok()?;
    let count = block[16];
    let stage = |byte: u8| byte & 0x0F < count;
    let rate = |byte: u8| usize::from(byte >> 4) < RATES.len();
    let used = (0..usize::from(count)).all(|i| {
        let at = 4 + 2 * i;
        block
            .get(at..at + 2)
            .is_some_and(|d| u16::from_le_bytes([d[0], d[1]]) >= 50)
    });
    let plausible = (1..=STAGES).contains(&usize::from(count))
        && [block[1], block[2]]
            .into_iter()
            .all(|b| stage(b) && rate(b))
        && used;
    plausible.then_some(block)
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    if [BATTERY, CONFIG].iter().any(|c| bytes == question(*c)) {
        return answer_to(bytes);
    }
    let [number, echo, rest @ ..] = bytes else {
        return None;
    };
    let plain: Vec<u8> = rest.iter().map(|b| !b).collect();
    let writes = (*number, !*echo) == (LONG.0, WRITE.to_be_bytes()[1])
        && bytes.len() == LONG.1.saturating_add(1)
        && block(&plain).is_some();
    writes.then_some(WRITE)
}

fn answer_to(question: &[u8]) -> Option<u16> {
    let [number, byte, ..] = question else {
        return None;
    };
    Some(u16::from_be_bytes([*number, !byte]))
}
