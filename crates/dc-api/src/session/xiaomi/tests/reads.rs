//! Reads: the handshake, identification and every reading of the init, over the derived fixtures.

use dc_core::{DeviceClass, Freshness, LinkState, Part, ReadError, Reading};
use dc_protocol::xiaomi::models::{
    GestureAction as A, GestureKind as K, NoiseMode, SpatialScene, TransparencyLevel, XiaomiEq,
};

use super::*;
use crate::xiaomi_snapshot::{
    ModeStrength, SidePair, Spatial, XiaomiNoise, XiaomiNoiseCycle, XiaomiReadings,
};

const NO_REPLY: ReadError = ReadError::NoReply;

fn pair<T: Copy>(left: T, right: T) -> SidePair<T> {
    SidePair { left, right }
}

fn reason<T>(r: &Reading<T>) -> Option<&str> {
    match r {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

fn want<T>() -> Reading<T> {
    Reading::Error(ReadError::InvalidValue {
        what: "handshake reply",
        raw: 0,
    })
}

fn x(s: &DeviceSnapshot) -> &XiaomiReadings {
    s.xiaomi.as_ref().unwrap()
}

fn check_settings(x: &XiaomiReadings) {
    // (type, left, right) per kind; the 6 Pro's tables: single/triple 08 none, 01 play-pause,
    // 03 skip-forward; hold 06 noise control, 08 voice assistant; swipe 0b change volume, 00 none
    assert_eq!(
        x.gestures,
        confirmed(
            vec![
                (K::Single, pair(A::NoAction, A::PlayPause)),
                (K::Double, pair(A::PlayPause, A::PlayPause)),
                (K::Triple, pair(A::SkipForward, A::SkipForward)),
                (K::Hold, pair(A::NoiseControl, A::VoiceAssistant)),
                (K::Swipe, pair(A::ChangeVolume, A::NoAction)),
            ],
            snapshot_at(80)
        )
    );
    assert_eq!(x.auto_answer, confirmed(true, snapshot_at(90)));
    assert_eq!(x.dual_connection, confirmed(false, snapshot_at(100)));
    assert_eq!(x.eq_preset, confirmed(XiaomiEq::Bass, snapshot_at(110)));
    // bit 0 off, bit 1 transparency, bit 2 noise cancelling: 07 all three, 05 off and NC
    assert_eq!(
        x.noise_cycle,
        confirmed(
            pair(
                XiaomiNoiseCycle {
                    off: true,
                    transparency: true,
                    noise_cancelling: true
                },
                XiaomiNoiseCycle {
                    off: true,
                    transparency: false,
                    noise_cancelling: true
                }
            ),
            snapshot_at(120)
        )
    );
    assert_eq!(x.adaptive_nc, confirmed(false, snapshot_at(140)));
    assert_eq!(x.adaptive_sound, confirmed(true, snapshot_at(150)));
    assert_eq!(x.low_latency, confirmed(false, snapshot_at(160)));
    // 1d = 0b is on with head tracking; 36 `01 02` is the Music scene
    assert_eq!(
        x.immersive,
        confirmed(Spatial::OnWithHeadTracking, snapshot_at(170))
    );
    assert_eq!(
        x.spatial_scene,
        confirmed(SpatialScene::Music, snapshot_at(180))
    );
}

// derived-upstream: redmiBudsSocket.js _parseVidPID :419-420, _parseBatteryInfo :366-392,
// _parseFirmware :398, _parseNoiseControl :658-682, _parseGestures :931-990, the config parsers
// :566-640 and _parseSpatialAudioState :890-897, c7d169b. The bytes are the fixture's synthetic
// inputs; the meanings are the parsers'.
#[tokio::test(start_paused = true)]
async fn six_pro_init_reads_every_value() {
    let mut h = start(SIX_PRO, None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Redmi Buds 6 Pro"));
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    // battery byte 50 = 80%, c6 = 70% with the charging bit, 64 = 100%
    assert_eq!(
        s.battery,
        parts_value(
            Reading::Value {
                value: battery(80, false),
                freshness: snapshot_at(60)
            },
            Reading::Value {
                value: battery(70, true),
                freshness: snapshot_at(60)
            },
            Reading::Value {
                value: battery(100, false),
                freshness: snapshot_at(60)
            },
        )
    );
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.3.4".to_owned(),
            freshness: snapshot_at(60)
        }
    );
    let x = x(&s);
    // 01 = noise cancelling, level 0a of 0..=20
    assert_eq!(
        x.noise_control,
        confirmed(
            XiaomiNoise {
                mode: NoiseMode::NoiseCancelling,
                strength: ModeStrength::NcLevel(10)
            },
            snapshot_at(130)
        )
    );
    check_settings(x);
    // gains 00 01 02 03 81 82 83 06 86 00 on the wire: negative is 128 - gain
    assert_eq!(
        x.custom_eq,
        confirmed([0, 1, 2, 3, -1, -2, -3, 6, -6, 0], snapshot_at(190))
    );
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: redmiBudsSocket.js REPORT_STATUS :209-215, _decodeDeviceUpdate and
// _decodeNotifyConfig :528-560, `_allowStatusNotifyConfigRsp` :92-95, c7d169b: a report and a
// notify are applied at once (`Live`) and answered with an empty response once init is done.
#[tokio::test(start_paused = true)]
async fn six_pro_report_push_is_live() {
    let mut h = start(SIX_PRO, None).await;
    h.init_done().await;
    let s = h
        .until("the report", |s| {
            matches!(
                part_battery(s, Part::Left),
                Some(Reading::Value {
                    freshness: Freshness::Live { .. },
                    ..
                })
            )
        })
        .await;
    // 4b = 75%, e4 = 100% with the charging bit
    assert_eq!(
        s.battery,
        parts_value(
            Reading::Value {
                value: battery(75, false),
                freshness: live_at(290)
            },
            Reading::Value {
                value: battery(75, false),
                freshness: live_at(290)
            },
            Reading::Value {
                value: battery(100, true),
                freshness: live_at(290)
            },
        )
    );
    // in_ear stays unanswered past the second the init gives, then the notify delivers it
    h.until("no reply", |s| x(s).in_ear == Reading::Error(NO_REPLY))
        .await;
    let s = h
        .until("the notify", |s| {
            matches!(x(s).in_ear, Reading::Value { .. })
        })
        .await;
    // byte 0c: bit 3 left, bit 2 right
    assert_eq!(
        x(&s).in_ear,
        Reading::Value {
            value: pair(true, true),
            freshness: live_at(1390)
        }
    );
    // the two acknowledgements are `out` lines of the fixture: any other write is a mismatch
    h.at(1400).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: deviceConfigs/RedmiBuds3Pro.js (noiseCancellationStrength, transparency,
// no EQ, no adaptive NC, no immersive sound), c7d169b.
#[tokio::test(start_paused = true)]
async fn three_pro_named_strength() {
    let mut h = start(THREE_PRO, None).await;
    // the auto answer GET is never answered: one second after the last GET it is "no reply"
    let s = h
        .until("no reply", |s| x(s).auto_answer == Reading::Error(NO_REPLY))
        .await;
    assert_eq!(s.model, Some("Redmi Buds 3 Pro"));
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    // `5a 5a ff`: both buds 90%, the case is not reported (ff)
    assert_eq!(
        s.battery,
        parts_value(
            Reading::Value {
                value: battery(90, false),
                freshness: snapshot_at(60)
            },
            Reading::Value {
                value: battery(90, false),
                freshness: snapshot_at(60)
            },
            Reading::Error(ReadError::NotReported),
        )
    );
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "2.1.0.3".to_owned(),
            freshness: snapshot_at(60)
        }
    );
    let x = x(&s);
    // ANC reply `02 01`: transparency, strength 01 is voice in the 3 Pro's two-entry table
    assert_eq!(
        x.noise_control,
        confirmed(
            XiaomiNoise {
                mode: NoiseMode::Transparency,
                strength: ModeStrength::Transparency(TransparencyLevel::Voice)
            },
            snapshot_at(110)
        )
    );
    // the 3 Pro has double, triple and hold; (type, left, right): 01 01 02, 02 03 04, 03 06 08
    assert_eq!(
        x.gestures,
        confirmed(
            vec![
                (K::Double, pair(A::PlayPause, A::SkipBack)),
                (K::Triple, pair(A::SkipForward, A::VolumeUp)),
                (K::Hold, pair(A::NoiseControl, A::VoiceAssistant)),
            ],
            snapshot_at(80)
        )
    );
    assert_eq!(x.dual_connection, confirmed(true, snapshot_at(90)));
    // 06 06: transparency and noise cancelling on both
    let tr_nc = XiaomiNoiseCycle {
        off: false,
        transparency: true,
        noise_cancelling: true,
    };
    assert_eq!(
        x.noise_cycle,
        confirmed(pair(tr_nc, tr_nc), snapshot_at(100))
    );
    let lacks = Some("not available on Redmi Buds 3 Pro");
    assert_eq!(reason(&x.eq_preset), lacks);
    assert_eq!(reason(&x.custom_eq), lacks);
    assert_eq!(reason(&x.adaptive_nc), lacks);
    assert_eq!(reason(&x.adaptive_sound), lacks);
    assert_eq!(reason(&x.low_latency), lacks);
    assert_eq!(reason(&x.immersive), lacks);
    assert_eq!(reason(&x.spatial_scene), lacks);
    // no GET for any of them is in the fixture, so a request for one would be a mismatch
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: deviceConfigs/XiaomiBuds3.js (battery and firmware only), c7d169b.
#[tokio::test(start_paused = true)]
async fn battery_only_model_asks_nothing_more() {
    let mut h = start(BUDS_3, None).await;
    let s = h
        .until("run info", |s| {
            s.model.is_some() && s.battery.iter().all(|p| p.reading.value().is_some())
        })
        .await;
    h.at(3_000).await;
    // the label the app and CLI print is "Xiaomi Buds 3": the model drops the brand (call 9)
    assert_eq!(s.model, Some("Buds 3"));
    assert_eq!(
        s.battery,
        parts_value(
            Reading::Value {
                value: battery(60, false),
                freshness: snapshot_at(60)
            },
            Reading::Value {
                value: battery(60, false),
                freshness: snapshot_at(60)
            },
            Reading::Value {
                value: battery(50, false),
                freshness: snapshot_at(60)
            },
        )
    );
    let s = h.state.borrow().clone();
    let x = x(&s);
    assert!(reason(&x.noise_control).is_some());
    assert!(reason(&x.eq_preset).is_some());
    assert!(reason(&x.gestures).is_some());
    assert!(reason(&x.in_ear).is_some());
    assert!(reason(&x.immersive).is_some());
    // the run info of this model (`03 09 00 00`) changes nothing, and no GET is written
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A1 and plan call 5, derived-upstream: updateBatteryProps :495-496 ignores the battery
// of an unknown model; the firmware comes from the same reply. The fixture is the Buds 3 stream
// with the PID changed to ff f1 (in no table entry) and no run info.
#[tokio::test(start_paused = true)]
async fn unknown_model_reads_only_firmware() {
    let mut lines = body(BUDS_3);
    lines.retain(|l| !l.contains(" c4 09 ") && !l.contains(" 04 09 "));
    let text = fixture_of(&lines).replace("27 17 50 26", "27 17 ff f1");
    let mut h = start(&text, None).await;
    let s = h.until("firmware", |s| s.firmware.value().is_some()).await;
    h.at(3_000).await;
    assert_eq!(s.model, None);
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.0.0.0".to_owned(),
            freshness: snapshot_at(60)
        }
    );
    let s = h.state.borrow().clone();
    assert_eq!(s.battery, Vec::new());
    let reason_text = "this Xiaomi or Redmi model is not in device-center's model table";
    let x = x(&s);
    assert_eq!(reason(&x.noise_control), Some(reason_text));
    assert_eq!(reason(&x.eq_preset), Some(reason_text));
    assert_eq!(reason(&x.in_ear), Some(reason_text));
    // the fixture has no run-info or config GET: any would be a mismatch
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A1 and plan call 3: a wrong response ends the reads; nothing more is written. The
// fixture is our challenge and a response with one byte flipped (87 13 91 -> 87 13 90).
#[tokio::test(start_paused = true)]
async fn bad_handshake_reply_reads_nothing() {
    let lines: Vec<String> = body(SIX_PRO).into_iter().take(2).collect();
    let text = fixture_of(&lines).replace("87 13 91", "87 13 90");
    let mut h = start(&text, None).await;
    let s = h
        .until("the failure", |s| x(s).noise_control == want())
        .await;
    h.at(10_000).await;
    assert_eq!(s.firmware, want());
    assert_eq!(x(&s).in_ear, want());
    // only our challenge was written: a confirm or a device info request would be a mismatch
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    // the session idles; it did not end
    assert!(matches!(h.state.borrow().link, LinkState::Connected { .. }));
}

// our rule A1 and plan call 3: no reply to the challenge in 5 s is "no reply".
#[tokio::test(start_paused = true)]
async fn no_handshake_reply_is_no_reply() {
    let lines: Vec<String> = body(SIX_PRO).into_iter().take(1).collect();
    let mut h = start(&fixture_of(&lines), None).await;
    h.at(4_900).await;
    assert_eq!(
        x(&h.state.borrow()).noise_control,
        Reading::Error(ReadError::NotReadYet)
    );
    let s = h
        .until("no reply", |s| {
            x(s).noise_control == Reading::Error(NO_REPLY)
        })
        .await;
    assert_eq!(s.firmware, Reading::Error(NO_REPLY));
    assert_eq!(x(&s).eq_preset, Reading::Error(NO_REPLY));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: redmiBudsSocket.js _getInfo :284-309, c7d169b: the device info is asked for
// up to five times, 300 ms apart (seq 2..6), then given up on.
#[tokio::test(start_paused = true)]
async fn device_info_asked_five_times() {
    let mut lines: Vec<String> = body(SIX_PRO).into_iter().take(9).collect();
    for seq in 3..=6 {
        lines.push(format!(
            "40 out fe dc ba c4 02 00 05 {seq:02x} ff ff ff ff ef"
        ));
    }
    let mut h = start(&fixture_of(&lines), None).await;
    // the fifth ask is at 1200 ms after the first; the give-up is 300 ms after it
    h.at(1_450).await;
    assert_eq!(
        x(&h.state.borrow()).noise_control,
        Reading::Error(ReadError::NotReadYet)
    );
    let s = h
        .until("no reply", |s| {
            x(s).noise_control == Reading::Error(NO_REPLY)
        })
        .await;
    assert_eq!(s.firmware, Reading::Error(NO_REPLY));
    // five asks and no sixth: the fixture holds exactly five `out` lines for it
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// plan call 2: replies are matched by opcode and config type, not by order, so a late reply is
// applied as any other. The fixture is the six-Pro stream with the ANC reply (line at 130 ms)
// moved after the GET two requests later, at that GET's time.
#[tokio::test(start_paused = true)]
async fn late_config_reply_is_applied() {
    let lines = body(SIX_PRO);
    let anc = lines
        .iter()
        .position(|l| l.contains("04 00 0b 01 0a"))
        .unwrap();
    let reply = lines.get(anc).unwrap().clone();
    let sound = lines
        .iter()
        .position(|l| l.ends_with("c4 f3 00 03 0b 00 29 ef"))
        .unwrap();
    let mut moved = lines.clone();
    moved.remove(anc);
    // `sound` shifted left by one once the reply is removed
    let at = moved
        .get(sound.saturating_sub(1))
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .to_owned();
    let rest = reply.split_once(' ').unwrap().1.to_owned();
    moved.insert(sound, format!("{at} {rest}"));
    let mut h = start(&fixture_of(&moved), None).await;
    let s = h.init_done().await;
    let want = confirmed(
        XiaomiNoise {
            mode: NoiseMode::NoiseCancelling,
            strength: ModeStrength::NcLevel(10),
        },
        snapshot_at(at.parse().unwrap()),
    );
    let s = if x(&s).noise_control == want {
        s
    } else {
        h.until("the late reply", |s| x(s).noise_control == want)
            .await
    };
    assert_eq!(x(&s).noise_control, want);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A1: a GET that is never answered is "no reply" a second after the last GET; every
// other reading is as it was read.
#[tokio::test(start_paused = true)]
async fn unanswered_get_is_no_reply() {
    let lines: Vec<String> = body(SIX_PRO)
        .into_iter()
        .filter(|l| !l.contains("03 00 07 05"))
        .collect();
    let mut h = start(&fixture_of(&lines), None).await;
    let s = h
        .until("no reply", |s| x(s).eq_preset == Reading::Error(NO_REPLY))
        .await;
    assert_eq!(x(&s).auto_answer, confirmed(true, snapshot_at(90)));
    assert_eq!(x(&s).dual_connection, confirmed(false, snapshot_at(100)));
}

// plan call 7: a bool byte other than 00 or 01 is an invalid value, not "unchanged".
#[tokio::test(start_paused = true)]
async fn bad_bool_byte_is_invalid_value() {
    let text = SIX_PRO.replace("03 00 03 01", "03 00 03 02");
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(
        x(&s).auto_answer,
        Reading::Error(ReadError::InvalidValue {
            what: "auto answer",
            raw: 2
        })
    );
    assert_eq!(x(&s).dual_connection, confirmed(false, snapshot_at(100)));
}

// rule A2: when the link drops every value turns stale, as of the drop.
#[tokio::test(start_paused = true)]
async fn link_drop_makes_values_stale() {
    let mut h = start(SIX_PRO, Some(600)).await;
    h.init_done().await;
    let s = h
        .until("the drop", |s| matches!(s.link, LinkState::Lost { .. }))
        .await;
    let stale = Freshness::Stale { since: ms(600) };
    assert_eq!(s.link, LinkState::Lost { at: ms(600) });
    assert_eq!(
        x(&s).auto_answer,
        Reading::Value {
            value: dc_core::WriteState::Confirmed(true),
            freshness: stale
        }
    );
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.3.4".to_owned(),
            freshness: stale
        }
    );
    // the model is identity: it does not go stale
    assert_eq!(s.model, Some("Redmi Buds 6 Pro"));
    // a setting asked for after the end is refused
    let (_, _, end) = h.ended().await;
    assert!(end.initialised);
}

// our rule (review I1, plan call 3): a peer that never answered our challenge gets no device info
// request, even when it sends the confirm request that follows an answer. The only line we write
// is our challenge: anything more is a mismatch. Frames are the six-Pro fixture's own.
#[tokio::test(start_paused = true)]
async fn confirm_request_without_a_response_asks_nothing() {
    let lines = body(SIX_PRO);
    let confirm = lines.iter().find(|l| l.contains("c0 51 00 03 21")).unwrap();
    let first = lines.first().unwrap().clone();
    let mut h = start(&fixture_of(&[first, confirm.clone()]), None).await;
    let s = h
        .until("no reply", |s| {
            x(s).noise_control == Reading::Error(NO_REPLY)
        })
        .await;
    assert_eq!(s.model, None);
    assert_eq!(s.firmware, Reading::Error(NO_REPLY));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule (review I1): a device info that arrives before the handshake is confirmed identifies
// nothing and starts no init requests. Its frame is the six-Pro fixture's (the line at 60 ms).
#[tokio::test(start_paused = true)]
async fn unsolicited_device_info_is_ignored() {
    let lines = body(SIX_PRO);
    let info = lines
        .iter()
        .find(|l| l.contains("in fe dc ba 04 02 00 13"))
        .unwrap();
    let first = lines.first().unwrap().clone();
    let mut h = start(&fixture_of(&[first, info.clone()]), None).await;
    let s = h
        .until("no reply", |s| {
            x(s).noise_control == Reading::Error(NO_REPLY)
        })
        .await;
    assert_eq!(s.model, None);
    assert_eq!(s.firmware, Reading::Error(NO_REPLY));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A1 (review I4): a gesture kind the reply lacks keeps no value that was read on an
// earlier link: the table has one freshness, and the new reply's would make the old value look
// freshly read. The seed holds all five kinds from an earlier link; the reply (the six-Pro one at
// 80 ms cut to its first triple, `04 08 01`) has one.
#[tokio::test(start_paused = true)]
async fn gesture_kind_missing_from_a_reply_is_not_carried_over_from_an_earlier_link() {
    let text = body(SIX_PRO)
        .into_iter()
        .map(|l| {
            if l.starts_with("80 in") {
                "80 in fe dc ba 04 f3 00 08 00 04 0f 00 02 04 08 01 ef".to_owned()
            } else {
                l
            }
        })
        .collect::<Vec<_>>();
    let mut h = start_seeded(&fixture_of(&text), None, |s| {
        s.model = Some("Redmi Buds 6 Pro");
        if let Some(x) = s.xiaomi.as_mut() {
            x.gestures = confirmed(
                vec![
                    (K::Single, pair(A::NoAction, A::PlayPause)),
                    (K::Double, pair(A::PlayPause, A::PlayPause)),
                    (K::Triple, pair(A::SkipForward, A::SkipForward)),
                    (K::Hold, pair(A::NoiseControl, A::VoiceAssistant)),
                    (K::Swipe, pair(A::ChangeVolume, A::NoAction)),
                ],
                snapshot_at(0),
            );
        }
    })
    .await;
    let s = h.init_done().await;
    let Reading::Value { value, freshness } = &x(&s).gestures else {
        panic!("gestures: {:?}", x(&s).gestures);
    };
    assert_eq!(*freshness, snapshot_at(80));
    assert_eq!(value.shown().len(), 1);
}

// plan call 7 and the cross-brand ruling: a GET reply that does not decode is an invalid value on
// the reading it was for, not "not read yet" and not "no reply". The reply is the six-Pro auto
// answer one (90 ms) cut to its config type with no data byte.
#[tokio::test(start_paused = true)]
async fn undecodable_get_reply_is_an_invalid_value() {
    let text = body(SIX_PRO)
        .into_iter()
        .map(|l| {
            if l.starts_with("90 in") {
                "90 in fe dc ba 04 f3 00 05 00 05 03 00 03 ef".to_owned()
            } else {
                l
            }
        })
        .collect::<Vec<_>>();
    let mut h = start(&fixture_of(&text), None).await;
    let s = h.init_done().await;
    assert_eq!(
        x(&s).auto_answer,
        Reading::Error(ReadError::InvalidValue {
            what: "auto answer reply",
            raw: 0
        })
    );
    assert_eq!(x(&s).dual_connection, confirmed(false, snapshot_at(100)));
}

// Audit X1: the Buds 3 stream with the PID changed to ff f1 (in no table entry), no run info, and
// the device info cut to its VID/PID and battery entries (the firmware entry `05 01 10 00 00 00`
// removed, its length 13 -> 0d). Nothing else is asked, so the firmware must say it was not
// reported, not "not read yet" for the whole link.
#[tokio::test(start_paused = true)]
async fn unknown_model_without_a_firmware_entry_says_not_reported() {
    let mut lines = body(BUDS_3);
    lines.retain(|l| !l.contains(" c4 09 ") && !l.contains(" 04 09 "));
    let text = fixture_of(&lines)
        .replace("27 17 50 26", "27 17 ff f1")
        .replace(
            "fe dc ba 04 02 00 13 00 02 05 01 10 00 00 00 05 03",
            "fe dc ba 04 02 00 0d 00 02 05 03",
        );
    let mut h = start(&text, None).await;
    let s = h
        .until("the firmware", |s| {
            s.firmware == Reading::Error(ReadError::NotReported)
        })
        .await;
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReported));
    h.at(3_000).await;
    assert_eq!(
        h.state.borrow().firmware,
        Reading::Error(ReadError::NotReported)
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Audit X1 with the recurring-defect ruling (review I2): the firmware read on an earlier link is
// Stale on this one. The earbuds are in no table entry and send no firmware entry, and nothing
// re-reads it, so it must say "not reported" and not stay Stale for the whole link. The stream is
// the X1 one above; the seed holds a firmware value from an earlier link.
#[tokio::test(start_paused = true)]
async fn stale_firmware_of_an_unknown_model_without_a_firmware_entry_says_not_reported() {
    let mut lines = body(BUDS_3);
    lines.retain(|l| !l.contains(" c4 09 ") && !l.contains(" 04 09 "));
    let text = fixture_of(&lines)
        .replace("27 17 50 26", "27 17 ff f1")
        .replace(
            "fe dc ba 04 02 00 13 00 02 05 01 10 00 00 00 05 03",
            "fe dc ba 04 02 00 0d 00 02 05 03",
        );
    let mut h = start_seeded(&text, None, |s| {
        s.firmware = Reading::Value {
            value: "1.0.0.0".to_owned(),
            freshness: snapshot_at(0),
        };
    })
    .await;
    h.until("the firmware", |s| {
        s.firmware == Reading::Error(ReadError::NotReported)
    })
    .await;
    h.at(3_000).await;
    assert_eq!(
        h.state.borrow().firmware,
        Reading::Error(ReadError::NotReported)
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Recurring defect (review M6), derived-upstream: the 6 Pro init (fixture) without the reply of
// the run info (70 ms) and of the noise control GET (seq 09, 130 ms). The noise control read on
// an earlier link is Stale on this one, its re-read is never answered, and it must become "no
// reply" when the reads' wait ends, not stay Stale for the whole link.
#[tokio::test(start_paused = true)]
async fn stale_noise_control_whose_re_read_is_unanswered_says_no_reply() {
    let mut lines = body(SIX_PRO);
    lines.retain(|l| !l.starts_with("70 in") && !l.starts_with("130 in"));
    let mut h = start_seeded(&fixture_of(&lines), None, |s| {
        s.model = Some("Redmi Buds 6 Pro");
        if let Some(x) = s.xiaomi.as_mut() {
            x.noise_control = confirmed(
                XiaomiNoise {
                    mode: NoiseMode::NoiseCancelling,
                    strength: ModeStrength::NcLevel(10),
                },
                snapshot_at(0),
            );
        }
    })
    .await;
    h.init_done().await;
    assert!(matches!(
        x(&h.state.borrow()).noise_control,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
    h.until("no reply", |s| {
        x(s).noise_control == Reading::Error(NO_REPLY)
    })
    .await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Review I1-r2 (per-link reset): the firmware said "not reported" on an earlier link. On this one
// the challenge is never answered (the stream is the 6 Pro's first line only, as in the test of
// the handshake wait above), so it must say "no reply" after the wait, not repeat a statement
// about the earlier link.
#[tokio::test(start_paused = true)]
async fn not_reported_firmware_of_an_earlier_link_is_reset_at_link_start() {
    let lines: Vec<String> = body(SIX_PRO).into_iter().take(1).collect();
    let mut h = start_seeded(&fixture_of(&lines), None, |s| {
        s.firmware = Reading::Error(ReadError::NotReported);
    })
    .await;
    h.at(100).await;
    assert_eq!(
        h.state.borrow().firmware,
        Reading::Error(ReadError::NotReadYet)
    );
    h.until("no reply", |s| s.firmware == Reading::Error(NO_REPLY))
        .await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
