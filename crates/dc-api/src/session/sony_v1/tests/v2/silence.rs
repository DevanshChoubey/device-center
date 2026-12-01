//! The silence probe on a Sony v2 model (WH-1000XM5). Timing and expectations as in
//! `tests/silence.rs`; here only the bytes differ.
//!
//! Provenance: derived-upstream. The probe is the battery GET the v2 init sends
//! (`sonySocketV2.js:_getCurrentState`, `22 08`, the `80 out` line of `xm5_init_derived.txt`);
//! 14 commands were sent, so our seq is 0 and the device's ACK of it carries 1; the reply is the
//! init's (`23 08 50 00`, 80%, device seq 0, the `100 in` line) and our ACK of it carries 1;
//! c7d169b. The last frame of the init arrives at 280 ms, so the probe is due at 60 280 ms.

use super::super::silence::{battery_freshness, settle};
use super::*;

#[tokio::test(start_paused = true)]
async fn the_probe_is_the_v2_battery_request() {
    let text = format!(
        "{XM5_INIT}60280 out 3e 0c 00 00 00 00 02 22 08 38 3c\n\
         60280 in 3e 01 01 00 00 00 00 02 3c\n\
         60280 in 3e 0c 00 00 00 00 04 23 08 50 00 8b 3c\n\
         60280 out 3e 01 01 00 00 00 00 02 3c\n"
    );
    let mut h = start_v2(&text, xm5(), None).await;
    h.init_done().await;
    h.answering_at(59_280).await;
    assert_eq!(h.battery_freshness(), Some(snapshot_at(100)));
    h.answering_at(61_000).await;
    assert_eq!(h.battery_freshness(), Some(snapshot_at(60_280)));
    h.answering_at(100_000).await;
}

#[tokio::test(start_paused = true)]
async fn no_reply_from_a_v2_device_shows_silent() {
    let text = format!("{XM5_INIT}60280 out 3e 0c 00 00 00 00 02 22 08 38 3c\n");
    let mut h = start_v2(&text, xm5(), None).await;
    h.init_done().await;
    h.answering_at(65_000).await;
    h.at(65_400).await;
    settle().await;
    let s = h.state.borrow().clone();
    assert_eq!(
        s.silence,
        Silence::Silent {
            last_frame: ms(280)
        }
    );
    assert_eq!(
        battery_freshness(&s.shown()),
        Some(Freshness::Stale { since: ms(280) })
    );
}
