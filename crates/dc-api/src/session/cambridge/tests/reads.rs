//! Init, pacing and reads of the Cambridge session.

use dc_core::{LinkState, Part, ReadError, Reading};
use dc_protocol::cambridge::messages::Request;
use dc_protocol::cambridge::values::{
    EqGains, EqSlot, Gesture, NoiseControl, PowerOffMinutes, Side, TouchAction, VoicePrompt,
};
use dc_transport::Link;

use super::*;
use crate::cambridge_snapshot::CambridgeEq;
use crate::cambridge_snapshot::CambridgeReadings;

// derived-upstream: deviceConfigs/MelomaniaA100.js :15-22 (the Rock preset, dB x 60), c7d169b.
const ROCK: EqGains = EqGains([84, 288, 66, 24, 84, 48, -102]);

fn c(s: &DeviceSnapshot) -> &CambridgeReadings {
    s.cambridge.as_ref().unwrap()
}

fn touch(s: &DeviceSnapshot, side: Side, gesture: Gesture) -> &Reading<WriteState<TouchAction>> {
    &c(s)
        .touch
        .iter()
        .find(|t| t.side == side && t.gesture == gesture)
        .unwrap()
        .action
}

// derived-upstream: cambridgeBudsSocket.js postConnectInitialization :37-63 (the order) and
// TX_INTERVAL_MS :15 (100 ms), c7d169b. The `out` lines of a fixture carry no deadline, so this
// runs on a hand-built link and reads the time each frame is written.
#[tokio::test(start_paused = true)]
async fn init_sends_upstream_frames_in_order_100ms_apart() {
    let (to_session, rx) = mpsc::channel(8);
    let (tx, mut from_session) = mpsc::channel(64);
    let start = Instant::now();
    let (state_tx, _state) = watch::channel(seed());
    let (_commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_cambridge(
        Link { rx, tx },
        a100(),
        clock_from(start),
        state_tx,
        command_rx,
    ));
    let fixture = parse(INIT).unwrap();
    let expected: Vec<Vec<u8>> = fixture
        .lines
        .iter()
        .filter(|l| l.dir == dc_transport::Dir::Out)
        .map(|l| l.bytes.clone())
        .collect();
    assert_eq!(expected.len(), 28);
    for (i, bytes) in expected.iter().enumerate() {
        let got = from_session.recv().await.unwrap();
        assert_eq!(&got, bytes, "frame {i}");
        assert_eq!(
            start.elapsed(),
            Duration::from_millis(100 * u64::try_from(i).unwrap()),
            "frame {i}"
        );
    }
    drop(to_session);
    task.await.unwrap();
}

