//! What the session reads at init, from pushes, on refresh and when the link drops.

use dc_core::{LinkState, Part, ReadError, Reading};
use dc_protocol::bose::messages::{
    AnrMode, Cnc, EqBand, Language, Sidetone, SpatialMode, VoicePrompts,
};
use dc_protocol::bose::models::BoseModelId;

use super::*;
use crate::bose_snapshot::AudioMode;

fn unsupported<T>(model: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: format!("not available on {model}"),
    }
}

const QCUE_NAME: &str = "QuietComfort Ultra Earbuds";

#[expect(
    clippy::too_many_lines,
    reason = "one assertion per reading, each with its own provenance"
)]
#[tokio::test(start_paused = true)]
async fn qc_ultra_earbuds_init_reads_every_value() {
    let (h, s) = qcue_init(QCUE).await;
    let b = s.bose.as_ref().unwrap();
    // derived-upstream: boseBudsSocket.js _parseFirmware (the `00 05` reply "1.2.3"), c7d169b;
    // reply at fixture time 41
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.3".to_owned(),
            freshness: snapshot_at(41)
        }
    );
    // derived-upstream: boseBudsSocket.js _parseBatteryLevel :510-550 (records level, 0, 0, id; ids
    // 2 left, 1 right, 3 case: 0x46 = 70, 0x41 = 65, 0x32 = 50), c7d169b. Ours: earbuds are
    // not asked whether they charge (docs/bose-id-audit.md), so no part claims to know
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Value {
            value: battery(70, None),
            freshness: snapshot_at(62)
        })
    );
    assert_eq!(
        part_battery(&s, Part::Right),
        Some(&Reading::Value {
            value: battery(65, None),
            freshness: snapshot_at(62)
        })
    );
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&Reading::Value {
            value: battery(50, None),
            freshness: snapshot_at(62)
        })
    );
    // derived-upstream: _parseInEar (`02 09` reply 0x03: both buds in), c7d169b; reply at 104
    assert_eq!(
        in_ear(&s),
        vec![
            (
                Part::Left,
                Reading::Value {
                    value: true,
                    freshness: snapshot_at(104)
                }
            ),
            (
                Part::Right,
                Reading::Value {
                    value: true,
                    freshness: snapshot_at(104)
                }
            ),
        ]
    );
    // derived-upstream: _parseEq (records min, max, gain, id: gains 0, 2, -2 within +-8), c7d169b
    let band = |gain| EqBand {
        min: -8,
        max: 8,
        gain,
    };
    assert_eq!(
        b.eq,
        confirmed(vec![band(0), band(2), band(-2)], snapshot_at(125))
    );
    // derived-upstream: audio mode index 0 is the first preset, "Quiet" (QCUltraEarbuds.js:24-88),
    // c7d169b
    assert_eq!(
        b.audio_mode,
        confirmed(
            AudioMode {
                index: 0,
                name: Some("Quiet")
            },
            snapshot_at(146)
        )
    );
    // derived-upstream: _parseCnc (`0a 00 01`: level cncMax - raw = 10, on), c7d169b
    assert_eq!(
        b.noise_cancelling,
        confirmed(
            Cnc {
                level: 10,
                enabled: true
            },
            snapshot_at(167)
        )
    );
    assert_eq!(b.spatial, confirmed(SpatialMode::Off, snapshot_at(188)));
    assert_eq!(b.multipoint, confirmed(true, snapshot_at(209)));
    assert_eq!(b.sidetone, confirmed(Sidetone::Low, snapshot_at(230)));
    assert_eq!(b.auto_answer, confirmed(false, snapshot_at(251)));
    assert_eq!(b.auto_pause, confirmed(true, snapshot_at(272)));
    assert_eq!(b.auto_transparency, confirmed(true, snapshot_at(293)));
    // derived-upstream: _parseVoicePrompts (0x21: on, language 1 = English US; mask 3; announce
    // flag 1 with state 0 = off), c7d169b
    assert_eq!(
        b.voice_prompts,
        confirmed(
            VoicePrompts {
                enabled: true,
                language: Language::EnglishUs,
                supported: 3,
                may_switch: false,
                battery_announce: Some(false)
            },
            snapshot_at(314)
        )
    );
    assert_eq!(b.anr, unsupported(QCUE_NAME));
    assert_eq!(b.auto_power_off, unsupported(QCUE_NAME));
    h.at(1_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (_, _, end) = h.ended().await;
    assert!(end.initialised);
}

