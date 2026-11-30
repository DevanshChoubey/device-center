#![no_main]
//! Feeds arbitrary bytes to the SDP record parser and the readers built on it.
//! It must never panic. Run: `cargo +nightly fuzz run windows_sdp` from the repo root.

use dc_transport_windows::sdp::{device_id, parse_record, service_class_uuids};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(record) = parse_record(data) {
        let _ = service_class_uuids(&record);
        let _ = device_id(&record);
    }
});
