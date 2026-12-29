//! Writes: confirmed only by what the device reports, never re-sent, one at a time.
//!
//! Every fixture here is an init exchange plus the write lines after it (times from 1000). The
//! SET bytes are derived-upstream from the setters of boseBudsSocket.js (the layouts of the
//! plan's Task 4 table); the replies are the STATUS layouts the parse functions read. The
//! confirmation rule itself is ours (plan call 6, rule A5): upstream confirms nothing.

use dc_core::{Freshness, Reading, WriteState};
use dc_protocol::bose::messages::{
    AnrMode, Cnc, EqBand, Language, Sidetone, SpatialMode, VoicePrompts,
};
use dc_protocol::bose::models::BoseModelId;

use super::reads::hex_line;
use super::*;
use crate::GalaxySetting;
use crate::bose_snapshot::BoseSetting;
use crate::bose_snapshot::{AudioMode, BoseReadings};
use crate::session::bose::plan::plan_write;

const NAME: &str = "QuietComfort Ultra Earbuds";

fn bose(setting: BoseSetting) -> Setting {
    Setting::Bose(setting)
}

/// `text` followed by the frame lines of a write exchange.
fn with(text: &str, lines: &str) -> String {
    format!("{text}{lines}")
}

async fn outcome(
    rx: oneshot::Receiver<Result<WriteOutcome, ApiError>>,
) -> Result<WriteOutcome, ApiError> {
    timeout(Duration::from_secs(120), rx)
        .await
        .unwrap()
        .unwrap()
}

/// The device answered the change to `requested` with `value` (`WriteState::observe`).
fn kept<T>(requested: T, value: T, freshness: Freshness) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::NotConfirmed {
            requested,
            last_confirmed: value,
        },
        freshness,
    }
}

fn bands(gains: [i8; 3]) -> Vec<EqBand> {
    gains
        .iter()
        .map(|gain| EqBand {
            min: -8,
            max: 8,
            gain: *gain,
        })
        .collect()
}

// derived-doc: the owner of a pair reports that writing the level changes nothing in any mode
// (docs/bose-id-audit.md, "Turned off"), so it is refused with its reason and nothing is sent. The
// level itself is still read.
#[tokio::test(start_paused = true)]
async fn cnc_write_is_refused_with_its_reason() {
    let (h, _) = qcue_init(QCUE).await;
    h.at(1000).await;
    let rx = h
        .set(bose(BoseSetting::NoiseCancelling {
            level: Some(7),
            enabled: None,
        }))
        .await;
    assert_eq!(
        outcome(rx).await,
        Err(ApiError::NotSupported {
            reason: "the mode sets the noise cancelling level on this model; choose a mode instead",
        })
    );
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().noise_cancelling,
        confirmed(
            Cnc {
                level: 10,
                enabled: true
            },
            snapshot_at(167)
        )
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: boseBudsSocket.js setCurrentAudioMode :706-710 (START `1f 03`, payload [index, 0]) and
// its RESULT reply (`1f 03 06`), c7d169b; the QCUE presets name index 1 "Aware".
#[tokio::test(start_paused = true)]
async fn audio_mode_write_confirmed_by_result() {
    let text = with(QCUE, "1000 out 1f 03 05 02 01 00\n1020 in 1f 03 06 01 01\n");
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::AudioMode(1))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().audio_mode,
        confirmed(
            AudioMode {
                index: 1,
                name: Some("Aware")
            },
            snapshot_at(1020)
        )
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn anr_write_confirmed() {
    // derived-upstream: setAnr (SETGET `01 06`, Low is 3 on the QC35 table) and _parseAnr
    let text = with(QC35II, "1000 out 01 06 02 01 03\n1020 in 01 06 03 01 03\n");
    let (h, _) = qc35_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::Anr(AnrMode::Low))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().anr,
        confirmed(AnrMode::Low, snapshot_at(1020))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: setEq / _setCustomEq :635-639, :1137-1142 (one SETGET `01 07` per band,
// payload [gain, band]) and _parseEq (records min, max, gain, id), c7d169b. Only treble differs.
#[tokio::test(start_paused = true)]
async fn eq_writes_only_changed_bands() {
    let text = with(
        QCUE,
        "1000 out 01 07 02 02 04 02\n1020 in 01 07 03 0c f8 08 00 00 f8 08 02 01 f8 08 04 02\n",
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::Eq([None, Some(2), Some(4)]))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().eq,
        confirmed(bands([0, 2, 4]), snapshot_at(1020))
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 7): bands go in order, each waiting for its STATUS.
#[tokio::test(start_paused = true)]
async fn eq_two_bands_confirmed_in_order() {
    let text = with(
        QCUE,
        "1000 out 01 07 02 02 03 00\n1020 in 01 07 03 0c f8 08 03 00 f8 08 02 01 f8 08 fe 02\n\
         1021 out 01 07 02 02 04 02\n1040 in 01 07 03 0c f8 08 03 00 f8 08 02 01 f8 08 04 02\n",
    );
    let (mut h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::Eq([Some(3), None, Some(4)]))).await;
    // after the first band the write is still pending and shows what the device now holds
    let s = h
        .until("the first band", |s| {
            matches!(
                s.bose.as_ref().map(|b| &b.eq),
                Some(Reading::Value {
                    value: WriteState::Pending { last_confirmed, .. },
                    ..
                }) if last_confirmed == &bands([3, 2, -2])
            )
        })
        .await;
    assert!(matches!(
        s.bose.unwrap().eq,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    ));
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().eq,
        confirmed(bands([3, 2, 4]), snapshot_at(1040))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 7): the first band whose STATUS still shows the old gain stops the sequence;
// no treble SET goes out (the fixture has no such `out` line, so one would be a mismatch).
#[tokio::test(start_paused = true)]
async fn eq_stops_at_first_unconfirmed_band() {
    let text = with(
        QCUE,
        "1000 out 01 07 02 02 03 00\n1020 in 01 07 03 0c f8 08 00 00 f8 08 02 01 f8 08 fe 02\n",
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::Eq([Some(3), None, Some(4)]))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    // the device still holds what it held: its value is shown, and that the change was not made
    assert_eq!(
        s.bose.unwrap().eq,
        kept(bands([3, 2, 4]), bands([0, 2, -2]), snapshot_at(1020))
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 7): a write equal to the current value sends one EQ GET (`01 07 01 00`) and
// confirms from its reply.
#[tokio::test(start_paused = true)]
async fn eq_unchanged_sends_a_get() {
    let text = with(
        QCUE,
        "1000 out 01 07 01 00\n1020 in 01 07 03 0c f8 08 00 00 f8 08 02 01 f8 08 fe 02\n",
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::Eq([Some(0), None, None]))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 6): an ERROR frame ends the write as not confirmed; the value shown stays the
// last confirmed one.
#[tokio::test(start_paused = true)]
async fn error_reply_is_not_confirmed() {
    let text = with(QCUE, "1000 out 01 1b 02 01 01\n1020 in 01 1b 04 01 05\n");
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::AutoAnswer(true))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    let b = s.bose.unwrap();
    assert_eq!(
        b.auto_answer,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: true,
                last_confirmed: false
            },
            freshness: snapshot_at(251)
        }
    );
    assert_eq!(b.auto_answer.value().map(WriteState::shown), Some(&false));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 6): a report of another value is not a confirmation, and the SET is not
