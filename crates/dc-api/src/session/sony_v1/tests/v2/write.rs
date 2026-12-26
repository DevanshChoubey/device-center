//! Sony v2 writes (WH-1000XM5, WH-1000XM6), replayed in lockstep after the XM5 init stream.
//!
//! Lockstep catches a wrong or an extra frame (a mismatch), and a missing one too: the device's
//! ACK and reply lines are released only after the host frame before them was written, so a
//! write without its SET or its read-back GET never sees a reply and ends `NotConfirmed` (or
//! hangs the wait). Every confirmed write below also checks the reading is the reply's own (its
//! read time is the reply's line time, 1030). A refusal checks that nothing was written.
//!
//! Every SET is derived-upstream: the payload the named `set*` function of sonySocketV2.js builds
//! (BudsLink c7d169b). Every read-back GET and every reply is our rule A5 (a write is confirmed
//! only by reading it back; upstream does not read back), the reply laid out as the named parse
//! function reads it. Frames are computed by hand from the upstream framing algorithm
//! (`_encodeSonyMessage`) with a scratch encoder that is not committed. The host seq follows the
//! end of `xm5_init_derived.txt` (its last command was seq 0, so the SET is seq 1, the GET seq 0),
//! the device seq too (its last was 0, so the reply is seq 1). The XM5 values are synthetic, as
//! in the init fixture.

use super::*;
use crate::session::sony_v1::{Protocol, Session};

/// The frames a write exchange holds after init: SET at 1000, ACK and GET at 1010, ACK at 1020,
/// reply and its ACK at 1030.
// derived-upstream: sonySocketV2.js:setAmbientSoundControl :413-450 (`68 17 01 on amb voice
// max(1, level)`), our GET `66 17` and the reply of _parseAmbientSoundControl (:343).
const AMBIENT: &str = "1000 out 3e 0c 01 00 00 00 07 68 17 01 01 01 00 05 9b 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 66 17 8b 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 07 67 17 01 01 01 00 05 9a 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: setAmbientSoundControl :413-450, noise cancelling is `on 1, amb 0`, the
// level 0 is sent as max(1, 0) = 1 (:443); reply `67 17 01 01 00 00 01`.
const NC: &str = "1000 out 3e 0c 01 00 00 00 07 68 17 01 01 00 00 01 96 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 66 17 8b 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 07 67 17 01 01 00 00 01 95 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: setPauseWhenTakenOff (`F8 01 d`, d the inverted flag: 01 = off), GET `F6 01`,
// reply of _parsePauseWhenTakenOff `F7 01 01`.
const PAUSE_OFF: &str = "1000 out 3e 0c 01 00 00 00 03 f8 01 01 0a 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 03 f7 01 01 09 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: setAudioUpsampling (`E8 01 00`: off), our GET `E6 01` (the DSEE GET, as
// _getCurrentState sends it; never `12 03`, the indicator), reply of _parseAudioUpsampling
// `E7 01 00`.
const DSEE_OFF: &str = "1000 out 3e 0c 01 00 00 00 03 e8 01 00 f9 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 e6 01 f5 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 03 e7 01 00 f8 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";
// as DSEE_OFF, the device answering `E7 01 01` (still on).
const DSEE_OFF_REPLY_ON: &str = "1000 out 3e 0c 01 00 00 00 03 e8 01 00 f9 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 e6 01 f5 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 03 e7 01 01 f9 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: setEqualizerPreset (`58 inquiry preset 00`, the inquiry byte 00 of the T1 id
// 50 and Bright = 10), GET `56 00` (the XM5 init's), reply of _parseEqualizer (:595) as the init's.
const EQ_BRIGHT: &str = "1000 out 3e 0c 01 00 00 00 04 58 00 10 00 79 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 56 00 64 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 0a 57 00 10 06 0a 0c 0d 0a 09 0b c5 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: setEqualizerPreset (:620-631, `58 inquiry preset 00`, the inquiry byte 00 of
// the T1 id 50 and Vocal = 14 of sonyConfig.js `EqualizerPreset`), GET `56 00`, and a reply of
// _parseEqualizer (:595) that still holds the init's Bright (`57 00 10 06 0a 0c 0d 0a 09 0b`):
// the device did not change preset. Frames computed by hand (framing: _encodeSonyMessage).
const EQ_VOCAL_REPLY_BRIGHT: &str = "1000 out 3e 0c 01 00 00 00 04 58 00 14 00 7d 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 56 00 64 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 0a 57 00 10 06 0a 0c 0d 0a 09 0b c5 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: setAutomaticPowerOff (:920, `28 05 state time`, state 11 = disabled), GET
// `26 05`, reply of _parseAutomaticPowerOff `27 05 11 00`.
const APO_OFF: &str = "1000 out 3e 0c 01 00 00 00 04 28 05 11 00 4f 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 26 05 39 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 04 27 05 11 00 4e 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: setSpeakToChatEnabled (:475, `F8 0C d 01`, d the inverted flag: 00 = on), GET
// `F6 0C`, reply of _parseSpeakToChatEnable `F7 0C 00 01`.
const STC_ON: &str = "1000 out 3e 0c 01 00 00 00 04 f8 0c 00 01 16 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 04 f7 0c 00 01 15 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

