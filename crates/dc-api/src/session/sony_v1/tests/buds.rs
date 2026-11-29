//! Earbud (left, right, case) battery tests: a part the device does not report.
//!
//! Upstream (`sonySocketV1.js` `_parseBatteryStatus`, c7d169b) skips a bud whose level byte is 0
//! and keeps its previous level; for the case it stores the 0. Neither is truthful here: a part
//! reported as 0 becomes `Error(NotReported)`, never 0% and never its previous value (rules A1,
//! A2; our deviation, recorded in `docs/upstream-sync.md`).

use super::*;

/// WF-SP800N (`deviceConfigs/WF-SP800N.js`, c7d169b: batteryDual, batteryCase, equalizer, ambient
/// sound control, no wind noise reduction). A protocol v1 earbud model.
pub(super) fn sp800n() -> &'static ModelEntry {
    SONY_MODELS.iter().find(|m| m.name == "WF-SP800N").unwrap()
}

/// The init exchange of [`sp800n`], with `dual` and `case` the device's battery replies.
///
/// derived-upstream: as `xm4_init_derived.txt` (same protocol info, firmware 2.5.0 and support
/// functions) up to the support functions' ACK; then `_getCurrentState` order for this model:
/// dual battery (10 01, our seq 1), case battery (10 02, seq 0), equalizer (56 01, seq 1), noise
/// control (66 02, seq 0), each released by the previous ACK; c7d169b. Frames computed from the
/// upstream framing algorithm (`_encodeSonyMessage`: sum checksum), by hand and with a scratch
/// script written from that algorithm, not with our encoder. `dual` arrives at 80 with device seq
/// 1, `case` at 100 with device seq 0. Equalizer reply at 120: preset a1 (Custom1), flat
/// bands. Noise control reply at 140: 67 02 01 00 01 01 00 00 (m0 01, m1 00, m2 01 = noise
/// cancelling, voice off, level 0).
pub(super) fn buds_init(dual: &str, case: &str) -> String {
    format!(
        "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 03 01 00 40 50 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 32 2e 35 2e 30 14 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 06 07 00 03 11 51 62 e0 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0c 01 00 00 00 02 10 01 20 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
70 out 3e 0c 00 00 00 00 02 10 02 20 3c\n\
80 in {dual}\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 56 01 66 3c\n\
100 in {case}\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
110 out 3e 0c 00 00 00 00 02 66 02 76 3c\n\
120 in 3e 0c 01 00 00 00 0a 57 01 a1 06 0a 0a 0a 0a 0a 0a 52 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
130 in 3e 01 01 00 00 00 00 02 3c\n\
140 in 3e 0c 00 00 00 00 08 67 02 01 00 01 01 00 00 80 3c\n\
140 out 3e 01 01 00 00 00 00 02 3c\n\
140 out 3e 0e 01 00 00 00 03 46 01 01 5a 3c\n\
150 in 3e 01 00 00 00 00 00 01 3c\n\
150 out 3e 0c 00 00 00 00 02 f6 03 07 3c\n\
160 in 3e 0e 01 00 00 00 04 47 01 01 01 5d 3c\n\
160 out 3e 01 00 00 00 00 00 01 3c\n\
170 in 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 f6 04 09 3c\n\
180 in 3e 0c 00 00 00 00 04 f7 03 00 01 0b 3c\n\
180 out 3e 01 01 00 00 00 00 02 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
200 in 3e 0c 01 00 00 00 05 f7 04 01 11 00 1f 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n"
    )
}

// derived-upstream: _parseBatteryStatus layout 11 01 <left> <status> <right> <status>, device
// seq 1; c7d169b, checksum by hand.
/// Dual reply: left 0 (not reported), right 70% (0x46) not charging.
const DUAL_LEFT_0_RIGHT_70: &str = "3e 0c 01 00 00 00 06 11 01 00 00 46 00 6b 3c";
/// Dual reply: both buds 0 (neither reported).
pub(super) const DUAL_BOTH_0: &str = "3e 0c 01 00 00 00 06 11 01 00 00 00 00 25 3c";
/// Dual reply: left 40% (0x28), right 70% (0x46), neither charging.
const DUAL_40_70: &str = "3e 0c 01 00 00 00 06 11 01 28 00 46 00 93 3c";
// derived-upstream: _parseBatteryStatus layout 11 02 <level> <status>, device seq 0; c7d169b.
/// Case reply: level 0 (upstream stores 0; we say not reported).
pub(super) const CASE_0: &str = "3e 0c 00 00 00 00 04 11 02 00 00 23 3c";
/// Case reply: 50% (0x32), not charging.
pub(super) const CASE_50: &str = "3e 0c 00 00 00 00 04 11 02 32 00 55 3c";
// derived-upstream: handleMessageType1 COMMON_NTFY_BATTERY_LEVEL 0x13, dual, left 0, right 65%
// (0x41) charging (01), device seq 0 (10 replies came before), acknowledged with seq 1; c7d169b, checksum by hand.
const NTFY_LEFT_0_RIGHT_65: &str = "2000 in 3e 0c 00 00 00 00 06 13 01 00 00 41 01 68 3c\n\
2000 out 3e 01 01 00 00 00 00 02 3c\n";

