//! The earbuds' own requests and the answers the session gives them.
//!
//! derived-private: PN-OPPO-400 (the answer table: `0x0500` → `00 <Unix seconds u32 LE>`, `0x050C` →
//! `00 01 00`, `0x051C` → `00 00 00`, `0x051D` → `01`, push `F2` → `00 F2`, push `F4` → `00 F4
//! {"cmd":<its cmd>}`, a command outside groups `01`-`05` and `0F` → `01`; each with the request's
//! sequence number and bit 15 set on its command), PN-OPPO-401 (no answer to any other push, nor to
//! `0x0501`, `0x0502`, `0x0504`) and PN-OPPO-402 (a firmware that gets no answer to `0x0500` stops
//! answering queries). The frames are laid out by hand from those rows with [`raw`]; none is copied
//! from our encoder.

use super::*;

/// The Air 7 exchange with `extra` lines added.
fn air7_with(extra: Vec<(u64, u8, Vec<u8>)>) -> Script {
    let mut script = Script::air7();
    script.extra = extra;
    script
}

fn json(text: &str, lead: &[u8]) -> Vec<u8> {
    let mut out = lead.to_vec();
    out.extend_from_slice(text.as_bytes());
    out
}

async fn replay(script: &Script, until_ms: u64) -> Harness {
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(until_ms).await;
    h
}

/// The sentinel: a left battery push of 42% at `at`. Lockstep holds it back until every `out` line
/// before it has been written, so seeing it proves the answers went out.
fn sentinel(at: u64) -> (u64, u8, Vec<u8>) {
    (at, 1, raw(0x0204, 0xFF, &[0x01, 0x01, 0x01, 0x2A]))
}

async fn sentinel_seen(h: &mut Harness, at: i64) {
    let s = h
        .until("the sentinel push", |s| {
            matches!(
                part_battery(s, Part::Left),
                Reading::Value { value, .. } if value.percent.get() == 42
            )
        })
        .await;
    assert_eq!(
        part_battery(&s, Part::Left),
        &Reading::Value {
            value: battery(42, false),
            freshness: live_at(at)
        }
    );
}

#[tokio::test(start_paused = true)]
async fn the_time_request_is_answered_with_its_seq_and_the_clock() {
    // at 2.5 s the clock says 2 s: 00, then 2 as u32 LE
    let script = air7_with(vec![
        (2500, 1, raw(0x0500, 0x21, &[0, 0, 0, 0])),
        (2501, 0, raw(0x8500, 0x21, &[0x00, 0x02, 0x00, 0x00, 0x00])),
        sentinel(3000),
    ]);
    let mut h = replay(&script, 4000).await;
    sentinel_seen(&mut h, 3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(matches!(
        h.state.borrow().link,
        dc_core::LinkState::Connected { .. }
    ));
}

#[tokio::test(start_paused = true)]
async fn a_request_during_the_init_is_answered_before_the_next_request() {
    // The earbuds ask at 5 ms, while the handshake waits; they answer the handshake only once
    // their own request has its answer (lockstep).
    let script = air7_with(vec![
        (5, 1, raw(0x0500, 0x07, &[])),
        (6, 0, raw(0x8500, 0x07, &[0x00, 0x00, 0x00, 0x00, 0x00])),
        sentinel(2000),
    ]);
    let mut h = replay(&script, 3000).await;
    sentinel_seen(&mut h, 2000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn every_request_of_the_table_gets_its_answer() {
    let script = air7_with(vec![
        (2000, 1, raw(0x050C, 0x30, &[])),
        (2001, 0, raw(0x850C, 0x30, &[0x00, 0x01, 0x00])),
        (2100, 1, raw(0x051C, 0x31, &[])),
        (2101, 0, raw(0x851C, 0x31, &[0x00, 0x00, 0x00])),
        (2200, 1, raw(0x051D, 0x32, &[0x02])),
        (2201, 0, raw(0x851D, 0x32, &[0x01])),
        // connected-devices push, answered whether or not it parses
        (2300, 1, raw(0x0204, 0xFF, &[0xF2, 0x01, 0x02])),
        (2301, 0, raw(0x8204, 0xFF, &[0x00, 0xF2])),
        // diagnostic JSON: its cmd is echoed
        (
            2400,
            1,
            raw(0x0204, 0xFF, &json(r#"{"cmd":"log","n":[1,2]}"#, &[0xF4])),
        ),
        (
            2401,
            0,
            raw(0x8204, 0xFF, &json(r#"{"cmd":"log"}"#, &[0x00, 0xF4])),
        ),
        // valid JSON with no top-level cmd string
        (
            2500,
            1,
            raw(0x0204, 0xFF, &json(r#"{"a":{"cmd":"in"}}"#, &[0xF4])),
        ),
        (2501, 0, raw(0x8204, 0xFF, &json("{}", &[0x00, 0xF4]))),
        // not JSON
        (2600, 1, raw(0x0204, 0xFF, &json("{cmd", &[0xF4]))),
        (2601, 0, raw(0x8204, 0xFF, &[0x01, 0xF4])),
        // empty
        (2700, 1, raw(0x0204, 0xFF, &[0xF4])),
        (2701, 0, raw(0x8204, 0xFF, &[0x00, 0xF4])),
        // a command outside groups 01-05 and 0F
        (2800, 1, raw(0x0601, 0x40, &[0x09])),
        (2801, 0, raw(0x8601, 0x40, &[0x01])),
        (2900, 1, raw(0x0014, 0x41, &[])),
        (2901, 0, raw(0x8014, 0x41, &[0x01])),
        sentinel(3000),
    ]);
    let mut h = replay(&script, 4000).await;
    sentinel_seen(&mut h, 3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn nothing_else_is_answered() {
    // No out line after the init: any frame the session writes is a mismatch.
    let script = air7_with(vec![
        // camera state and shutter, EQ changed, a feature push
        (2000, 1, raw(0x0501, 0x50, &[0x01])),
        (2010, 1, raw(0x0502, 0x51, &[0x05])),
        (2020, 1, raw(0x0504, 0x52, &[0x01])),
        (2030, 1, raw(0x0503, 0x53, &[0x01, 0x04, 0x01])),
        // pushes: battery, wearing, noise, dual connection devices, F3
        (2040, 1, raw(0x0204, 0xFF, &[0x01, 0x01, 0x01, 0x50])),
        (2050, 1, raw(0x0204, 0xFF, &[0x02, 0x01, 0x01, 0x03])),
        (2060, 1, raw(0x0204, 0xFF, &[0x06, 0x00])),
        (2070, 1, raw(0x0204, 0xFF, &[0xF3, 0x00])),
        // a reply nobody asked for, in groups 05 and 0F, and a private-channel command
        (2080, 1, raw(0x8500, 0x54, &[0x00])),
        (2090, 1, raw(0x8F01, 0x55, &[0x00])),
        (2100, 1, raw(0x0F01, 0x56, &[0x00])),
        // other groups 01-04 without bit 15
        (2110, 1, raw(0x0106, 0x57, &[])),
        (2120, 1, raw(0x0301, 0x58, &[])),
        (2130, 1, raw(0x0404, 0x59, &[0x01])),
    ]);
    let h = replay(&script, 4000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
