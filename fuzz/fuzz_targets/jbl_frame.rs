#![no_main]
//! Feeds arbitrary bytes, as one notification, to the JBL frame decoder, the message decoder and
//! the scrubber. They must never panic. Run: `cargo +nightly fuzz run jbl_frame` from the repo
//! root.

use dc_protocol::jbl::frame::frames;
use dc_protocol::jbl::messages::decode;
use dc_protocol::jbl::scrub::JblScrubber;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    for frame in frames(data) {
        let _ = decode(&frame);
    }
    let out = JblScrubber::new([2, 0, 0, 0, 0, 1]).push(data);
    assert_eq!(out.bytes.len(), data.len());
});
