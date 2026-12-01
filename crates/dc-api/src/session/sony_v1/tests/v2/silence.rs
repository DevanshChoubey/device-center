//! The silence probe on a Sony v2 model (WH-1000XM5). Timing and expectations as in
//! `tests/silence.rs`; here only the bytes differ.
//!
//! Provenance: derived-upstream. The WH-1000XM5's battery request (`22 08`) is turned off by the
//! wire guard (docs/sony-id-audit.md), so the probe is the firmware request the v2 init sends
//! first (`sonySocketV2.js:_requestDeviceInfoFirmwareVersion`, `04 02`, the `20 out` line of
//! `xm5_init_derived.txt`); nine commands were sent, so our seq is 1 and the device's ACK of it
//! carries 0; the reply is the init's (`05 02 05 "1.2.3"`, the `40 in` line, device seq 1) and our
//! ACK of it carries 0; c7d169b. The last frame of the init arrives at 260 ms, so the probe is
//! due at 60 260 ms.

use super::super::silence::settle;
use super::*;

fn firmware_freshness(s: &DeviceSnapshot) -> Option<Freshness> {
    match &s.firmware {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

#[tokio::test(start_paused = true)]
async fn the_probe_is_the_v2_firmware_request_when_the_battery_request_is_off() {
    let text = format!(
        "{XM5_INIT}60260 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
         60260 in 3e 01 00 00 00 00 00 01 3c\n\
         60260 in 3e 0c 01 00 00 00 08 05 02 05 31 2e 32 2e 33 13 3c\n\
         60260 out 3e 01 00 00 00 00 00 01 3c\n"
    );
    let mut h = start_v2(&text, xm5(), None).await;
    h.init_done().await;
    h.answering_at(59_260).await;
    assert_eq!(firmware_freshness(&h.state.borrow()), Some(snapshot_at(40)));
    h.answering_at(61_000).await;
    assert_eq!(
        firmware_freshness(&h.state.borrow()),
        Some(snapshot_at(60_260))
    );
    h.answering_at(100_000).await;
}

#[tokio::test(start_paused = true)]
async fn no_reply_from_a_v2_device_shows_silent() {
    let text = format!("{XM5_INIT}60260 out 3e 0c 01 00 00 00 02 04 02 15 3c\n");
    let mut h = start_v2(&text, xm5(), None).await;
    h.init_done().await;
    h.answering_at(65_000).await;
    h.at(65_400).await;
    settle().await;
    let s = h.state.borrow().clone();
    assert_eq!(
        s.silence,
        Silence::Silent {
            last_frame: ms(260)
        }
    );
    assert_eq!(
        firmware_freshness(&s.shown()),
        Some(Freshness::Stale { since: ms(260) })
    );
}
