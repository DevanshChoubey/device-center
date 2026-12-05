#![no_main]
//! Feeds arbitrary bytes, split into arbitrary chunks, to the Xiaomi frame decoder and the
//! recording scrubber. Neither may panic. Run: `cargo +nightly fuzz run xiaomi_frame` from the repo
//! root.

use dc_protocol::xiaomi::frame::Decoder;
use dc_protocol::xiaomi::messages::decode;
use dc_protocol::xiaomi::scrub::XiaomiScrubber;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut decoder = Decoder::new();
    let mut scrubber = XiaomiScrubber::new();
    let mut rest = data;
    // The first byte of each chunk sets its length, so the fuzzer controls the split points.
    while let Some((&len, tail)) = rest.split_first() {
        let n = usize::from(len).min(tail.len());
        let (chunk, next) = tail.split_at(n);
        for frame in decoder.push(chunk).into_iter().flatten() {
            let _ = decode(&frame);
        }
        let _ = scrubber.push(chunk);
        rest = next;
    }
    let _ = scrubber.finish();
});
