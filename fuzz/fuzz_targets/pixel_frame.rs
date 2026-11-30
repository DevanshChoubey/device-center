#![no_main]
//! Feeds arbitrary bytes, split into arbitrary chunks, to one Pixel Buds HDLC frame decoder, and each frame's RPC packet to the message decoders.
//! It must never panic. Run: `cargo +nightly fuzz run pixel_frame` from the repo root.

use dc_protocol::pixel::hdlc::Decoder;
use dc_protocol::pixel::messages::{classify, decode_firmware, decode_runtime_info, decode_settings_change};
use dc_protocol::pixel::rpc;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut decoder = Decoder::new();
    let mut rest = data;
    // The first byte of each chunk sets its length, so the fuzzer controls the split points.
    while let Some((&len, tail)) = rest.split_first() {
        let n = usize::from(len).min(tail.len());
        let (chunk, next) = tail.split_at(n);
        for frame in decoder.push(chunk).into_iter().flatten() {
            if let Ok(packet) = rpc::decode(&frame.data) {
                let _ = classify(&packet);
                let _ = decode_runtime_info(&packet.payload);
                let _ = decode_settings_change(&packet.payload);
                let _ = decode_firmware(&packet.payload);
            }
        }
        rest = next;
    }
});