fn parts(
    left: Reading<Battery>,
    right: Reading<Battery>,
    case: Reading<Battery>,
) -> Vec<PartReading<Battery>> {
    vec![
        PartReading {
            part: Part::Left,
            reading: left,
        },
        PartReading {
            part: Part::Right,
            reading: right,
        },
        PartReading {
            part: Part::Case,
            reading: case,
        },
    ]
}

fn not_reported() -> Reading<Battery> {
    Reading::Error(ReadError::NotReported)
}

#[test]
fn buds_fixtures_parse_and_render_canonically() {
    for text in [
        buds_init(DUAL_LEFT_0_RIGHT_70, CASE_0),
        buds_init(DUAL_BOTH_0, CASE_50),
        format!("{}{NTFY_LEFT_0_RIGHT_65}", buds_init(DUAL_40_70, CASE_50)),
    ] {
        let fixture = parse(&text).unwrap();
        assert_eq!(render(&fixture), text);
    }
}

#[tokio::test(start_paused = true)]
async fn a_bud_and_the_case_at_zero_are_not_reported() {
    let mut h = start(&buds_init(DUAL_LEFT_0_RIGHT_70, CASE_0), sp800n(), None).await;
    let s = h.init_done().await;
    // derived-upstream for the right bud (70%, status 00, reply at 80, c7d169b); left 0 and case
    // 0 are our deviation (rule A1): every part of the model is listed, none is 0%
    assert_eq!(
        s.battery,
        parts(
            not_reported(),
            Reading::Value {
                value: battery(70, false),
                freshness: snapshot_at(80),
            },
            not_reported(),
        )
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn both_buds_at_zero_are_not_reported() {
    let mut h = start(&buds_init(DUAL_BOTH_0, CASE_50), sp800n(), None).await;
    let s = h.init_done().await;
    // our deviation (rule A1): the device answered, so both buds have an answer, not "not read
    // yet"; derived-upstream for the case (50%, status 00, reply at 100, c7d169b)
    assert_eq!(
        s.battery,
        parts(
            not_reported(),
            not_reported(),
            Reading::Value {
                value: battery(50, false),
                freshness: snapshot_at(100),
            },
        )
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_bud_reporting_zero_later_drops_its_old_value() {
    let text = format!("{}{NTFY_LEFT_0_RIGHT_65}", buds_init(DUAL_40_70, CASE_50));
    let mut h = start(&text, sp800n(), None).await;
    let s = h.init_done().await;
    // derived-upstream: 11 01 28 00 46 00 = left 40%, right 70%, reply at 80; case 50% at 100
    assert_eq!(
        s.battery,
        parts(
            Reading::Value {
                value: battery(40, false),
                freshness: snapshot_at(80),
            },
            Reading::Value {
                value: battery(70, false),
                freshness: snapshot_at(80),
            },
            Reading::Value {
                value: battery(50, false),
                freshness: snapshot_at(100),
            },
        )
    );
    let s = h
        .until("notification", |s| {
            s.battery.get(1).and_then(|p| p.reading.value()) == Some(&battery(65, true))
        })
        .await;
    // derived-upstream for the right bud (13 = notification, 41 01 = 65% charging, at 2000);
    // our deviation for the left (rule A2): upstream keeps the 40% from 80 ms, which is not
    // current, so the left bud is not reported
    assert_eq!(
        s.battery,
        parts(
            not_reported(),
            Reading::Value {
                value: battery(65, true),
                freshness: Freshness::Live {
                    received_at: ms(2000),
                },
            },
            Reading::Value {
                value: battery(50, false),
                freshness: snapshot_at(100),
            },
        )
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_stale_bud_reporting_zero_after_reconnect_is_not_reported() {
    // The previous link left every part stale; on this link the left bud reports 0.
    let seed = |mut s: DeviceSnapshot| {
        let old = |percent| Reading::Value {
            value: battery(percent, false),
            freshness: Freshness::Live {
                received_at: ms(-500),
            },
        };
        s.battery = parts(old(30), old(20), old(10));
        s
    };
    let mut h = start_seeded(
        &buds_init(DUAL_LEFT_0_RIGHT_70, CASE_50),
        sp800n(),
        None,
        seed,
    )
    .await;
    let s = h.init_done().await;
    // our deviation (rule A2): the left bud's old 30% is not shown under Connected, stale or not
    assert_eq!(
        s.battery,
        parts(
            not_reported(),
            Reading::Value {
                value: battery(70, false),
                freshness: snapshot_at(80),
            },
            Reading::Value {
                value: battery(50, false),
                freshness: snapshot_at(100),
            },
        )
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