// re-sent; the device's value is what is shown, with the change that was not made.
#[tokio::test(start_paused = true)]
async fn other_value_is_not_confirmed_and_not_resent() {
    let text = with(QCUE, "1000 out 01 18 02 01 00\n1020 in 01 18 03 01 01\n");
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::AutoPause(false))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().auto_pause,
        kept(false, true, snapshot_at(1020))
    );
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 6): 5 s of silence is not a confirmation; the SET is sent once.
#[tokio::test(start_paused = true)]
async fn silence_is_not_confirmed_after_5s() {
    let text = with(QCUE, "1000 out 05 0f 02 01 01\n");
    let (mut h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    // pending until the 5 s are up
    let s = h
        .until("pending", |s| {
            matches!(
                s.bose.as_ref().map(|b| &b.spatial),
                Some(Reading::Value {
                    value: WriteState::Pending { .. },
                    ..
                })
            )
        })
        .await;
    assert_eq!(
        *s.bose.unwrap().spatial.value().unwrap().shown(),
        SpatialMode::Off
    );
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert!(matches!(
        s.bose.unwrap().spatial,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: SpatialMode::Still,
                last_confirmed: SpatialMode::Off
            },
            ..
        }
    ));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: setVoicePrompts (`01 03`, payload [enabled << 5 | language, announce]) and
// _parseVoicePrompts, c7d169b; the two-byte form was captured on these headphones (bose-rfcomm
// `PROTOCOL.md`, "`01 03`"). Language and announcement come from the Snapshot (plan call 8).
#[tokio::test(start_paused = true)]
async fn voice_prompts_write_keeps_given_parts() {
    let text = with(
        ULTRA_HEADPHONES,
        "1000 out 01 03 02 02 01 00\n1020 in 01 03 03 07 01 00 00 00 7f 01 00\n",
    );
    let h = start(&text, BoseModelId::QcUltraHeadphones, None).await;
    h.at(1000).await;
    let rx = h
        .set(bose(BoseSetting::VoicePrompts {
            enabled: Some(false),
            language: None,
            battery_announce: None,
        }))
        .await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().voice_prompts,
        confirmed(
            VoicePrompts {
                enabled: false,
                language: Language::EnglishUs,
                supported: 0x7f,
                may_switch: false,
                battery_announce: Some(false)
            },
            snapshot_at(1020)
        )
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn auto_off_write_confirmed() {
    // derived-upstream: setAutoPowerOff (`01 04`, payload [minutes]) and its STATUS
    let text = with(QC35II, "1000 out 01 04 02 01 3c\n1020 in 01 04 03 01 3c\n");
    let (h, _) = qc35_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::AutoPowerOff(60))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().auto_power_off,
        confirmed(60, snapshot_at(1020))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 6, rule A5): the link dropping with a write in flight leaves it not confirmed.
