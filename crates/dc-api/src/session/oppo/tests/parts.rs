//! Battery parts from the reply: a model whose battery parts no source gives (a neckband without
//! `oneButton`) shows exactly the parts its battery reply or push carries, never a part it does
//! not; every other model keeps its row's parts.
//!
//! derived-private: PN-OPPO-241 (reply `0x8106` = `00 <count> <part> <raw>...`, push `0x0204 01
//! <count> <part> <raw>...`; part 1 left, 2 right, 3 case; level `raw & 7F`, bit 7 charging),
//! PN-OPPO-242 (a closed case leaves the case and the bud in it out of the reply: `01 01 5A`),
//! PN-OPPO-243 (a neckband's reply holds one entry, part 1: `01 01 1E`), PN-OPPO-54 and PN-OPPO-55
//! (the Bullets Wireless Z3 entry: switches `1B` and `1D`, presets, no noise, no `oneButton`). No
//! source shows what a Bullets replies; each reply below is laid out by hand from the format, not
//! captured from that model.

use super::*;

/// The switch ids of the Bullets Wireless Z3 row: spatial audio and dynamic bass.
const Z3_IDS: [u8; 2] = [0x1B, 0x1D];

impl Script {
    /// A `OnePlus` Bullets Wireless Z3 (`051014`, reply `00 14 10 05`) whose battery reply is
    /// `battery`; switches off, preset id 0 (Balanced).
    fn bullets_z3(battery: &[u8]) -> Self {
        Self::head("OnePlus Bullets Wireless Z3", [0x14, 0x10, 0x05])
            .push_step(step(0x0106, &[], battery))
            .push_step(step(
                0x010D,
                &feature_request(&Z3_IDS),
                &feature_reply(&[(0x1B, 0), (0x1D, 0)]),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x00]))
            .with_gestures()
    }
}

fn level(percent: u8, freshness: Freshness) -> Reading<Battery> {
    Reading::Value {
        value: battery(percent, false),
        freshness,
    }
}

fn parts_read(s: &DeviceSnapshot) -> Vec<Part> {
    s.battery.iter().map(|p| p.part).collect()
}

