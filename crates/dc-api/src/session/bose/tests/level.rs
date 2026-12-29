//! Noise cancelling on the models that set it directly: the Noise Cancelling Headphones 700, and the
//! `QuietComfort` Earbuds of 2020, which are not switched.

use dc_protocol::bose::messages::Request;

use super::*;
use crate::bose_snapshot::{BoseSetting, Cnc, Own};
use crate::session::bose::plan::plan_write;

// observed: every reply payload but the battery, charging and firmware ones is bosectl's
// `NOTES.md` :53-125 (67386bf; firmware 1.8.2, Linux; read 2026-12-21), here with noise cancelling
// off at step 4 (:85). The level counts down from the most cancelling, so step 4 is our level 6. The
// times, battery and version are synthetic.
const NC700: &str = "# provenance: derived-doc\n\
# model: Noise Cancelling Headphones 700\n\
# address: 02:00:00:00:00:01\n\
0 out 09 02 02 05 01 00 00 02 27\n\
20 in 09 02 03 04 00 00 02 27\n\
21 out 00 05 01 00\n\
41 in 00 05 03 05 31 2e 38 2e 32\n\
42 out 02 02 01 00\n\
62 in 02 02 03 04 3c ff ff 00\n\
63 out 02 05 01 00\n\
83 in 02 05 03 01 00\n\
84 out 01 07 01 00\n\
104 in 01 07 03 0c f6 0a 0a 00 f6 0a 00 01 f6 0a 00 02\n\
105 out 01 05 01 00\n\
125 in 01 05 03 03 0b 04 00\n\
126 out 01 0a 01 00\n\
146 in 01 0a 03 01 03\n\
147 out 01 0b 01 00\n\
167 in 01 0b 03 03 01 02 0f\n\
168 out 01 04 01 00\n\
188 in 01 04 03 01 b4\n\
189 out 01 08 01 00\n\
190 in 01 08 04 01 04\n\
190 out 01 0e 01 00\n\
191 in 01 0e 03 01 01\n\
191 out 01 10 01 00\n\
192 in 01 10 04 01 04\n\
192 out 01 16 01 00\n\
193 in 01 16 04 01 04\n\
193 out 01 20 01 00\n\
194 in 01 20 04 01 04\n\
194 out 01 22 01 00\n\
195 in 01 22 04 01 04\n\
195 out 01 09 01 00\n\
196 in 01 09 03 0b 80 05 03 00 01 20 88 00 00 00 80\n";

fn cnc(level: u8, enabled: bool) -> Cnc {
    Cnc { level, enabled }
}

/// The session after its init, with `lines` as what follows it.
async fn started(lines: &str) -> Harness {
    let text = format!("{NC700}{lines}");
    let mut h = start(&text, BoseModelId::Nc700, None).await;
    let s = h
        .until("the auto power off", |s| {
            s.bose
                .as_ref()
                .is_some_and(|b| b.auto_power_off.value().is_some())
        })
        .await;
    let b = s.bose.unwrap();
    assert_eq!(
        b.noise_cancelling,
        confirmed(cnc(6, false), snapshot_at(125))
    );
    assert_eq!(b.multipoint, confirmed(true, snapshot_at(146)));
    assert_eq!(b.auto_power_off, confirmed(180, snapshot_at(188)));
    assert!(matches!(b.audio_mode, Reading::Unsupported { .. }));
    h
}

async fn write(
    h: &Harness,
    at: u64,
    level: Option<u8>,
    enabled: Option<bool>,
) -> Result<WriteOutcome, ApiError> {
    h.at(at).await;
    let setting = Setting::Bose(BoseSetting::NoiseCancelling { level, enabled });
    let rx = h.set(setting).await;
    timeout(Duration::from_secs(60), rx).await.unwrap().unwrap()
}

