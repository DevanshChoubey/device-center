//! Confirmed writes on a Nothing Ear through the device manager, over recorded exchanges.
//!
//! Provenance of every frame: derived-upstream, nothingBudsSocket.js (the setters and parsers for
//! noise control, enhanced bass and multipoint), c7d169b; CRCs from an independent script; control
//! bytes copied from the host encoder, not observed on a device. The init exchange is
//! `fixtures/nothing_ear_init_derived.txt`; the sequence numbers continue from its 11 requests.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::nothing::{EnhancedBass, NothingNoise, NothingSetting};
use dc_api::{ApiError, DeviceSnapshot, Setting, WriteOutcome};
use dc_core::{Freshness, ReadError, Reading, WriteState};
use dc_protocol::nothing::models::NOTHING_UUID;
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, parse};

const INIT: &str = include_str!("../fixtures/nothing_ear_init_derived.txt");
const WRITES: &str = include_str!("../fixtures/nothing_ear_writes_derived.txt");
const STALE_REPLIES: &str = include_str!("../fixtures/nothing_ear_stale_replies_derived.txt");

const ANC_SET_HIGH: &str = "55 60 01 0f f0 03 00 0c 01 01 00 fb 7b";
const ANC_GET: &str = "55 60 01 1e c0 00 00 0d b1 18";
const ANC_RET_HIGH: &str = "55 60 01 1e 40 03 00 0d 01 01 00 8b 8c";
const ANC_RET_OLD: &str = "55 60 01 1e 40 03 00 0d 01 07 00 88 2c";
const BASS_SET_4: &str = "55 60 01 51 f0 02 00 0c 01 08 e7 38";
const BASS_GET: &str = "55 60 01 4e c0 00 00 0d 71 14";
const BASS_STATE_4: &str = "55 60 01 51 70 02 00 0c 01 08 f8 f8";

fn transport(text: &str) -> RecordedTransport {
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 0x21]),
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids: vec![NOTHING_UUID],
        connected: true,
        identity_known: true,
    };
    RecordedTransport::new(device, parse(text).unwrap())
}

fn with(extra: &[&str]) -> String {
    let mut text = INIT.to_owned();
    for line in extra {
        text.push_str(line);
        text.push('\n');
    }
    text
}

fn ok<T>(value: T, freshness: Freshness) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness,
    }
}

fn snapshot_at(t: i64) -> Freshness {
    Freshness::Snapshot { read_at: ms(t) }
}

fn live_at(t: i64) -> Freshness {
    Freshness::Live { received_at: ms(t) }
}

struct Rig {
    h: Harness,
    transport: RecordedTransport,
}

async fn rig(text: &str) -> (Rig, DeviceSnapshot) {
    let transport = transport(text);
    let mut h = start(Arc::new(transport.clone()));
    // the init (and its two pushes) is done by 800 ms
    let s = h
        .first("init", |s| {
            s.nothing.as_ref().is_some_and(|n| {
                matches!(
                    n.noise_control.value(),
                    Some(WriteState::Confirmed(NothingNoise::AncLow))
                )
            })
        })
        .await;
    (Rig { h, transport }, s)
}

impl Rig {
    async fn set(
        &self,
        id: &dc_core::DeviceId,
        setting: NothingSetting,
    ) -> Result<WriteOutcome, ApiError> {
        let ticket = self.h.manager().set(id, Setting::Nothing(setting));
        answer(&ticket).await
    }

    fn now(&self) -> DeviceSnapshot {
        self.h.devices().remove(0)
    }
}

const HIGH: NothingSetting = NothingSetting::NoiseControl(NothingNoise::AncHigh);

