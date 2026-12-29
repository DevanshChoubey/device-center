//! The settings of the newer models: switches, gestures, the custom ambient sound in its long form and the own curve, on states
//! real earbuds sent. The bytes of each change: `dc-protocol`, `galaxy/messages/more.rs`.

use super::*;
use crate::galaxy_snapshot::{AmbientCustom, GalaxyCurve, GalaxySwitch};

const PRO3: GalaxyModelId = GalaxyModelId::Buds3Pro;

// observed: Galaxy Buds3 Pro, firmware R630XXU0AZG2, revision 4: Omega-Destroyer/PairFree 67877f4,
// data/samsung/reports/SM-R630_R630XXU0AZG2.txt.
fn state() -> Vec<u8> {
    let text = "04 08 5f 00 00 01 10 00 00 00 ff 22 02 00 54 01 54 01 03 00 04 bb 00 03 04 10 00 01 01 00 11 02 00 01 \
                00 00 00 00 01 00 00 00 00 00 00 01 01 00 00 00 00 01 00 00 01 01 01 00 00 01 00";
    unhex(&text.replace(' ', ""))
}

fn galaxy(h: &Harness) -> crate::GalaxyReadings {
    *h.state.borrow().galaxy.clone().unwrap()
}

fn switch(h: &Harness, which: GalaxySwitch) -> Reading<WriteState<bool>> {
    galaxy(h).more.switches.get(&which).unwrap().clone()
}

fn set(which: GalaxySwitch, on: bool) -> Setting {
    Setting::Galaxy(GalaxySetting::Switch(which, on))
}

async fn connected(tail: &str) -> Harness {
    let status = wire(model_of(PRO3), 0x61, &state()).replace(' ', "");
    let mut h = session(PRO3, &status, tail).await;
    h.until("the first status", has_left_battery).await;
    h
}

/// `SET` at `t`, our 0x61 and the acknowledgement 100 ms later.
fn exchange(t: u32, id: u8, payload: &[u8]) -> String {
    let m = model_of(PRO3);
    let mut ack = vec![id];
    ack.extend(payload);
    let later = t.saturating_add(100);
    format!(
        "{t} out {}\n{t} out {}\n{later} in {}\n",
        wire(m, id, payload),
        wire(m, 0x61, &[]),
        wire(m, 0x42, &ack),
    )
}