// observed: bosectl NOTES.md :79-86: with `0b 04 00`, one `[04 01]` returned `0b 03 01` and a second
// `0b 04 01`; :94-95: each answer comes twice.
#[tokio::test(start_paused = true)]
async fn switching_on_keeps_the_level_with_a_second_request() {
    let h = started(
        "1000 out 01 05 02 02 04 01\n\
1020 in 01 05 03 03 0b 03 01\n\
1021 out 01 05 02 02 04 01\n\
1022 in 01 05 03 03 0b 03 01\n\
1041 in 01 05 03 03 0b 04 01\n",
    )
    .await;
    assert_eq!(
        write(&h, 1000, None, Some(true)).await,
        Ok(WriteOutcome::Confirmed)
    );
    let s = h.state.borrow().clone();
    let level = s.bose.unwrap().noise_cancelling;
    assert_eq!(level.value(), Some(&WriteState::Confirmed(cnc(6, true))));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (rule A5): a device that answers the first request with "off" is not asked again.
#[tokio::test(start_paused = true)]
async fn a_refused_switch_on_is_not_asked_twice() {
    let h = started("1000 out 01 05 02 02 04 01\n1020 in 01 05 03 03 0b 04 00\n").await;
    assert_eq!(
        write(&h, 1000, None, Some(true)).await,
        Ok(WriteOutcome::NotConfirmed)
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: bosectl NOTES.md :81-82: the step changes only while noise cancelling is on, so a level
// for noise cancelling that is or goes off is refused before anything is sent.
#[tokio::test(start_paused = true)]
async fn a_level_while_off_is_refused() {
    let h = started("").await;
    for enabled in [None, Some(false)] {
        assert!(matches!(
            write(&h, 1000, Some(3), enabled).await,
            Err(ApiError::InvalidValue { .. })
        ));
    }
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours: the second request is a part of the change, not a retry: with no answer to the first, nothing
// more is sent and the change is not confirmed.
#[tokio::test(start_paused = true)]
async fn an_unanswered_switch_on_is_not_asked_twice() {
    let h = started("1000 out 01 05 02 02 04 01\n").await;
    assert_eq!(
        write(&h, 1000, None, Some(true)).await,
        Ok(WriteOutcome::NotConfirmed)
    );
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours: the same two requests when the first already brings back the level. The bytes are those of
// `switching_on_keeps_the_level_with_a_second_request`; the first answer is made up.
#[tokio::test(start_paused = true)]
async fn switching_on_is_two_requests_even_at_the_wanted_level() {
    let h = started(
        "1000 out 01 05 02 02 04 01\n1020 in 01 05 03 03 0b 04 01\n\
1021 out 01 05 02 02 04 01\n1041 in 01 05 03 03 0b 04 01\n",
    )
    .await;
    assert_eq!(
        write(&h, 1000, None, Some(true)).await,
        Ok(WriteOutcome::Confirmed)
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: docs/bose-id-audit.md, "Off": no source switches noise cancelling on the 2020 earbuds,
// and bosectl's qc_earbuds.py (67386bf) sets their level with `[step, 1]`.
#[test]
fn the_2020_earbuds_take_a_level_and_no_switch() {
    let model = model(BoseModelId::QcEarbuds);
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(model.name),
        Some(model.class),
    );
    bose_unreadable(&mut s, model, &ReadError::NotReadYet);
    let mut b = s.bose.unwrap();
    let plan = |b: &_, level, enabled| {
        plan_write(BoseSetting::NoiseCancelling { level, enabled }, b, model).map(|p| p.requests)
    };
    b.noise_cancelling = confirmed(cnc(6, true), snapshot_at(1));
    assert_eq!(
        plan(&b, Some(3), None),
        Ok(vec![Request::SetCnc {
            level: 3,
            enabled: true
        }])
    );
    let refused = |r| matches!(r, Err(ApiError::NotSupported { .. }));
    assert!(refused(plan(&b, None, Some(false))));
    b.noise_cancelling = confirmed(cnc(6, false), snapshot_at(1));
    assert!(refused(plan(&b, None, Some(true))));
}

// observed: bosectl NOTES.md :87-89 (`01` to `00` and back, answered with the new value) and :98-105 (the shortcut, its list and
// a change of it), 67386bf, read 2026-12-28; which action is chosen is ours.
#[tokio::test(start_paused = true)]
async fn what_the_headphones_answered_for_is_read_and_changed() {
    let h = started(
        "1000 out 01 0e 02 01 00\n\
1020 in 01 0e 03 01 00\n\
1021 out 01 09 02 03 80 05 10\n\
1041 in 01 09 03 0b 80 05 10 00 01 20 88 00 00 00 80\n",
    )
    .await;
    h.at(900).await;
    let s = h.state.borrow().clone();
    let b = s.bose.as_ref().unwrap();
    // Seven were asked, and one is there.
    assert_eq!(b.own.keys().collect::<Vec<_>>(), [&Own::KeepLevel]);
    assert_eq!(b.own[&Own::KeepLevel], confirmed(true, snapshot_at(191)));
    let shortcut = &b.shortcuts[0];
    assert_eq!((shortcut.button, shortcut.press), (0x80, 5));
    assert_eq!(shortcut.offered, [3, 13, 16]);
    assert_eq!(shortcut.action, confirmed(3, snapshot_at(196)));
    // Both were changed on a real one of this model.
    assert_eq!(s.settings_not_tried(), None);

    let send = async |at, setting| {
        h.at(at).await;
        let rx = h.set(Setting::Bose(setting)).await;
        timeout(Duration::from_secs(60), rx).await.unwrap().unwrap()
    };
    // What the headphones do not have, or do not offer now, is not sent.
    for setting in [
        BoseSetting::Own(Own::AutoVolume, true),
        BoseSetting::Shortcut(0x80, 1),
        BoseSetting::Shortcut(0x80, 7),
        BoseSetting::Shortcut(3, 3),
    ] {
        assert!(send(950, setting).await.is_err(), "{setting:?}");
    }
    let off = BoseSetting::Own(Own::KeepLevel, false);
    assert_eq!(send(1000, off).await, Ok(WriteOutcome::Confirmed));
    let spotify = BoseSetting::Shortcut(0x80, 16);
    assert_eq!(send(1020, spotify).await, Ok(WriteOutcome::Confirmed));
    let b = h.state.borrow().bose.clone().unwrap();
    assert_eq!(b.own[&Own::KeepLevel].value().unwrap().shown(), &false);
    assert_eq!(b.shortcuts[0].action.value().unwrap().shown(), &16);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