#[tokio::test(start_paused = true)]
async fn qc35_ii_init_reads_every_value() {
    let mut h = start(QC35II, BoseModelId::Qc35Ii, None).await;
    let s = h
        .until("the auto power off", |s| {
            s.bose
                .as_ref()
                .is_some_and(|b| b.auto_power_off.value().is_some())
        })
        .await;
    let b = s.bose.as_ref().unwrap();
    // derived-upstream: boseBudsSocket.js postConnectInitialization :48-53: the legacy INIT
    // (`00 01 01 00`) goes first; the lockstep replay below fails on any other first frame
    let first = parse(QC35II).unwrap().lines.first().unwrap().bytes.clone();
    assert_eq!(first, [0x00, 0x01, 0x01, 0x00]);
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "4.5.6".to_owned(),
            freshness: snapshot_at(62)
        }
    );
    // derived-upstream: _parseBattery (single record 0x50 = 80), c7d169b. observed: a QC35 II
    // refuses the charging request (captures/qc35_ii_4.8.1.txt), so it is not asked and not known
    assert_eq!(
        s.battery,
        vec![PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: battery(80, None),
                freshness: snapshot_at(83)
            }
        }]
    );
    // derived-upstream: _parseAnr (`01 0b`: 0x01 is High on the QC35 table), c7d169b
    assert_eq!(b.anr, confirmed(AnrMode::High, snapshot_at(125)));
    // derived-doc: these headphones have no multipoint function (docs/bose-id-audit.md)
    assert_eq!(
        b.multipoint,
        Reading::Unsupported {
            reason: "this model has no multipoint switch".to_owned()
        }
    );
    assert_eq!(b.sidetone, confirmed(Sidetone::Medium, snapshot_at(167)));
    assert_eq!(
        b.voice_prompts,
        confirmed(
            VoicePrompts {
                enabled: false,
                language: Language::EnglishUs,
                supported: 3,
                may_switch: false,
                battery_announce: None
            },
            snapshot_at(188)
        )
    );
    assert_eq!(b.auto_power_off, confirmed(20, snapshot_at(209)));
    let name = "QuietComfort 35 II";
    assert_eq!(b.in_ear, Vec::new());
    assert_eq!(b.eq, unsupported(name));
    assert_eq!(b.noise_cancelling, unsupported(name));
    assert_eq!(b.audio_mode, unsupported(name));
    assert_eq!(b.spatial, unsupported(name));
    assert_eq!(b.auto_answer, unsupported(name));
    assert_eq!(b.auto_pause, unsupported(name));
    assert_eq!(b.auto_transparency, unsupported(name));
    h.at(1_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn headphones_with_three_settings_read_only_those() {
    let mut h = start(QCH2, BoseModelId::QcHeadphones2, None).await;
    let s = h
        .until("the sidetone", |s| {
            s.bose
                .as_ref()
                .is_some_and(|b| b.sidetone.value().is_some())
        })
        .await;
    assert_eq!(
        s.battery,
        vec![PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: battery(60, Some(true)),
                freshness: snapshot_at(83)
            }
        }]
    );
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "7.8.9".to_owned(),
            freshness: snapshot_at(41)
        }
    );
    let b = s.bose.as_ref().unwrap();
    let name = "QuietComfort Headphones (2nd Gen)";
    assert_eq!(b.in_ear, Vec::new());
    assert_eq!(b.anr, unsupported(name));
    assert_eq!(b.noise_cancelling, unsupported(name));
    assert_eq!(
        b.audio_mode,
        confirmed(
            AudioMode {
                index: 0,
                name: Some("Quiet")
            },
            snapshot_at(125)
        )
    );
    assert_eq!(b.eq.value().unwrap().shown().len(), 3);
    assert_eq!(b.spatial, unsupported(name));
    assert_eq!(b.multipoint, unsupported(name));
    assert_eq!(b.sidetone, confirmed(Sidetone::Medium, snapshot_at(146)));
    assert_eq!(b.voice_prompts, unsupported(name));
    assert_eq!(b.auto_power_off, unsupported(name));
    h.at(1_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: boseBudsSocket.js _processQueue :60-87 (250 ms release) and
// processData :116-127 (every frame is handled), c7d169b; our deviation (plan call 4): the
// reading of a GET nobody answered is NoReply, not blank. The sidetone reply (fixture time 230)
// is removed; its GET goes out at 209, so the auto-answer GET goes out at 459 and its reply
// (due at 251, already past) arrives at once.
#[tokio::test(start_paused = true)]
async fn unanswered_get_is_no_reply_and_next_is_sent() {
    let text = QCUE.replace("230 in 01 0b 03 02 01 03\n", "");
    let (h, s) = qcue_init(&text).await;
    let b = s.bose.as_ref().unwrap();
    assert_eq!(b.sidetone, Reading::Error(ReadError::NoReply));
    assert_eq!(b.auto_answer, confirmed(false, snapshot_at(459)));
    assert_eq!(b.multipoint, confirmed(true, snapshot_at(209)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: processData :116-127 handles every frame, whether or not a request waits
// for it, c7d169b. The sidetone GET goes out at 209 and its reply arrives at 610: the request
// no longer holds the queue, so it is a Live reading.
#[tokio::test(start_paused = true)]
async fn late_reply_still_applies() {
    let text = QCUE.replace("230 in 01 0b 03 02 01 03\n", "").replace(
        "210 out 01 0b 01 00\n",
        "210 out 01 0b 01 00\n610 in 01 0b 03 02 01 03\n",
    );
    let (h, s) = qcue_init(&text).await;
    let b = s.bose.as_ref().unwrap();
    assert_eq!(b.sidetone, confirmed(Sidetone::Low, live_at(610)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the notification blocks push the same layouts as the replies (`_handleMessage`
// reads STATUS whoever asked), c7d169b. The CNC byte 1 is the inverse level (10 - 3 = 7).
#[tokio::test(start_paused = true)]
async fn push_is_live() {
    let text = format!("{QCUE}400 in 01 05 03 03 0a 03 01\n410 in 02 09 03 01 01\n");
    let (mut h, _) = qcue_init(&text).await;
    let s = h
        .until("the pushes", |s| {
            in_ear(s)
                .last()
                .is_some_and(|(_, r)| r.value() == Some(&false))
        })
        .await;
    let b = s.bose.as_ref().unwrap();
    assert_eq!(
        b.noise_cancelling,
        confirmed(
            Cnc {
                level: 7,
                enabled: true
            },
            live_at(400)
        )
    );
    // derived-upstream: _parseInEarState (:578-588), c7d169b: left is bit 0, right is bit 1, so
    // 0x01 is the left bud in and the right out
    assert_eq!(
        in_ear(&s),
        vec![
            (
                Part::Left,
                Reading::Value {
                    value: true,
                    freshness: live_at(410)
                }
            ),
            (
                Part::Right,
                Reading::Value {
                    value: false,
                    freshness: live_at(410)
                }
            ),
        ]
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: _parseBattery (level, 0, 0, id), c7d169b; ours (plan Review Focus 5): a level
// of 0 is "not reported", above 100 is invalid, and an id the model has no part for is ignored.
#[tokio::test(start_paused = true)]
async fn battery_edge_values() {
    let text = QCUE.replace(
        "62 in 02 02 03 0c 46 00 00 02 41 00 00 01 32 00 00 03",
        "62 in 02 02 03 10 00 00 00 02 65 00 00 01 32 00 00 00 32 00 00 07",
    );
    let (h, s) = qcue_init(&text).await;
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Error(ReadError::NotReported))
    );
    assert_eq!(
        part_battery(&s, Part::Right),
        Some(&Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: 101
        }))
    );
    // ids 0 (a single battery) and 7 (unknown) name no part of earbuds: no Single part appears
    assert!(part_battery(&s, Part::Single).is_none());
    assert_eq!(s.battery.len(), 3);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 9): a charging report before the level is held, and attached when the level
// arrives. The battery reply is left out of the fixture (its GET goes unanswered) and the battery
// arrives as a push at 1700, after the charging reply. Headphones: earbuds are not asked.
#[tokio::test(start_paused = true)]
async fn charging_before_level_is_held() {
    let text = format!(
        "{}1700 in 02 02 03 04 3c 00 00 00\n",
        QCH2.replace("62 in 02 02 03 04 3c 00 00 00\n", "")
    );
    let mut h = start(&text, BoseModelId::QcHeadphones2, None).await;
    h.at(1600).await;
    let s = h.state.borrow().clone();
    // no level yet: no part has a value, so nothing claims to be charging
    assert_eq!(
        part_battery(&s, Part::Single),
        Some(&Reading::Error(ReadError::NoReply))
    );
    let s = h
        .until("the battery", |s| {
            part_battery(s, Part::Single).is_some_and(|r| r.value().is_some())
        })
        .await;
    assert_eq!(
        part_battery(&s, Part::Single),
        Some(&Reading::Value {
            value: battery(60, Some(true)),
            freshness: live_at(1700)
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-doc: on earbuds the charging report follows the earbuds being in the case, not the case
// charging (docs/bose-id-audit.md), so a push of it changes nothing.
#[tokio::test(start_paused = true)]
async fn a_charging_push_from_earbuds_changes_no_part() {
    let text = format!("{QCUE}400 in 02 05 03 01 01\n");
    let (h, before) = qcue_init(&text).await;
    h.at(1_000).await;
    assert_eq!(h.state.borrow().battery, before.battery);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan calls 1 and 2, review I1): a reply that releases the queue but cannot be decoded
// must not leave its reading "not read yet". EQ is exact (`bands * 4`): a 13-byte payload
// (derived-upstream: `_parseEq` :595-633 reads `bandCount * 4`, c7d169b; the extra byte is
// synthetic) is an InvalidValue, and the next read goes on at its own time.
#[tokio::test(start_paused = true)]
async fn undecodable_get_reply_is_an_invalid_value() {
    let text = QCUE.replace(
        "125 in 01 07 03 0c f8 08 00 00 f8 08 02 01 f8 08 fe 02",
        "125 in 01 07 03 0d f8 08 00 00 f8 08 02 01 f8 08 fe 02 00",
    );
    let (h, s) = qcue_init(&text).await;
    let b = s.bose.as_ref().unwrap();
    assert!(
        matches!(
            &b.eq,
            Reading::Error(ReadError::InvalidValue { what: "eq", .. })
        ),
        "{:?}",
        b.eq
    );
    assert_eq!(
        b.noise_cancelling,
        confirmed(
            Cnc {
                level: 10,
                enabled: true
            },
            snapshot_at(167)
        )
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (review I1): a reply with no payload is decoded as "not read" by us; the reading says so
// instead of staying blank. Derived-upstream: `_handleMessage` ignores a payload shorter than 1
// (boseBudsSocket.js:158-359), c7d169b.
#[tokio::test(start_paused = true)]
async fn empty_get_reply_is_unsupported() {
    let text = QCUE.replace("146 in 1f 03 03 01 00", "146 in 1f 03 03 00");
    let (h, s) = qcue_init(&text).await;
    let b = s.bose.as_ref().unwrap();
    assert_eq!(
        b.audio_mode,
        Reading::Unsupported {
            reason: "the device sent a reply this app does not read".to_owned()
        }
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 3): an ERROR frame for a GET reads as Unsupported, and the queue moves on at
// once (the next reply is a Snapshot at its own fixture time).
#[tokio::test(start_paused = true)]
async fn device_error_on_get_is_unsupported() {
    let text = QCUE.replace("230 in 01 0b 03 02 01 03", "230 in 01 0b 04 01 05");
    let (h, s) = qcue_init(&text).await;
    let b = s.bose.as_ref().unwrap();
    assert_eq!(
        b.sidetone,
        Reading::Unsupported {
            reason: "the device reported an error for this request".to_owned()
        }
    );
    assert_eq!(b.auto_answer, confirmed(false, snapshot_at(251)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn disconnect_makes_values_stale() {
    let mut h = start(QCUE, BoseModelId::QcUltraEarbuds, Some(2000)).await;
    h.until("the voice prompts", |s| {
        s.bose
            .as_ref()
            .is_some_and(|b| b.voice_prompts.value().is_some())
    })
    .await;
    let (s, transport, end) = h.ended().await;
    // our rule A2: every value turns stale at the drop (2000) and keeps what it said
    assert_eq!(s.link, LinkState::Lost { at: ms(2000) });
    let stale = Freshness::Stale { since: ms(2000) };
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&Reading::Value {
            value: battery(50, None),
            freshness: stale
        })
    );
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.3".to_owned(),
            freshness: stale
        }
    );
    let b = s.bose.as_ref().unwrap();
    assert_eq!(b.multipoint, confirmed(true, stale));
    assert_eq!(
        b.noise_cancelling,
        confirmed(
            Cnc {
                level: 10,
                enabled: true
            },
            stale
        )
    );
    assert!(in_ear(&s).iter().all(|(_, r)| matches!(
        r,
        Reading::Value { freshness, .. } if *freshness == stale
    )));
    assert!(end.initialised);
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: _getConfiguration :370-431 (the GET list; INIT and the notification
// subscription are postConnectInitialization and are not repeated), c7d169b. The refresh repeats
// the GETs of the fixture from firmware on, with a new firmware reply.
#[tokio::test(start_paused = true)]
async fn refresh_rereads_without_init() {
    let gets: Vec<_> = parse(QCUE).unwrap().lines.into_iter().skip(2).collect();
    let extra = gets
        .as_chunks::<2>()
        .0
        .iter()
        .zip(0_u64..)
        .map(|([out, reply], k)| {
            let at = 3000 + 21 * k;
            let reply_bytes = if k == 0 {
                "00 05 03 05 31 2e 32 2e 34".to_owned()
            } else {
                hex_line(&reply.bytes)
            };
            format!(
                "{at} out {}\n{} in {reply_bytes}\n",
                hex_line(&out.bytes),
                at + 20
            )
        })
        .collect::<Vec<String>>()
        .concat();
    let text = format!("{QCUE}{extra}");
    let (mut h, _) = qcue_init(&text).await;
    h.at(3_000).await;
    h.refresh().await;
    let s = h
        .until("the new firmware", |s| {
            s.firmware.value().map(String::as_str) == Some("1.2.4")
        })
        .await;
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.4".to_owned(),
            freshness: snapshot_at(3020)
        }
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

pub(super) fn hex_line(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

// Audit B3 (battery_reply_without_the_case_reports_it_not_reported): earbuds answer the battery
// GET with left and right rows only. The case is then "not reported", never "not read yet" for the
// whole link. derived-upstream: _parseBattery (level, 0, 0, id) :510-571, c7d169b; the short reply
// is a code path, not observed on a device.
#[tokio::test(start_paused = true)]
async fn battery_reply_without_the_case_reports_it_not_reported() {
    let text = QCUE.replace(
        "62 in 02 02 03 0c 46 00 00 02 41 00 00 01 32 00 00 03",
        "62 in 02 02 03 08 46 00 00 02 41 00 00 01",
    );
    let (h, s) = qcue_init(&text).await;
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&Reading::Error(ReadError::NotReported))
    );
    assert!(part_battery(&s, Part::Left).is_some_and(|r| r.value().is_some()));
    assert!(part_battery(&s, Part::Right).is_some_and(|r| r.value().is_some()));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Audit B3 (empty_battery_reply_leaves_no_part_not_read_yet): an empty payload is already typed
// (the GET reads as unsupported, see empty_get_reply_is_unsupported); pinned so it stays so.
#[tokio::test(start_paused = true)]
async fn empty_battery_reply_leaves_no_part_not_read_yet() {
    let text = QCUE.replace(
        "62 in 02 02 03 0c 46 00 00 02 41 00 00 01 32 00 00 03",
        "62 in 02 02 03 00",
    );
    let (h, s) = qcue_init(&text).await;
    for part in [Part::Left, Part::Right, Part::Case] {
        assert!(
            matches!(part_battery(&s, part), Some(Reading::Unsupported { .. })),
            "{part:?}: {:?}",
            part_battery(&s, part)
        );
    }
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// provenance: observed, value only: the current mode `[31.3]` reads ff when no mode is active, on a
// QuietComfort Ultra Earbuds (2nd Gen) with firmware 8.4.8 (depau/bosectl-android 1ece0cd
// docs/PROTOCOL.md section 9) and on QuietComfort Ultra Headphones with firmware 1.6.7
// (narendran-kannan/quietcontrol 0030dd9 docs/hardware-notes.md, 2026-12-17). The frame around it is
// the one-byte STATUS of the QCUE fixture.
#[tokio::test(start_paused = true)]
async fn no_active_mode_is_read_and_has_no_name() {
    let text = QCUE.replace("146 in 1f 03 03 01 00", "146 in 1f 03 03 01 ff");
    assert_ne!(text, QCUE);
    let (h, s) = qcue_init(&text).await;
    let Reading::Value { value, .. } = &s.bose.as_ref().unwrap().audio_mode else {
        panic!("the mode was answered");
    };
    assert_eq!(
        *value,
        WriteState::Confirmed(AudioMode {
            index: AudioMode::NONE_ACTIVE,
            name: None
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed, value only: a level of ff is a part that is absent (depau/bosectl-android 1ece0cd
// docs/PROTOCOL.md section 2, on a QuietComfort Ultra Earbuds (2nd Gen), firmware 8.4.8; bosectl
// 67386bf NOTES.md :48-50 says the same of its combined record). The frame around it is the fixture's.
#[tokio::test(start_paused = true)]
async fn an_absent_part_has_no_battery_level() {
    let text = QCUE.replace("32 00 00 03", "ff ff ff 03");
    assert_ne!(text, QCUE);
    let (h, s) = qcue_init(&text).await;
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&Reading::Error(ReadError::NotReported))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: on Sport Earbuds the left bit never changed, whichever earbud was moved, and only the
// right one did (bose-rfcomm docs/PROTOCOL.md :697-721, bb97860). So a clear left bit says nothing.
#[tokio::test(start_paused = true)]
async fn a_clear_left_bit_does_not_say_the_left_earbud_is_out() {
    let text = QCUE.replace("104 in 02 09 03 01 03", "104 in 02 09 03 01 02");
    assert_ne!(text, QCUE);
    let (h, s) = qcue_init(&text).await;
    assert_eq!(
        in_ear(&s),
        vec![
            (Part::Left, Reading::Error(ReadError::NotReported)),
            (
                Part::Right,
                Reading::Value {
                    value: true,
                    freshness: snapshot_at(104)
                }
            ),
        ]
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
