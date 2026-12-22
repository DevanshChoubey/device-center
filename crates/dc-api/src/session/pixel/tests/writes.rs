//! Writes: refused before a byte is sent, sent once, confirmed only by an equal read-back.
//!
//! Every fixture here is the init exchange (`init`, no pushes) plus the write frames. Lockstep
//! replay makes "sent once" part of the expectation: a re-sent or extra frame is a mismatch.

use dc_core::WriteState;

use super::*;
use crate::pixel::{AncState, EqBands, NoiseMode, PixelEqPreset};

fn bands(values: [i8; 5]) -> EqBands {
    EqBands::new(values).unwrap()
}

fn known(mode: NoiseMode) -> AncState {
    AncState::Known(mode)
}

fn anc(mode: NoiseMode) -> PixelSetting {
    PixelSetting::NoiseControl(mode)
}

fn pending<T>(
    requested: T,
    last_confirmed: T,
    since: i64,
    at: Freshness,
) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Pending {
            requested,
            last_confirmed,
            since: ms(since),
        },
        freshness: at,
    }
}

fn not_confirmed<T>(requested: T, last_confirmed: T, at: Freshness) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::NotConfirmed {
            requested,
            last_confirmed,
        },
        freshness: at,
    }
}

/// The init chain's values: ANC 2 (noise cancelling) read at 120, EQ [5,3,0,0,0] at 200.
const INIT_ANC: NoiseMode = NoiseMode::NoiseCancelling;

// derived-upstream: googleBudsSocket.js:_queueWriteSetting/_refreshWrittenSetting :325-398, c7d169b (plan call
// 4): write with call id 101, then read the setting back with 102; the read-back decides.
#[tokio::test(start_paused = true)]
async fn noise_control_confirmed_by_read_back() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_13),
            (600, Dir::In, RB_ANC1),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    let s = h
        .until("the pending write", |s| {
            matches!(
                s.pixel.as_ref().and_then(|p| p.noise_control.value()),
                Some(WriteState::Pending { .. })
            )
        })
        .await;
    // the requested value is never shown as current
    assert_eq!(
        pixel(&s).noise_control,
        pending(
            known(NoiseMode::Off),
            known(INIT_ANC),
            500,
            snapshot_at(120)
        )
    );
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(known(NoiseMode::Off), snapshot_at(600))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: same as above; a read-back that still holds the old value (the buds ignored
// the write) is shown, and the write is not confirmed (plan call 4).
#[tokio::test(start_paused = true)]
async fn old_value_in_read_back_is_not_confirmed() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_13),
            (600, Dir::In, RB_ANC2),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        pixel(&s).noise_control,
        not_confirmed(known(NoiseMode::Off), known(INIT_ANC), snapshot_at(600))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:_processPacket :198-207, c7d169b: a server error still