#[tokio::test(start_paused = true)]
#[allow(clippy::too_many_lines, reason = "one assertion per reading")]
async fn init_reads_every_reading_as_snapshot() {
    let mut h = start(INIT, Some(3500)).await;
    let s = h.init_done().await;
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    // derived-upstream: the battery reply of the fixture (case 40, left 72, right 65, single 0xff:
    // no part), cambridgeBudsSocket.js :245-265, c7d169b
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Value {
            value: battery(72),
            freshness: snapshot_at(1220)
        })
    );
    assert_eq!(
        part_battery(&s, Part::Right),
        Some(&Reading::Value {
            value: battery(65),
            freshness: snapshot_at(1220)
        })
    );
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&Reading::Value {
            value: battery(40),
            freshness: snapshot_at(1220)
        })
    );
    assert_eq!(s.battery.len(), 3);
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.0".to_owned(),
            freshness: snapshot_at(1120)
        }
    );
    // derived-upstream: the replies of the init fixture (cambridgeBudsSocket.js :100-265, c7d169b):
    // noise control 02, voice prompt 01, auto power off 01 00 00 (60 min), toggles 01 00 01 00 00,
    // codecs with LDAC, gestures 00/01/05/06 as `touch.rs` decodes them (config :146-195); the
    // values are synthetic, each time is its reply's line in the fixture.
    let r = c(&s);
    assert_eq!(
        r.noise_control,
        confirmed(NoiseControl::Transparency, snapshot_at(1920))
    );
    // the slot answered at 1320, the bands at 1420: as old as the older
    assert_eq!(
        r.eq,
        confirmed(
            CambridgeEq {
                slot: EqSlot::User,
                gains: ROCK
            },
            snapshot_at(1320)
        )
    );
    assert_eq!(
        r.eq.value().and_then(|w| w.shown().preset(a100())),
        Some(dc_protocol::cambridge::values::EqPreset::Rock)
    );
    assert_eq!(
        r.voice_prompt,
        confirmed(VoicePrompt::English, snapshot_at(2020))
    );
    assert_eq!(
        r.auto_power_off,
        confirmed(PowerOffMinutes(60), snapshot_at(2120))
    );
    assert_eq!(r.dynamic_eq, confirmed(true, snapshot_at(2220)));
    assert_eq!(r.gaming_mode, confirmed(false, snapshot_at(2320)));
    assert_eq!(r.wear_detection, confirmed(true, snapshot_at(2420)));
    assert_eq!(r.mono, confirmed(false, snapshot_at(2520)));
    assert_eq!(r.sleep_mode, confirmed(false, snapshot_at(2620)));
    assert_eq!(
        r.ldac,
        Reading::Value {
            value: true,
            freshness: snapshot_at(2720)
        }
    );
    let at = |side, gesture| touch(&s, side, gesture);
    let play = |t: i64| confirmed(TouchAction::PlayPause, snapshot_at(t));
    assert_eq!(at(Side::Left, Gesture::Single), &play(1520));
    assert_eq!(at(Side::Right, Gesture::Single), &play(1520));
    assert_eq!(
        at(Side::Left, Gesture::Double),
        &confirmed(TouchAction::Next, snapshot_at(1720))
    );
    assert_eq!(
        at(Side::Right, Gesture::Double),
        &confirmed(TouchAction::Previous, snapshot_at(1720))
    );
    assert_eq!(
        at(Side::Left, Gesture::Triple),
        &confirmed(TouchAction::None, snapshot_at(1620))
    );
    assert_eq!(
        at(Side::Right, Gesture::Triple),
        &confirmed(TouchAction::None, snapshot_at(1620))
    );
    assert_eq!(
        at(Side::Left, Gesture::Long),
        &confirmed(TouchAction::NoiseControl, snapshot_at(1820))
    );
    assert_eq!(
        at(Side::Right, Gesture::Long),
        &confirmed(TouchAction::VoiceAssistant, snapshot_at(1820))
    );
    let (_, transport, end) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert!(end.initialised);
}

#[tokio::test(start_paused = true)]
async fn status_push_is_live() {
    let mut h = start(INIT, None).await;
    let s = h
        .until("the status push", |s| {
            matches!(
                part_battery(s, Part::Left),
                Some(Reading::Value {
                    freshness: Freshness::Live { .. },
                    ..
                })
            )
        })
        .await;
    // derived-upstream: cambridgeBudsSocket.js :212-216 (levels at payload 4, 5, 6), c7d169b
    for (part, level) in [(Part::Left, 71), (Part::Right, 65), (Part::Case, 40)] {
        assert_eq!(
            part_battery(&s, part),
            Some(&Reading::Value {
                value: battery(level),
                freshness: live_at(3000)
            })
        );
    }
}

// derived-upstream: the status push layout (levels at payload 4, 5, 6; cambridgeBudsSocket.js
// :212-216) and upstream's own reading of 0xff and above 100 as "disconnected" (:246-250), c7d169b;
// we show them as `NotReported` and `InvalidValue` instead of 0 (plan call 4). Values synthetic.
#[tokio::test(start_paused = true)]
async fn battery_ff_and_over_100_are_not_a_level() {
    // a status push: left 0xff, right 101, case 40 (payload bytes 4, 5, 6)
    let text = init_then("3000 in ff 04 00 07 0b 9e 01 03 00 00 00 00 ff 65 28\n");
    let mut h = start(&text, None).await;
    let s = h
        .until("the status push", |s| {
            matches!(
                part_battery(s, Part::Case),
                Some(Reading::Value {
                    freshness: Freshness::Live { .. },
                    ..
                })
            )
        })
        .await;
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
    assert!(matches!(
        part_battery(&s, Part::Case),
        Some(Reading::Value { .. })
    ));
}

