//! The G3 V2 and the A7e: 64-byte reports without a number on a collection of the maker's own.
//!
//! derived-upstream, facts only: `alexfrih/mchose-linux` `9d6ee203` `PROTOCOL.md` and `src/g3.rs`, tried there on a G3 V2
//! (firmware 2.3.5). Its receiver keeps a copy of the configuration of its own and did not pass a write on: the settings are
//! only read and written by cable. The lift-off height is left as it is: this project counts it from 1, `M-RustHub` from 0.

use std::time::Duration;

/// The reports the interface must take: without number, of 64 bytes.
pub const REPORTS: &[(u8, usize)] = &[(0, LENGTH)];
/// The length of a report without its number.
pub const LENGTH: usize = 64;
/// How long an answer is waited for.
pub const LIMIT: Duration = Duration::from_millis(500);
/// How long a written configuration needs.
pub const SETTLE: Duration = Duration::from_millis(60);

const SYNC: u8 = 0x55;
const ACK: u8 = 0xAA;

/// Reading the battery.
pub const BATTERY: u16 = 0x5530;
/// Whether the receiver reaches the mouse: 1 when it does. Four projects read it like that and one the other way round.
pub const LINK: u16 = 0x55ED;
/// Reading the configuration.
pub const CONFIG: u16 = 0x550E;
/// Writing it.
pub const WRITE: u16 = 0x550F;

const CONFIG_ARGS: [u8; 8] = [0xA5, 0x0B, 0x30, 0x01, 0x01, 0x01, 0x00, 0x00];
const BATTERY_ARGS: [u8; 8] = [0xA5, 0x0B, 0x2E, 0x01, 0x01, 0x01, 0x00, 0x00];
/// What a written configuration begins with.
const WRITE_HEADER: [u8; 10] = [SYNC, 0x0F, 0xAE, 0x0A, 0x30, 0x01, 0x01, 0x01, 0x00, 0x00];

/// The stages there are.
pub const STAGES: usize = 6;
/// The rates, by their number from 1.
pub const RATES: [u16; 4] = [125, 250, 500, 1000];
/// The resolutions, from the model's configuration in the maker's driver.
pub const DPI: (u16, u16) = (200, 12000);

/// The longest wait for a button, in milliseconds.
pub const MOST_DEBOUNCE: u8 = 20;
/// The most minutes until it sleeps.
pub const MOST_SLEEP: u8 = 100;

/// The configuration as the device sends it, without the report's number.
pub type Block = [u8; LENGTH];

/// A report with its number, 0, in front.
fn report(body: &[u8]) -> Vec<u8> {
    let mut report = vec![0];
    report.extend_from_slice(body);
    report.resize(LENGTH.saturating_add(1), 0);
    report
}

/// The question of `command`.
#[must_use]
pub fn question(command: u16) -> Vec<u8> {
    let [_, byte] = command.to_be_bytes();
    let args: &[u8] = match command {
        BATTERY => &BATTERY_ARGS,
        CONFIG => &CONFIG_ARGS,
        _ => &[],
    };
    let mut body = vec![SYNC, byte];
    body.extend_from_slice(args);
    report(&body)
}

/// The report that writes `block`, as it was read, after the header of a write.
#[must_use]
pub fn write(block: &Block) -> Vec<u8> {
    let mut body = block.to_vec();
    for (to, from) in body.iter_mut().zip(WRITE_HEADER) {
        *to = from;
    }
    report(&body)
}

/// The answer to `command`, without the report's number; `None` when the report is something else, such as one of
/// those the mouse sends by itself.
#[must_use]
pub fn answer(command: u16, report: &[u8]) -> Option<&[u8]> {
    let [_, byte] = command.to_be_bytes();
    let [0, body @ ..] = report else {
        return None;
    };
    let ours = body.starts_with(&[ACK, byte]) && body.len() == LENGTH;
    let fits = match command {
        CONFIG => block(body).is_some(),
        LINK => matches!(body.get(8), Some(0 | 1)),
        BATTERY => true,
        _ => false,
    };
    (ours && fits).then_some(body)
}

/// The configuration in an answer to [`CONFIG`]; `None` when it holds none, as from a receiver whose mouse is off.
#[must_use]
pub fn block(body: &[u8]) -> Option<Block> {
    let block: Block = body.try_into().ok()?;
    let count = block[11];
    let stages = block.get(13..25)?.as_chunks::<2>().0;
    let mut used = stages.iter().take(usize::from(count));
    let used = used.all(|d| (DPI.0..=DPI.1).contains(&u16::from_le_bytes(*d)));
    let plausible = (1..=4).contains(&block[10])
        && (1..=STAGES).contains(&usize::from(count))
        && (1..=count).contains(&block[12])
        && used;
    plausible.then_some(block)
}

/// Whether the settings in `block` may be written: a delay and a sleep time as the maker's app has them.
fn may(block: &Block) -> bool {
    block[48] <= 1 && block[51] <= MOST_DEBOUNCE && block[52] <= MOST_SLEEP
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    if let Some(command) = [BATTERY, LINK, CONFIG]
        .into_iter()
        .find(|c| bytes == question(*c))
    {
        return Some(command);
    }
    let [0, body @ ..] = bytes else {
        return None;
    };
    let mut read: Block = body.try_into().ok()?;
    if !read.starts_with(&WRITE_HEADER) {
        return None;
    }
    // As the answer it was made from.
    (read[0], read[1]) = (ACK, 0x0E);
    block(&read).is_some_and(|b| may(&b)).then_some(WRITE)
}