#[tokio::test(start_paused = true)]
async fn a_switch_is_read_and_confirmed_by_its_acknowledgement() {
    let h = connected(&exchange(1_000, 0x6C, &[0])).await;
    let pause = GalaxySwitch::PauseMedia;
    assert_eq!(switch(&h, pause), confirmed(true, snapshot_at(40)));
    h.at(1_000).await;
    let answer = h.set(set(pause, false)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(switch(&h, pause), confirmed(false, live_at(1_100)));
    // no other setting changed, and one the model lacks has no entry
    let siren = switch(&h, GalaxySwitch::Siren);
    assert_eq!(siren, confirmed(false, snapshot_at(40)));
    assert!(
        !galaxy(&h)
            .more
            .switches
            .contains_key(&GalaxySwitch::SoundFit)
    );
    quiet(&h, 8_000).await;
}

// The second change must carry the first one, though no new state came between: the bytes beside a change are what the earbuds
// said last, not the state of the connect.
#[tokio::test(start_paused = true)]
async fn a_second_gesture_keeps_the_first_change() {
    let tail = format!(
        "{}{}",
        exchange(1_000, 0x90, &[1, 1, 0, 1, 1, 1, 1, 1, 1, 0]),
        exchange(9_000, 0x90, &[1, 1, 0, 1, 1, 1, 1, 0, 1, 0]),
    );
    let h = connected(&tail).await;
    for (t, which) in [
        (1_000, GalaxySwitch::DoubleTap),
        (9_000, GalaxySwitch::Swipe),
    ] {
        h.at(t).await;
        let answer = h.set(set(which, false)).await;
        assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    }
    for which in [GalaxySwitch::DoubleTap, GalaxySwitch::Swipe] {
        assert!(matches!(
            switch(&h, which).value(),
            Some(WriteState::Confirmed(false))
        ));
    }
    quiet(&h, 16_000).await;
}

#[tokio::test(start_paused = true)]
async fn the_long_custom_ambient_sound_sends_no_tone() {
    // on, left 3, right 1, the boost off, then bytes 40 and 37 as they were
    let h = connected(&exchange(1_000, 0x82, &[1, 3, 1, 0, 0, 0])).await;
    h.at(1_000).await;
    let custom = AmbientCustom {
        enabled: true,
        left: 3,
        right: 1,
        tone: 2,
    };
    let answer = h
        .set(Setting::Galaxy(GalaxySetting::AmbientCustom(custom)))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    quiet(&h, 8_000).await;
}

// derived-doc: openbuds db6d2ca, re/vendors/samsung/PROTOCOL.md L174, L193-L194: the bands first, then `86 06`; `69` asks for them.
#[tokio::test(start_paused = true)]
async fn the_own_curve_is_read_set_and_read_again() {
    let m = model_of(PRO3);
    let reply = |own: [u8; 9]| {
        let mut payload = vec![6, 9];
        payload.extend([0; 45]);
        payload.extend(own);
        wire(m, 0x69, &payload)
    };
    let gains = [3, 2, 0, 0, 0, 0, 0, 0xFF, 0xF6];
    let mut set = vec![9];
    set.extend(gains);
    let tail = format!(
        "60 in {}\n1000 out {}\n1000 out {}\n1000 out {}\n1000 out {}\n1050 in {}\n1100 in {}\n",
        reply([0; 9]),
        wire(m, 0x89, &set),
        wire(m, 0x86, &[6]),
        wire(m, 0x69, &[]),
        wire(m, 0x61, &[]),
        wire(m, 0x42, &[0x86, 6]),
        reply(gains),
    );
    let h = connected(&tail).await;
    h.at(500).await;
    let flat = GalaxyCurve([0; 9]);
    assert_eq!(
        galaxy(&h).more.curve,
        Some(confirmed(flat, snapshot_at(60)))
    );
    h.at(1_000).await;
    let curve = GalaxyCurve([3, 2, 0, 0, 0, 0, 0, -1, -10]);
    let answer = h.set(Setting::Galaxy(GalaxySetting::Curve(curve))).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        galaxy(&h).more.curve,
        Some(confirmed(curve, snapshot_at(1_100)))
    );
    // the acknowledgement of the preset that went with it
    assert_eq!(galaxy(&h).eq, confirmed(GalaxyEq::Custom, live_at(1_050)));
    quiet(&h, 8_000).await;
}

// Rule: read first, keep the old value. A pair that never says its curve gets none, and the reading says so.
#[tokio::test(start_paused = true)]
async fn a_curve_that_was_never_read_is_not_written() {
    let h = connected("").await;
    let unread = Some(Reading::Error(ReadError::NotReported));
    assert_eq!(galaxy(&h).more.curve, unread);
    let curve = GalaxyCurve([1; 9]);
    let answer = h.set(Setting::Galaxy(GalaxySetting::Curve(curve))).await;
    assert!(matches!(
        answer.await.unwrap(),
        Err(ApiError::StateUnknown { .. })
    ));
    quiet(&h, 5_000).await;
}

#[tokio::test(start_paused = true)]
async fn a_switch_the_model_lacks_is_refused() {
    let h = connected("").await;
    let answer = h.set(set(GalaxySwitch::SoundFit, true)).await;
    assert!(matches!(
        answer.await.unwrap(),
        Err(ApiError::FeatureNotOnModel { .. })
    ));
    quiet(&h, 5_000).await;
}
