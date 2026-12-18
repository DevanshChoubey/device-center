//! The extra reads and the write gates on a Nord row: both sides of the command bitmap after the
//! paced init, and one answer per request of the earbuds on that session.
//!
//! The sources are the parent module's; `oppo/bitmap.rs` cites each bit. The lists are the
//! synthetic ones of the session tests.

use dc_protocol::oppo::guard::{CAPS_NOT_READ, NO_FIND, NO_GESTURE_SET, NO_SWITCH_SET};
use dc_protocol::oppo::models::Feature;

use super::*;
use crate::oppo::{
    CUSTOM_EQ_NOT_LISTED, FindAction, GESTURES_NOT_LISTED, Gesture, GestureAction,
    HOSTS_NOT_LISTED, OppoReadings, Side,
};

fn gesture(o: &OppoReadings, side: Side, gesture: Gesture) -> Reading<WriteState<GestureAction>> {
    o.gestures
        .all()
        .find(|(s, g, _)| *s == side && *g == gesture)
        .map(|(_, _, reading)| reading.clone())
        .unwrap()
}

// The reads this family's other rows have besides: the gesture table, the custom equalizer list, the
// hearing profile and the dual connection list. On a Nord row they go through the paced, gated init
// and nothing is left "not read yet".
#[tokio::test(start_paused = true)]
async fn the_paced_init_reads_the_gestures_custom_eq_hearing_profile_and_hosts() {
    let h = paced(Buds::nord4(&BITMAP_BATCH), NORD4, None);
    h.at(1400).await;
    let s = h.snapshot();
    let o = s.oppo.as_ref().unwrap();
    // SYNTHETIC_TABLE: left double tap 06
    assert_eq!(
        gesture(o, Side::Left, Gesture::DoubleTap),
        confirmed(GestureAction::NextTrack, snapshot_at(1110))
    );
    // CUSTOM_LIST: id 4, "C"; HOSTS_LIST: "Desk Laptop"
    let Reading::Value { value: list, .. } = &o.custom_eq else {
        panic!("{:?}", o.custom_eq);
    };
    assert_eq!(list.len(), 1);
    let Reading::Value { value: hosts, .. } = &o.hosts else {
        panic!("{:?}", o.hosts);
    };
    assert_eq!(hosts[0].name, "Desk Laptop");
    // its own read, its own reply: the row's switches keep the values of theirs
    assert_eq!(o.hearing_profile, confirmed(false, snapshot_at(1310)));
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(1110)));
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_hearing_profile_read_is_no_reply() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.hearing = false;
    let h = paced(buds, NORD4, None);
    h.at(6299).await;
    assert_eq!(
        h.snapshot().oppo.as_ref().unwrap().hearing_profile,
        Reading::Error(ReadError::NotReadYet)
    );
    h.at(6301).await;
    let s = h.snapshot();
    let o = s.oppo.as_ref().unwrap();
    assert_eq!(o.hearing_profile, Reading::Error(ReadError::NoReply));
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(1110)));
}

