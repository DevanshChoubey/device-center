//! Sennheiser writes through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use super::*;

// ---- writes (T8) ----

/// One scripted line: `<ms> <out|in> <frame>`.
fn line(ms: u32, direction: &str, command: u16, payload: &[u8]) -> String {
    format!("{ms} {direction} {}", frame(command, payload))
}

/// `base` followed by `extra` lines.
fn script(base: &str, extra: &[String]) -> String {
    let mut text = base.to_owned();
    for l in extra {
        text.push_str(l);
        text.push('\n');
    }
    text
}

/// What one write did: the answer, the snapshot after it, and the replay's mismatches.
struct Written {
    outcome: Result<dc_api::WriteOutcome, ApiError>,
    snapshot: DeviceSnapshot,
    mismatches: Vec<String>,
}

/// Starts `text`, lets the init finish, asks for `setting` at 1 s and waits for the answer.
async fn write_once(text: &str, setting: SennheiserSetting) -> Written {
    let transport = replay(text);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    h.at(1_000).await;
    let ticket = h.manager().set(&s.id, Setting::Sennheiser(setting));
    let outcome = answer(&ticket).await;
    h.at(20_000).await;
    let snapshot = h.first("after the write", |_| true).await;
    Written {
        outcome,
        snapshot,
        mismatches: transport.mismatches(),
    }
}

const GET_ANC: u16 = 0x1a05;
const SET_ANC: u16 = 0x1a04;

#[tokio::test(start_paused = true)]
async fn anc_off_confirmed() {
    // derived-upstream: senhBudsSocket.js:724-727 (the SET), :86-111 (reply = request | 0x0100),
    // c7d169b; the read-back is our rule (plan T8): SET, its reply, one GET, its reply
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", SET_ANC, &[0]),
            line(1_010, "in", 0x1b04, &[]),
            line(1_020, "out", GET_ANC, &[]),
            line(1_030, "in", 0x1b05, &[0]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::Anc(false)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::Confirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert_eq!(confirmed(&r.anc), Some(false));
}

#[tokio::test(start_paused = true)]
async fn noise_level_confirmed_by_noti() {
    // derived-upstream: senhBudsConfig.js (NOISE_LEVEL_SET 0x1a02, its NOTI is GET | 0x0080),
    // c7d169b. The notification comes before the SET reply, so no read-back is sent: the
    // lockstep replay has no GET line and would record one as a mismatch.
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", 0x1a02, &[70]),
            line(1_005, "in", 0x1a83, &[70]),
            line(1_010, "in", 0x1b02, &[]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::NoiseLevel(70)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::Confirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert_eq!(confirmed(&r.noise_level), Some(70));
}

#[tokio::test(start_paused = true)]
async fn eq_band_confirmed() {
    // derived-upstream: senhBudsSocket.js:856-860 (EQ band SET `[band, gain]`), c7d169b; band 4
    // at -25 tenths is 0xe7. Our EQ read is one GET [00] answering all five bands.
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", 0x1001, &[4, 0xe7]),
            line(1_010, "in", 0x1101, &[]),
            line(1_020, "out", 0x1002, &[0]),
            line(1_030, "in", 0x1102, &[0, 0x14, 0x19, 0x0f, 0xe7]),
        ],
    );
    let w = write_once(
        &text,
        SennheiserSetting::EqBand {
            index: 4,
            gain_tenths: -25,
        },
    )
    .await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::Confirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert_eq!(confirmed(&r.eq), Some([0, 20, 25, 15, -25]));
}

