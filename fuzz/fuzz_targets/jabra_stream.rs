#![no_main]
//! Feeds arbitrary bytes, as a stream, to the Jabra frame decoder, the message readers and the
//! scrubber. They must never panic. Run: `cargo +nightly fuzz run jabra_stream` from the repo
//! root.

use dc_protocol::jabra::frame::Decoder;
use dc_protocol::jabra::messages::{Request, answer, event};
use dc_protocol::jabra::scrub::JabraScrubber;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    for frame in Decoder::new().push(data) {
        let _ = event(&frame);
        for request in [
            Request::ProductId,
            Request::Firmware,
            Request::Battery,
            Request::Mode,
            Request::Level,
            Request::Equalizer,
            Request::EqualizerOn,
        ] {
            let _ = answer(request, &frame);
        }
    }
    let mut s = JabraScrubber::new();
    let out = s.push(data);
    let end = s.finish();
    assert_eq!(out.bytes.len() + end.bytes.len(), data.len());
});