/// The session after init, idle at 1000.
async fn ready(exchange: &str) -> Harness {
    let mut h = start_v2(&format!("{XM5_INIT}{exchange}"), xm5(), None).await;
    hosts_done(&mut h).await;
    h.at(1000).await;
    h
}

/// Nothing re-sent and the link still up long after the write.
async fn settled(h: &Harness) {
    quiet_after(h, 30_000).await;
    assert!(!h.task.is_finished());
}

#[tokio::test(start_paused = true)]
async fn v2_ambient_write_confirmed() {
    let h = ready(AMBIENT).await;
    let requested = NcAsmSetting {
        mode: ListeningMode::Ambient,
        focus_on_voice: false,
        ambient_level: 5,
    };
    let outcome = h.set(Setting::Listening(requested)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    // the reading is the reply's (read at 1030); one SET and one GET, no more
    assert_eq!(h.state.borrow().listening, value(requested, 1030));
    settled(&h).await;
}

#[tokio::test(start_paused = true)]
async fn v2_nc_write_sends_level_one() {
    let h = ready(NC).await;
    let outcome = h
        .set(Setting::Listening(NcAsmSetting {
            mode: ListeningMode::NoiseCancelling,
            focus_on_voice: false,
            ambient_level: 0,
        }))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    // derived-upstream: the level shown is the 1 the SET carried (`Math.max(1, level)`, :443)
    assert_eq!(
        h.state.borrow().listening,
        value(
            NcAsmSetting {
                mode: ListeningMode::NoiseCancelling,
                focus_on_voice: false,
                ambient_level: 1,
            },
            1030
        )
    );
    settled(&h).await;
}

#[tokio::test(start_paused = true)]
async fn v2_pause_write_confirmed() {
    let h = ready(PAUSE_OFF).await;
    let outcome = h.set(Setting::PauseWhenTakenOff(false)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().pause_when_taken_off, value(false, 1030));
    settled(&h).await;
}

#[tokio::test(start_paused = true)]
async fn v2_voice_notifications_write_is_refused() {
    // The list of this device does not name them, so the write is refused before any byte goes out
    // (lockstep holds no exchange). On a list that does: `super::voice`.
    let h = ready("").await;
    let outcome = h.set(Setting::VoiceNotifications(false)).await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::NotSupported { reason: NO_VOICE })
    );
    assert_eq!(h.state.borrow().voice_notifications, voice_off());
    settled(&h).await;
}

#[tokio::test(start_paused = true)]
async fn v2_dsee_reads_back_dsee_not_the_indicator() {
    // the GET in the stream is `E6 01`; the indicator read `12 03` would be a mismatch
    let h = ready(DSEE_OFF).await;
    let outcome = h.set(Setting::Dsee(false)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().dsee, value(false, 1030));
    settled(&h).await;
}