// One entry, part 1 at 30 (`1E`): one battery, no buds and no case. The reply is answered at
// 90 ms (four head steps of 20 ms, then the battery request).
#[tokio::test(start_paused = true)]
async fn a_one_part_reply_shows_one_battery_and_no_case() {
    let mut h = start(&Script::bullets_z3(&[0x00, 1, 1, 0x1E]).text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Bullets Wireless Z3"));
    assert_eq!(s.parts, &[Part::Single]);
    assert_eq!(parts_read(&s), [Part::Single]);
    assert_eq!(*part_battery(&s, Part::Single), level(30, snapshot_at(90)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Two entries, left 80 (`50`) and right 75 (`4B`): two parts, no case.
#[tokio::test(start_paused = true)]
async fn a_two_part_reply_shows_no_case() {
    let script = Script::bullets_z3(&[0x00, 2, 1, 0x50, 2, 0x4B]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.parts, &[Part::Left, Part::Right]);
    assert_eq!(parts_read(&s), [Part::Left, Part::Right]);
    assert_eq!(*part_battery(&s, Part::Left), level(80, snapshot_at(90)));
    assert_eq!(*part_battery(&s, Part::Right), level(75, snapshot_at(90)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A part the reply names at level 0 (`00`) is a part, and its level is "not reported", never 0%
// (deviceUtils.js:66 `isInvalid`, the rule every OPPO-family battery follows; rule A1): left 80
// (`50`), right `00`.
#[tokio::test(start_paused = true)]
async fn a_part_at_level_zero_is_shown_as_not_reported() {
    let script = Script::bullets_z3(&[0x00, 2, 1, 0x50, 2, 0x00]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.parts, &[Part::Left, Part::Right]);
    assert_eq!(parts_read(&s), [Part::Left, Part::Right]);
    assert_eq!(*part_battery(&s, Part::Left), level(80, snapshot_at(90)));
    assert_eq!(
        *part_battery(&s, Part::Right),
        Reading::Error(ReadError::NotReported)
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Three entries: the parts are left, right and case, as the reply carries them.
#[tokio::test(start_paused = true)]
async fn a_three_part_reply_shows_both_buds_and_the_case() {
    let script = Script::bullets_z3(&[0x00, 3, 1, 0x50, 2, 0x4B, 3, 0x3C]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(*part_battery(&s, Part::Case), level(60, snapshot_at(90)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Before any reply the parts are not known: the battery is one reading that says why it has no
// value, never a level and never a part the device did not name.
#[tokio::test(start_paused = true)]
async fn an_unanswered_battery_request_reads_no_reply_on_one_battery() {
    let mut script = Script::bullets_z3(&[]);
    script.no_reply(0x0106);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.parts, &[Part::Single]);
    assert_eq!(
        *part_battery(&s, Part::Single),
        Reading::Error(ReadError::NoReply)
    );
}

// A push carries parts too: one battery, then a push naming left 71 (`47`) and right 70 (`46`)
// turns it into two buds.
#[tokio::test(start_paused = true)]
async fn a_push_with_more_parts_adds_them() {
    let mut script = Script::bullets_z3(&[0x00, 1, 1, 0x1E]);
    script
        .pushes
        .push((900, raw(0x0204, 0, &[1, 2, 1, 0x47, 2, 0x46])));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    let s = h.until("the push", |s| s.parts.len() == 2).await;
    assert_eq!(s.parts, &[Part::Left, Part::Right]);
    assert_eq!(parts_read(&s), [Part::Left, Part::Right]);
    assert_eq!(*part_battery(&s, Part::Left), level(71, live_at(900)));
    assert_eq!(*part_battery(&s, Part::Right), level(70, live_at(900)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A push that leaves a part out changes only the part it names; the layout never shrinks.
#[tokio::test(start_paused = true)]
async fn a_push_with_fewer_parts_leaves_the_others() {
    let mut script = Script::bullets_z3(&[0x00, 2, 1, 0x50, 2, 0x4B]);
    script.pushes.push((900, raw(0x0204, 0, &[1, 1, 1, 0x47])));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    let s = h
        .until("the push", |s| {
            s.battery
                .iter()
                .any(|p| p.reading == level(71, live_at(900)))
        })
        .await;
    assert_eq!(s.parts, &[Part::Left, Part::Right]);
    assert_eq!(*part_battery(&s, Part::Right), level(75, snapshot_at(90)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

async fn after_a_two_part_link() -> DeviceSnapshot {
    let script = Script::bullets_z3(&[0x00, 2, 1, 0x50, 2, 0x4B]);
    let mut h = start(&script.text(), Some(2000)).await;
    h.init_done().await;
    let (s, _transport, _end) = h.ended().await;
    s
}

// A later link starts from the parts an earlier one learned, stale, and a reply that now carries
// one part leaves the other "not reported" rather than turning the buds into one battery.
#[tokio::test(start_paused = true)]
async fn a_later_link_keeps_the_learned_parts() {
    let earlier = after_a_two_part_link().await;
    assert_eq!(earlier.parts, &[Part::Left, Part::Right]);

    let mut silent = Script::bullets_z3(&[]);
    silent.no_reply(0x0106);
    let mut h = start_after(earlier.clone(), &silent.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.parts, &[Part::Left, Part::Right]);
    assert!(matches!(
        part_battery(&s, Part::Left),
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));

    let one = Script::bullets_z3(&[0x00, 1, 1, 0x5A]);
    let mut h = start_after(earlier, &one.text(), None).await;
    let s = h
        .until("the reply", |s| {
            *part_battery(s, Part::Left) == level(90, snapshot_at(90))
        })
        .await;
    assert_eq!(s.parts, &[Part::Left, Part::Right]);
    assert_eq!(
        *part_battery(&s, Part::Right),
        Reading::Error(ReadError::NotReported)
    );
}

// A model with a row shape keeps it whatever the reply carries: a Buds 4 with its lid closed
// reports only the bud outside (`01 01 5A`), and the right bud and the case read "not reported".
#[tokio::test(start_paused = true)]
async fn a_row_shape_stays_when_the_reply_carries_fewer_parts() {
    let mut script = Script::buds4();
    script.reply(0x0106, &[0x00, 1, 1, 0x5A]);
    script.pushes.clear();
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(*part_battery(&s, Part::Left), level(90, snapshot_at(90)));
    for part in [Part::Right, Part::Case] {
        assert_eq!(
            *part_battery(&s, part),
            Reading::Error(ReadError::NotReported)
        );
    }
}

// The realme Buds Wireless 3 `050812` (reply `00 12 08 05`; derived-private: PN-OPPO-147, a neckband
// without `oneButton`) takes its parts from the reply too: one entry, one battery, no case. Its
// switches `06 11 1B 1D` are off and the flat tree reports noise cancelling (bit 3).
#[tokio::test(start_paused = true)]
async fn the_wireless3_050812_shows_the_one_battery_its_reply_carries() {
    let script = Script::head("Realme Buds Wireless 3", [0x12, 0x08, 0x05])
        .push_step(step(0x0106, &[], &[0x00, 1, 1, 0x1E]))
        .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
        .push_step(step(
            0x010D,
            &feature_request(&[0x06, 0x11, 0x1B, 0x1D]),
            &feature_reply(&[(0x06, 0), (0x11, 0), (0x1B, 0), (0x1D, 0)]),
        ))
        .push_step(step(0x010F, &[], &[0x00, 0x00]))
        .with_gestures();
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.parts, &[Part::Single]);
    assert_eq!(*part_battery(&s, Part::Single), level(30, snapshot_at(90)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