// triggers the read-back; even if it shows the requested value the write is not confirmed
// because the buds said it failed (plan call 4).
#[tokio::test(start_paused = true)]
async fn server_error_is_not_confirmed_after_read_back() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (540, Dir::In, W_SE),
            (541, Dir::Out, RB_13),
            (600, Dir::In, RB_ANC1),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    // the read-back value is what the buds hold, and it is shown as such
    assert_eq!(
        pixel(&s).noise_control,
        not_confirmed(
            known(NoiseMode::Off),
            known(NoiseMode::Off),
            snapshot_at(600)
        )
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: plan call 4 (owner ruling: no silent retries): with no reply to the write, the
// session waits 3 s, says not confirmed, and sends nothing more.
#[tokio::test(start_paused = true)]
async fn no_write_reply_is_not_confirmed_and_not_resent() {
    let text = init(0, &[], &[(500, Dir::Out, W_ANC1)]);
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(10_000).await;
    let s = h.state.borrow().clone();
    assert_eq!(
        pixel(&s).noise_control,
        not_confirmed(known(NoiseMode::Off), known(INIT_ANC), snapshot_at(120))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: plan call 4: the write was answered but the read-back never came; not confirmed,
// the write is not sent again.
#[tokio::test(start_paused = true)]
async fn no_read_back_is_not_confirmed() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_13),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(10_000).await;
    let s = h.state.borrow().clone();
    assert_eq!(
        pixel(&s).noise_control,
        not_confirmed(known(NoiseMode::Off), known(INIT_ANC), snapshot_at(120))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:_processSettingsPayload :484-496, c7d169b: a settings
// push naming the requested value arrives while the write waits; it updates what the device last
// reported but does not confirm the write, only the read-back does (plan call 4).
#[tokio::test(start_paused = true)]
async fn stream_push_while_pending_does_not_confirm() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (520, Dir::In, STREAM_ANC1),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_13),
            (600, Dir::In, RB_ANC2),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    let s = h
        .until("the push", |s| {
            matches!(
                s.pixel.as_ref().and_then(|p| p.noise_control.value()),
                Some(WriteState::Pending { last_confirmed, .. })
                    if *last_confirmed == known(NoiseMode::Off)
            )
        })
        .await;
    assert_eq!(
        pixel(&s).noise_control,
        pending(
            known(NoiseMode::Off),
            known(NoiseMode::Off),
            500,
            live_at(520)
        )
    );
    // the read-back says the buds hold noise cancelling after all
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsConfig.js, c7d169b: a preset is a write of its bands to
// CURRENT_USER_EQ, confirmed by reading the EQ back.
// provenance: derived-doc: Balanced is [-3.5,0.5,1,-1,2.5] on real buds (tedsluis/
// opencontrolpixelbudspro2 29ca74d PROTOCOL.md:980, nikhil-prabhu/BarBuds dd376d8 fixtures.rs:99).
// This test had [-3,1,1,-1,3], which BudsLink rounded (googleBudsConfig.js:68).
#[tokio::test(start_paused = true)]
async fn eq_preset_writes_its_bands() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_EQ_BAL),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_16),
            (600, Dir::In, RB_EQ_BAL),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(PixelSetting::EqPreset(PixelEqPreset::Balanced)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    let p = pixel(&s);
    let balanced = EqBands::from_bits([-3.5_f32, 0.5, 1.0, -1.0, 2.5].map(f32::to_bits)).unwrap();
    assert_eq!(p.eq, confirmed(balanced, snapshot_at(600)));
    // the preset follows the bands that are now confirmed
    assert_eq!(
        p.eq_preset,
        value(PixelEqPreset::Balanced, snapshot_at(600))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsProtocol.js volume-EQ setting (id 15), c7d169b.
#[tokio::test(start_paused = true)]
async fn volume_eq_off_is_confirmed() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_VOL_OFF),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_15),
            (600, Dir::In, RB_VOL_OFF),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(PixelSetting::VolumeEq(false)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(pixel(&s).volume_eq, confirmed(false, snapshot_at(600)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:174-187 (the last saved EQ read), c7d169b: the
// last saved preset writes the bands the buds reported for it ([-1,0,4,2,0] in the fixture).
#[tokio::test(start_paused = true)]
async fn last_saved_preset_writes_last_saved_bands() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_EQ_LAST),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_16),
            (600, Dir::In, RB_EQ_LAST),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h
        .set(PixelSetting::EqPreset(PixelEqPreset::LastSaved))
        .await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        pixel(&s).eq,
        confirmed(bands([-1, 0, 4, 2, 0]), snapshot_at(600))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: plan call 4 (rule A1): the buds answered the last saved EQ read with something
// that is not bands (a fingerprint), so the preset has no bands to write: refused, nothing sent.
#[tokio::test(start_paused = true)]
async fn last_saved_unknown_is_refused() {
    let text = init(0, &[(LAST_SAVED, LAST_SAVED_FP)], &[]);
    let mut h = start(&text, None).await;
    h.until("the last saved EQ read", |s| {
        s.pixel
            .as_ref()
            .is_some_and(|p| matches!(p.last_saved_eq, Reading::Unsupported { .. }))
    })
    .await;
    let reply = h
        .set(PixelSetting::EqPreset(PixelEqPreset::LastSaved))
        .await;
    assert_eq!(
        reply.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "last saved equalizer"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsDevice.js:197-231, c7d169b: Adaptive is offered only when the gesture
// loop lists it; the fixture's loop is off, transparency and noise cancelling.
#[tokio::test(start_paused = true)]
async fn adaptive_not_offered_is_refused() {
    let mut h = start(INIT, None).await;
    h.init_done().await;
    let reply = h.set(anc(NoiseMode::Adaptive)).await;
    assert_eq!(
        reply.await.unwrap(),
        Err(ApiError::NotSupported {
            reason: "these buds have not shown Adaptive, neither as their mode nor in their press-and-hold modes"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: plan call 9 (rule A1): the gesture loop reply could not be decoded, so what the
// buds offer is unknown, and Adaptive is neither allowed nor said to be missing.
#[tokio::test(start_paused = true)]
async fn adaptive_with_unknown_modes_is_refused() {
    let text = init(0, &[(GESTURE, GESTURE_BAD)], &[]);
    let mut h = start(&text, None).await;
    h.init_done().await;
    let reply = h.set(anc(NoiseMode::Adaptive)).await;
    assert_eq!(
        reply.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "noise control modes"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsDevice.js:197-231, c7d169b: with Adaptive in the gesture loop it is
// a mode like the others: wire value 4, confirmed by the read-back.
#[tokio::test(start_paused = true)]
async fn adaptive_offered_is_sent() {
    let text = init(
        0,
        &[(GESTURE, GESTURE_ADAPTIVE)],
        &[
            (500, Dir::Out, W_ANC4),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_13),
            (600, Dir::In, RB_ANC4),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Adaptive)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(known(NoiseMode::Adaptive), snapshot_at(600))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: plan call 13: `Custom` is only derived from bands that match no preset; it cannot
// be written, bands are.
#[tokio::test(start_paused = true)]
async fn custom_preset_is_refused() {
    let mut h = start(INIT, None).await;
    h.init_done().await;
    let reply = h.set(PixelSetting::EqPreset(PixelEqPreset::Custom)).await;
    assert_eq!(
        reply.await.unwrap(),
        Err(ApiError::InvalidValue {
            what: "equalizer preset (custom is set with bands)"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: cross-brand ruling: one write in flight; a second is refused with `WritePending`
// and nothing of it is sent.
#[tokio::test(start_paused = true)]
async fn second_write_while_pending_is_refused() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (1500, Dir::In, W_OK),
            (1501, Dir::Out, RB_13),
            (1600, Dir::In, RB_ANC1),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let first = h.set(anc(NoiseMode::Off)).await;
    h.at(600).await;
    let second = h.set(anc(NoiseMode::Transparency)).await;
    assert_eq!(second.await.unwrap(), Err(ApiError::WritePending));
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:_refreshWrittenSetting :372-376, c7d169b: replies are matched by call id; a
// reply to another call (99) does not answer the write.
#[tokio::test(start_paused = true)]
async fn stale_reply_call_id_is_ignored() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (520, Dir::In, W_OK_99),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_13),
            (600, Dir::In, RB_ANC1),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:25 and :372-398, c7d169b: each write takes the next two
// call ids, 103 for the write and 104 for its read-back after the first pair.
#[tokio::test(start_paused = true)]
async fn second_write_uses_call_ids_103_104() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_13),
            (600, Dir::In, RB_ANC1),
            (1000, Dir::Out, W2_ANC3),
            (1040, Dir::In, W2_OK),
            (1041, Dir::Out, RB2_13),
            (1100, Dir::In, RB2_ANC3),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let first = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(1000).await;
    let second = h.set(anc(NoiseMode::Transparency)).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(known(NoiseMode::Transparency), snapshot_at(1100))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: cross-brand ruling: a write asked while the init reads are under way is held and
// sent when they are done, never in between.
#[tokio::test(start_paused = true)]
async fn write_asked_during_init_is_held_then_sent() {
    let text = init(
        0,
        &[],
        &[
            (250, Dir::Out, W_ANC1),
            (290, Dir::In, W_OK),
            (291, Dir::Out, RB_13),
            (350, Dir::In, RB_ANC1),
        ],
    );
    let h = start(&text, None).await;
    h.at(100).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(known(NoiseMode::Off), snapshot_at(350))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: plan call 2: we never send first; with no software info there is no channel, so a
// write is refused when the wait for it has run out.
#[tokio::test(start_paused = true)]
async fn write_before_software_info_is_refused() {
    let h = start("# provenance: derived-doc\n", None).await;
    h.at(100).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(
        reply.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "settings"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: plan call 4: the link drops while the write waits; the answer is not confirmed
// and the value shown stays the last one the buds reported, now stale.
#[tokio::test(start_paused = true)]
async fn link_drop_during_write_is_not_confirmed() {
    let text = init(0, &[], &[(500, Dir::Out, W_ANC1)]);
    let mut h = start(&text, Some(1000)).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let (s, transport, _end) = h.ended().await;
    assert!(matches!(
        pixel(&s).noise_control.value(),
        Some(WriteState::NotConfirmed { .. })
    ));
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:372-398 (the read-back after any reply), c7d169b; ours
// (cross-brand ruling): a SERVER_ERROR read-back is a refusal, so the write ends `NotConfirmed`
// at once, not after the 3 s read-back wait.
#[tokio::test(start_paused = true)]
async fn server_error_read_back_ends_the_write_at_once() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_13),
            (600, Dir::In, RB_SE),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert!(h.start.elapsed() < Duration::from_millis(1500));
    let s = h.state.borrow().clone();
    // the buds showed no value, so what they last reported stands
    assert_eq!(
        pixel(&s).noise_control,
        not_confirmed(known(NoiseMode::Off), known(INIT_ANC), snapshot_at(120))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (cross-brand ruling: a reply is matched on its call id and its method): a ReadSetting
// reply that carries the write's call id is not the write's reply. The write then sees no reply.
#[tokio::test(start_paused = true)]
async fn a_read_reply_with_the_write_call_id_is_not_the_write_reply() {
    let text = init(
        0,
        &[],
        &[(500, Dir::Out, W_ANC1), (540, Dir::In, READ_AS_WRITE_ID)],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    // no read-back was sent: the write never got its reply
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (cross-brand ruling): a refresh asked while a write is in flight is held until the write
// ends, then runs, not dropped.
#[tokio::test(start_paused = true)]
async fn refresh_during_a_write_runs_after_it() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_13),
            (600, Dir::In, RB_ANC1),
            (601, Dir::Out, READ_12),
            (640, Dir::In, GESTURE),
            (641, Dir::Out, READ_13),
            (680, Dir::In, ANC2),
            (681, Dir::Out, READ_15),
            (720, Dir::In, VOL_ON),
            (721, Dir::Out, READ_16),
            (760, Dir::In, EQ_5300),
            (761, Dir::Out, READ_18),
            (800, Dir::In, LAST_SAVED),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    h.refresh().await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.until("the refresh", |s| {
        matches!(
            pixel(s).last_saved_eq,
            Reading::Value { freshness: Freshness::Snapshot { read_at }, .. } if read_at == ms(800)
        )
    })
    .await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (cross-brand ruling: drain, then check, then send): a Set held during the init runs after
// the last read, and a settings push that is already waiting then is handled first, so the check
// sees what it made. Adaptive is offered only once the push says the state is adaptive; without
// the drain the held Set is refused `FeatureNotOnModel`.
#[tokio::test(start_paused = true)]
async fn push_waiting_when_a_held_write_runs_is_handled_first() {
    let text = init(
        0,
        &[],
        &[
            (240, Dir::In, STREAM_ANC4),
            (241, Dir::Out, W_ANC4),
            (280, Dir::In, W_OK),
            (281, Dir::Out, RB_13),
            (320, Dir::In, RB_ANC4),
        ],
    );
    let h = start(&text, None).await;
    h.at(100).await;
    let reply = h.set(anc(NoiseMode::Adaptive)).await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (a held refresh is held once): three refreshes asked during one write run one chain of
// reads, not three; a second chain would send reads the fixture does not have, a mismatch.
#[tokio::test(start_paused = true)]
async fn refreshes_during_a_write_run_one_chain() {
    let text = init(
        0,
        &[],
        &[
            (500, Dir::Out, W_ANC1),
            (540, Dir::In, W_OK),
            (541, Dir::Out, RB_13),
            (600, Dir::In, RB_ANC1),
            (601, Dir::Out, READ_12),
            (640, Dir::In, GESTURE),
            (641, Dir::Out, READ_13),
            (680, Dir::In, ANC2),
            (681, Dir::Out, READ_15),
            (720, Dir::In, VOL_ON),
            (721, Dir::Out, READ_16),
            (760, Dir::In, EQ_5300),
            (761, Dir::Out, READ_18),
            (800, Dir::In, LAST_SAVED),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    let reply = h.set(anc(NoiseMode::Off)).await;
    h.refresh().await;
    h.refresh().await;
    h.refresh().await;
    assert_eq!(reply.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.until("the refresh", |s| {
        matches!(
            pixel(s).last_saved_eq,
            Reading::Value { freshness: Freshness::Snapshot { read_at }, .. } if read_at == ms(800)
        )
    })
    .await;
    h.at(8000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
