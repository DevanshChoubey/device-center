//! The silence probe of a Liberty 4 NC: 60 s without a frame, one host list request (`0b 01`), 5 s
//! for the reply. Lockstep replay makes the probe part of the expectation (an extra, missing or
//! early request is a mismatch).
//!
//! Provenance. The 60 s and 5 s are the owner's approved behaviour, not upstream's. The bytes are
//! upstream's, from [`init`]. Its last frame is the host list at 650 ms, so the probe is due at
//! 60 650 ms.

use dc_core::LinkState;
use dc_protocol::soundcore::models::Flag;

use super::*;
use crate::Silence;
use crate::soundcore::SoundcoreSetting;

fn silent() -> Silence {
    Silence::Silent {
        last_frame: ms(650),
    }
}

fn freshness<T>(reading: &Reading<T>) -> Option<Freshness> {
    match reading {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

impl Harness {
    /// The silence verdict at `t` ms, with the link up and nothing mismatched.
    async fn silence_at(&self, t: u64) -> Silence {
        self.at(t).await;
        settle().await;
        let s = self.state.borrow().clone();
        assert!(matches!(s.link, LinkState::Connected { .. }), "at {t}");
        assert_eq!(self.transport.mismatches(), Vec::<String>::new(), "at {t}");
        s.silence
    }
}

#[tokio::test(start_paused = true)]
async fn one_probe_at_60_seconds_and_a_reply_keeps_it_answering() {
    let text = format!("{}60650 out {OUT_HOSTS}\n60650 in {HOSTS}\n", init());
    let mut h = start(&text, None).await;
    h.init_done().await;
    assert_eq!(h.silence_at(60_000).await, Silence::Answering);
    assert_eq!(h.silence_at(61_000).await, Silence::Answering);
    let s = h.state.borrow().clone();
    let hosts = s.soundcore.unwrap().hosts;
    assert_eq!(freshness(&hosts), Some(snapshot_at(60_650)));
    assert_eq!(h.silence_at(120_000).await, Silence::Answering);
}

#[tokio::test(start_paused = true)]
async fn no_reply_shows_silent_and_nothing_is_asked_again() {
    let text = format!("{}60650 out {OUT_HOSTS}\n", init());
    let mut h = start(&text, None).await;
    h.init_done().await;
    assert_eq!(h.silence_at(65_500).await, Silence::Answering);
    assert_eq!(h.silence_at(65_800).await, silent());
    let shown = h.state.borrow().shown();
    let ambient = shown.soundcore.unwrap().ambient;
    assert_eq!(
        freshness(&ambient),
        Some(Freshness::Stale { since: ms(650) })
    );
    assert_eq!(h.silence_at(400_000).await, silent());
}

#[tokio::test(start_paused = true)]
async fn any_frame_lifts_the_silence() {
    let text = format!("{}60650 out {OUT_HOSTS}\n70000 in {MODES_PUSH}\n", init());
    let mut h = start(&text, None).await;
    h.init_done().await;
    assert_eq!(h.silence_at(69_000).await, silent());
    assert_eq!(h.silence_at(70_100).await, Silence::Answering);
}

#[tokio::test(start_paused = true)]
async fn a_link_that_drops_while_silent_clears_the_verdict() {
    let text = format!("{}60650 out {OUT_HOSTS}\n", init());
    let mut h = start(&text, Some(100_000)).await;
    h.init_done().await;
    h.until("silent", |s| s.silence != Silence::Answering).await;
    let (s, _, _) = h.ended().await;
    assert_eq!(s.silence, Silence::Answering);
    assert!(matches!(s.link, LinkState::Lost { .. }));
}

// A write that waits while the device is judged silent stays pending in what the app draws: the
// link is up, and its own window decides it.
#[tokio::test(start_paused = true)]
async fn a_pending_write_stays_pending_while_silent() {
    let mut h = start(&init(), None).await;
    let mut s = h.init_done().await;
    let r = s.soundcore.as_mut().unwrap();
    let pending = WriteState::Pending {
        requested: true,
        last_confirmed: false,
        since: ms(700),
    };
    r.wind_noise = Reading::Value {
        value: pending.clone(),
        freshness: live_at(700),
    };
    s.silence = silent();
    let shown = s.shown().soundcore.unwrap();
    assert_eq!(
        shown.wind_noise,
        Reading::Value {
            value: pending,
            freshness: Freshness::Stale { since: ms(650) }
        }
    );
}

// derived-doc: PairFree PROTOCOL.md "Liberty 4 NC (A3947)" at 46e760b: the vendor's app has the
// low battery prompt on firmware 03.81 to 03.99 and from 04.81 on.
#[tokio::test(start_paused = true)]
async fn the_low_battery_prompt_needs_new_firmware() {
    for (firmware, has) in [
        ("04.88", true),
        ("04.81", true),
        ("03.81", true),
        ("04.80", false),
        ("04.20", false),
        ("03.80", false),
        ("xx.yy", false),
    ] {
        let mut body = state_body();
        body[6..11].copy_from_slice(firmware.as_bytes());
        body[11..16].copy_from_slice(firmware.as_bytes());
        let state = frame_hex(0x0101, body);
        let mut h = start(&init().replace(STATE, &state), None).await;
        let s = h.init_done().await;
        let r = s.soundcore.unwrap();
        for f in &r.flags {
            let supported = !matches!(f.reading, Reading::Unsupported { .. });
            let expected = has || f.flag != Flag::LowBatteryPrompt;
            assert_eq!(supported, expected, "{firmware} {:?}", f.flag);
        }
        if !has {
            let setting = SoundcoreSetting::Flag(Flag::LowBatteryPrompt, true);
            let reply = h.set(Setting::Soundcore(setting)).await.await.unwrap();
            assert!(matches!(reply, Err(ApiError::NotSupported { .. })));
            assert_eq!(h.transport.mismatches(), Vec::<String>::new());
        }
    }
}

// The disputed preset is refused with its reason and nothing is sent.
#[tokio::test(start_paused = true)]
async fn the_disputed_preset_is_refused_before_anything_is_sent() {
    let mut h = start(&init(), None).await;
    h.init_done().await;
    let setting = SoundcoreSetting::EqPreset(crate::soundcore::EqPreset::Rock);
    let reply = h.set(Setting::Soundcore(setting)).await.await.unwrap();
    assert_eq!(
        reply,
        Err(ApiError::NotSupported {
            reason: "sources disagree on this preset's curve, so this app does not set it",
        })
    );
    assert_eq!(h.silence_at(5_000).await, Silence::Answering);
}
