//! Replies that do not give a value: a checksummed reply, a battery reply that omits a part or is
//! empty, and an equalizer write that stops after the slot step. Each ends in a typed reading, not
//! in "not read yet" or in a value the device contradicted.
//!
//! Frames are laid out per the upstream parsers (`cambridgeBudsSocket.js` :100-265), c7d169b, with
//! lengths counted by hand; the checksum flag adds one byte after the payload (:115-129).

use dc_core::WriteState;
use dc_protocol::cambridge::values::{EqGains, EqSlot, NoiseControl};

use super::*;
use crate::cambridge_snapshot::{CambridgeEq, CambridgeReadings, CambridgeSetting};

const ROCK: EqGains = EqGains([84, 288, 66, 24, 84, 48, -102]);

fn c(s: &DeviceSnapshot) -> &CambridgeReadings {
    s.cambridge.as_ref().unwrap()
}

// derived-upstream: cambridgeBudsSocket.js :115-129 (the checksum flag 01 adds one byte). We verify
// nothing; the reply to our GET is not a value, so its reading is a typed error right away, not
// "no reply" 5 s later (coordinator ruling, fix round 1). Its mode would be Transparency (02).
#[tokio::test(start_paused = true)]
async fn checksummed_reply_to_a_read_is_a_typed_error() {
    let text = INIT.replace(
        "1920 in ff 04 00 01 0b 9e 01 0d 02",
        "1920 in ff 04 01 01 0b 9e 01 0d 02 aa",
    );
    assert_ne!(text, INIT, "the fixture line to replace was not found");
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(
        c(&s).noise_control,
        Reading::Error(ReadError::InvalidValue {
            what: "checksum not verified",
            raw: 0
        })
    );
}

// derived-upstream: the noise control write of `writes.rs` (SET 0x000e, GET 0x000d), c7d169b; the
// GET reply carries the checksum flag.
#[tokio::test(start_paused = true)]
async fn checksummed_reply_to_a_write_get_is_not_confirmed_at_once() {
    let text = init_then(
        "3100 out ff 04 00 01 0b 9e 00 0e 01\n\
         3120 in ff 04 00 01 0b 9e 01 0e 01\n\
         3200 out ff 04 00 00 0b 9e 00 0d\n\
         3220 in ff 04 01 01 0b 9e 01 0d 01 aa\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    let mut outcome = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    h.at(3_300).await;
    // answered long before the 5 s wait of the GET
    assert_eq!(outcome.try_recv(), Ok(Ok(WriteOutcome::NotConfirmed)));
}

// synthetic, from plan call 4 and the fix-round-1 ruling: a battery reply that omits a part whose
// reading was never answered says that part is not reported (upstream shows a missing level as
// disconnected, :246-250). The fixture reply carries left 0x48 and right 0x41 only.
#[tokio::test(start_paused = true)]
async fn battery_reply_without_the_case_says_not_reported() {
    let text = INIT.replace(
        "1220 in ff 04 00 08 00 1d 1b 01 03 28 01 48 02 41 00 ff",
        "1220 in ff 04 00 04 00 1d 1b 01 01 48 02 41",
    );
    assert_ne!(text, INIT, "the fixture line to replace was not found");
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&Reading::Error(ReadError::NotReported))
    );
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Value {
            value: battery(72),
            freshness: snapshot_at(1220)
        })
    );
}

// synthetic, from the fix-round-1 ruling (an empty payload is a typed error): a battery reply with
// no pairs names no part. c7d169b :156-160 reads pairs.
#[tokio::test(start_paused = true)]
async fn empty_battery_reply_is_a_typed_error_for_every_part() {
    let text = INIT.replace(
        "1220 in ff 04 00 08 00 1d 1b 01 03 28 01 48 02 41 00 ff",
        "1220 in ff 04 00 00 00 1d 1b 01",
    );
    assert_ne!(text, INIT, "the fixture line to replace was not found");
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    for part in [Part::Left, Part::Right, Part::Case] {
        assert_eq!(
            part_battery(&s, part),
            Some(&Reading::Error(ReadError::InvalidValue {
                what: "reply length",
                raw: 0
            })),
            "{part:?}"
        );
    }
}