// Bits 3, 29 and 34 clear: none of the three reads goes out, in the init or in a refresh, and each
// reading says the earbuds do not list it.
#[tokio::test(start_paused = true)]
async fn extra_reads_the_bitmap_leaves_out_are_not_sent() {
    let mut bitmap = BITMAP_BATCH;
    bitmap[1] &= !0x08;
    bitmap[4] &= !0x20;
    bitmap[5] &= !0x04;
    let h = paced(Buds::nord4(&bitmap), NORD4, None);
    h.at(7000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(9000).await;
    let mut batch = vec![0x05];
    batch.extend(item(0x010D, &feature_request(&NORD4_IDS)));
    batch.extend(item(0x010C, &[0x01, 0x01]));
    batch.extend(item(0x0106, &[]));
    batch.extend(item(0x0105, &[]));
    batch.extend(item(0x010F, &[]));
    assert_eq!(h.requests()[4], w(1100, 0x012F, 0x05, &batch));
    assert!(
        h.requests()
            .iter()
            .all(|w| ![0x0108, 0x0112, 0x0122].contains(&w.command))
    );
    let s = h.snapshot();
    let o = s.oppo.as_ref().unwrap();
    let because = |reason: &str| reason.to_owned();
    assert_eq!(
        gesture(o, Side::Left, Gesture::DoubleTap),
        Reading::Unsupported {
            reason: because(GESTURES_NOT_LISTED)
        }
    );
    assert_eq!(
        o.custom_eq,
        Reading::Unsupported {
            reason: because(CUSTOM_EQ_NOT_LISTED)
        }
    );
    assert_eq!(
        o.hosts,
        Reading::Unsupported {
            reason: because(HOSTS_NOT_LISTED)
        }
    );
}

async fn set(h: &Paced, setting: OppoSetting) -> Result<WriteOutcome, ApiError> {
    let (tx, rx) = oneshot::channel();
    h.commands
        .send(SessionCommand::Set(Setting::Oppo(setting), tx))
        .await
        .unwrap();
    rx.await.unwrap()
}

/// A read's command and the payload that answers it.
type Reply = (u16, Vec<u8>);
/// Frames the earbuds send on their own: time, bytes.
type Pushes = Vec<(u64, Vec<u8>)>;

const LEFT_DOUBLE_PLAY: OppoSetting =
    OppoSetting::Gesture(Side::Left, Gesture::DoubleTap, GestureAction::PlayPause);

// A gated write after the paced init, on a link whose bitmap lists it: the gesture (bit 3) and dual
// connection (bit 7) go out once and are confirmed by the read-back; find my earbuds (bit 5) by its
// acknowledgement.
#[tokio::test(start_paused = true)]
async fn a_gated_write_after_the_paced_init_goes_out_where_the_bitmap_lists_it() {
    let mut table = SYNTHETIC_TABLE;
    table[1][3] = 0x01;
    let off: Vec<(u8, u8)> = NORD4_IDS
        .iter()
        .map(|id| (*id, u8::from(*id != 0x11)))
        .collect();
    let cases: [(OppoSetting, Reply, Vec<Written>); 3] = [
        (
            LEFT_DOUBLE_PLAY,
            (0x0108, gesture_reply(&table)),
            vec![
                w(7000, 0x0401, 0x07, &[0x01, 0x01, 0x01, 0x02, 0x01]),
                w(7010, 0x0108, 0x08, &[]),
            ],
        ),
        (
            OppoSetting::Switch(Feature::DualConnection, false),
            (0x010D, feature_reply(&off)),
            vec![
                w(7000, 0x0403, 0x07, &[0x11, 0x00]),
                w(7010, 0x010D, 0x08, &feature_request(&NORD4_IDS)),
                // the list may have changed with it (bit 29)
                w(7020, 0x0112, 0x09, &[]),
            ],
        ),
        (
            OppoSetting::Find(FindAction::Stop),
            (0x0106, BATTERY.to_vec()),
            vec![w(7000, 0x0400, 0x07, &[0x00])],
        ),
    ];
    for (setting, after, expected) in cases {
        let mut buds = Buds::nord4(&BITMAP_BATCH);
        buds.after_write = Some(after);
        let h = paced(buds, NORD4, None);
        h.at(7000).await;
        assert_eq!(set(&h, setting).await, Ok(WriteOutcome::Confirmed));
        h.at(9000).await;
        let tail: Vec<Written> = h.requests().into_iter().skip(6).collect();
        assert_eq!(tail, expected);
    }
}

/// The four gated writes of a Nord row, each refused with the reason beside it, and no byte sent.
async fn all_refused(h: &Paced, reasons: [&str; 4], what: &str) {
    let before = h.requests().len();
    let settings = [
        LEFT_DOUBLE_PLAY,
        OppoSetting::Switch(Feature::DualConnection, false),
        OppoSetting::Switch(Feature::HearingProfile, true),
        OppoSetting::Find(FindAction::Stop),
    ];
    for (setting, reason) in settings.into_iter().zip(reasons) {
        let outcome = set(h, setting).await;
        assert!(
            matches!(&outcome, Err(ApiError::NotSupported { reason: r }) if *r == reason),
            "{what}: {setting:?} {outcome:?}"
        );
    }
    assert_eq!(h.requests().len(), before, "{what}");
}

// Reads count a missing bitmap as "everything listed" (PN-OPPO-410); a write gate never does. No
// answer to the handshake, one with another status, one with the status alone, and one that comes
// once the init is over each leave the gates closed.
#[tokio::test(start_paused = true)]
async fn without_a_bitmap_no_gated_write_goes_out_after_the_paced_init() {
    let late = raw(0x8100, 0x01, &BITMAP_BATCH);
    let mut refused = BITMAP_BATCH;
    refused[0] = 0x01;
    let cases: [(&str, Option<Vec<u8>>, Pushes); 4] = [
        ("no reply", None, vec![]),
        ("status 01", Some(refused.to_vec()), vec![]),
        ("status alone", Some(vec![0x00]), vec![]),
        ("late reply", None, vec![(3000, late)]),
    ];
    for (what, bitmap, pushes) in cases {
        let mut buds = Buds::nord4(&BITMAP_BATCH);
        buds.bitmap = bitmap;
        buds.pushes = pushes;
        buds.after_write = Some((0x0106, BATTERY.to_vec()));
        let h = paced(buds, NORD4, None);
        h.at(7000).await;
        let o = h.snapshot().oppo.unwrap();
        assert_eq!(
            gesture(&o, Side::Left, Gesture::DoubleTap),
            confirmed(GestureAction::NextTrack, snapshot_at(1110)),
            "{what}"
        );
        // a status alone is an answer that lists no gesture change; for the others it says nothing
        let gestures = if what == "status alone" {
            NO_GESTURE_SET
        } else {
            CAPS_NOT_READ
        };
        all_refused(
            &h,
            [gestures, CAPS_NOT_READ, CAPS_NOT_READ, CAPS_NOT_READ],
            what,
        )
        .await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_clear_bit_closes_the_gate_after_the_paced_init() {
    // bits 3, 5 and 7 clear
    let mut bitmap = BITMAP_BATCH;
    bitmap[1] &= !0xA8;
    let mut buds = Buds::nord4(&bitmap);
    buds.after_write = Some((0x0106, BATTERY.to_vec()));
    let h = paced(buds, NORD4, None);
    h.at(7000).await;
    all_refused(
        &h,
        [NO_GESTURE_SET, NO_SWITCH_SET, NO_SWITCH_SET, NO_FIND],
        "bits clear",
    )
    .await;
}

// The bitmap is the link's own: the next link, on which it does not come, opens no gate.
#[tokio::test(start_paused = true)]
async fn the_next_paced_link_starts_with_the_gates_closed() {
    let first = paced(Buds::nord4(&BITMAP_BATCH), NORD4, None);
    first.at(7000).await;
    let earlier = first.snapshot();
    assert_eq!(earlier.model, Some("Nord Buds 4"));
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.bitmap = None;
    buds.after_write = Some((0x0106, BATTERY.to_vec()));
    let h = paced(buds, NORD4, Some(earlier));
    h.at(7000).await;
    all_refused(&h, [CAPS_NOT_READ; 4], "second link").await;
}

// One time answer per request on the paced session too, init, batch and idle alike, and the
// request in flight keeps its reply.
#[tokio::test(start_paused = true)]
async fn each_time_request_gets_one_answer_on_the_paced_session() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.pushes = vec![
        (305, raw(0x0500, 0x21, &[])),
        (1105, raw(0x0500, 0x22, &[0xAC, 0x01, 0x00, 0x00])),
        (9000, raw(0x0500, 0x23, &[])),
    ];
    let h = paced(buds, NORD4, None);
    h.at(10_000).await;
    nord4_read_at(&h.snapshot(), 1110);
    let answers: Vec<Written> = h
        .all_writes()
        .into_iter()
        .filter(|w| w.command & 0x8000 != 0)
        .collect();
    // the clock in whole seconds, u32 LE (PN-OPPO-400)
    assert_eq!(
        answers,
        [
            w(305, 0x8500, 0x21, &[0x00, 0x00, 0x00, 0x00, 0x00]),
            w(1105, 0x8500, 0x22, &[0x00, 0x01, 0x00, 0x00, 0x00]),
            w(9000, 0x8500, 0x23, &[0x00, 0x09, 0x00, 0x00, 0x00]),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_refresh_leaves_out_what_the_bitmap_does_not_list() {
    // bit 8 (0x010C) and bit 0 (0x0105) cleared, no batch
    let mut bitmap = BITMAP_ALONE;
    bitmap[2] &= !0x01;
    bitmap[1] &= !0x01;
    let h = paced(Buds::nord4(&bitmap), NORD4, None);
    h.at(7000).await;
    let before = h.requests().len();
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(8000).await;
    let refresh: Vec<(u16, Vec<u8>)> = h
        .requests()
        .into_iter()
        .skip(before)
        .map(|w| (w.command, w.payload))
        .collect();
    // no 0x0105 and no 0x010C; then this model's gesture table (bit 3), custom equalizer list (bit
    // 34), hearing profile and dual connection list (bit 29), which this bitmap lists
    assert_eq!(
        refresh,
        [
            (0x0106, vec![]),
            (0x010D, feature_request(&NORD4_IDS)),
            (0x010F, vec![]),
            (0x0108, vec![]),
            (0x0122, vec![]),
            (0x010D, HEARING_QUERY.to_vec()),
            (0x0112, vec![]),
        ]
    );
}
