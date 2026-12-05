#![no_main]
//! Feeds arbitrary bytes, as a stream, to the Edifier frame decoder, the message decoder and the
//! scrubber. They must never panic. Run: `cargo +nightly fuzz run edifier_stream` from the repo
//! root.

use dc_protocol::edifier::frame::Decoder;
use dc_protocol::edifier::messages::decode;
use dc_protocol::edifier::scrub::EdifierScrubber;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    for frame in Decoder::new().push(data) {
        let _ = decode(&frame);
    }
    let mut s = EdifierScrubber::new();
    let out = s.push(data);
    let end = s.finish();
    assert_eq!(out.bytes.len() + end.bytes.len(), data.len());
});