// derived-upstream: SET_SELECTED_EQ_PRESET 0x0a03 [3f], GET 0x0a02 and its reply 0x0b02, then the
// bands SET 0x0a06 and GET 0x0a05 (cambridgeBudsConfig.js :23-34), c7d169b; plan call 2. The slot
// reply is 3f and the bands GET gets no reply: the device is on the user slot, still on its old
// user bands (the init fixture's Rock gains), and the reading must say so.
#[tokio::test(start_paused = true)]
async fn eq_write_that_stops_after_the_slot_step_shows_the_confirmed_slot() {
    let text = init_then_of(
        BUILTIN,
        "3100 out ff 04 00 01 00 1d 0a 03 3f\n\
         3200 out ff 04 00 00 00 1d 0a 02\n\
         3220 in ff 04 00 01 00 1d 0b 02 3f\n\
         3300 out ff 04 00 10 00 1d 0a 06 00 06 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
         3400 out ff 04 00 02 00 1d 0a 05 00 06\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    let outcome = h.set(CambridgeSetting::EqBands(EqGains([0; 7]))).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.snapshot();
    match c(&s).eq.value() {
        Some(WriteState::NotConfirmed {
            requested,
            last_confirmed,
        }) => {
            assert_eq!(requested.slot, EqSlot::User);
            assert_eq!(
                *last_confirmed,
                CambridgeEq {
                    slot: EqSlot::User,
                    gains: ROCK
                }
            );
        }
        other => panic!("expected a not confirmed equalizer, got {other:?}"),
    }
}

/// `init_then` over a fixture text other than [`INIT`].
fn init_then_of(base: &str, tail: &str) -> String {
    let cut = base.rfind("3000 in").unwrap();
    format!("{}{tail}", &base[..cut])
}

// derived-upstream: cambridgeBudsSocket.js :100-265 reads each reply by a fixed layout, the gesture
// reply as [gesture, entries as u16 pairs] (c7d169b); the bad reply here has the double tap (05)
// and one stray byte, so it is not a whole number of entries. The three gesture GETs are all out
// when it arrives (lockstep: the replies are delivered after the third GET was written): it ends
// the double tap's GET, not the oldest (the single tap's).
#[tokio::test(start_paused = true)]
async fn bad_gesture_reply_lands_on_its_own_gesture() {
    use dc_protocol::cambridge::values::{Gesture, Side};
    let text = INIT
        .replace(
            "1520 in ff 04 00 09 00 1d 17 04 00 81 00 80 80 41 00 40 80\n",
            "",
        )
        .replace("1620 in ff 04 00 01 00 1d 17 04 01\n", "")
        .replace(
            "1720 in ff 04 00 05 00 1d 17 04 05 80 82 40 83\n",
            "1720 in ff 04 00 02 00 1d 17 04 05 aa\n\
             1721 in ff 04 00 09 00 1d 17 04 00 81 00 80 80 41 00 40 80\n\
             1722 in ff 04 00 01 00 1d 17 04 01\n",
        );
    assert_ne!(text, INIT, "the fixture lines to replace were not found");
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    let touch = |gesture| {
        c(&s)
            .touch
            .iter()
            .find(|t| t.side == Side::Left && t.gesture == gesture)
            .unwrap()
            .action
            .clone()
    };
    assert_eq!(
        touch(Gesture::Double),
        Reading::Error(ReadError::InvalidValue {
            what: "reply length",
            raw: 2
        })
    );
    assert!(matches!(touch(Gesture::Single), Reading::Value { .. }));
}

// A new link asks again: what the device did not report on the last one is "not read yet" until it
// answers (as the Sony session does).
#[test]
fn a_part_not_reported_on_the_last_link_is_not_read_yet_on_the_next() {
    let mut s = seed();
    cambridge_unreadable(&mut s, a100(), &ReadError::NotReported);
    crate::session::cambridge::values::not_yet(&mut s);
    assert!(
        s.battery
            .iter()
            .all(|p| p.reading == Reading::Error(ReadError::NotReadYet))
    );
    assert_eq!(c(&s).noise_control, Reading::Error(ReadError::NotReadYet));
}
