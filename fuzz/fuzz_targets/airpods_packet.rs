#![no_main]
//! Feeds arbitrary bytes, as one L2CAP packet, to the AirPods decoder and scrubber.
//! They must never panic. Run: `cargo +nightly fuzz run airpods_packet` from the repo root.

use dc_protocol::airpods::messages::decode;
use dc_protocol::airpods::scrub::{AirpodsScrubber, mask_sound};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = decode(data);
    let out = AirpodsScrubber::new().push(data);
    assert_eq!(out.bytes.len(), data.len());
    assert_eq!(mask_sound(data).bytes.len(), data.len());
});
