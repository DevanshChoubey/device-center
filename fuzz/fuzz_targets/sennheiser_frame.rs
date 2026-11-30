#![no_main]
//! Feeds arbitrary bytes, split into arbitrary chunks, to one Sennheiser frame decoder.
//! It must never panic. Run: `cargo +nightly fuzz run sennheiser_frame` from the repo root.

use dc_protocol::sennheiser::frame::Decoder;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut decoder = Decoder::new();
    let mut rest = data;
    // The first byte of each chunk sets its length, so the fuzzer controls the split points.
    while let Some((&len, tail)) = rest.split_first() {
        let n = usize::from(len).min(tail.len());
        let (chunk, next) = tail.split_at(n);
        let _ = decoder.push(chunk);
        rest = next;
    }
});