#[tokio::test(start_paused = true)]
async fn v2_dsee_not_confirmed_when_reply_differs() {
    let h = ready(DSEE_OFF_REPLY_ON).await;
    let outcome = h.set(Setting::Dsee(false)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    // our deviation (rule A5): the reading shows what the device reported (on, read at 1030),
    // never the request
    assert_eq!(
        h.state.borrow().dsee,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: false,
                last_confirmed: true,
            },
            freshness: snapshot_at(1030),
        }
    );
    // nothing is re-sent: one SET and one GET only
    settled(&h).await;
}

#[tokio::test(start_paused = true)]
async fn v2_eq_preset_uses_inquiry_type() {
    let h = ready(EQ_BRIGHT).await;
    let outcome = h.set(Setting::EqPreset(EqPreset::Bright)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        h.state.borrow().equalizer,
        value(
            Equalizer {
                preset: EqPreset::Bright,
                bands: [0, 2, 3, 0, -1, 1],
            },
            1030
        )
    );
    settled(&h).await;
}

#[tokio::test(start_paused = true)]
async fn v2_eq_preset_not_confirmed_when_reply_differs() {
    let h = ready(EQ_VOCAL_REPLY_BRIGHT).await;
    let outcome = h.set(Setting::EqPreset(EqPreset::Vocal)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    // our rule A5: the reading shows what the device reported (Bright, read at 1030), never the
    // request
    let equalizer = h.state.borrow().equalizer.clone();
    let Reading::Value {
        value:
            WriteState::NotConfirmed {
                requested,
                last_confirmed,
            },
        freshness,
    } = equalizer
    else {
        panic!("not a not-confirmed write: {equalizer:?}");
    };
    assert_eq!(requested.preset, EqPreset::Vocal);
    assert_eq!(
        (last_confirmed, freshness),
        (
            Equalizer {
                preset: EqPreset::Bright,
                bands: [0, 2, 3, 0, -1, 1],
            },
            snapshot_at(1030)
        )
    );
    // nothing is re-sent: one SET and one GET only
    settled(&h).await;
}

#[tokio::test(start_paused = true)]
async fn v2_apo_write_when_taken_off() {
    let h = ready(APO_OFF).await;
    let outcome = h.set(Setting::AutoPowerOff(AutoPowerOff::Off)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        h.state.borrow().auto_power_off,
        value(AutoPowerOff::Off, 1030)
    );
    settled(&h).await;
}

#[tokio::test(start_paused = true)]
async fn v2_speak_to_chat_write() {
    let h = ready(STC_ON).await;
    let outcome = h.set(Setting::SpeakToChat(true)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().speak_to_chat, value(true, 1030));
    settled(&h).await;
}

#[tokio::test(start_paused = true)]
async fn v2_wind_refused_on_dual_type() {
    // the XM5 stream is the dual type `17`: wind reduction is not on it (v2::set_nc_asm); no frame
    let h = ready("").await;
    let outcome = h
        .set(Setting::Listening(NcAsmSetting {
            mode: ListeningMode::Wind,
            focus_on_voice: false,
            ambient_level: 5,
        }))
        .await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "wind noise reduction",
            model: "WH-1000XM5",
        })
    );
    settled(&h).await;
    // the refused write left the reading as it was read at init
    assert!(matches!(
        &h.state.borrow().listening,
        Reading::Value { value: WriteState::Confirmed(_), freshness } if *freshness == snapshot_at(140)
    ));
}

#[tokio::test(start_paused = true)]
async fn v2_ten_band_eq_write_refused() {
    let mut h = start_v2(&xm6_init(), model("WH-1000XM6"), None).await;
    hosts_done(&mut h).await;
    let refused = Err(ApiError::NotSupported {
        reason: TEN_BANDS_APART,
    });
    let outcome = h.set(Setting::EqPreset(EqPreset::Bright)).await;
    assert_eq!(outcome.await.unwrap(), refused);
    let outcome = h.set(Setting::EqBands([0, 2, 3, 0, -1, 1])).await;
    assert_eq!(outcome.await.unwrap(), refused);
    // no frame went out (lockstep holds none), and the reading still says why
    quiet_after(&h, 1000).await;
    assert_eq!(h.state.borrow().equalizer, unsupported(TEN_BANDS_APART));
}

