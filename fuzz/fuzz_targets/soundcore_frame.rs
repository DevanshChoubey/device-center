#![no_main]
//! Feeds arbitrary bytes, split into arbitrary chunks, to one Soundcore frame decoder.
//! It must never panic. Run: `cargo +nightly fuzz run soundcore_frame` from the repo root.

use dc_protocol::soundcore::frame::{Decoder, Direction};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // The first byte picks the direction.
    let Some((&mode, mut rest)) = data.split_first() else {
        return;
    };
    let dir = if mode & 1 == 0 {
        Direction::DeviceToHost
    } else {
        Direction::HostToDevice
    };
    let mut decoder = Decoder::new(dir);
    // The first byte of each chunk sets its length, so the fuzzer controls the split points.
    while let Some((&len, tail)) = rest.split_first() {
        let n = usize::from(len).min(tail.len());
        let (chunk, next) = tail.split_at(n);
        let _ = decoder.push(chunk);
        rest = next;
    }
});
