//! Battery messages that carry no real level: they never become a reading, a part or a class.
//!
//! `JLab` `JBuds` Lux ANC, over-ear headphones: their owner reports that the Fast Pair battery message
//! is "three slots at 0%" while the operating system reads 100%. The report gives the values and
//! not the bytes, so the frame here is laid out from it.

use super::*;

// provenance: derived-upstream, BudsLink issue 144 (owner's report, BlueZ 5.87), read 2026-12-21
const THREE_ZEROS: &[u8] = &[0x00, 0x00, 0x00];

#[tokio::test(start_paused = true)]
async fn three_zeros_are_not_three_flat_batteries() {
    let zeros = frame_hex(0x03, 0x03, THREE_ZEROS);
    // no `out` line: the parts are still not known, so nothing is asked
    let text = format!("# provenance: derived-upstream\n10 in {zeros}\n");
    let mut h = start(&text, None).await;
    h.at(5_100).await;
    let s = h
        .until("no reply", |s| {
            s.gfps
                .as_ref()
                .is_some_and(|g| g.noise_control == error(ReadError::NoReply))
        })
        .await;
    assert_eq!(s.battery.len(), 0);
    // headphones, so "earbuds" would be false as well
    assert_eq!(s.class, None);
    h.close().await;
    let (_, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// our rule 3: after real levels the parts stay, and none of them shows 0% or its old level
#[tokio::test(start_paused = true)]
async fn three_zeros_after_real_levels_are_not_reported() {
    let buds = frame_hex(0x03, 0x03, &[0x57, 0x41, 0x7f]);
    let zeros = frame_hex(0x03, 0x03, THREE_ZEROS);
    let text =
        format!("# provenance: derived-upstream\n10 in {buds}\n11 out {OUT_GET}\n20 in {zeros}\n");
    let mut h = start(&text, None).await;
    let s = h
        .until("the zeros", |s| {
            part_battery(s, Part::Left) == Some(&error(ReadError::NotReported))
        })
        .await;
    assert_eq!(
        s.battery,
        parts_value(
            error(ReadError::NotReported),
            error(ReadError::NotReported),
            error(ReadError::NotReported),
        )
    );
}

// our rule 3: one empty part beside parts that have a level is a reading like any other
#[tokio::test(start_paused = true)]
async fn one_part_at_zero_is_a_level() {
    let buds = frame_hex(0x03, 0x03, &[0x57, 0x41, 0x00]);
    let text = format!("# provenance: derived-upstream\n10 in {buds}\n11 out {OUT_GET}\n");
    let mut h = start(&text, None).await;
    let s = h.until("the battery", |s| !s.battery.is_empty()).await;
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&value(battery(0, false), live_at(10)))
    );
}