#[tokio::test(start_paused = true)]
async fn auto_power_off_60_confirmed() {
    // derived-upstream: senhBudsConfig.js (AUTO_POWER_OFF_SET 0x0600, seconds as u16 after a zero
    // byte), c7d169b: 60 min is 3600 s = 0x0e10
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", 0x0600, &[0, 0x0e, 0x10]),
            line(1_010, "in", 0x0700, &[]),
            line(1_020, "out", 0x0601, &[0]),
            line(1_030, "in", 0x0701, &[0, 0x0e, 0x10]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::AutoPowerOff(AutoPowerOff::Min60)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::Confirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert_eq!(confirmed(&r.auto_power_off), Some(AutoPowerOff::Min60));
}

#[tokio::test(start_paused = true)]
async fn differing_readback_not_confirmed() {
    // the device says noise cancelling is still on: not confirmed, the device value is shown,
    // and exactly one SET went out
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", SET_ANC, &[0]),
            line(1_010, "in", 0x1b04, &[]),
            line(1_020, "out", GET_ANC, &[]),
            line(1_030, "in", 0x1b05, &[1]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::Anc(false)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::NotConfirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert_eq!(confirmed(&r.anc), Some(true));
}

#[tokio::test(start_paused = true)]
async fn error_reply_not_confirmed() {
    // derived-upstream: senhBudsSocket.js:86-111 (an error reply is the request | 0x0180), c7d169b
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", SET_ANC, &[0]),
            line(1_010, "in", 0x1b84, &[]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::Anc(false)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::NotConfirmed));
    // nothing was sent after the refused SET: no resend, no read-back
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert!(matches!(
        r.anc.value(),
        Some(WriteState::NotConfirmed {
            requested: false,
            last_confirmed: true
        })
    ));
}

#[tokio::test(start_paused = true)]
async fn timeout_not_confirmed() {
    // no reply at all: after PACE one read-back goes out, and 5 s after the SET the write is not
    // confirmed. The SET is never sent again (the replay has one SET line).
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", SET_ANC, &[0]),
            line(1_250, "out", GET_ANC, &[]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::Anc(false)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::NotConfirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert!(matches!(
        r.anc.value(),
        Some(WriteState::NotConfirmed {
            requested: false,
            last_confirmed: true
        })
    ));
}

/// Starts `text` and asks for `setting` once the init is done; the replay must see no byte.
async fn refused(text: &str, setting: SennheiserSetting) -> ApiError {
    let transport = replay(text);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the in-ear state", |s| {
            s.sennheiser.as_ref().is_some_and(|r| {
                !r.wear.is_empty() && r.wear.iter().all(|w| w.reading.value().is_some())
            })
        })
        .await;
    h.at(1_000).await;
    let ticket = h.manager().set(&s.id, Setting::Sennheiser(setting));
    let error = answer(&ticket).await.unwrap_err();
    h.at(2_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    error
}

#[tokio::test(start_paused = true)]
async fn crossfeed_on_momentum4_refused() {
    assert_eq!(
        refused(MOMENTUM4, SennheiserSetting::Crossfeed(Crossfeed::Low)).await,
        ApiError::FeatureNotOnModel {
            feature: "crossfeed",
            model: "Momentum Wireless 4",
        }
    );
}

#[tokio::test(start_paused = true)]
async fn noise_level_101_refused() {
    assert_eq!(
        refused(MOMENTUM4, SennheiserSetting::NoiseLevel(101)).await,
        ApiError::InvalidValue {
            what: "noise level"
        }
    );
}

#[tokio::test(start_paused = true)]
async fn values_the_model_does_not_offer_are_refused() {
    // derived-upstream: deviceConfigs/MomentumWireless4.js (audioModes without PEQ, five sidetone
    // levels, EQ range 6 dB), c7d169b
    let cases = [
        (SennheiserSetting::AudioMode(AudioMode::Peq), "audio mode"),
        (SennheiserSetting::Sidetone(5), "sidetone level"),
        (
            SennheiserSetting::EqBand {
                index: 5,
                gain_tenths: 0,
            },
            "eq band",
        ),
        (
            SennheiserSetting::EqBand {
                index: 0,
                gain_tenths: 61,
            },
            "eq gain",
        ),
        (
            SennheiserSetting::AntiWind(AntiWind::Unknown(9)),
            "anti wind",
        ),
    ];
    for (setting, what) in cases {
        assert_eq!(
            refused(MOMENTUM4, setting).await,
            ApiError::InvalidValue { what },
            "{setting:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn second_write_while_pending_refused() {
    let text = script(MOMENTUM4, &[line(1_000, "out", SET_ANC, &[0])]);
    let transport = replay(&text);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    h.at(1_000).await;
    let first = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(false)));
    h.at(1_100).await;
    let second = h.manager().set(
        &s.id,
        Setting::Sennheiser(SennheiserSetting::BassBoost(true)),
    );
    assert_eq!(answer(&second).await, Err(ApiError::WritePending));
    // the first is still waiting, shown as pending, and the second sent nothing
    assert_eq!(first.poll(), None);
    let s = h.first("pending", |_| true).await;
    assert!(matches!(
        s.sennheiser.unwrap().anc.value(),
        Some(WriteState::Pending {
            requested: false,
            last_confirmed: true,
            ..
        })
    ));
}

#[tokio::test(start_paused = true)]
async fn basic_model_refuses_every_setting() {
    // derived-upstream: senhBudsConfig.js:11-19 (the MTW4 config enables nothing beyond battery),
    // c7d169b
    let settings = [
        (SennheiserSetting::Anc(true), "noise cancelling"),
        (
            SennheiserSetting::Adaptive(true),
            "adaptive noise cancelling",
        ),
        (SennheiserSetting::AntiWind(AntiWind::Max), "anti-wind"),
        (SennheiserSetting::NoiseLevel(10), "noise level"),
        (SennheiserSetting::AudioMode(AudioMode::Eq), "audio mode"),
        (
            SennheiserSetting::EqBand {
                index: 0,
                gain_tenths: 0,
            },
            "equalizer",
        ),
        (SennheiserSetting::BassBoost(true), "bass boost"),
        (SennheiserSetting::Crossfeed(Crossfeed::Low), "crossfeed"),
        (SennheiserSetting::Sidetone(1), "sidetone"),
        (SennheiserSetting::ComfortCall(true), "comfort calls"),
        (
            SennheiserSetting::PauseOnTransparency(true),
            "pause on transparency",
        ),
        (
            SennheiserSetting::OnHeadDetection(true),
            "on-head detection",
        ),
        (SennheiserSetting::SmartPause(true), "smart pause"),
        (SennheiserSetting::AutoAnswer(true), "auto answer"),
        (
            SennheiserSetting::AutoPowerOff(AutoPowerOff::Never),
            "auto power off",
        ),
    ];
    for (setting, feature) in settings {
        assert_eq!(
            refused(MTW4, setting).await,
            ApiError::FeatureNotOnModel {
                feature,
                model: "Momentum True Wireless 4",
            },
            "{setting:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn unknown_model_refuses_writes() {
    let transport = replay(UNKNOWN);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("not recognised", |s| {
            s.firmware == Reading::Error(ReadError::ModelNotRecognised)
        })
        .await;
    h.at(1_000).await;
    let ticket = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(true)));
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::NotSupported {
            reason: "this device's model is not recognised"
        })
    );
    h.at(2_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn eq_band_needs_bands_read_on_this_link() {
    // the equaliser reply has the wrong length: the bands are an InvalidValue, so a band cannot be
    // built on them (the other four gains would be guessed)
    let text = with_reply(MOMENTUM4, 0x1102, &frame(0x1102, &[0, 1]));
    assert_eq!(
        refused(
            &text,
            SennheiserSetting::EqBand {
                index: 0,
                gain_tenths: 10
            }
        )
        .await,
        ApiError::StateUnknown {
            feature: "equalizer"
        }
    );
}

#[tokio::test(start_paused = true)]
async fn link_drop_while_pending_is_not_confirmed() {
    let text = script(MOMENTUM4, &[line(1_000, "out", SET_ANC, &[0])]);
    let transport = replay(&text).disconnect_at(1_100);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    h.at(1_000).await;
    let ticket = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(false)));
    assert_eq!(
        answer(&ticket).await,
        Ok(dc_api::WriteOutcome::NotConfirmed)
    );
    let s = h
        .first("stale", |s| {
            s.sennheiser.as_ref().is_some_and(|r| {
                matches!(
                    r.anc,
                    Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    }
                )
            })
        })
        .await;
    // never shown as the requested value: the last confirmed one, stale
    assert!(matches!(
        s.sennheiser.unwrap().anc.value(),
        Some(WriteState::NotConfirmed {
            requested: false,
            last_confirmed: true
        })
    ));
}