#[tokio::test(start_paused = true)]
async fn link_drop_leaves_the_write_not_confirmed() {
    let text = with(QCUE, "1000 out 01 1b 02 01 01\n");
    let mut h = start(&text, BoseModelId::QcUltraEarbuds, Some(2000)).await;
    h.until("the voice prompts", |s| {
        s.bose
            .as_ref()
            .is_some_and(|b| b.voice_prompts.value().is_some())
    })
    .await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::AutoAnswer(true))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::NotConfirmed));
    let (s, transport, _) = h.ended().await;
    let stale = Freshness::Stale { since: ms(2000) };
    assert!(matches!(
        s.bose.unwrap().auto_answer,
        Reading::Value {
            value: WriteState::NotConfirmed { .. },
            freshness
        } if freshness == stale
    ));
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 8, rule A3): each refusal happens before any byte is sent; the fixture has no
// `out` line after the init, so a frame would be a mismatch.
#[tokio::test(start_paused = true)]
async fn refusals_send_nothing() {
    let (h, s) = qcue_init(QCUE).await;
    h.at(1000).await;
    // a feature the model lacks
    let rx = h.set(bose(BoseSetting::Anr(AnrMode::Low))).await;
    assert_eq!(
        outcome(rx).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "noise reduction",
            model: NAME
        })
    );
    // outside the band's range
    let rx = h.set(bose(BoseSetting::Eq([None, None, Some(9)]))).await;
    assert_eq!(
        outcome(rx).await,
        Err(ApiError::InvalidValue {
            what: "equalizer gain"
        })
    );
    // a mode the model lacks: these earbuds have modes 0 to 9 (QCUltraEarbuds.js
    // `totalModes`, c7d169b)
    let rx = h.set(bose(BoseSetting::AudioMode(10))).await;
    assert_eq!(
        outcome(rx).await,
        Err(ApiError::InvalidValue { what: "audio mode" })
    );
    // derived-doc: docs/bose-id-audit.md, "Off": no source shows a pair of these earbuds accepting
    // one of these changes
    for setting in [
        BoseSetting::Multipoint(false),
        // The fixture's earbuds say that the user may not switch their prompts (bit 7 is clear).
        BoseSetting::VoicePrompts {
            enabled: Some(false),
            language: None,
            battery_announce: None,
        },
    ] {
        let rx = h.set(bose(setting)).await;
        assert!(matches!(
            outcome(rx).await,
            Err(ApiError::NotSupported { .. })
        ));
    }
    // a stale reading and a part not given
    let mut stale: BoseReadings = *s.bose.clone().unwrap();
    stale.make_stale(ms(900), true);
    assert_eq!(
        plan_write(
            BoseSetting::VoicePrompts {
                enabled: Some(false),
                language: None,
                battery_announce: None
            },
            &stale,
            crate::session::bose::tests::model(BoseModelId::QcUltraHeadphones),
        ),
        Err(ApiError::StateUnknown {
            feature: "voice prompts"
        })
    );
    // other families' settings
    let rx = h.set(Setting::Galaxy(GalaxySetting::TouchLock(true))).await;
    assert_eq!(
        outcome(rx).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Galaxy Buds settings",
            model: NAME
        })
    );
    let rx = h.set(Setting::Dsee(true)).await;
    assert_eq!(
        outcome(rx).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Sony headphone settings",
            model: NAME
        })
    );
    h.at(5_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 8): a language the device does not list (the fixture's mask 0x3: UK and US
// English) is refused before any byte is sent.
#[tokio::test(start_paused = true)]
async fn a_language_the_device_does_not_list_is_refused() {
    let (h, _) = qc35_init(QC35II).await;
    let rx = h
        .set(bose(BoseSetting::VoicePrompts {
            enabled: None,
            language: Some(Language::French),
            battery_announce: None,
        }))
        .await;
    assert_eq!(
        outcome(rx).await,
        Err(ApiError::InvalidValue {
            what: "voice prompt language"
        })
    );
    h.at(5_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 6): one write at a time; the second is refused and the first goes on.
#[tokio::test(start_paused = true)]
async fn a_second_write_while_one_is_pending_is_refused() {
    let text = with(QCUE, "1000 out 01 1b 02 01 01\n1020 in 01 1b 03 01 01\n");
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let first = h.set(bose(BoseSetting::AutoAnswer(true))).await;
    let second = h.set(bose(BoseSetting::AutoPause(false))).await;
    assert_eq!(outcome(second).await, Err(ApiError::WritePending));
    assert_eq!(outcome(first).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (amendment of 2026-12-01, replaces review M1's refusal): a write queued behind a refresh is
// not refused; it goes out after the refresh's GETs and its own STATUS confirms it. This test
// first expected TooManyRequests; the amendment forbids refusing a write for a read in flight.
#[tokio::test(start_paused = true)]
async fn a_write_queued_behind_a_refresh_is_not_refused() {
    let gets: Vec<_> = parse(QCUE).unwrap().lines.into_iter().skip(2).collect();
    let extra = gets
        .as_chunks::<2>()
        .0
        .iter()
        .zip(0_u64..)
        .map(|([out, reply], k)| {
            let at = 1000 + 21 * k;
            format!(
                "{at} out {}\n{} in {}\n",
                hex_line(&out.bytes),
                at + 20,
                hex_line(&reply.bytes)
            )
        })
        .collect::<Vec<String>>()
        .concat();
    let text = format!("{QCUE}{extra}2000 out 01 1b 02 01 01\n2020 in 01 1b 03 01 01\n");
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    h.refresh().await;
    let rx = h.set(bose(BoseSetting::AutoAnswer(true))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Amendment 2 (a dropped GET, then two writes): a refresh's spatial GET never gets its reply, so
// one reply stays owed. The write inside 30 s of the expiry sends and is never decided: the
// device's reply to it pays off the debt, so it ends NotConfirmed (never Confirmed); the write
// after 30 s finds the debt forgotten and is Confirmed by its own STATUS.
#[tokio::test(start_paused = true)]
async fn a_dropped_get_then_two_writes() {
    let gets: Vec<_> = parse(QCUE).unwrap().lines.into_iter().skip(2).collect();
    let extra = gets
        .as_chunks::<2>()
        .0
        .iter()
        .zip(0_u64..)
        .map(|([out, reply], k)| {
            let at = 1000 + 21 * k;
            let bytes = hex_line(&out.bytes);
            if bytes.starts_with("05 0f") {
                format!("{at} out {bytes}\n")
            } else {
                format!(
                    "{at} out {bytes}\n{} in {}\n",
                    at + 20,
                    hex_line(&reply.bytes)
                )
            }
        })
        .collect::<Vec<String>>()
        .concat();
    let text = format!(
        "{QCUE}{extra}2000 out 05 0f 02 01 01\n2020 in 05 0f 03 01 01\n40000 out 05 0f 02 01 00\n40020 in 05 0f 03 01 00\n"
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    h.refresh().await;
    h.at(2000).await;
    let inside = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    assert_eq!(outcome(inside).await, Ok(WriteOutcome::NotConfirmed));
    h.at(40_000).await;
    let after = h.set(bose(BoseSetting::Spatial(SpatialMode::Off))).await;
    assert_eq!(outcome(after).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 8): a reading the device never answered cannot be built on.
#[tokio::test(start_paused = true)]
async fn an_unanswered_reading_cannot_be_written() {
    let text = QCUE.replace(
        "125 in 01 07 03 0c f8 08 00 00 f8 08 02 01 f8 08 fe 02\n",
        "",
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::Eq([Some(3), None, None]))).await;
    assert_eq!(
        outcome(rx).await,
        Err(ApiError::StateUnknown {
            feature: "equalizer"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Audit B1 (eq_push_while_the_write_waits_behind_init_gets): the user sets bass to 3 and mid to 2,
// which mid already is, while init GETs are still queued; mid then moves to 5 on the device before
// the SET can go out. The write is built after that push, so it also sends mid. (It was a noise
// cancelling level write until that was turned off.) derived-upstream: setEq (SETGET `01 07`, [gain,
// band]) and the STATUS layout of _parseEq, c7d169b; the push is the same STATUS (observed: no).
const EQ_PUSH: &str = "in 01 07 03 0c f8 08 00 00 f8 08 05 01 f8 08 fe 02";
const EQ_AFTER_PUSH: &str = "400 out 01 07 02 02 03 00\n\
    420 in 01 07 03 0c f8 08 03 00 f8 08 05 01 f8 08 fe 02\n\
    421 out 01 07 02 02 02 01\n\
    440 in 01 07 03 0c f8 08 03 00 f8 08 02 01 f8 08 fe 02\n";

async fn eq_write_at(text: &str, at: u64) {
    let mut h = start(text, BoseModelId::QcUltraEarbuds, None).await;
    h.until("the equalizer", |s| {
        s.bose.as_ref().is_some_and(|b| b.eq.value().is_some())
    })
    .await;
    h.at(at).await;
    let rx = h.set(bose(BoseSetting::Eq([Some(3), Some(2), None]))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().eq,
        confirmed(bands([3, 2, -2]), snapshot_at(440))
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn eq_push_while_the_write_waits_behind_init_gets() {
    let text = QCUE.replace(
        "168 out 05 0f 01 00\n",
        &format!("180 {EQ_PUSH}\n168 out 05 0f 01 00\n"),
    );
    eq_write_at(&with(&text, EQ_AFTER_PUSH), 170).await;
}

// Audit B2 (late_status_of_a_timed_out_set_cannot_decide_the_next_write): W1 gets no STATUS
// within 5 s. The retry W2 goes out at once (an owed reply never refuses a write, amendment of
// 2026-12-01); W1's late STATUS pays off the debt and is applied as Live; only W2's own STATUS
// confirms it. Changed from the first version of this test, which expected W2 refused with
// TooManyRequests while W1's reply was outstanding: the amendment forbids that refusal.
// derived-upstream: setSpatial (`05 0f`), c7d169b; the timing is ours.
#[tokio::test(start_paused = true)]
async fn late_status_of_a_timed_out_set_cannot_decide_the_next_write() {
    let text = with(
        QCUE,
        "1000 out 05 0f 02 01 01\n6200 in 05 0f 03 01 01\n6300 out 05 0f 02 01 00\n6320 in 05 0f 03 01 00\n",
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    let first = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    assert_eq!(outcome(first).await, Ok(WriteOutcome::NotConfirmed));
    h.at(6100).await;
    let retry = h.set(bose(BoseSetting::Spatial(SpatialMode::Off))).await;
    assert_eq!(outcome(retry).await, Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().spatial,
        confirmed(SpatialMode::Off, snapshot_at(6320))
    );
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Audit R (eq_push_waiting_in_rx_when_the_write_starts): the write waits behind the last init
// GET. The GET's reply and an equalizer push arrive in two chunks at the same instant, so the push
// is still in `rx` (not the inbox) when the reply frees the queue and the write starts. The SETs
// must be built after that push. Deterministic: the replay delivers both chunks before the session
// runs, and only the `rx` branch is ready.
#[tokio::test(start_paused = true)]
async fn eq_push_waiting_in_rx_when_the_write_starts() {
    let text = with(QCUE, &format!("314 {EQ_PUSH}\n{EQ_AFTER_PUSH}"));
    eq_write_at(&text, 300).await;
}

// Audit M1 (a_timed_out_write_that_paid_no_debt_owes_its_reply_for_30_s): a refresh's spatial GET
// is dropped (debt forgotten about 31.3 s). W1 (Still) goes out at 28 s inside that window, takes
// the debt, and no frame pays it; W1 times out at 33 s. Its own owed reply must be forgotten 30 s
// after ITS request expired (63 s), not with the old debt (already past). W1's STATUS arrives 6 s
// late, at 34 s, after W2 (Off) went out at 33.5 s: it pays W1's debt and cannot decide W2, whose
// own STATUS at 34.1 s does. derived-upstream: setSpatial (`05 0f`), c7d169b; the timing is ours.
#[tokio::test(start_paused = true)]
async fn a_timed_out_write_that_paid_no_debt_owes_its_reply_for_30_s() {
    let text = format!(
        "{QCUE}{}28000 out 05 0f 02 01 01\n33500 out 05 0f 02 01 00\n34000 in 05 0f 03 01 01\n34100 in 05 0f 03 01 00\n",
        refresh_lines(1000, true)
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    h.refresh().await;
    h.at(28_000).await;
    let first = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    assert_eq!(outcome(first).await, Ok(WriteOutcome::NotConfirmed));
    h.at(33_500).await;
    let second = h.set(bose(BoseSetting::Spatial(SpatialMode::Off))).await;
    assert_eq!(outcome(second).await, Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().spatial,
        confirmed(SpatialMode::Off, live_at(34_100))
    );
    h.at(70_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The lines of one refresh starting at `base`: every GET of the fixture answered 20 ms later,
/// except the spatial one when `drop_spatial`.
fn refresh_lines(base: u64, drop_spatial: bool) -> String {
    let gets: Vec<_> = parse(QCUE).unwrap().lines.into_iter().skip(2).collect();
    gets.as_chunks::<2>()
        .0
        .iter()
        .zip(0_u64..)
        .map(|([out, reply], k)| {
            let at = base.saturating_add(k.saturating_mul(21));
            let bytes = hex_line(&out.bytes);
            if drop_spatial && bytes.starts_with("05 0f") {
                format!("{at} out {bytes}\n")
            } else {
                format!(
                    "{at} out {bytes}\n{} in {}\n",
                    at.saturating_add(20),
                    hex_line(&reply.bytes)
                )
            }
        })
        .collect::<Vec<String>>()
        .concat()
}

// Amendment 3 (the_debt_clock_does_not_roll_forward_under_polling): one spatial reply is dropped at
// 1 s (owed, forgotten about 31.3 s). The app then refreshes at 20 s (the reply pays the debt and
// the GET's own expiry must not start a fresh 30 s), writes at 22 s (NotConfirmed: its reply pays
// the inherited debt), refreshes at 40 s and writes at 41 s: everything owed was forgotten by
// 31.3 s, but the capped GET leaves a ghost until 50.4 s (amendment 3b), so the write answered at
// once is NotConfirmed; ghost_heal_after_polling_and_the_ghosts_lapse shows it is Confirmed once
// the ghosts lapse.
// derived-upstream: setSpatial (`05 0f`), c7d169b; the timing is ours.
#[tokio::test(start_paused = true)]
async fn the_debt_clock_does_not_roll_forward_under_polling() {
    let text = format!(
        "{QCUE}{}{}22000 out 05 0f 02 01 01\n22020 in 05 0f 03 01 01\n{}41000 out 05 0f 02 01 00\n41020 in 05 0f 03 01 00\n",
        refresh_lines(1000, true),
        refresh_lines(20_000, false),
        refresh_lines(40_000, false)
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    h.refresh().await;
    h.at(20_000).await;
    h.refresh().await;
    h.at(22_000).await;
    let first = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    assert_eq!(outcome(first).await, Ok(WriteOutcome::NotConfirmed));
    h.at(40_000).await;
    h.refresh().await;
    h.at(41_000).await;
    let second = h.set(bose(BoseSetting::Spatial(SpatialMode::Off))).await;
    // Amendment 3b: the GET of the 20 s refresh was capped at the dropped read's time, so a ghost
    // lives until 50.4 s; the write at 41 s is NotConfirmed (it was Confirmed before the quarantine).
    assert_eq!(outcome(second).await, Ok(WriteOutcome::NotConfirmed));
    h.at(70_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Amendment 2(b), (c) (a_write_held_behind_queued_gets_ends_after_the_hold_limit): the GETs after
// the CNC never get a reply, so each holds the queue for 250 ms. A write accepted behind them is
// refused with TooManyRequests when its hold limit (shortened to 1 s here, 5 s in production) runs
// out, and nothing is sent for it. The 5 s limit is the constant `HOLD_MAX`. ours (plan call 8).
#[tokio::test(start_paused = true)]
async fn a_write_held_behind_queued_gets_ends_after_the_hold_limit() {
    let kept = QCUE
        .lines()
        .filter(|line| {
            line.contains(" out ")
                || line
                    .split(' ')
                    .next()
                    .and_then(|t| t.parse::<u64>().ok())
                    .is_some_and(|t| t <= 167)
        })
        .collect::<Vec<&str>>()
        .join("\n")
        + "\n";
    let mut h = start_held(
        &kept,
        BoseModelId::QcUltraEarbuds,
        None,
        Duration::from_secs(1),
    )
    .await;
    h.until("the cnc", |s| {
        s.bose
            .as_ref()
            .is_some_and(|b| b.noise_cancelling.value().is_some())
    })
    .await;
    h.at(170).await;
    let rx = h.set(bose(BoseSetting::Eq([Some(3), None, None]))).await;
    h.at(1100).await;
    assert_eq!(
        outcome(rx).await,
        Err(ApiError::TooManyRequests),
        "refused when the hold ends"
    );
    let s = h.state.borrow().clone();
    assert_eq!(
        s.bose.unwrap().eq,
        confirmed(bands([0, 2, -2]), snapshot_at(125))
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ---- Amendment 3b (ghost quarantine) -------------------------------------------------------
// derived-upstream: setSpatial / getSpatial (`05 0f`), c7d169b; the timing and the rule are ours.

fn freshness_of<T>(reading: &Reading<T>) -> Option<Freshness> {
    match reading {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

// Refresh 1's spatial GET (out 1126, expires 1376, owed until 31_376) gets no reply in time;
// its reply arrives at 20_160, while refresh 2's spatial GET (out 20_126) is in flight, so it pays
// the debt and caps that GET at 31_376 (a ghost lives until 50_376). Refresh 2's own reply is late
// too. The write goes out at `write_at`; `tail` are the frames after it.
fn ghost_queue_text(write_at: u64, tail: &str) -> String {
    let r2 = refresh_lines(20_000, true).replace(
        "20126 out 05 0f 01 00\n",
        "20126 out 05 0f 01 00\n20160 in 05 0f 03 01 01\n",
    );
    format!(
        "{QCUE}{}{r2}{write_at} out 05 0f 02 01 01\n{tail}",
        refresh_lines(1000, true),
    )
}

async fn ghost_queue_run(
    write_at: u64,
    tail: &str,
) -> (
    Result<WriteOutcome, ApiError>,
    Reading<WriteState<SpatialMode>>,
) {
    let text = ghost_queue_text(write_at, tail);
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    h.refresh().await;
    h.at(20_000).await;
    h.refresh().await;
    h.at(write_at).await;
    let rx = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    let result = outcome(rx).await;
    h.at(write_at.saturating_add(20_000)).await;
    let shown = h.state.borrow().bose.as_ref().unwrap().spatial.clone();
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    (result, shown)
}

// G4, queue path, STATUS refusal: refresh 2's late reply (Still, equal to the target) arrives
// before the device's answer to the SET, which refuses (Off). A ghost is live, so the late reply
// never decides the write.
#[tokio::test(start_paused = true)]
async fn ghost_queue_path_status_refusal_is_not_confirmed() {
    let tail = "32010 in 05 0f 03 01 01\n32020 in 05 0f 03 01 00\n";
    let (result, _) = ghost_queue_run(32_000, tail).await;
    assert_eq!(result, Ok(WriteOutcome::NotConfirmed));
}

// The same refusal in the reading: the late reply showed the target, the device then kept Off.
#[tokio::test(start_paused = true)]
async fn ghost_queue_path_status_refusal_is_told_by_the_reading() {
    let tail = "32010 in 05 0f 03 01 01\n32020 in 05 0f 03 01 00\n";
    let (_, shown) = ghost_queue_run(32_000, tail).await;
    assert_eq!(
        shown.value(),
        Some(&WriteState::NotConfirmed {
            requested: SpatialMode::Still,
            last_confirmed: SpatialMode::Off
        })
    );
}

// A late reply that differs is not the answer: the write waits on.
#[tokio::test(start_paused = true)]
async fn a_late_reply_with_the_old_value_leaves_the_write_waiting() {
    let (h, _) = qcue_init(&ghost_queue_text(32_000, "32010 in 05 0f 03 01 00\n")).await;
    h.at(1000).await;
    h.refresh().await;
    h.at(20_000).await;
    h.refresh().await;
    h.at(32_000).await;
    let _rx = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    h.at(32_015).await;
    let shown = h.state.borrow().bose.as_ref().unwrap().spatial.clone();
    assert!(
        matches!(shown.value(), Some(WriteState::Pending { .. })),
        "{shown:?}"
    );
}

// G4, queue path, ERROR refusal.
#[tokio::test(start_paused = true)]
async fn ghost_queue_path_error_refusal_is_not_confirmed() {
    let tail = "32010 in 05 0f 03 01 01\n32020 in 05 0f 04 01 05\n";
    let (result, _) = ghost_queue_run(32_000, tail).await;
    assert_eq!(result, Ok(WriteOutcome::NotConfirmed));
}

// G5 inside a live ghost: the late reply differs (Off) and the device applies the write (Still).
// The write ends NotConfirmed (errs safe) and the reading still follows the device.
#[tokio::test(start_paused = true)]
async fn ghost_g5_inside_a_live_ghost_is_not_confirmed() {
    let tail = "32010 in 05 0f 03 01 00\n32020 in 05 0f 03 01 01\n";
    let (result, shown) = ghost_queue_run(32_000, tail).await;
    assert_eq!(result, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        shown.value().map(|w| format!("{w:?}")),
        Some("Confirmed(Still)".to_owned()),
        "the reading follows the device: {shown:?}"
    );
}

// G5 after the ghost lapsed (50_376): no stray reply is left, the device applies the write and
// answers at once: Confirmed. (A stray late reply that differs would itself decide the write; a
// reply more than 30 s late is Amendment 2's accepted residual.)
#[tokio::test(start_paused = true)]
async fn ghost_g5_after_the_ghost_lapsed_is_confirmed() {
    let (result, shown) = ghost_queue_run(52_000, "52020 in 05 0f 03 01 01\n").await;
    assert_eq!(result, Ok(WriteOutcome::Confirmed));
    assert_eq!(shown, confirmed(SpatialMode::Still, snapshot_at(52_020)));
}

// G4 on the write path: W1 (Still) at 28_000 takes the debt (owed until 31_376), the debt's late
// reply pays it at 28_010, W1 times out at 33_000 and its own owed reply inherits 31_376 (a ghost
// lives until 63_000). W2 (Still) goes out at 33_500; W1's own reply arrives at 33_510; the device
// then answers `device`.
async fn ghost_write_run(
    device: &str,
) -> (
    Result<WriteOutcome, ApiError>,
    Result<WriteOutcome, ApiError>,
) {
    let text = format!(
        "{QCUE}{}28000 out 05 0f 02 01 01\n28010 in 05 0f 03 01 00\n33500 out 05 0f 02 01 01\n33510 in 05 0f 03 01 01\n33520 in {device}\n",
        refresh_lines(1000, true),
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    h.refresh().await;
    h.at(28_000).await;
    let w1 = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    let first = outcome(w1).await;
    h.at(33_500).await;
    let w2 = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    let second = outcome(w2).await;
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    (first, second)
}

#[tokio::test(start_paused = true)]
async fn ghost_write_path_status_refusal_is_not_confirmed() {
    let (first, second) = ghost_write_run("05 0f 03 01 00").await;
    assert_eq!(first, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(second, Ok(WriteOutcome::NotConfirmed));
}

#[tokio::test(start_paused = true)]
async fn ghost_write_path_error_refusal_is_not_confirmed() {
    let (first, second) = ghost_write_run("05 0f 04 01 05").await;
    assert_eq!(first, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(second, Ok(WriteOutcome::NotConfirmed));
}

// Heal: one reply dropped at 1 s, the app refreshes every 20 s (each answered), and writes once
// every ghost has lapsed (the last one at about 50.4 s; the write at 71 s is well after): Confirmed.
#[tokio::test(start_paused = true)]
async fn ghost_heal_after_polling_and_the_ghosts_lapse() {
    let text = format!(
        "{QCUE}{}{}{}{}71000 out 05 0f 02 01 01\n71020 in 05 0f 03 01 01\n",
        refresh_lines(1000, true),
        refresh_lines(20_000, false),
        refresh_lines(40_000, false),
        refresh_lines(60_000, false),
    );
    let (h, _) = qcue_init(&text).await;
    for at in [1000, 20_000, 40_000, 60_000] {
        h.at(at).await;
        h.refresh().await;
    }
    h.at(71_000).await;
    let rx = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// M-1 (queue path): spatial replies dropped at 1 s and 10 s (owed until 31_376 and 40_376). The
// refresh at 20 s is answered and pays the first, so the second is forgotten with it at 31_376
// (amendment 3). The refresh at 36 s is therefore answered as a plain reply (Snapshot); with the
// hand-over removed the second debt would still be owed and the reply would be a late one (Live).
#[tokio::test(start_paused = true)]
async fn two_drops_the_queue_hand_over_forgets_the_second_debt_with_the_first() {
    let text = format!(
        "{QCUE}{}{}{}{}",
        refresh_lines(1000, true),
        refresh_lines(10_000, true),
        refresh_lines(20_000, false),
        refresh_lines(36_000, false),
    );
    let (h, _) = qcue_init(&text).await;
    for at in [1000, 10_000, 20_000, 36_000] {
        h.at(at).await;
        h.refresh().await;
    }
    h.at(37_000).await;
    let spatial = h.state.borrow().bose.as_ref().unwrap().spatial.clone();
    assert_eq!(
        freshness_of(&spatial),
        Some(snapshot_at(36_000 + 21 * 6 + 20)),
        "{spatial:?}"
    );
}

// M-1 (write path): drops at 1 s and 10 s; W1 at 25 s takes both, its first reply pays the first,
// so the second is forgotten with it (31_376). W1 times out at 30 s and returns the second debt.
// The refresh at 36 s is answered as a plain reply (Snapshot); with the write-side hand-over
// removed the second debt (40_376) would still be owed and the reply would be Live.
#[tokio::test(start_paused = true)]
async fn two_drops_the_write_hand_over_forgets_the_second_debt_with_the_first() {
    let text = format!(
        "{QCUE}{}{}25000 out 05 0f 02 01 01\n25010 in 05 0f 03 01 01\n{}",
        refresh_lines(1000, true),
        refresh_lines(10_000, true),
        refresh_lines(36_000, false),
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    h.refresh().await;
    h.at(10_000).await;
    h.refresh().await;
    h.at(25_000).await;
    let w = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    assert_eq!(outcome(w).await, Ok(WriteOutcome::NotConfirmed));
    h.at(36_000).await;
    h.refresh().await;
    h.at(37_000).await;
    let spatial = h.state.borrow().bose.as_ref().unwrap().spatial.clone();
    assert_eq!(
        freshness_of(&spatial),
        Some(snapshot_at(36_000 + 21 * 6 + 20)),
        "{spatial:?}"
    );
}

// Ruling 3b-c (ghost_retries_heal_...): one spatial reply is dropped at 1 s, an answered refresh at
// 20 s pays it and leaves a ghost until 50.4 s. Writes are then sent every `gap` ms from 35 s, each
// answered by the device 20 ms after the SET. A write whose reply the ghost quarantined ends
// NotConfirmed and owes no new debt for that reply, so the next write is not quarantined by it:
// the first write sent after the original ghost lapsed is Confirmed. derived-upstream: setSpatial
// (`05 0f`), c7d169b; the timing and the rule are ours.
async fn retry_run(gap: u64, n: u64) -> Vec<Result<WriteOutcome, ApiError>> {
    let mut tail = String::new();
    for i in 0..n {
        let at = 35_000_u64.saturating_add(gap.saturating_mul(i));
        let value = if i % 2 == 0 { "01" } else { "00" };
        let reply_at = at.saturating_add(20);
        tail = format!("{tail}{at} out 05 0f 02 01 {value}\n{reply_at} in 05 0f 03 01 {value}\n");
    }
    let text = format!(
        "{QCUE}{}{}{tail}",
        refresh_lines(1000, true),
        refresh_lines(20_000, false)
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    h.refresh().await;
    h.at(20_000).await;
    h.refresh().await;
    let mut results = Vec::new();
    for i in 0..n {
        h.at(35_000_u64.saturating_add(gap.saturating_mul(i))).await;
        let mode = if i % 2 == 0 {
            SpatialMode::Still
        } else {
            SpatialMode::Off
        };
        let rx = h.set(bose(BoseSetting::Spatial(mode))).await;
        results.push(outcome(rx).await);
    }
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    results
}

// Writes at 35 s and 50 s are inside the ghost (until 50.4 s); the one at 65 s is Confirmed, and so
// are the later ones.
#[tokio::test(start_paused = true)]
async fn ghost_retries_every_15_s_heal_after_the_ghost_lapses() {
    let results = retry_run(15_000, 6).await;
    let (nc, ok) = (Ok(WriteOutcome::NotConfirmed), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        results,
        vec![nc.clone(), nc, ok.clone(), ok.clone(), ok.clone(), ok]
    );
}

// The 30 s-gap variant: 35 s is inside the ghost, 65 s is the first write after it lapsed.
#[tokio::test(start_paused = true)]
async fn ghost_retries_every_30_s_heal_after_the_ghost_lapses() {
    let results = retry_run(30_000, 4).await;
    let (nc, ok) = (Ok(WriteOutcome::NotConfirmed), Ok(WriteOutcome::Confirmed));
    assert_eq!(results, vec![nc, ok.clone(), ok.clone(), ok]);
}

// M-3 (the ghost at the next-entry min of `Queue::pay`): drops at 1 s and 10 s (owed until 31_376
// and 40_376). The first reply arrives late at 15 s with nothing in flight: it pays the first debt
// and the second is forgotten at 31_376, covered only by a ghost until 40_376 (no flight cap
// applies). Write Still at 33 s; the second debt's late reply (Still) arrives at 33_010 and the
// device then refuses (Off) at 33_020: the late reply must not confirm the write.
#[tokio::test(start_paused = true)]
async fn ghost_at_the_queue_next_entry_min_blocks_a_false_confirmation() {
    let text = format!(
        "{QCUE}{}{}15000 in 05 0f 03 01 01\n33000 out 05 0f 02 01 01\n33010 in 05 0f 03 01 01\n33020 in 05 0f 03 01 00\n",
        refresh_lines(1000, true),
        refresh_lines(10_000, true),
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    h.refresh().await;
    h.at(10_000).await;
    h.refresh().await;
    h.at(33_000).await;
    let rx = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::NotConfirmed));
    h.at(40_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// N-5: a write whose hold ran out while the loop turn's frames were handled is refused by
// `start_queued` itself, before anything is built or sent. The session is driven directly (no
// select) so the order is fixed: with the `hold_expired` call removed the write would instead be
// refused as StateUnknown (nothing read yet) or sent.
#[tokio::test(start_paused = true)]
async fn start_queued_refuses_a_write_whose_hold_ran_out() {
    let mut session = bare_session(Duration::from_secs(5)).await;
    let (reply, rx) = oneshot::channel();
    let deadline = Instant::now()
        .checked_sub(Duration::from_millis(1))
        .unwrap();
    session.queued = Some(crate::session::bose::write::QueuedWrite {
        deadline,
        setting: BoseSetting::Spatial(SpatialMode::Still),
        reply,
    });
    session.start_queued().await.unwrap();
    assert_eq!(rx.await.unwrap(), Err(ApiError::TooManyRequests));
}

// Ruling 3b-d: one spatial reply dropped at 1 s, an answered refresh at 20 s (ghost until 50.4 s).
// W1 (Still) at 45 s is inside the ghost: the ghost's late reply (45.01 s) is quarantined and W1
// times out at 50 s, owing no debt, but leaving a short ghost of its own until 60 s. W1's own
// reply then arrives 6 s past its window (56 s), during the same-mode retry W2 (Still, sent at
// 55 s); the device then refuses W2 (Off). The late reply must not confirm W2.
// derived-upstream: setSpatial (`05 0f`), c7d169b; the timing and the rule are ours.
#[tokio::test(start_paused = true)]
async fn ghost_own_late_reply_cannot_confirm_the_same_mode_retry() {
    let text = format!(
        "{QCUE}{}{}45000 out 05 0f 02 01 01\n45010 in 05 0f 03 01 00\n55000 out 05 0f 02 01 01\n56000 in 05 0f 03 01 01\n56020 in 05 0f 03 01 00\n",
        refresh_lines(1000, true),
        refresh_lines(20_000, false),
    );
    let (h, _) = qcue_init(&text).await;
    h.at(1000).await;
    h.refresh().await;
    h.at(20_000).await;
    h.refresh().await;
    h.at(45_000).await;
    let w1 = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    assert_eq!(outcome(w1).await, Ok(WriteOutcome::NotConfirmed));
    h.at(55_000).await;
    let w2 = h.set(bose(BoseSetting::Spatial(SpatialMode::Still))).await;
    assert_eq!(outcome(w2).await, Ok(WriteOutcome::NotConfirmed));
    h.at(80_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Ruling 3b-e: short ghosts never chain. Writes every 8 s (and every 6 s) from 35 s after a drop at
// 1 s and an answered refresh at 20 s, each applied and read back as its target: one of the writes
// sent within about 85 s of the drop is Confirmed, and once one is, the later ones are too.
async fn heals_within_85_s(gap: u64) {
    let n = 51_000_u64.checked_div(gap).unwrap_or(0).saturating_add(1);
    let results = retry_run(gap, n).await;
    let first = results
        .iter()
        .position(|r| *r == Ok(WriteOutcome::Confirmed))
        .unwrap_or(usize::MAX);
    assert_ne!(first, usize::MAX, "never healed: {results:?}");
    assert!(
        results[first..]
            .iter()
            .all(|r| *r == Ok(WriteOutcome::Confirmed)),
        "{results:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn ghost_retries_every_8_s_heal_within_85_s() {
    heals_within_85_s(8_000).await;
}

#[tokio::test(start_paused = true)]
async fn ghost_retries_every_6_s_heal_within_85_s() {
    heals_within_85_s(6_000).await;
}

// ---- opened on 2026-12-25 -----------------------------------------------------------------------

// provenance: derived-doc, both read 2026-12-25: airvzxf/audiovek e8ec809 `docs/protocol.md` L1860-1870 (`1f 03 05 02 slot 00`,
// answered `1f 03 03 01 slot`) and aaronsb/bosectl pull request 37; the 4083's modes.
#[tokio::test(start_paused = true)]
async fn the_second_quietcomfort_headphones_take_a_mode() {
    let text = with(QCH2, "1000 out 1f 03 05 02 01 00\n1020 in 1f 03 03 01 01\n");
    let mut h = start(&text, BoseModelId::QcHeadphones2, None).await;
    h.until("the mode", |s| {
        s.bose
            .as_ref()
            .is_some_and(|b| b.audio_mode.value().is_some())
    })
    .await;
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::AudioMode(1))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    // Not on this model, so nothing is sent.
    let rx = h.set(bose(BoseSetting::Multipoint(true))).await;
    assert!(outcome(rx).await.is_err());
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// provenance: derived-doc, the layouts of the vendor's app 13.3.4 (earshot 2da98aa `docs/bmap-from-bose-app-13.3.4.md` L135, L143),
// read 2026-12-28; that a STATUS with the new value answers is what every captured model does.
#[tokio::test(start_paused = true)]
async fn the_ultra_earbuds_take_what_the_app_writes_once_they_answered() {
    let prompts = QCUE
        .lines()
        .find(|l| l.contains(" in 01 03 03 "))
        .unwrap()
        .to_owned();
    // The same report with the bit that lets the user switch the prompts.
    let first = prompts.split(' ').nth(6).unwrap();
    let raw = u8::from_str_radix(first, 16).unwrap() | 0x80;
    let may = prompts.replacen(&format!("03 07 {first}"), &format!("03 07 {raw:02x}"), 1);
    assert_ne!(may, prompts);
    let text = with(
        &QCUE.replace(&prompts, &may),
        "1000 out 01 0b 02 02 01 01\n1020 in 01 0b 03 03 01 01 0f\n",
    );
    let (h, s) = qcue_init(&text).await;
    let kept = *s
        .bose
        .as_ref()
        .unwrap()
        .voice_prompts
        .value()
        .unwrap()
        .shown();
    assert!(kept.may_switch);
    h.at(1000).await;
    let rx = h.set(bose(BoseSetting::Sidetone(Sidetone::High))).await;
    assert_eq!(outcome(rx).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
