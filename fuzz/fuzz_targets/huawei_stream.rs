#![no_main]
//! Feeds arbitrary bytes, as a stream, to the Huawei and Honor frame decoder, the message decoder
//! and the scrubber. They must never panic. Run: `cargo +nightly fuzz run huawei_stream` from the
//! repo root.

use dc_protocol::huawei::frame::Decoder;
use dc_protocol::huawei::messages::decode;
use dc_protocol::huawei::scrub::HuaweiScrubber;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    for frame in Decoder::new().push(data) {
        let _ = decode(&frame);
    }
    let mut s = HuaweiScrubber::new();
    let out = s.push(data);
    let end = s.finish();
    assert_eq!(out.bytes.len() + end.bytes.len(), data.len());
});