#[tokio::test(start_paused = true)]
async fn anc_write_confirmed_by_reply() {
    let text = with(&[
        &format!("1000 out {ANC_SET_HIGH}"),
        &format!("1000 out {ANC_GET}"),
        &format!("1020 in {ANC_RET_HIGH}"),
    ]);
    let (rig, s) = rig(&text).await;
    rig.h.at(1_000).await;
    assert_eq!(rig.set(&s.id, HIGH).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        rig.now().nothing.unwrap().noise_control,
        ok(NothingNoise::AncHigh, snapshot_at(1_020))
    );
    assert_eq!(rig.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: `0x404E` is the reply to the read-back GET (seq 13); the bass state `0x7051`
// that echoes the SET's seq (12) is the SET's own reply and settles nothing (controller ruling,
// 2026-12-01). Frames from the independent script.
const BASS_RET_4: &str = "55 60 01 4e 40 02 00 0d 01 08 42 09";

#[tokio::test(start_paused = true)]
async fn bass_write_confirmed_by_the_read_back_reply() {
    let text = with(&[
        &format!("1000 out {BASS_SET_4}"),
        &format!("1000 out {BASS_GET}"),
        &format!("1020 in {BASS_STATE_4}"),
        &format!("1040 in {BASS_RET_4}"),
    ]);
    let (rig, s) = rig(&text).await;
    rig.h.at(1_000).await;
    assert_eq!(rig.set(&s.id, BASS_4).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        rig.now().nothing.unwrap().enhanced_bass,
        ok(
            EnhancedBass {
                enabled: true,
                level: Some(4)
            },
            snapshot_at(1_040)
        )
    );
    assert_eq!(rig.transport.mismatches(), Vec::<String>::new());
}

// The device's state message that echoes the SET (same sequence number) may only repeat the
// request: alone it confirms nothing, and the reading keeps the last confirmed value.
#[tokio::test(start_paused = true)]
async fn the_sets_own_state_reply_never_confirms() {
    let text = with(&[
        &format!("1000 out {BASS_SET_4}"),
        &format!("1000 out {BASS_GET}"),
        &format!("1020 in {BASS_STATE_4}"),
    ]);
    let (rig, s) = rig(&text).await;
    rig.h.at(1_000).await;
    assert_eq!(rig.set(&s.id, BASS_4).await, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        rig.now().nothing.unwrap().enhanced_bass,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: EnhancedBass {
                    enabled: true,
                    level: Some(4)
                },
                last_confirmed: EnhancedBass {
                    enabled: true,
                    level: Some(3)
                }
            },
            freshness: snapshot_at(480)
        }
    );
    assert_eq!(rig.transport.mismatches(), Vec::<String>::new());
}

// A state message of another sequence number is the device's own report (a later push) and
// confirms when it shows the requested value.
#[tokio::test(start_paused = true)]
async fn a_later_state_push_confirms() {
    // seq 0x30: the device's own counter, not the SET's
    let text = with(&[
        &format!("1000 out {BASS_SET_4}"),
        &format!("1000 out {BASS_GET}"),
        "1020 in 55 60 01 51 70 02 00 30 01 08 38 f4",
    ]);
    let (rig, s) = rig(&text).await;
    rig.h.at(1_000).await;
    assert_eq!(rig.set(&s.id, BASS_4).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        rig.now().nothing.unwrap().enhanced_bass,
        ok(
            EnhancedBass {
                enabled: true,
                level: Some(4)
            },
            live_at(1_020)
        )
    );
}

const BASS_4: NothingSetting = NothingSetting::EnhancedBass(EnhancedBass {
    enabled: true,
    level: Some(4),
});

// The recorded file holds both exchanges in a row (sequence numbers 12-15).
#[tokio::test(start_paused = true)]
async fn recorded_writes_in_sequence() {
    let (rig, s) = rig(WRITES).await;
    rig.h.at(1_000).await;
    assert_eq!(rig.set(&s.id, HIGH).await, Ok(WriteOutcome::Confirmed));
    rig.h.at(2_000).await;
    let bass = NothingSetting::EnhancedBass(EnhancedBass {
        enabled: true,
        level: Some(4),
    });
    assert_eq!(rig.set(&s.id, bass).await, Ok(WriteOutcome::Confirmed));
    rig.h.at(2_100).await;
    assert_eq!(rig.transport.mismatches(), Vec::<String>::new());
    let n = rig.now().nothing.unwrap();
    assert_eq!(
        n.noise_control,
        ok(NothingNoise::AncHigh, snapshot_at(1_020))
    );
    // the reply after the state push is only a read of the same value
    assert_eq!(
        n.enhanced_bass,
        ok(
            EnhancedBass {
                enabled: true,
                level: Some(4)
            },
            snapshot_at(2_040)
        )
    );
}

// The reply still shows the old value: not confirmed, the device's value is shown, and the SET
// is not sent again.
#[tokio::test(start_paused = true)]
async fn old_value_in_reply_is_not_confirmed() {
    let text = with(&[
        &format!("1000 out {ANC_SET_HIGH}"),
        &format!("1000 out {ANC_GET}"),
        &format!("1020 in {ANC_RET_OLD}"),
    ]);
    let (rig, s) = rig(&text).await;
    rig.h.at(1_000).await;
    assert_eq!(rig.set(&s.id, HIGH).await, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        rig.now().nothing.unwrap().noise_control,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: NothingNoise::AncHigh,
                last_confirmed: NothingNoise::Transparency,
            },
            freshness: snapshot_at(1_020),
        }
    );
    rig.h.at(8_000).await;
    assert_eq!(rig.transport.mismatches(), Vec::<String>::new());
}