#[tokio::test(start_paused = true)]
async fn v2_listening_refused_on_adaptive_ambient_type() {
    // type `19` is read, and written only on the models two sources agree on (v2::set_nc_asm), of
    // which this is none: NotSupported, no frame
    let mut h = start_v2(streams::XM5_ASM_NA, xm5(), None).await;
    hosts_done(&mut h).await;
    let outcome = h
        .set(Setting::Listening(NcAsmSetting {
            mode: ListeningMode::Ambient,
            focus_on_voice: false,
            ambient_level: 5,
        }))
        .await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::NotSupported {
            reason: dc_protocol::sony::v2::ADAPTIVE_AMBIENT,
        })
    );
    quiet_after(&h, 1000).await;
}

#[tokio::test]
async fn v2_write_before_the_support_list_is_state_unknown() {
    // The session only takes commands after init, so this is the seam under it: `prepare` on a
    // v2 session whose support list has not been seen builds nothing (no context to build from).
    let (_to_session, rx) = mpsc::channel(1);
    let (tx, _from_session) = mpsc::channel(1);
    let (state, _watch) = watch::channel(DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some("WH-1000XM5"),
        Some(xm5().class),
    ));
    let (_commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let clock = Clock::from_source(Arc::new(|| Timestamp::from_millis(0)));
    let mut session = Session::new(
        dc_transport::Link { rx, tx },
        xm5(),
        clock,
        state,
        command_rx,
    );
    session.protocol = Protocol::V2 { context: None };
    let refused = session.prepare(Setting::Dsee(false)).unwrap_err();
    assert_eq!(refused, ApiError::StateUnknown { feature: "DSEE" });
    let refused = session
        .prepare(Setting::Listening(NcAsmSetting {
            mode: ListeningMode::Ambient,
            focus_on_voice: false,
            ambient_level: 5,
        }))
        .unwrap_err();
    assert_eq!(
        refused,
        ApiError::StateUnknown {
            feature: "noise control"
        }
    );
}

// S1 of the write-ordering audit, v2. W1 turns pause-when-taken-off off; no report comes in its
// ACK window, so its read-back GET goes out (1010). A notification (1030, `F9 01 01`) is held: it
// never decides a write, only the reply to the GET does (1500), which confirms W1. W2 (back on) is
// asked for right after and goes out at once: the reply to W1's GET was paid off by W1 and is not
// taken for W2's, so the reply to W2's own GET (1530) decides. Frames computed by hand from the framing
// algorithm (`_encodeSonyMessage`) with a scratch script, checked against `PAUSE_OFF`'s.
#[tokio::test(start_paused = true)]
async fn v2_the_reply_to_the_previous_read_back_does_not_settle_the_next_write() {
    let exchange = "1000 out 3e 0c 01 00 00 00 03 f8 01 01 0a 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 03 f9 01 01 0b 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n\
1500 in 3e 0c 00 00 00 00 03 f7 01 01 08 3c\n\
1500 out 3e 01 01 00 00 00 00 02 3c\n\
1500 out 3e 0c 01 00 00 00 03 f8 01 00 09 3c\n\
1510 in 3e 01 00 00 00 00 00 01 3c\n\
1510 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
1520 in 3e 01 01 00 00 00 00 02 3c\n\
1530 in 3e 0c 01 00 00 00 03 f7 01 00 08 3c\n\
1530 out 3e 01 00 00 00 00 00 01 3c\n";
    let h = ready(exchange).await;
    let first = h.set(Setting::PauseWhenTakenOff(false)).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let second = h.set(Setting::PauseWhenTakenOff(true)).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().pause_when_taken_off, value(true, 1530));
    settled(&h).await;
}

