//! Writes in the Cambridge session: refused before a byte is sent, or sent once and confirmed only
//! by the GET that follows it.
//!
//! Every fixture is lockstep, so a reply that is acted on proves the frames before it were
//! written, and a frame written beyond the `out` lines is a mismatch: an empty mismatch list after
//! the settling time proves nothing was re-sent (and, for a refusal, that nothing was sent).
//!
//! Frames are laid out per the upstream setters (`cambridgeBudsSocket.js` :272-322) and command
//! ids (`cambridgeBudsConfig.js` :23-81), c7d169b, with lengths counted by hand. Every value
//! written differs from what the init reports, so a confirmation is a change. A write starts at
//! 3100 ms: the SET leaves then, the GET 100 ms later (call 1).

use dc_core::WriteState;
use dc_protocol::cambridge::values::{
    EqGains, EqSlot, Gesture, NoiseControl, PowerOffMinutes, Side, TouchAction,
};

use super::*;
use crate::cambridge_snapshot::{CambridgeEq, CambridgeReadings, CambridgeSetting, Toggle};

pub(super) const ROCK: EqGains = EqGains([84, 288, 66, 24, 84, 48, -102]);
pub(super) const FLAT: EqGains = EqGains([0; 7]);
// derived-upstream: setEqGains :311-322 ([0, bands-1, 7 x i16 big endian]) under SET_USER_EQ_BANDS
// 0x0a06 (config :23-34, `QcCmd`), c7d169b.
pub(super) const SET_BANDS_ROCK: &str =
    "ff 04 00 10 00 1d 0a 06 00 06 00 54 01 20 00 42 00 18 00 54 00 30 ff 9a";
pub(super) const SET_BANDS_FLAT: &str =
    "ff 04 00 10 00 1d 0a 06 00 06 00 00 00 00 00 00 00 00 00 00 00 00 00 00";
pub(super) const GET_BANDS: &str = "ff 04 00 02 00 1d 0a 05 00 06";

fn c(s: &DeviceSnapshot) -> &CambridgeReadings {
    s.cambridge.as_ref().unwrap()
}

fn is_pending<T>(r: &Reading<WriteState<T>>) -> bool {
    matches!(
        r,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    )
}

/// The init exchange, then `tail`, started and settled at 3100 ms.
async fn session(text: &str) -> Harness {
    let mut h = start(text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    h
}

async fn nothing_else_sent(h: &Harness, at: u64) {
    h.at(at).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: setNoiseControl :272-274 (SET 0x000e [mode]), the GET 0x000d, replies 0x010e
// and 0x010d (config :60-81, handlers :143-265), c7d169b; hand-built.
const NC_ANC: &str = "3100 out ff 04 00 01 0b 9e 00 0e 01\n\
3120 in ff 04 00 01 0b 9e 01 0e 01\n\
3200 out ff 04 00 00 0b 9e 00 0d\n";

#[tokio::test(start_paused = true)]
async fn noise_control_confirmed_by_get_reply() {
    let text = init_then(&format!("{NC_ANC}3220 in ff 04 00 01 0b 9e 01 0d 01\n"));
    let h = session(&text).await;
    let outcome = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    h.at(3_150).await;
    assert!(is_pending(&c(&h.snapshot()).noise_control));
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.snapshot();
    assert_eq!(
        c(&s).noise_control,
        confirmed(NoiseControl::Anc, snapshot_at(3220))
    );
    nothing_else_sent(&h, 9_000).await;
}

#[tokio::test(start_paused = true)]
async fn set_reply_alone_is_not_confirmation() {
    // the GET is never answered: one SET and one GET went out, nothing confirmed
    let text = init_then(NC_ANC);
    let h = session(&text).await;
    let outcome = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.snapshot();
    assert_eq!(
        c(&s).noise_control,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: NoiseControl::Anc,
                last_confirmed: NoiseControl::Transparency
            },
            freshness: snapshot_at(1920)
        }
    );
    nothing_else_sent(&h, 9_000).await;
}

#[tokio::test(start_paused = true)]
async fn old_value_in_get_reply_is_not_confirmed() {
    // the GET reply still says 02 (Transparency)
    let text = init_then(&format!("{NC_ANC}3220 in ff 04 00 01 0b 9e 01 0d 02\n"));
    let h = session(&text).await;
    let outcome = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.snapshot();
    let reading = c(&s).noise_control.value().unwrap();
    assert_eq!(*reading.shown(), NoiseControl::Transparency);
    assert!(matches!(
        reading,
        WriteState::NotConfirmed {
            requested: NoiseControl::Anc,
            ..
        }
    ));
    nothing_else_sent(&h, 9_000).await;
}

