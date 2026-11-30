#![no_main]
//! Feeds arbitrary bytes, split into arbitrary chunks, to the Cambridge GAIA frame decoder.
//! It must never panic. Run: `cargo +nightly fuzz run cambridge_frame` from the repo root.

use dc_protocol::cambridge::frame::Decoder;
use dc_protocol::cambridge::messages::decode;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut decoder = Decoder::new();
    let mut rest = data;
    // The first byte of each chunk sets its length, so the fuzzer controls the split points.
    while let Some((&len, tail)) = rest.split_first() {
        let n = usize::from(len).min(tail.len());
        let (chunk, next) = tail.split_at(n);
        for frame in decoder.push(chunk).into_iter().flatten() {
            let _ = decode(&frame);
        }
        rest = next;
    }
});