// ---- WH-1000XM6: the ten-band equalizer and the adaptive-ambient noise control -----------------

// provenance: derived-doc, a WH-1000XM6 (firmware 3.1.5) takes `58 04 a0 0a band*10` and answers
// `56 04` with it, and takes `68 19 01 on mode voice level auto sensitivity` (Sony-Sound-Studio
// src-tauri/src/discovery.rs L1343-1353, L2439-2453, c089ec8f); derived-upstream, BudsLink
// sonySocketV2.js L413-450, L585-665 build the same bytes. The values are synthetic and the frames
// computed by hand from the framing algorithm.
const TEN_BANDS_SET: &str = "1000 out 3e 0c 01 00 00 00 0e 58 04 a0 0a 00 03 06 06 06 07 08 09 0a 0c 64 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 56 04 68 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 0e 57 04 a0 0a 00 03 06 06 06 07 08 09 0a 0c 63 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";
const ADAPTIVE_NC: &str = "1000 out 3e 0c 01 00 00 00 09 68 19 01 01 00 00 01 00 00 9a 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 66 19 8d 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 09 67 19 01 01 00 00 01 00 00 99 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

const TEN_GAINS: [i8; 10] = [-6, -3, 0, 0, 0, 1, 2, 3, 4, 6];

fn ten_bands_of(h: &Harness) -> Reading<WriteState<TenBandEqualizer>> {
    h.state.borrow().ten_band_equalizer.clone().unwrap()
}

#[tokio::test(start_paused = true)]
async fn v2_ten_bands_are_written_and_confirmed_on_the_xm6() {
    let text = format!("{}{TEN_BANDS_SET}", xm6_init());
    let mut h = start_v2(&text, model("WH-1000XM6"), None).await;
    hosts_done(&mut h).await;
    let outcome = h.set(Setting::TenBandEqBands(TEN_GAINS)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        ten_bands_of(&h),
        value(
            TenBandEqualizer {
                preset: TenBandPreset::Custom,
                bands: TEN_GAINS,
            },
            1030
        )
    );
}

// provenance: as `TEN_BANDS_SET` for the exchange; `58 04 30 00` from the sources at `sony::v2::opened_tests`, the
// curve of Heavy as a real one reported it (andreabedini/overheard 91b42ca
// docs/protocol/10-live-device-readout.md L401). Framed by refit.py, not by our encoder.
const HEAVY_SET: &str = "1000 out 3e 0c 01 00 00 00 04 58 04 30 00 9d 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 56 04 68 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 0e 57 04 30 0a 0a 0a 05 05 06 06 06 06 06 06 f2 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

#[tokio::test(start_paused = true)]
async fn v2_a_ten_band_preset_is_chosen_and_confirmed_on_the_xm6() {
    let text = format!("{}{HEAVY_SET}", xm6_init());
    let mut h = start_v2(&text, model("WH-1000XM6"), None).await;
    hosts_done(&mut h).await;
    let outcome = h.set(Setting::TenBandEqPreset(TenBandPreset::Heavy)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        ten_bands_of(&h),
        value(
            TenBandEqualizer {
                preset: TenBandPreset::Heavy,
                bands: [4, 4, -1, -1, 0, 0, 0, 0, 0, 0],
            },
            1030
        )
    );
}

// The auto and sensitivity bytes of the SET are the ones the init reply carried.
#[tokio::test(start_paused = true)]
async fn v2_adaptive_ambient_mode_is_written_and_confirmed_on_the_xm6() {
    let text = format!("{}{ADAPTIVE_NC}", xm6_init());
    let mut h = start_v2(&text, model("WH-1000XM6"), None).await;
    hosts_done(&mut h).await;
    let requested = NcAsmSetting {
        mode: ListeningMode::NoiseCancelling,
        focus_on_voice: false,
        ambient_level: 1,
    };
    let outcome = h.set(Setting::Listening(requested)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, value(requested, 1030));
}