// No reply: not confirmed after 5 s, exactly one SET out. The reply that comes late shows the
// device's value without confirming anything, and an unanswered read never refuses a later write
// (owed replies never block a write, amendment 2026-12-01): the next write goes out.
#[tokio::test(start_paused = true)]
async fn no_reply_is_not_confirmed_and_not_resent() {
    let text = with(&[
        &format!("1000 out {ANC_SET_HIGH}"),
        &format!("1000 out {ANC_GET}"),
        &format!("6500 in {ANC_RET_HIGH}"),
    ]);
    let (rig, s) = rig(&text).await;
    rig.h.at(1_000).await;
    assert_eq!(rig.set(&s.id, HIGH).await, Ok(WriteOutcome::NotConfirmed));
    assert!(rig.h.now_ms() >= 6_000);
    // the reading shows the last value the device confirmed, with the write marked unconfirmed
    assert_eq!(
        rig.now().nothing.unwrap().noise_control,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: NothingNoise::AncHigh,
                last_confirmed: NothingNoise::AncLow
            },
            freshness: live_at(800)
        }
    );
    rig.h.at(6_600).await;
    assert_eq!(
        rig.now().nothing.unwrap().noise_control,
        ok(NothingNoise::AncHigh, snapshot_at(6_500))
    );
    assert_eq!(rig.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: replies carry the sequence number of their request
// (nothingBudsSocket.js:89-102,132). The review's repro: a multipoint write times out, a refresh
// asks again, and the retry is asked while the refresh runs. The late reply to the first GET
// (seq 13) must not stand in for the refresh's read (seq 21), and the reply to seq 21, which
// arrives after the retry's SET, is a read that was asked before it and must not decide it. Only
// the reply to the retry's own GET (seq 23) does.
#[tokio::test(start_paused = true)]
async fn late_replies_never_decide_a_later_write() {
    let (rig, s) = rig(STALE_REPLIES).await;
    rig.h.at(1_000).await;
    let off = NothingSetting::Multipoint(false);
    assert_eq!(rig.set(&s.id, off).await, Ok(WriteOutcome::NotConfirmed));
    rig.h.at(6_000).await;
    let refresh = rig.h.manager().refresh(&s.id);
    rig.h.at(6_050).await;
    // held until the refresh is over
    let on = NothingSetting::Multipoint(true);
    let ticket = rig.h.manager().set(&s.id, Setting::Nothing(on));
    assert_eq!(answer(&ticket).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        rig.now().nothing.unwrap().multipoint,
        ok(true, snapshot_at(8_320))
    );
    assert_eq!(rig.transport.mismatches(), Vec::<String>::new());
    let _ = refresh;
}

// One write at a time: a second one while the first waits is refused at once.
#[tokio::test(start_paused = true)]
async fn second_write_while_pending_is_refused() {
    let text = with(&[
        &format!("1000 out {ANC_SET_HIGH}"),
        &format!("1000 out {ANC_GET}"),
    ]);
    let (rig, s) = rig(&text).await;
    rig.h.at(1_000).await;
    let first = rig.h.manager().set(&s.id, Setting::Nothing(HIGH));
    rig.h.at(2_000).await;
    let bass = NothingSetting::LowLatency(true);
    assert_eq!(rig.set(&s.id, bass).await, Err(ApiError::WritePending));
    assert_eq!(answer(&first).await, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(rig.transport.mismatches(), Vec::<String>::new());
    let _ = ReadError::NoReply;
}

// Refusals that depend on the session: a setting of another family, and a feature the model
// lacks, send nothing.
#[tokio::test(start_paused = true)]
async fn refusals_send_nothing() {
    let (rig, s) = rig(INIT).await;
    rig.h.at(1_000).await;
    assert_eq!(
        rig.set(&s.id, NothingSetting::SpatialAudio(true)).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "spatial audio",
            model: "Nothing Ear"
        })
    );
    assert_eq!(
        rig.set(
            &s.id,
            NothingSetting::NoiseControl(NothingNoise::NoiseCancelling)
        )
        .await,
        Err(ApiError::InvalidValue {
            what: "noise control mode"
        })
    );
    rig.h.at(2_000).await;
    assert_eq!(rig.transport.mismatches(), Vec::<String>::new());
}

