//! Automatic power off on protocol v2: the function the device lists decides whether it is asked,
//! and with which inquiry type.
//!
//! provenance: derived-doc, mos9527/SonyHeadphonesClient@6d6296ad `ProtocolV2.hpp` L122-123 (T1
//! functions 0x24 `AUTO_POWER_OFF` and 0x25 `AUTO_POWER_OFF_WITH_WEARING_DETECTION`),
//! `ProtocolV2T1.hpp` L280-288 and L1330-1331, `HeadphonesV2.cpp` L260-269, and
//! docs/device-support/WF-C700N.md, where a real one lists 0x24 alone and answers. The values are
//! synthetic; the frames were made with `refit.py`'s framer.

use super::*;
use crate::PowerOffTime;

/// `xm5_init_derived.txt` with neither function in the T1 list, so without the `26 05` exchange.
const UNLISTED: &str = "0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 31 2e 32 2e 33 13 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 09 07 00 03 28 00 50 00 6b 00 02 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 08 38 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 56 00 65 3c\n\
100 in 3e 0c 00 00 00 00 04 23 08 50 00 8b 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
110 out 3e 0c 00 00 00 00 02 66 17 8b 3c\n\
120 in 3e 0c 01 00 00 00 0a 57 00 10 06 0a 0c 0d 0a 09 0b c5 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
130 in 3e 01 01 00 00 00 00 02 3c\n\
140 in 3e 0c 00 00 00 00 07 67 17 01 01 01 01 0c a1 3c\n\
140 out 3e 01 01 00 00 00 00 02 3c\n\
150 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
170 in 3e 01 00 00 00 00 00 01 3c\n\
170 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
180 in 3e 0c 01 00 00 00 03 e7 01 01 f9 3c\n\
180 out 3e 01 00 00 00 00 00 01 3c\n\
190 in 3e 01 01 00 00 00 00 02 3c\n\
190 out 3e 0c 01 00 00 00 02 f6 0c 11 3c\n\
200 in 3e 0c 00 00 00 00 03 f7 01 00 07 3c\n\
200 out 3e 01 01 00 00 00 00 02 3c\n\
210 in 3e 01 00 00 00 00 00 01 3c\n\
210 out 3e 0c 00 00 00 00 02 fa 0c 14 3c\n\
220 in 3e 0c 01 00 00 00 04 f7 0c 01 01 16 3c\n\
220 out 3e 01 00 00 00 00 00 01 3c\n\
230 in 3e 01 01 00 00 00 00 02 3c\n\
230 out 3e 0e 01 00 00 00 02 36 02 49 3c\n\
240 in 3e 0c 00 00 00 00 04 fb 0c 01 02 1a 3c\n\
240 out 3e 01 01 00 00 00 00 02 3c\n\
250 in 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 0e 01 00 00 00 04 37 02 00 00 4c 3c\n\
250 out 3e 01 00 00 00 00 00 01 3c\n";

/// `xm5_init_derived.txt` with 0x24 in place of 0x25: asked with type 04, answered 15 minutes.
fn timer() -> String {
    let mut text = XM5_INIT.to_owned();
    for (from, to) in [
        (
            "28 00 50 00 6b 00 25 00 2a 3c",
            "28 00 50 00 6b 00 24 00 29 3c",
        ),
        ("02 26 05 3a 3c", "02 26 04 39 3c"),
        ("04 27 05 10 00 4d 3c", "04 27 04 04 04 44 3c"),
    ] {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text = text.replace(from, to);
    }
    text
}

async fn refused(h: &Harness, reason: &'static str) {
    let outcome = h.set(Setting::AutoPowerOff(AutoPowerOff::Off)).await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::NotSupported { reason })
    );
    h.at(5_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn power_off_the_device_does_not_list_is_never_asked() {
    let mut h = start_v2(UNLISTED, model("WH-1000XM5"), None).await;
    let s = h
        .until("paired hosts", |s| {
            matches!(s.paired_hosts, Reading::Value { .. })
        })
        .await;
    let reason = "the device lists no automatic power off";
    assert_eq!(s.auto_power_off, unsupported(reason));
    refused(&h, reason).await;
}

#[tokio::test(start_paused = true)]
async fn a_listed_timer_is_read_and_never_written() {
    let mut h = start_v2(&timer(), model("WH-1000XM5"), None).await;
    let s = h
        .until("paired hosts", |s| {
            matches!(s.paired_hosts, Reading::Value { .. })
        })
        .await;
    assert_eq!(
        s.auto_power_off,
        value(AutoPowerOff::After(PowerOffTime::Min15), 220)
    );
    refused(
        &h,
        "Not confirmed on this model yet, so Device Center only shows it.",
    )
    .await;
}
