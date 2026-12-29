//! The case battery when a 0x61 has 0 for it after a 0x60 gave a level.
//
// provenance: observed: hmarquez-solutions/omarchy-buds, commit
// 74fde21cd44baed5173c7f05284887d8519a7ed9, `tests/fixtures/buds4pro-capture-2.log`, a real Galaxy
// Buds4 Pro on Linux, 2026-09-13: the payloads below, in their order (13:16:46.542, 13:18:04.068 and
// 13:18:18.305). The times here are ours.

use super::*;

const STATUS_AT_CONNECT: &str = "040d6461010111000003ff220000670167010300049900020410010000001102000000000000000100000000000001000101000000ff0101000000000001";
const PUSH: [u8; 8] = [0x01, 0x64, 0x61, 0x01, 0x01, 0x22, 0x64, 0x00];
const STATUS_LATER: &str = "040d6461010112000003ff220200670167010300049900020410010000001102000000000000000100000000000001000101000000ff0101000000000001";

fn payload(hex: &str) -> Vec<u8> {
    hex.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn buds4_pro() -> &'static GalaxyModel {
    dc_protocol::galaxy::models::GALAXY_MODELS
        .iter()
        .find(|m| m.name == "Galaxy Buds4 Pro")
        .unwrap()
}

fn script(tail: &str) -> String {
    format!(
        "# provenance: observed\n0 out {}\n40 in {}\n41 out {}\n41 out {}\n{tail}",
        frame_hex(0x61, &[]),
        frame_hex(0x61, &payload(STATUS_AT_CONNECT)),
        frame_hex(0x88, &[0x01, 0x01, 0x22]),
        // the own equalizer curve, which this model has
        frame_hex(0x69, &[]),
    )
}

fn case_is_not_reported(s: &DeviceSnapshot) -> bool {
    part_battery(s, Part::Case) == Some(&Reading::Error(ReadError::NotReported))
}

#[tokio::test(start_paused = true)]
async fn a_zero_in_a_later_status_does_not_erase_the_case_level() {
    let fixture = script(&format!(
        "1000 in {}\n15000 in {}\n",
        frame_hex(0x60, &PUSH),
        frame_hex(0x61, &payload(STATUS_LATER)),
    ));
    let mut h = start_model(&fixture, buds4_pro(), None).await;
    // Nothing known yet: 0 is still "not reported", never 0%.
    h.until("the first status", case_is_not_reported).await;
    h.at(16_000).await;
    let s = h.state.borrow().clone();
    // the second status was read
    assert!(matches!(
        part_battery(&s, Part::Left),
        Some(Reading::Value { freshness, .. }) if *freshness == live_at(15_000)
    ));
    // the case keeps the push's level and the push's time (rule A2)
    assert!(matches!(
        part_battery(&s, Part::Case),
        Some(Reading::Value { value, freshness })
            if value.percent.get() == 100 && *freshness == live_at(1_000)
    ));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Our rule: a 0 in the 0x60, the message that carries the case, still takes the level away.
#[tokio::test(start_paused = true)]
async fn a_zero_in_a_battery_push_is_not_reported() {
    let mut gone = PUSH;
    gone[6] = 0;
    let fixture = script(&format!(
        "1000 in {}\n2000 in {}\n",
        frame_hex(0x60, &PUSH),
        frame_hex(0x60, &gone),
    ));
    let h = start_model(&fixture, buds4_pro(), None).await;
    h.at(3_000).await;
    assert!(case_is_not_reported(&h.state.borrow()));
}
