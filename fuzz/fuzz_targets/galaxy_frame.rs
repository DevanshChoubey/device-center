#![no_main]
//! Feeds arbitrary bytes, split into arbitrary chunks, to one Galaxy frame decoder.
//! It must never panic. Run: `cargo +nightly fuzz run galaxy_frame` from the repo root.

use dc_protocol::galaxy::frame::{Decoder, Framing};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // The first byte picks the framing.
    let Some((&mode, mut rest)) = data.split_first() else {
        return;
    };
    let framing = if mode & 1 == 0 {
        Framing::Standard
    } else {
        Framing::Legacy
    };
    let mut decoder = Decoder::new(framing);
    // The first byte of each chunk sets its length, so the fuzzer controls the split points.
    while let Some((&len, tail)) = rest.split_first() {
        let n = usize::from(len).min(tail.len());
        let (chunk, next) = tail.split_at(n);
        let _ = decoder.push(chunk);
        rest = next;
    }
});