/// The init's reads of the Momentum Wireless 4 as (out line, reply line) pairs without their
/// times: what one refresh sends and the device answers.
fn refresh_pairs() -> Vec<(String, String)> {
    let start_at = MOMENTUM4
        .lines()
        .position(|l| l.ends_with("out ff 03 00 00 04 95 12 02"))
        .unwrap();
    let rest = |l: &str| l.split_once(' ').unwrap().1.to_owned();
    MOMENTUM4
        .lines()
        .skip(start_at)
        .take_while(|l| !l.starts_with("400 "))
        .collect::<Vec<_>>()
        .chunks(2)
        .map(|pair| (rest(pair.first().unwrap()), rest(pair.last().unwrap())))
        .collect()
}

/// One refresh at `at` ms: every read goes out 20 ms apart and is answered 10 ms later, except
/// the noise-cancelling read, which is answered `anc_reply` (an `in` line) or never.
fn refresh_lines(at: u32, anc_reply: Option<&str>) -> Vec<String> {
    let mut lines = Vec::new();
    for (i, (out, reply)) in refresh_pairs().iter().enumerate() {
        let t = at + u32::try_from(i).unwrap() * 20;
        lines.push(format!("{t} {out}"));
        if out.ends_with("1a 05") {
            if let Some(late) = anc_reply {
                lines.push(format!("{} in {late}", t + 10));
            }
        } else {
            lines.push(format!("{} {reply}", t + 10));
        }
    }
    lines
}

/// Runs `extra` after the init, refreshes at each of `refreshes`, asks `anc off` at `set_at` and
/// returns the write's answer with the replay's mismatches.
async fn anc_off_after(
    extra: Vec<String>,
    refreshes: &[u32],
    set_at: u64,
) -> (Result<dc_api::WriteOutcome, ApiError>, Vec<String>) {
    let text = script(MOMENTUM4, &extra);
    let transport = replay(&text);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    for &at in refreshes {
        h.at(u64::from(at)).await;
        let _ = h.manager().refresh(&s.id);
    }
    h.at(set_at).await;
    let ticket = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(false)));
    let outcome = answer(&ticket).await;
    h.at(30_000).await;
    (outcome, transport.mismatches())
}

/// The refresh at `at` ms split after its noise-cancelling read: that read and what came before
/// it, then the reads after it.
fn refresh_split_at_anc(at: u32) -> (Vec<String>, Vec<String>) {
    let all = refresh_lines(at, None);
    let anc_out = all
        .iter()
        .position(|l| l.contains(" out ") && l.ends_with("1a 05"))
        .unwrap();
    let (head, tail) = all.split_at(anc_out + 1);
    (head.to_vec(), tail.to_vec())
}

#[tokio::test(start_paused = true)]
async fn replies_owed_to_earlier_reads_never_decide_a_write() {
    // Replies carry no request id and come back in order. Two anc reads are owed (sent at about
    // 1.1 s and 3.1 s, never answered in time) when the write is asked for. It is not held: the
    // SET goes out at once. The two late replies both say "on", the state before the SET; each
    // pays off one owed read and neither is the effect of the write. The third reply, to the
    // read-back, decides: off, Confirmed.
    // derived-upstream: senhBudsSocket.js:86-111 (reply = request | 0x0100, no request id), c7d169b;
    // the pay-off per reply is our rule (cross-brand ruling, exec-brief 2026-12-01)
    let mut extra = refresh_lines(1_000, None);
    let (head, tail) = refresh_split_at_anc(3_000);
    extra.extend(head);
    extra.extend([
        line(3_400, "out", SET_ANC, &[0]),
        line(3_500, "in", 0x1b05, &[1]),
        line(3_600, "in", 0x1b05, &[1]),
        line(3_700, "in", 0x1b04, &[]),
        line(3_710, "out", GET_ANC, &[]),
        line(3_800, "in", 0x1b05, &[0]),
    ]);
    extra.extend(tail);
    let (outcome, mismatches) = anc_off_after(extra, &[1_000, 3_000], 3_100).await;
    assert_eq!(mismatches, Vec::<String>::new());
    assert_eq!(outcome, Ok(dc_api::WriteOutcome::Confirmed));
}