// derived-upstream: setAutoPowerOff :292-294 with autoPowerOffToBytes (config :128-130: [min / 60,
// min % 60, 0]) under SET 0x0008, GET 0x0009, reply 0x0109, c7d169b.
#[tokio::test(start_paused = true)]
async fn auto_power_off_30_confirmed() {
    let text = init_then(
        "3100 out ff 04 00 03 0b 9e 00 08 00 1e 00\n\
         3120 in ff 04 00 03 0b 9e 01 08 00 1e 00\n\
         3200 out ff 04 00 00 0b 9e 00 09\n\
         3220 in ff 04 00 03 0b 9e 01 09 00 1e 00\n",
    );
    let h = session(&text).await;
    let outcome = h
        .set(CambridgeSetting::AutoPowerOff(PowerOffMinutes(30)))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        c(&h.snapshot()).auto_power_off,
        confirmed(PowerOffMinutes(30), snapshot_at(3220))
    );
    nothing_else_sent(&h, 9_000).await;
}

// derived-upstream: setToggle :276-286 (mono -> SET 0x0208 [01]), GET 0x0209, reply 0x0309
// (config :60-81), c7d169b.
#[tokio::test(start_paused = true)]
async fn mono_on_confirmed() {
    let text = init_then(
        "3100 out ff 04 00 01 0b 9e 02 08 01\n\
         3120 in ff 04 00 01 0b 9e 03 08 01\n\
         3200 out ff 04 00 00 0b 9e 02 09\n\
         3220 in ff 04 00 01 0b 9e 03 09 01\n",
    );
    let h = session(&text).await;
    let outcome = h.set(CambridgeSetting::Toggle(Toggle::Mono, true)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(c(&h.snapshot()).mono, confirmed(true, snapshot_at(3220)));
    nothing_else_sent(&h, 9_000).await;
}

#[tokio::test(start_paused = true)]
async fn eq_preset_rock_from_flat_confirmed() {
    // the user slot (3f) holding flat bands; Rock is five of the six presets away
    let text = INIT.replace(
        "1420 in ff 04 00 33 00 1d 0b 05 00 06 00 00 00 00 00 00 54 01 00 00 00 00 01 20 02 00 00 00 00 00 42 03 00 00 00 00 00 18 04 00 00 00 00 00 54 05 00 00 00 00 00 30 06 00 00 00 00 ff 9a",
        &format!("1420 in {}", eq_reply([0; 7])),
    );
    assert_ne!(text, INIT, "the fixture line to replace was not found");
    let text = init_then_of(
        &text,
        &format!(
            "3100 out {SET_BANDS_ROCK}\n3200 out {GET_BANDS}\n3220 in {}\n",
            eq_reply([84, 288, 66, 24, 84, 48, -102])
        ),
    );
    let h = session(&text).await;
    let outcome = h
        .set(CambridgeSetting::EqPreset(
            dc_protocol::cambridge::values::EqPreset::Rock,
        ))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        c(&h.snapshot()).eq,
        confirmed(
            CambridgeEq {
                slot: EqSlot::User,
                gains: ROCK
            },
            snapshot_at(1320)
        )
    );
    nothing_else_sent(&h, 9_000).await;
}

/// `init_then` over a fixture text other than [`INIT`].
fn init_then_of(base: &str, tail: &str) -> String {
    let cut = base.rfind("3000 in").unwrap();
    format!("{}{tail}", &base[..cut])
}