// A frame already waiting when a held write runs is handled first, and the SET is built from what
// it says. The write is asked for during the init, so it waits; the bass state push (level 2)
// arrives with the last init reply, so it is still unread when the write starts. "Off" carries
// back level 2, not the level 3 the init read. derived-upstream as above; frames from the same
// script.
#[tokio::test(start_paused = true)]
async fn waiting_frames_are_handled_before_the_set_is_built() {
    let mut lines: Vec<String> = INIT.lines().map(str::to_owned).collect();
    let after = lines.iter().position(|l| l.starts_with("500 in ")).unwrap() + 1;
    let write = [
        "500 in 55 60 01 51 70 02 00 30 01 04 38 f1".to_owned(),
        "500 out 55 60 01 51 f0 02 00 0c 00 04 e6 ad".to_owned(),
        format!("500 out {BASS_GET}"),
        "520 in 55 60 01 51 70 02 00 31 00 04 68 a1".to_owned(),
    ];
    lines.splice(after..after, write);
    let text = lines.join("\n");
    let transport = transport(&text);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("listing", |_| true).await;
    h.at(150).await;
    let off = NothingSetting::EnhancedBass(EnhancedBass {
        enabled: false,
        level: None,
    });
    let ticket = h.manager().set(&s.id, Setting::Nothing(off));
    assert_eq!(answer(&ticket).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// Fix round 2, N1 (re-review probe P1). An echo of an EARLIER write's SET (seq 12) arriving during
// a retry (SET 15, GET 16) must not decide it: the retry ends NotConfirmed because only its own
// read-back could confirm it, and the echo is no proof about the device.
// Frames: derived-upstream, nothingBudsSocket.js setters/parsers, c7d169b; CRCs from an
// independent script.
#[tokio::test(start_paused = true)]
async fn an_earlier_sets_echo_never_decides_a_later_write() {
    let text = with(&[
        &format!("1000 out {BASS_SET_4}"),
        &format!("1000 out {BASS_GET}"),
        "6000 out 55 60 01 51 f0 02 00 0e 01 08 46 f8",
        "6000 out 55 60 01 4e c0 00 00 0f f0 d5",
        &format!("6020 in {BASS_STATE_4}"),
    ]);
    let (rig, s) = rig(&text).await;
    rig.h.at(1_000).await;
    assert_eq!(rig.set(&s.id, BASS_4).await, Ok(WriteOutcome::NotConfirmed));
    rig.h.at(6_000).await;
    assert_eq!(rig.set(&s.id, BASS_4).await, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(rig.transport.mismatches(), Vec::<String>::new());
}

// N1 (probe P2): the same late echo with no write in flight is not shown as the device's state.
#[tokio::test(start_paused = true)]
async fn a_late_set_echo_is_not_shown_as_live_state() {
    let text = with(&[
        &format!("1000 out {BASS_SET_4}"),
        &format!("1000 out {BASS_GET}"),
        &format!("6500 in {BASS_STATE_4}"),
    ]);
    let (rig, s) = rig(&text).await;
    rig.h.at(1_000).await;
    assert_eq!(rig.set(&s.id, BASS_4).await, Ok(WriteOutcome::NotConfirmed));
    let before = rig.now().nothing.unwrap().enhanced_bass;
    rig.h.at(6_600).await;
    assert_eq!(rig.now().nothing.unwrap().enhanced_bass, before);
}

// N2 (probe P5): I1 end to end. Link 1 gets multipoint from a push after its GET went unanswered;
// the link drops at 3000 and the value goes stale; link 2 replays the same bytes, its GET is
// unanswered again, so the stale value must become NoReply instead of staying stale.
#[tokio::test(start_paused = true)]
async fn reconnect_with_an_unanswered_re_read_ends_no_reply() {
    let mut text = String::new();
    for line in INIT.lines().filter(|l| !l.contains("01 27 40 01 00 0b")) {
        text.push_str(line);
        text.push('\n');
    }
    // a multipoint push (0xE006), seq 0x23
    text.push_str("2500 in 55 60 01 06 e0 01 00 23 01 87 f7\n");
    let transport = transport(&text).disconnect_at(3_000);
    let mut h = start(Arc::new(transport.clone()));
    h.first("link 1 multipoint push", |s| {
        s.nothing.as_ref().is_some_and(|n| {
            matches!(
                n.multipoint,
                Reading::Value {
                    freshness: Freshness::Live { .. },
                    ..
                }
            )
        })
    })
    .await;
    h.first(
        "link 2 up",
        |s| matches!(s.link, dc_core::LinkState::Connected { since } if since > ms(3_000)),
    )
    .await;
    h.first("link 2 multipoint no reply", |s| {
        s.nothing
            .as_ref()
            .is_some_and(|n| n.multipoint == Reading::Error(ReadError::NoReply))
    })
    .await;
}