// derived-upstream: the battery reply is pairs of (id, level), :156-160, c7d169b; a part a reply
// leaves out keeps what this link already answered (plan call 4). Values synthetic (case 0x11 = 17).
#[tokio::test(start_paused = true)]
async fn a_part_missing_from_a_battery_reply_keeps_its_reading() {
    // a battery reply with the case only, at 3000 ms (GET reply with nothing awaited: live)
    let text = init_then("3000 in ff 04 00 02 00 1d 1b 01 03 11\n");
    let mut h = start(&text, None).await;
    let s = h
        .until("the case reply", |s| {
            matches!(part_battery(s, Part::Case), Some(Reading::Value { value, .. }) if value.percent.get() == 17)
        })
        .await;
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Value {
            value: battery(72),
            freshness: snapshot_at(1220)
        })
    );
}

#[tokio::test(start_paused = true)]
async fn builtin_preset_at_connect_sends_no_write() {
    let mut h = start(BUILTIN, Some(3500)).await;
    let s = h.init_done().await;
    assert_eq!(
        c(&s).eq.value().map(|w| *w.shown()),
        Some(CambridgeEq {
            slot: EqSlot::Builtin(1),
            gains: ROCK
        })
    );
    let (_, transport, _) = h.ended().await;
    // an out line beyond the fixture (a 0a 03 write) would be a mismatch
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn no_reply_is_no_reply() {
    // the noise-control reply (1920 ms) is dropped; its GET left at 1900
    let text = INIT
        .lines()
        .filter(|l| !l.starts_with("1920 in"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let h = start(&text, None).await;
    h.at(6_850).await;
    let s = h.snapshot();
    assert_eq!(c(&s).noise_control, Reading::Error(ReadError::NotReadYet));
    h.at(6_950).await;
    let s = h.snapshot();
    assert_eq!(c(&s).noise_control, Reading::Error(ReadError::NoReply));
    // every other reading is unchanged
    assert_eq!(
        c(&s).voice_prompt,
        confirmed(VoicePrompt::English, snapshot_at(2020))
    );
    assert_eq!(c(&s).mono, confirmed(false, snapshot_at(2520)));
}

#[tokio::test(start_paused = true)]
async fn eq_changed_notification_rereads_bands_once() {
    // two notifications, one GET_USER_EQ_BANDS, answered with flat bands
    let flat = eq_reply([0; 7]);
    let text = init_then(&format!(
        "3000 in ff 04 00 00 00 1d 0a 82\n3000 in ff 04 00 00 00 1d 0a 82\n\
         3000 out ff 04 00 02 00 1d 0a 05 00 06\n3050 in {flat}\n"
    ));
    let mut h = start(&text, Some(3500)).await;
    let s = h
        .until("the flat bands", |s| {
            c(s).eq.value().map(|w| w.shown().gains) == Some(EqGains([0; 7]))
        })
        .await;
    assert_eq!(c(&s).eq.value().map(|w| w.shown().slot), Some(EqSlot::User));
    h.at(3_300).await;
    let (_, transport, _) = h.ended().await;
    // a second GET would be written past the last out line: a mismatch
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn gesture_changed_notification_rereads_that_gesture() {
    // the double-tap gesture (05) changed; it now holds volume up on the left
    let text = init_then(
        "3000 in ff 04 00 01 00 1d 16 80 05\n\
         3000 out ff 04 00 02 00 1d 16 04 05 00\n\
         3050 in ff 04 00 05 00 1d 17 04 05 40 83 80 10\n",
    );
    let mut h = start(&text, None).await;
    let s = h
        .until("the new double tap", |s| {
            touch(s, Side::Left, Gesture::Double)
                .value()
                .map(|w| *w.shown())
                == Some(TouchAction::VolumeUp)
        })
        .await;
    // 0x4083 is the right earpiece's next-track... and 0x8010 the left's volume up
    assert_eq!(
        touch(&s, Side::Right, Gesture::Double)
            .value()
            .map(|w| *w.shown()),
        Some(TouchAction::Previous)
    );
    assert_eq!(
        *touch(&s, Side::Left, Gesture::Double),
        confirmed(TouchAction::VolumeUp, snapshot_at(3050))
    );
}

#[tokio::test(start_paused = true)]
async fn unsolicited_set_reply_is_live() {
    // a SET reply for noise control (Anc) with no write pending
    let text = init_then("3000 in ff 04 00 01 0b 9e 01 0e 01\n");
    let mut h = start(&text, None).await;
    let s = h
        .until("the pushed mode", |s| {
            c(s).noise_control.value().map(|w| *w.shown()) == Some(NoiseControl::Anc)
        })
        .await;
    assert_eq!(
        c(&s).noise_control,
        confirmed(NoiseControl::Anc, live_at(3000))
    );
}

#[tokio::test(start_paused = true)]
async fn checksummed_frame_changes_nothing() {
    // derived-upstream: cambridgeBudsSocket.js :115-129 (the checksum flag 01 adds one byte); we
    // verify nothing, so the frame is dropped (plan call 3). Its mode would be Anc.
    let text = init_then(
        "3000 in ff 04 01 01 0b 9e 01 0d 01 aa\n3100 in ff 04 00 07 0b 9e 01 03 00 00 00 00 10 11 12\n",
    );
    let mut h = start(&text, None).await;
    let s = h
        .until("the push after it", |s| {
            matches!(part_battery(s, Part::Left), Some(Reading::Value { value, .. }) if value.percent.get() == 16)
        })
        .await;
    assert_eq!(
        c(&s).noise_control,
        confirmed(NoiseControl::Transparency, snapshot_at(1920))
    );
}

#[tokio::test(start_paused = true)]
async fn disconnect_makes_values_stale() {
    let mut h = start(INIT, Some(4000)).await;
    h.init_done().await;
    let (s, _, end) = h.ended().await;
    assert_eq!(s.link, LinkState::Lost { at: ms(4000) });
    let stale = Freshness::Stale { since: ms(4000) };
    let r = c(&s);
    assert!(matches!(r.noise_control, Reading::Value { freshness, .. } if freshness == stale));
    assert!(matches!(r.eq, Reading::Value { freshness, .. } if freshness == stale));
    assert!(matches!(r.ldac, Reading::Value { freshness, .. } if freshness == stale));
    assert!(matches!(s.firmware, Reading::Value { freshness, .. } if freshness == stale));
    assert!(
        s.battery
            .iter()
            .all(|p| matches!(p.reading, Reading::Value { freshness, .. } if freshness == stale))
    );
    assert!(
        r.touch
            .iter()
            .all(|t| matches!(t.action, Reading::Value { freshness, .. } if freshness == stale))
    );
    assert!(end.initialised);
}

// derived-upstream: the read requests are those of the init (postConnectInitialization :37-63),
// c7d169b; a refresh sends them again, each once (plan call 7).
#[tokio::test(start_paused = true)]
async fn refresh_requeues_reads() {
    // 17 GETs: firmware, battery, EQ slot and bands, four gestures, nine Cambridge settings; the
    // battery and noise-control ones are answered
    let gets = [
        "ff 04 00 00 00 1d 00 05",
        "ff 04 00 04 00 1d 1a 01 03 01 02 00",
        "ff 04 00 00 00 1d 0a 02",
        "ff 04 00 02 00 1d 0a 05 00 06",
        "ff 04 00 02 00 1d 16 04 00 00",
        "ff 04 00 02 00 1d 16 04 01 00",
        "ff 04 00 02 00 1d 16 04 05 00",
        "ff 04 00 02 00 1d 16 04 06 00",
        "ff 04 00 00 0b 9e 00 0d",
        "ff 04 00 00 0b 9e 00 06",
        "ff 04 00 00 0b 9e 00 09",
        "ff 04 00 00 0b 9e 00 15",
        "ff 04 00 00 0b 9e 02 01",
        "ff 04 00 00 0b 9e 02 07",
        "ff 04 00 00 0b 9e 02 09",
        "ff 04 00 00 0b 9e 02 0b",
        "ff 04 00 00 0b 9e 04 01",
    ];
    let mut tail = String::new();
    for (i, get) in gets.iter().enumerate() {
        let _ = writeln!(tail, "{} out {get}", 4000 + 100 * i);
    }
    // the battery reply (L50 R51 case 52) and the noise-control reply (Anc), both inside 5 s
    tail.push_str("6000 in ff 04 00 08 00 1d 1b 01 03 34 01 32 02 33 00 ff\n");
    tail.push_str("6000 in ff 04 00 01 0b 9e 01 0d 01\n");
    let text = init_then(&tail);
    let mut h = start(&text, Some(8000)).await;
    h.init_done().await;
    // the push at 3000 is not in this fixture; refresh once the init is read
    h.at(4_000).await;
    h.refresh().await;
    let s = h
        .until("the refreshed noise control", |s| {
            c(s).noise_control.value().map(|w| *w.shown()) == Some(NoiseControl::Anc)
        })
        .await;
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Value {
            value: battery(50),
            freshness: snapshot_at(6000)
        })
    );
    let (_, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// A request the session builds is the one the fixture lists.
#[test]
fn the_gesture_order_is_upstreams() {
    assert_eq!(
        Request::GetGesture(Gesture::Triple).frame().payload,
        vec![0x01, 0x00]
    );
}

// A reply that does not fit its layout is a typed error, never "not read yet" (coordinator
// ruling 2026-12-01). derived-upstream: cambridgeBudsSocket.js :100-265 reads each reply by a fixed
// layout, c7d169b; an empty noise-control reply has no mode byte.
#[tokio::test(start_paused = true)]
async fn a_reply_that_does_not_fit_is_a_typed_error() {
    let text = INIT.replace(
        "1920 in ff 04 00 01 0b 9e 01 0d 02",
        "1920 in ff 04 00 00 0b 9e 01 0d",
    );
    assert_ne!(text, INIT, "the fixture line to replace was not found");
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(
        c(&s).noise_control,
        Reading::Error(ReadError::InvalidValue {
            what: "reply length",
            raw: 0
        })
    );
    // the other readings are unaffected
    assert_eq!(
        c(&s).voice_prompt,
        confirmed(VoicePrompt::English, snapshot_at(2020))
    );
}

// derived-upstream: the init exchange of `a100_init_derived.txt` (postConnectInitialization :37-63),
// c7d169b, with the noise control reply (the line at 1920 ms) removed; a read that is never
// answered fails after 5 s (plan call 7). The recurring defect of the brief: a value left Stale by
// the last link, whose re-read on the new link gets no reply, must end as `NoReply`, not stay Stale.
#[tokio::test(start_paused = true)]
async fn a_stale_value_whose_reread_is_dropped_ends_in_no_reply() {
    let mut first = start(INIT, Some(4000)).await;
    first.init_done().await;
    let (stale, _, _) = first.ended().await;
    assert!(matches!(
        c(&stale).noise_control,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
    let mut dropped = String::new();
    for line in INIT.lines().filter(|l| !l.starts_with("1920 in ")) {
        let _ = writeln!(dropped, "{line}");
    }
    let second = start_with(&dropped, None, stale).await;
    second.at(6_950).await;
    let s = second.snapshot();
    assert_eq!(
        c(&s).noise_control,
        Reading::Error(ReadError::NoReply),
        "{:?}",
        c(&s).noise_control
    );
    assert!(matches!(
        c(&s).dynamic_eq,
        Reading::Value {
            freshness: Freshness::Snapshot { .. },
            ..
        }
    ));
}