// derived-upstream: SET_SELECTED_EQ_PRESET 0x0a03 [3f] then GET 0x0a02 and its reply 0x0b02
// (config :23-34, `QcCmd`; handlers), then the bands step, c7d169b; plan call 2.
#[tokio::test(start_paused = true)]
async fn eq_on_builtin_slot_switches_slot_then_bands() {
    let slot = "3100 out ff 04 00 01 00 1d 0a 03 3f\n\
                3200 out ff 04 00 00 00 1d 0a 02\n\
                3220 in ff 04 00 01 00 1d 0b 02 3f\n";
    let bands = format!(
        "3300 out {SET_BANDS_FLAT}\n3400 out {GET_BANDS}\n3420 in {}\n",
        eq_reply([0; 7])
    );
    let text = init_then_of(BUILTIN, &format!("{slot}{bands}"));
    let h = session(&text).await;
    let outcome = h.set(CambridgeSetting::EqBands(FLAT)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.snapshot();
    assert_eq!(
        c(&s).eq.value().map(|w| *w.shown()),
        Some(CambridgeEq {
            slot: EqSlot::User,
            gains: FLAT
        })
    );
    nothing_else_sent(&h, 9_000).await;
}

#[tokio::test(start_paused = true)]
async fn eq_slot_not_confirmed_sends_no_bands() {
    // the slot reply stays 01: the bands (0a 06) must not be written
    let text = init_then_of(
        BUILTIN,
        "3100 out ff 04 00 01 00 1d 0a 03 3f\n\
         3200 out ff 04 00 00 00 1d 0a 02\n\
         3220 in ff 04 00 01 00 1d 0b 02 01\n",
    );
    let h = session(&text).await;
    let outcome = h.set(CambridgeSetting::EqBands(FLAT)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.snapshot();
    assert!(matches!(
        c(&s).eq.value(),
        Some(WriteState::NotConfirmed { .. })
    ));
    assert_eq!(
        c(&s).eq.value().map(|w| w.shown().slot),
        Some(EqSlot::Builtin(1))
    );
    nothing_else_sent(&h, 9_000).await;
}

// derived-upstream: setGesture :304-309 (payload [gesture, 0, entries as u16 big endian]) under
// SET_GESTURE_CONFIG 0x1605, GET 0x1604, reply 0x1704 (config :23-34, `QcCmd`, and `QcRsp`); entries 0x8010 (volume up,
// left) and 0x4083 (previous, right), c7d169b. `applyTouchAction` (config :146-195) keeps the other side's entries, then appends the new ones.
#[tokio::test(start_paused = true)]
async fn touch_double_left_volume_up_confirmed() {
    let text = init_then(
        "3100 out ff 04 00 06 00 1d 16 05 05 00 40 83 80 10\n\
         3200 out ff 04 00 02 00 1d 16 04 05 00\n\
         3220 in ff 04 00 05 00 1d 17 04 05 40 83 80 10\n",
    );
    let h = session(&text).await;
    let outcome = h
        .set(CambridgeSetting::Touch {
            side: Side::Left,
            gesture: Gesture::Double,
            action: TouchAction::VolumeUp,
        })
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.snapshot();
    let at = |side| {
        c(&s)
            .touch
            .iter()
            .find(|t| t.side == side && t.gesture == Gesture::Double)
            .unwrap()
            .action
            .clone()
    };
    assert_eq!(
        at(Side::Left),
        confirmed(TouchAction::VolumeUp, snapshot_at(3220))
    );
    assert_eq!(
        at(Side::Right),
        confirmed(TouchAction::Previous, snapshot_at(3220))
    );
    nothing_else_sent(&h, 9_000).await;
}

#[tokio::test(start_paused = true)]
async fn touch_write_on_unread_entries_is_refused() {
    // before the gesture replies (1500 ms on) the entries are unknown (call 8)
    let h = start(INIT, None).await;
    h.at(1_000).await;
    let outcome = h
        .set(CambridgeSetting::Touch {
            side: Side::Left,
            gesture: Gesture::Double,
            action: TouchAction::VolumeUp,
        })
        .await;
    assert!(matches!(
        outcome.await.unwrap(),
        Err(ApiError::StateUnknown { .. })
    ));
    nothing_else_sent(&h, 3_100).await;
}

#[tokio::test(start_paused = true)]
async fn custom_and_out_of_range_are_refused() {
    let h = session(&init_then("")).await;
    let refused = [
        CambridgeSetting::Touch {
            side: Side::Left,
            gesture: Gesture::Double,
            action: TouchAction::Custom,
        },
        CambridgeSetting::AutoPowerOff(PowerOffMinutes(45)),
        CambridgeSetting::EqBands(EqGains([361, 0, 0, 0, 0, 0, 0])),
        CambridgeSetting::NoiseControl(NoiseControl::Unknown(9)),
    ];
    for setting in refused {
        let outcome = h.set(setting).await;
        assert!(
            matches!(outcome.await.unwrap(), Err(ApiError::InvalidValue { .. })),
            "{setting:?}"
        );
    }
    nothing_else_sent(&h, 3_150).await;
}

// derived-upstream: the limit is the model's +-6 dB range, 360 raw at 60 per dB (models, plan call
// 5); 360 = 0x0168 and -360 = 0xfe98 as i16 big endian.
#[tokio::test(start_paused = true)]
async fn eq_gain_at_the_limit_is_sent() {
    let text = init_then(
        "3100 out ff 04 00 10 00 1d 0a 06 00 06 01 68 00 00 00 00 00 00 00 00 00 00 fe 98\n\
         3200 out ff 04 00 02 00 1d 0a 05 00 06\n",
    );
    let h = session(&text).await;
    let outcome = h
        .set(CambridgeSetting::EqBands(EqGains([
            360, 0, 0, 0, 0, 0, -360,
        ])))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    nothing_else_sent(&h, 9_000).await;
}

#[tokio::test(start_paused = true)]
async fn second_write_while_pending_is_busy() {
    let text = init_then(NC_ANC);
    let h = session(&text).await;
    let first = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    h.at(3_150).await;
    let second = h.set(CambridgeSetting::Toggle(Toggle::Mono, true)).await;
    assert!(matches!(second.await.unwrap(), Err(ApiError::WritePending)));
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    nothing_else_sent(&h, 9_000).await;
}

#[tokio::test(start_paused = true)]
async fn link_drop_while_pending_is_not_confirmed() {
    let text = init_then(NC_ANC);
    let mut h = start(&text, Some(3_500)).await;
    h.init_done().await;
    h.at(3_100).await;
    let outcome = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let (s, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert!(matches!(
        c(&s).noise_control,
        Reading::Value {
            value: WriteState::NotConfirmed { .. },
            freshness: Freshness::Stale { .. }
        }
    ));
}