// provenance: as `ADAPTIVE_NC`. The device pushes other bytes (auto on, sensitivity low) after the
// init reply (auto off, standard): the write sends back the pushed ones, the latest of this link.
// Frames framed by refit.py, not by our encoder.
#[tokio::test(start_paused = true)]
async fn v2_adaptive_ambient_write_echoes_the_latest_report() {
    let exchange = "900 in 3e 0c 01 00 00 00 09 69 19 01 01 01 01 0c 01 02 ab 3c\n\
900 out 3e 01 00 00 00 00 00 01 3c\n\
1000 out 3e 0c 01 00 00 00 09 68 19 01 01 00 00 0c 01 02 a8 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 66 19 8d 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 00 00 00 00 09 67 19 01 01 00 00 0c 01 02 a6 3c\n\
1030 out 3e 01 01 00 00 00 00 02 3c\n";
    let text = format!("{}{exchange}", xm6_init());
    let mut h = start_v2(&text, model("WH-1000XM6"), None).await;
    hosts_done(&mut h).await;
    quiet_after(&h, 1000).await;
    let requested = NcAsmSetting {
        mode: ListeningMode::NoiseCancelling,
        focus_on_voice: false,
        ambient_level: 12,
    };
    let outcome = h.set(Setting::Listening(requested)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, value(requested, 1030));
}

/// A session over a closed link whose device listed the adaptive-ambient type (0x6D) and has
/// reported nothing yet.
pub(super) fn adaptive_session(model: &'static ModelEntry) -> Session {
    let (_to_session, rx) = mpsc::channel(1);
    let (tx, _from_session) = mpsc::channel(1);
    let (state, _watch) = watch::channel(DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(model.name),
        Some(model.class),
    ));
    let (_commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let clock = Clock::from_source(Arc::new(|| Timestamp::from_millis(0)));
    let mut session = Session::new(
        dc_transport::Link { rx, tx },
        model,
        clock,
        state,
        command_rx,
    );
    session.protocol = Protocol::V2 { context: None };
    session.learn_support(&[0x28, 0x57, 0x6D]);
    session
}

// provenance: ours (rule A2): before the first report of this link there is nothing to send back,
// so no SET is built; a new support list (a new init) forgets the bytes of the one before.
#[tokio::test]
async fn v2_adaptive_ambient_write_before_the_first_report_builds_nothing() {
    let mut session = adaptive_session(model("WH-1000XM6"));
    let set = Setting::Listening(NcAsmSetting {
        mode: ListeningMode::NoiseCancelling,
        focus_on_voice: false,
        ambient_level: 12,
    });
    let unknown = ApiError::StateUnknown {
        feature: "noise control",
    };
    assert_eq!(session.prepare(set).unwrap_err(), unknown);
    let report = [0x67, 0x19, 0x01, 0x01, 0x01, 0x01, 0x0c, 0x01, 0x02];
    session.apply_payload(MessageType::Command1, &report);
    let (_, payload, ..) = session.prepare(set).unwrap();
    assert_eq!(
        payload,
        [0x68, 0x19, 0x01, 0x01, 0x00, 0x00, 0x0c, 0x01, 0x02]
    );
    session.learn_support(&[0x28, 0x57, 0x6D]);
    assert_eq!(session.prepare(set).unwrap_err(), unknown);
}

// provenance: ours: a six-band model has no ten bands, so nothing is sent. The models with ten
// bands and no second source for the write are refused in dc-protocol (`v2::ten_band_tests`).
#[tokio::test(start_paused = true)]
async fn v2_ten_band_write_refused_on_a_six_band_model() {
    let mut h = start_v2(XM5_INIT, xm5(), None).await;
    hosts_done(&mut h).await;
    assert_eq!(h.state.borrow().ten_band_equalizer, None);
    let outcome = h.set(Setting::TenBandEqBands(TEN_GAINS)).await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "Ten-band equalizer",
            model: "WH-1000XM5",
        })
    );
    quiet_after(&h, 1000).await;
}