#[tokio::test(start_paused = true)]
async fn a_dropped_read_costs_the_writes_inside_30_s_and_the_next_is_confirmed() {
    // The device never answers the anc read of the refresh at 1 s (a dropped reply). A write
    // inside 30 s of that read's wait running out goes out, is acknowledged and read back, but the
    // one reply that comes pays off the dropped read, so nothing decides it: its 5 s run out,
    // NotConfirmed. Without request ids a dropped reply cannot be told from a late one, so an
    // owed reply is forgotten 30 s after its wait; a write after that starts clean and its
    // read-back reply decides: Confirmed. Owed replies never refuse a write.
    // derived-upstream: senhBudsSocket.js:86-111 (no request id on replies), c7d169b; the 30 s
    // is our rule (cross-brand amendment 2, exec-brief 2026-12-01)
    let mut extra = refresh_lines(1_000, None);
    extra.extend([
        line(2_000, "out", SET_ANC, &[0]),
        line(2_010, "in", 0x1b04, &[]),
        line(2_020, "out", GET_ANC, &[]),
        line(2_030, "in", 0x1b05, &[0]),
        line(20_000, "out", SET_ANC, &[1]),
        line(20_010, "in", 0x1b04, &[]),
        line(20_020, "out", GET_ANC, &[]),
        line(20_030, "in", 0x1b05, &[1]),
        line(40_000, "out", SET_ANC, &[1]),
        line(40_010, "in", 0x1b04, &[]),
        line(40_020, "out", GET_ANC, &[]),
        line(40_030, "in", 0x1b05, &[1]),
        line(60_000, "out", SET_ANC, &[0]),
        line(60_010, "in", 0x1b04, &[]),
        line(60_020, "out", GET_ANC, &[]),
        line(60_030, "in", 0x1b05, &[0]),
    ]);
    let transport = replay(&script(MOMENTUM4, &extra));
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    h.at(1_000).await;
    let _ = h.manager().refresh(&s.id);
    h.at(2_000).await;
    let first = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(false)));
    assert_eq!(answer(&first).await, Ok(dc_api::WriteOutcome::NotConfirmed));
    // a write 18 s later is still inside the debt of the dropped read: the debt does not move
    // forward to the read-back of the write before it (amendment 3), but it is not yet forgotten
    h.at(20_000).await;
    let middle = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(true)));
    assert_eq!(
        answer(&middle).await,
        Ok(dc_api::WriteOutcome::NotConfirmed)
    );
    h.at(40_000).await;
    let second = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(true)));
    // amendment 3b: the read-back of the write at 20 s was forgotten at 36.1 s, before its
    // natural 55.0 s, so this write is quarantined (it was Confirmed under amendment 3)
    assert_eq!(
        answer(&second).await,
        Ok(dc_api::WriteOutcome::NotConfirmed)
    );
    h.at(60_000).await;
    let third = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(false)));
    assert_eq!(answer(&third).await, Ok(dc_api::WriteOutcome::Confirmed));
    h.at(80_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_equal_to_the_target_does_not_confirm_a_refused_write() {
    // The anc read of 2.2 s is never answered within its 5 s, so it no longer holds the write,
    // but it is still owed. Its late reply (anc off, equal to the target) arrives after the SET
    // went out; the device then refuses the SET. The reply pays off the old read and is not the
    // write's effect: the answer is NotConfirmed.
    // derived-upstream: senhBudsSocket.js:86-111 (error reply = request | 0x0180), c7d169b
    let mut extra = refresh_lines(1_000, None);
    extra.extend([
        line(8_000, "out", SET_ANC, &[0]),
        line(8_005, "in", 0x1b05, &[0]),
        line(8_010, "in", 0x1b84, &[]),
    ]);
    let (outcome, mismatches) = anc_off_after(extra, &[1_000], 8_000).await;
    assert_eq!(outcome, Ok(dc_api::WriteOutcome::NotConfirmed));
    assert_eq!(mismatches, Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_with_the_old_value_is_not_the_effect_of_the_write() {
    // As above, but the late reply says "on" and the SET is then acknowledged and read back as
    // "off": the old reply neither ends the write NotConfirmed nor shows "on" as current.
    let mut extra = refresh_lines(1_000, None);
    extra.extend([
        line(8_000, "out", SET_ANC, &[0]),
        line(8_005, "in", 0x1b05, &[1]),
        line(8_010, "in", 0x1b04, &[]),
        line(8_020, "out", GET_ANC, &[]),
        line(8_030, "in", 0x1b05, &[0]),
    ]);
    let (outcome, mismatches) = anc_off_after(extra, &[1_000], 8_000).await;
    assert_eq!(outcome, Ok(dc_api::WriteOutcome::Confirmed));
    assert_eq!(mismatches, Vec::<String>::new());
}

/// One thing the app does in a scripted run.
#[derive(Clone, Copy)]
enum Do {
    /// A refresh at this time (ms); its noise-cancelling read is answered "on".
    Refresh(u32),
    /// A write of noise cancelling at this time (ms), answered at once and read back as asked.
    Write(u32, bool),
}

/// The lines the device sees for a write at `at` ms that it acknowledges and reads back as `on`.
fn write_lines(at: u32, on: bool) -> Vec<String> {
    vec![
        line(at, "out", SET_ANC, &[u8::from(on)]),
        line(at + 10, "in", 0x1b04, &[]),
        line(at + 20, "out", GET_ANC, &[]),
        line(at + 30, "in", 0x1b05, &[u8::from(on)]),
    ]
}

/// Drops the noise-cancelling read of a refresh at 1 s, then does `events` in order (a refresh
/// is answered, a write is acknowledged and read back). Returns each write's answer and the
/// replay's mismatches.
async fn after_a_drop(events: &[Do]) -> (Vec<Result<dc_api::WriteOutcome, ApiError>>, Vec<String>) {
    let mut extra = refresh_lines(1_000, None);
    let on = frame(0x1b05, &[1]);
    for event in events {
        match *event {
            Do::Refresh(at) => extra.extend(refresh_lines(at, Some(&on))),
            Do::Write(at, value) => extra.extend(write_lines(at, value)),
        }
    }
    extra.sort_by_key(|l| l.split(' ').next().unwrap().parse::<u32>().unwrap());
    let transport = replay(&script(MOMENTUM4, &extra));
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    h.at(1_000).await;
    let _ = h.manager().refresh(&s.id);
    let mut outcomes = Vec::new();
    let mut last = 1_000;
    for event in events {
        match *event {
            Do::Refresh(at) => {
                h.at(u64::from(at)).await;
                let _ = h.manager().refresh(&s.id);
                last = at;
            }
            Do::Write(at, value) => {
                h.at(u64::from(at)).await;
                let ticket = h
                    .manager()
                    .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(value)));
                outcomes.push(answer(&ticket).await);
                last = at;
            }
        }
    }
    h.at(u64::from(last) + 30_000).await;
    (outcomes, transport.mismatches())
}

const CONFIRMED: Result<dc_api::WriteOutcome, ApiError> = Ok(dc_api::WriteOutcome::Confirmed);
const NOT_CONFIRMED: Result<dc_api::WriteOutcome, ApiError> =
    Ok(dc_api::WriteOutcome::NotConfirmed);

// derived-upstream for the three tests below: senhBudsSocket.js:86-111 (no request id on
// replies), c7d169b; the forgetting and the clock are our rule (cross-brand amendments 2 and 3,
// exec-brief 2026-12-01). The anc read of the refresh at 1 s is sent at 1.1 s, its 5 s wait ends
// at 6.1 s, so it is forgotten at 36.1 s.

#[tokio::test(start_paused = true)]
async fn after_a_drop_the_write_at_40_s_is_quarantined_by_the_ghost_and_one_at_80_s_is_confirmed() {
    // Amendment 3 alone confirmed the write at 40 s. Under amendment 3b the read-back of the
    // write at 10 s inherited the dropped read's clock and was forgotten at 36.1 s, before its
    // natural 45.0 s: a ghost until then, so the write at 40 s is NotConfirmed; the one at 80 s
    // is Confirmed.
    let (outcomes, mismatches) = after_a_drop(&[
        Do::Write(10_000, false),
        Do::Write(40_000, true),
        Do::Write(80_000, false),
    ])
    .await;
    assert_eq!(mismatches, Vec::<String>::new());
    assert_eq!(outcomes, [NOT_CONFIRMED, NOT_CONFIRMED, CONFIRMED]);
}

#[tokio::test(start_paused = true)]
async fn after_a_drop_refreshing_every_20_s_does_not_keep_the_debt_alive() {
    let (outcomes, mismatches) = after_a_drop(&[
        Do::Refresh(21_000),
        Do::Refresh(41_000),
        Do::Write(42_000, false),
        Do::Write(60_000, true),
    ])
    .await;
    assert_eq!(mismatches, Vec::<String>::new());
    // amendment 3b: the read of 21 s inherited the dropped read's clock and was forgotten at
    // 36.1 s, before its natural 56.0 s, so the write at 42 s is quarantined; the one at 60 s
    // is Confirmed
    assert_eq!(outcomes, [NOT_CONFIRMED, CONFIRMED]);
}

#[tokio::test(start_paused = true)]
async fn after_a_drop_writes_every_25_s_heal_once_the_ghost_lapses() {
    // writes at 10 s and 35 s are inside the debt (forgotten at 36.1 s) and end NotConfirmed;
    // amendment 3b: the read-back of the write at 35 s was forgotten at 36.1 s, before its
    // natural 70.0 s, so the write at 60 s is quarantined too; the one at 85 s is Confirmed
    let (outcomes, mismatches) = after_a_drop(&[
        Do::Write(10_000, false),
        Do::Write(35_000, true),
        Do::Write(60_000, false),
        Do::Write(85_000, true),
    ])
    .await;
    assert_eq!(mismatches, Vec::<String>::new());
    assert_eq!(
        outcomes,
        [NOT_CONFIRMED, NOT_CONFIRMED, NOT_CONFIRMED, CONFIRMED]
    );
}

#[tokio::test(start_paused = true)]
async fn a_reply_restored_before_the_set_goes_out_is_not_the_effect_of_the_write() {
    // The write is asked for while the anc read of a refresh is in flight, so the SET waits for
    // it. A notification and then that read's reply (both "on") come before the SET goes out:
    // they cannot be its effect, so the write goes back to pending and the SET follows. The
    // read-back says "off": Confirmed.
    // derived-upstream: senhBudsSocket.js:86-111 (no request id on replies), c7d169b; the
    // restore is our rule (rule A3: only the device's report after the SET confirms)
    let (head, tail) = refresh_split_at_anc(1_000);
    let anc_out_at: u32 = head
        .last()
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let mut extra = head;
    extra.extend([
        line(anc_out_at + 100, "in", 0x1a85, &[1]),
        line(anc_out_at + 150, "in", 0x1b05, &[1]),
        line(anc_out_at + 160, "out", SET_ANC, &[0]),
        line(anc_out_at + 170, "in", 0x1b04, &[]),
        line(anc_out_at + 180, "out", GET_ANC, &[]),
        line(anc_out_at + 190, "in", 0x1b05, &[0]),
    ]);
    extra.extend(tail);
    let (outcome, mismatches) = anc_off_after(extra, &[1_000], u64::from(anc_out_at) + 50).await;
    assert_eq!(mismatches, Vec::<String>::new());
    assert_eq!(outcome, CONFIRMED);
}

#[tokio::test(start_paused = true)]
async fn an_error_reply_that_pays_off_an_old_read_does_not_refuse_the_write() {
    // The anc read at 1 s is never answered. At 8 s the write goes out; the device's late error
    // reply to that old read (`0x1b85`, the GET's error, not the SET's `0x1b84`) arrives after
    // the SET. It pays off the old read and says nothing about the write; the SET is then
    // acknowledged and read back "off": Confirmed.
    // derived-upstream: senhBudsSocket.js:86-111 (error reply = request | 0x0180), c7d169b
    let mut extra = refresh_lines(1_000, None);
    extra.extend([
        line(8_000, "out", SET_ANC, &[0]),
        line(8_005, "in", 0x1b85, &[]),
        line(8_010, "in", 0x1b04, &[]),
        line(8_020, "out", GET_ANC, &[]),
        line(8_030, "in", 0x1b05, &[0]),
    ]);
    let (outcome, mismatches) = anc_off_after(extra, &[1_000], 8_000).await;
    assert_eq!(mismatches, Vec::<String>::new());
    assert_eq!(outcome, CONFIRMED);
}

/// The anc reads of refreshes at 1 s and 20 s, the first answered "on" 20 s late (at 21 s): it
/// pays off its own read, and the read of 20 s inherits its forget time (36.1 s). That read is
/// forgotten by 37 s while its own reply is still coming. `rest` follows, then a write "off" at
/// 37 s.
async fn forgotten_read_then_write(rest: Vec<String>) -> Result<dc_api::WriteOutcome, ApiError> {
    forgotten_read_then_write_at(37_000, rest).await
}

/// As [`forgotten_read_then_write`], the write asked for at `at` ms (the SET goes out then).
async fn forgotten_read_then_write_at(
    at: u32,
    rest: Vec<String>,
) -> Result<dc_api::WriteOutcome, ApiError> {
    let mut extra = refresh_lines(1_000, None);
    extra.extend(refresh_lines(20_000, None));
    extra.push(line(21_000, "in", 0x1b05, &[1]));
    extra.push(line(at, "out", SET_ANC, &[0]));
    extra.extend(rest);
    let (outcome, mismatches) = anc_off_after(extra, &[1_000, 20_000], u64::from(at)).await;
    assert_eq!(mismatches, Vec::<String>::new());
    outcome
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_to_a_forgotten_read_does_not_confirm_a_refused_write() {
    // G4. The late reply (anc off, equal to the target) pays off no owed read, so it is an old
    // answer; the device then refuses the SET with 0x1b84: NotConfirmed.
    // derived-upstream: senhBudsSocket.js:86-111 (no request id on replies; error reply =
    // request | 0x0180), c7d169b; the rule is ours (cross-brand amendment 3a, exec-brief
    // 2026-12-01)
    let outcome = forgotten_read_then_write(vec![
        line(37_005, "in", 0x1b05, &[0]),
        line(37_010, "in", 0x1b84, &[]),
    ])
    .await;
    assert_eq!(outcome, NOT_CONFIRMED);
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_to_a_forgotten_read_with_the_old_value_inside_a_ghost_is_not_confirmed() {
    // G5, the mirror of G4. The late reply says "on", the state before the SET; the device then
    // applies the SET and the read-back says "off": Confirmed.
    // derived-upstream: as G4
    let outcome = forgotten_read_then_write(vec![
        line(37_005, "in", 0x1b05, &[1]),
        line(37_010, "in", 0x1b04, &[]),
        line(37_020, "out", GET_ANC, &[]),
        line(37_030, "in", 0x1b05, &[0]),
    ])
    .await;
    // amendment 3b: the read of 20 s was forgotten at 36.1 s, before its natural 55.0 s: a ghost
    // is live, so the write is quarantined (it was Confirmed under amendment 3a)
    assert_eq!(outcome, NOT_CONFIRMED);
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_with_the_old_value_after_the_ghost_lapses_is_confirmed() {
    // G5 once the ghost has lapsed (the write at 56 s; the ghost ended at 55.0 s): the late reply
    // says "on", the device applies the write and the read-back says "off": Confirmed.
    // derived-upstream: as G4
    let outcome = forgotten_read_then_write_at(
        56_000,
        vec![
            line(56_005, "in", 0x1b05, &[1]),
            line(56_010, "in", 0x1b04, &[]),
            line(56_020, "out", GET_ANC, &[]),
            line(56_030, "in", 0x1b05, &[0]),
        ],
    )
    .await;
    assert_eq!(outcome, CONFIRMED);
}

#[tokio::test(start_paused = true)]
async fn an_old_error_reply_after_the_read_back_went_out_does_not_refuse_the_write() {
    // The anc read at 1 s is never answered. The write goes out at 8 s, is acknowledged, and
    // the read-back GET is out when the device's late error reply to the old read (0x1b85)
    // arrives. It pays off the old read, so it must not end the write as refused; the
    // read-back's own reply, "off", confirms it.
    // derived-upstream: senhBudsSocket.js:86-111 (error reply = request | 0x0180), c7d169b
    let mut extra = refresh_lines(1_000, None);
    extra.extend([
        line(8_000, "out", SET_ANC, &[0]),
        line(8_010, "in", 0x1b04, &[]),
        line(8_020, "out", GET_ANC, &[]),
        line(8_025, "in", 0x1b85, &[]),
        line(8_030, "in", 0x1b05, &[0]),
    ]);
    let (outcome, mismatches) = anc_off_after(extra, &[1_000], 8_000).await;
    assert_eq!(mismatches, Vec::<String>::new());
    assert_eq!(outcome, CONFIRMED);
}

#[tokio::test(start_paused = true)]
async fn a_slow_late_reply_after_the_read_back_went_out_does_not_confirm_a_refused_write() {
    // G6 (ruling 3b-all). As G4, but the late reply to the forgotten read comes in order after
    // the write's own read-back GET went out (the SET was not answered within PACE, so the GET
    // follows at 37.25 s) and pays off the read-back's entry. It equals the target, and the
    // device then refuses the SET: NotConfirmed, because a forgotten read left a ghost.
    // derived-upstream: senhBudsSocket.js:86-111 (no request id on replies; error reply =
    // request | 0x0180), c7d169b; the rule is ours (cross-brand amendment 3b, exec-brief
    // 2026-12-01)
    let outcome = forgotten_read_then_write(vec![
        line(37_250, "out", GET_ANC, &[]),
        line(37_300, "in", 0x1b05, &[0]),
        line(37_310, "in", 0x1b84, &[]),
    ])
    .await;
    assert_eq!(outcome, NOT_CONFIRMED);
}

#[tokio::test(start_paused = true)]
async fn after_a_drop_writes_every_15_s_from_35_s_heal_when_the_ghost_lapses() {
    // The anc read of 1 s is dropped. The write at 35 s pays it off with its read-back reply, and
    // the read-back's own entry inherits its clock (36.1 s) and is forgotten early, so it leaves
    // a ghost until its natural forget time (35 s after it was sent, about 70 s). While the
    // ghost is live no reply confirms a write; the write at 80 s is Confirmed (ruling 3b-c: the
    // quarantined replies are paid off, no new debt, no new ghost).
    // derived-upstream: senhBudsSocket.js:86-111 (no request id on replies), c7d169b; the rule
    // is ours (cross-brand amendment 3b and ruling 3b-c, exec-brief 2026-12-01)
    let (outcomes, mismatches) = after_a_drop(&[
        Do::Write(35_000, false),
        Do::Write(50_000, true),
        Do::Write(65_000, false),
        Do::Write(80_000, true),
    ])
    .await;
    assert_eq!(mismatches, Vec::<String>::new());
    assert_eq!(
        outcomes,
        [NOT_CONFIRMED, NOT_CONFIRMED, NOT_CONFIRMED, CONFIRMED]
    );
}

#[tokio::test(start_paused = true)]
async fn a_quarantined_write_that_timed_out_leaves_a_short_ghost_of_its_own() {
    // Ruling 3b-d. The read of 20 s is forgotten at 36.1 s: a ghost until 55.0 s. The write
    // "off" at 54 s is inside it. The ghost's late reply (off) arrives at 54.03 s and is
    // quarantined (it pays off the write's read-back entry, so the write owes no debt); the
    // write times out at 59 s. Its own reply then arrives slightly late, 4 s past that, at 63 s,
    // during a retry of the same write at 62 s that the device refuses (a reply more than 5 s
    // past the window is the accepted residual of ruling 3b-d: it needs two late replies in a
    // row). It must not decide the
    // retry: NotConfirmed.
    // derived-upstream: senhBudsSocket.js:86-111 (no request id on replies; error reply =
    // request | 0x0180), c7d169b; the rule is ours (cross-brand ruling 3b-d, exec-brief
    // 2026-12-01)
    let mut extra = refresh_lines(1_000, None);
    extra.extend(refresh_lines(20_000, None));
    extra.extend([
        line(21_000, "in", 0x1b05, &[1]),
        line(54_000, "out", SET_ANC, &[0]),
        line(54_010, "in", 0x1b04, &[]),
        line(54_020, "out", GET_ANC, &[]),
        line(54_030, "in", 0x1b05, &[0]),
        line(62_000, "out", SET_ANC, &[0]),
        line(62_250, "out", GET_ANC, &[]),
        line(63_000, "in", 0x1b05, &[0]),
        line(63_010, "in", 0x1b84, &[]),
    ]);
    let transport = replay(&script(MOMENTUM4, &extra));
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    for at in [1_000, 20_000] {
        h.at(at).await;
        let _ = h.manager().refresh(&s.id);
    }
    let mut outcomes = Vec::new();
    for at in [54_000, 62_000] {
        h.at(at).await;
        let ticket = h
            .manager()
            .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(false)));
        outcomes.push(answer(&ticket).await);
    }
    h.at(80_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert_eq!(outcomes, [NOT_CONFIRMED, NOT_CONFIRMED]);
}

/// Writes every `step` ms from 35 s after a drop, each applied and read back as asked: the time
/// of the first Confirmed answer, if any, with the replay's mismatches.
async fn first_confirmed_with_writes_every(step: u32) -> (Option<u32>, Vec<String>) {
    let times: Vec<u32> = (0..)
        .map(|k| 35_000 + k * step)
        .take_while(|t| *t <= 110_000)
        .collect();
    let events: Vec<Do> = times
        .iter()
        .enumerate()
        .map(|(k, &t)| Do::Write(t, k % 2 == 1))
        .collect();
    let (outcomes, mismatches) = after_a_drop(&events).await;
    let first = outcomes
        .iter()
        .position(|o| *o == CONFIRMED)
        .and_then(|k| times.get(k).copied());
    (first, mismatches)
}

#[tokio::test(start_paused = true)]
async fn after_a_drop_writes_retried_every_8_s_still_heal() {
    // Ruling 3b-e: the short ghost of a quarantined write does not chain. The anc read of 1 s is
    // dropped; writes every 8 s from 35 s are each applied and read back. A write held only by
    // another write's short ghost leaves none, so one is Confirmed within about 85 s of the drop.
    // derived-upstream: senhBudsSocket.js:86-111 (no request id on replies), c7d169b; the rule is
    // ours (cross-brand rulings 3b-c to 3b-e, exec-brief 2026-12-01)
    let (first, mismatches) = first_confirmed_with_writes_every(8_000).await;
    assert_eq!(mismatches, Vec::<String>::new());
    assert!(first.is_some_and(|t| t <= 85_000), "{first:?}");
}

#[tokio::test(start_paused = true)]
async fn after_a_drop_writes_retried_every_6_s_still_heal() {
    // As above with writes every 6 s.
    // derived-upstream: as above
    let (first, mismatches) = first_confirmed_with_writes_every(6_000).await;
    assert_eq!(mismatches, Vec::<String>::new());
    assert!(first.is_some_and(|t| t <= 85_000), "{first:?}");
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_equal_to_the_target_before_an_old_read_back_is_not_confirmed_inside_a_ghost()
{
    // G4's second refusal form (the read-back reports the old value), in order: the forgotten
    // read's late reply "off" (equal to the target) arrives after the read-back GET went out and
    // pays off its entry; the read-back's own reply, "on", the old value, follows. Inside the
    // ghost the late reply cannot decide: NotConfirmed.
    // derived-upstream: senhBudsSocket.js:86-111 (no request id on replies), c7d169b; the rule
    // is ours (cross-brand amendment 3b)
    let outcome = forgotten_read_then_write(vec![
        line(37_010, "in", 0x1b04, &[]),
        line(37_020, "out", GET_ANC, &[]),
        line(37_030, "in", 0x1b05, &[0]),
        line(37_040, "in", 0x1b05, &[1]),
    ])
    .await;
    assert_eq!(outcome, NOT_CONFIRMED);
}

#[tokio::test(start_paused = true)]
async fn an_entry_dropped_by_the_cap_leaves_a_ghost() {
    // The 64-entry cap forgets the oldest owed read before its natural time: a ghost until then
    // (amendment 3b, the cap path). Four refreshes answer only the anc read, so the others stay
    // owed and the fourth overflows the cap at about 19 s. The write at 25 s is inside the
    // ghost (until about 36 s): NotConfirmed though its reply says "off"; the write at 45 s,
    // after the ghost lapsed, is Confirmed.
    // derived-upstream: senhBudsSocket.js:86-111 (no request id on replies), c7d169b; the cap
    // and the rule are ours (cross-brand amendment 3b)
    let on = frame(0x1b05, &[1]);
    let mut extra = Vec::new();
    for at in [1_000, 7_000, 13_000, 19_000] {
        extra.extend(
            refresh_lines(at, Some(&on))
                .into_iter()
                .filter(|l| !l.contains(" in ") || l.ends_with(&on)),
        );
    }
    extra.extend(write_lines(25_000, false));
    extra.extend(write_lines(45_000, true));
    extra.sort_by_key(|l| l.split(' ').next().unwrap().parse::<u32>().unwrap());
    let transport = replay(&script(MOMENTUM4, &extra));
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    for at in [1_000, 7_000, 13_000, 19_000] {
        h.at(at).await;
        let _ = h.manager().refresh(&s.id);
    }
    let mut outcomes = Vec::new();
    for (at, on) in [(25_000, false), (45_000, true)] {
        h.at(at).await;
        let ticket = h
            .manager()
            .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(on)));
        outcomes.push(answer(&ticket).await);
    }
    h.at(60_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert_eq!(outcomes, [NOT_CONFIRMED, CONFIRMED]);
}
