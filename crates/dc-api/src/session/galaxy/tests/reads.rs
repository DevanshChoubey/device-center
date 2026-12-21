//! What the session reads at init, from pushes, on refresh and when the link drops.

use dc_core::{DeviceClass, DeviceId, LinkState};
use dc_protocol::galaxy::messages::{
    AmbientCustom, ConversationTimeout, CycleSet, GalaxyEq, NoiseControl, NoiseCycle, WearState,
};

use super::*;
use crate::{TouchAction, TouchHold};

fn unsupported<T>(r: &Reading<T>) -> bool {
    matches!(r, Reading::Unsupported { reason } if reason == "not reported by this firmware")
}

/// Every freshness in the snapshot, with a name: three battery parts, the firmware, two wear
/// parts and the thirteen settings.
fn freshnesses(s: &DeviceSnapshot) -> Vec<(&'static str, Option<Freshness>)> {
    fn f<T>(r: &Reading<T>) -> Option<Freshness> {
        match r {
            Reading::Value { freshness, .. } => Some(*freshness),
            Reading::Unsupported { .. } | Reading::Error(_) => None,
        }
    }
    let g = s.galaxy.as_ref().unwrap();
    let mut out = vec![
        ("left battery", part_battery(s, Part::Left).and_then(f)),
        ("right battery", part_battery(s, Part::Right).and_then(f)),
        ("case battery", part_battery(s, Part::Case).and_then(f)),
        ("firmware", f(&s.firmware)),
        ("left wear", f(&g.wear[0].reading)),
        ("right wear", f(&g.wear[1].reading)),
    ];
    out.extend([
        ("noise control", f(&g.noise_control)),
        ("ambient level", f(&g.ambient_level)),
        ("anc level", f(&g.anc_level)),
        ("noise cycle", f(&g.noise_cycle)),
        ("detect conversations", f(&g.detect_conversations)),
        ("conversation timeout", f(&g.conversation_timeout)),
        ("eq", f(&g.eq)),
        ("stereo balance", f(&g.stereo_balance)),
        ("touch lock", f(&g.touch_lock)),
        ("touch and hold", f(&g.touch_and_hold)),
        ("sidetone", f(&g.sidetone)),
        ("one earbud", f(&g.one_earbud)),
        ("outside double tap", f(&g.outside_double_tap)),
        ("ambient custom", f(&g.ambient_custom)),
        ("low latency", f(&g.low_latency)),
    ]);
    out
}

#[expect(
    clippy::too_many_lines,
    reason = "one assertion per reading, each with its own provenance"
)]
#[tokio::test(start_paused = true)]
async fn init_reads_every_pro_reading_as_snapshot() {
    let mut h = start(INIT, None).await;
    let s = h.init_done().await;
    let at = snapshot_at(40);
    // derived-upstream: galaxyBudsSocket.js:_parseExtendedStatusUpdate :526-690 (Pro branch):
    // bytes 2, 3 and 7 are left 0x48 = 72, right 0x41 = 65, case 0x28 = 40; the Pro has no
    // charging state, so charging is unknown (plan call 9), c7d169b; reply at fixture time 40
    assert_eq!(
        s.battery,
        parts_value(
            Reading::Value {
                value: battery(72),
                freshness: at
            },
            Reading::Value {
                value: battery(65),
                freshness: at
            },
            Reading::Value {
                value: battery(40),
                freshness: at
            },
        )
    );
    // derived-upstream: plan call 7: firmware comes from a 0x68 push only, none has arrived
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReported));
    let g = s.galaxy.unwrap();
    // derived-upstream: byte 6 = 0x12: left high nibble 1 (Wearing), right low nibble 2 (Idle)
    // (_processEar, galaxyBudsConfig.js GalaxyBudsEarDetectionState :134-140), c7d169b
    assert_eq!(
        g.wear,
        vec![
            PartReading {
                part: Part::Left,
                reading: Reading::Value {
                    value: WearState::Wearing,
                    freshness: at
                }
            },
            PartReading {
                part: Part::Right,
                reading: Reading::Value {
                    value: WearState::Idle,
                    freshness: at
                }
            },
        ]
    );
    // derived-upstream: galaxyBudsSocket.js _parseExtendedStatusUpdate :526-690 at c7d169b, read
    // at the offsets of the frame's 37-byte payload (revision 9):
    //   byte 12 = 0x02 -> _processNCModes :617 -> GalaxyBudsAnc.AmbientSound (config :127-132);
    //   byte 23 = 0x02 -> _processAmbientVolume :621 -> ambient level 2;
    //   byte 24 = 0x01 -> _recvNoiseReductionLevel :622 -> noise-cancelling level 1;
    //   byte 9 = 0x03 -> _processEqPresets :582 -> 3 - 1 = 2 = EqPresets.Dynamic (config :149-155);
    //   byte 10 = 0x00 -> _recvTouchpadLock :603, `=== 1` is false -> not locked;
    //   byte 21 = 0x56 -> _recvNoiseControlCycle :619 (bits 0-2 right: off 0, ambient 1, anc 1;
    //     bits 4-6 left: off 1, ambient 0, anc 1; :382-406);
    //   byte 26 = 0x01 -> _recvDetectConversations :625, byte 27 = 0x01 -> :626 duration 1
    //     (the 5/10/15 s labels of the values [0, 1, 2]: configureWindow.js:249-250);
    //   byte 29 = 0x10 -> _recvStereoBal :631 -> 16; byte 31 = 0x01 -> :634 double tap on;
    //   byte 32 = 0x00 -> :637 one earbud off; bytes 33-35 = 01 32 02 -> :638
    //     _recvAmbientCustomization (:474-481: on, left 0x32 >> 4 = 3, right 0x32 & 0xF = 2, tone 2);
    //   byte 36 = 0x00 -> :642 sidetone off.
    assert_eq!(g.noise_control, confirmed(NoiseControl::Ambient, at));
    assert_eq!(g.ambient_level, confirmed(2, at));
    assert_eq!(g.anc_level, confirmed(1, at));
    assert_eq!(g.eq, confirmed(GalaxyEq::Dynamic, at));
    assert_eq!(g.touch_lock, confirmed(false, at));
    // derived-upstream: byte 11 = 0x21 -> _recvTouchpadOptionL/R :606-607 (high nibble 2 left,
    // low nibble 1 right); deviceConfigs/GalaxyBudsPro.js touchOptions :36-38 gives
    // voiceAssistant 1 and noiseControl 2, c7d169b
    assert_eq!(
        g.touch_and_hold,
        confirmed(
            TouchHold {
                left: TouchAction::NoiseControl,
                right: TouchAction::VoiceAssistant,
            },
            at
        )
    );
    let cycle = NoiseCycle {
        left: CycleSet {
            off: true,
            ambient: false,
            anc: true,
            adaptive: false,
        },
        right: CycleSet {
            off: false,
            ambient: true,
            anc: true,
            adaptive: false,
        },
    };
    assert_eq!(g.noise_cycle, confirmed(cycle, at));
    assert_eq!(g.detect_conversations, confirmed(true, at));
    assert_eq!(
        g.conversation_timeout,
        confirmed(ConversationTimeout::Seconds10, at)
    );
    assert_eq!(g.stereo_balance, confirmed(16, at));
    assert_eq!(g.outside_double_tap, confirmed(true, at));
    assert_eq!(g.one_earbud, confirmed(false, at));
    assert_eq!(
        g.ambient_custom,
        confirmed(
            AmbientCustom {
                enabled: true,
                left: 3,
                right: 2,
                tone: 2
            },
            at
        )
    );
    assert_eq!(g.sidetone, confirmed(false, at));
    // derived-doc: GalaxyBudsClient ExtendedStatusUpdateDecoder.cs:340 (byte 8), 9896f5e; it is 0x00.
    assert_eq!(g.low_latency, confirmed(false, at));
    // our rule A2: every reading but the firmware (no 0x68 yet) is a snapshot at 40, and the
    // link shows connected from the start (rule D3)
    let s = h.state.borrow().clone();
    for (name, freshness) in freshnesses(&s) {
        if name != "firmware" {
            assert_eq!(freshness, Some(at), "{name}");
        }
    }
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(s.name.as_deref(), Some("Pocket Buds"));
    assert_eq!(s.model, Some("Galaxy Buds Pro"));
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn pushes_are_live() {
    let mut h = start(INIT, None).await;
    let s = h
        .until("the noise-control push", |s| {
            s.galaxy.as_ref().is_some_and(|g| {
                g.noise_control.value()
                    == Some(&WriteState::Confirmed(NoiseControl::NoiseReduction))
            })
        })
        .await;
    // derived-upstream: galaxyBudsSocket.js:_parseStatusUpdate :507-524 (0x60 battery and wear
    // applied, plan call 5; upstream parses it but never calls _processBattery), frame at 900:
    // left 0x47 = 71, right 0x41 = 65, wear 0x11 = both Wearing, case 0x28 = 40, c7d169b
    let battery_at = live_at(900);
    assert_eq!(
        s.battery,
        parts_value(
            Reading::Value {
                value: battery(71),
                freshness: battery_at
            },
            Reading::Value {
                value: battery(65),
                freshness: battery_at
            },
            Reading::Value {
                value: battery(40),
                freshness: battery_at
            },
        )
    );
    let g = s.galaxy.as_ref().unwrap();
    for part in &g.wear {
        assert_eq!(
            part.reading,
            Reading::Value {
                value: WearState::Wearing,
                freshness: battery_at
            },
            "{:?}",
            part.part
        );
    }
    // derived-upstream: galaxyBudsSocket.js:_parseFirmwareVersion :224-232 (payload bytes 2..14),
    // frame at 950, c7d169b
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "R190XXU0AUA1".to_owned(),
            freshness: live_at(950),
        }
    );
    // derived-upstream: galaxyBudsSocket.js processData NOISE_CONTROLS_UPDATE :199-202 (0x77,
    // payload 01 = noise reduction, galaxyBudsConfig.js GalaxyBudsAnc), frame at 1000, c7d169b
    assert_eq!(
        g.noise_control,
        confirmed(NoiseControl::NoiseReduction, live_at(1000))
    );
    // a push changes only what it carries: the rest is still the snapshot of the reply
    assert_eq!(g.eq, confirmed(GalaxyEq::Dynamic, snapshot_at(40)));
    assert_eq!(g.sidetone, confirmed(false, snapshot_at(40)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn init_sends_no_debug_serial() {
    // derived-upstream: upstream asks for the debug serial (0x29) after the first extended
    // status (galaxyBudsSocket.js :165-171); we never do (plan call 6, privacy). The replay is in
    // lockstep and the fixture's only `out` lines are 0x61 and 0x88
    // (`fixture_frames_are_the_task_frames`), so a 0x29 frame would be a mismatch.
    let mut h = start(INIT, None).await;
    h.until("the last push", |s| {
        s.galaxy.as_ref().is_some_and(|g| {
            g.noise_control.value() == Some(&WriteState::Confirmed(NoiseControl::NoiseReduction))
        })
    })
    .await;
    h.at(3_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: galaxyBudsSocket.js:postConnectInitialization :220-222 asks once, and
// :165-171 sends the manager info on the first extended status; we wait 5 s (plan call 6) and
// then show `NoReply`. A push that arrives meanwhile is not erased, and a late first extended
// status is still the first: it is a push (Live) and releases the manager info, c7d169b.
#[tokio::test(start_paused = true)]
async fn no_reply_is_no_reply_and_pushes_still_apply() {
    let fixture = format!(
        "# provenance: derived-upstream\n0 out {OUT_STATUS}\n\
         2000 in fd 04 00 77 01 ef 81 dd\n\
         7000 in {PRO_STATUS}\n\
         7001 out {OUT_MANAGER_INFO}\n7001 out {OUT_ALL_DATA}\n"
    );
    let mut h = start(&fixture, None).await;
    // a push inside the 5 s wait stays
    let s = h
        .until("the push", |s| {
            s.galaxy
                .as_ref()
                .is_some_and(|g| g.noise_control.value().is_some())
        })
        .await;
    let g = s.galaxy.as_ref().unwrap();
    assert_eq!(
        g.noise_control,
        confirmed(NoiseControl::NoiseReduction, live_at(2000))
    );
    // after 5 s: everything else says the device did not reply, and nothing is a value
    let s = h
        .until("no reply", |s| {
            s.firmware == Reading::Error(ReadError::NoReply)
        })
        .await;
    let g = s.galaxy.as_ref().unwrap();
    assert_eq!(
        g.noise_control,
        confirmed(NoiseControl::NoiseReduction, live_at(2000))
    );
    let no_reply = |name: &str, r: Option<Freshness>| {
        if name != "noise control" {
            assert_eq!(r, None, "{name}");
        }
    };
    for (name, freshness) in freshnesses(&s) {
        no_reply(name, freshness);
    }
    assert!(
        s.battery
            .iter()
            .all(|p| p.reading == Reading::Error(ReadError::NoReply))
    );
    assert_eq!(g.eq, Reading::Error(ReadError::NoReply));
    assert_eq!(g.wear[0].reading, Reading::Error(ReadError::NoReply));
    // the late status is a push: Live, and it releases the manager info (the `out` at 7001)
    let s = h
        .until("the late status", |s| {
            part_battery(s, Part::Left).is_some_and(|r| r.value().is_some())
        })
        .await;
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Value {
            value: battery(72),
            freshness: live_at(7000)
        })
    );
    h.at(8_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (_, _, end) = h.ended().await;
    assert!(end.initialised);
}

/// The init exchange with a left bud level of `left`, a right of `right` and a case of `case`
/// (payload bytes 2, 3 and 7 of the extended status).
async fn battery_case(left: u8, right: u8, case: u8) -> DeviceSnapshot {
    let mut payload = status_payload();
    payload[2] = left;
    payload[3] = right;
    payload[7] = case;
    let mut h = start(&init_with(&payload, ""), None).await;
    h.init_done().await
}

fn snapshot_battery(percent: u8) -> Reading<Battery> {
    Reading::Value {
        value: battery(percent),
        freshness: snapshot_at(40),
    }
}

// derived-upstream: galaxyBudsSocket.js:_processBattery :251-293: a bud at 0 is `disconnected`,
// a case above 100 is treated as 0 and is `disconnected` too (c7d169b). Plan call 9: those are
// `Error(NotReported)`, neither 0% nor the previous value.
#[tokio::test(start_paused = true)]
async fn zero_bud_level_is_not_reported() {
    let s = battery_case(0, 65, 40).await;
    assert_eq!(
        s.battery,
        parts_value(
            Reading::Error(ReadError::NotReported),
            snapshot_battery(65),
            snapshot_battery(40)
        )
    );
    let s = battery_case(72, 0, 40).await;
    assert_eq!(
        s.battery,
        parts_value(
            snapshot_battery(72),
            Reading::Error(ReadError::NotReported),
            snapshot_battery(40)
        )
    );
}

#[tokio::test(start_paused = true)]
async fn case_over_100_is_not_reported() {
    // 101 is above 100, 255 is the "no case" value upstream defaults to (`battery.case ?? 255`,
    // :255), and 0 is a case that is not there (`caseLevel === 0`, :270-271)
    for case in [101, 255, 0] {
        let s = battery_case(72, 65, case).await;
        assert_eq!(
            s.battery,
            parts_value(
                snapshot_battery(72),
                snapshot_battery(65),
                Reading::Error(ReadError::NotReported)
            ),
            "case {case}"
        );
    }
    // 100 is a level
    let s = battery_case(72, 65, 100).await;
    assert_eq!(part_battery(&s, Part::Case), Some(&snapshot_battery(100)));
}

// our rule A1 (plan call 9): upstream passes a bud above 100 through (:251-293); a level above
// 100 is not a percentage, so it is an invalid value, not clamped and not "not reported"
#[tokio::test(start_paused = true)]
async fn bud_over_100_is_invalid() {
    let s = battery_case(101, 65, 40).await;
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: 101
        }))
    );
    assert_eq!(part_battery(&s, Part::Right), Some(&snapshot_battery(65)));
    let s = battery_case(72, 200, 40).await;
    assert_eq!(
        part_battery(&s, Part::Right),
        Some(&Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: 200
        }))
    );
}

#[tokio::test(start_paused = true)]
async fn disconnect_makes_values_stale() {
    let mut h = start(INIT, Some(2000)).await;
    h.until("the last push", |s| {
        s.galaxy.as_ref().is_some_and(|g| {
            g.noise_control.value() == Some(&WriteState::Confirmed(NoiseControl::NoiseReduction))
        })
    })
    .await;
    let (s, transport, end) = h.ended().await;
    // our rule A2: every value turns stale at the drop (2000) and keeps what it said
    assert_eq!(s.link, LinkState::Lost { at: ms(2000) });
    let stale = Freshness::Stale { since: ms(2000) };
    let all = freshnesses(&s);
    // the readings `freshnesses` lists, low latency (6d1986a) among them
    assert_eq!(all.len(), 21);
    for (name, freshness) in all {
        assert_eq!(freshness, Some(stale), "{name}");
    }
    assert_eq!(
        s.battery,
        parts_value(
            Reading::Value {
                value: battery(71),
                freshness: stale
            },
            Reading::Value {
                value: battery(65),
                freshness: stale
            },
            Reading::Value {
                value: battery(40),
                freshness: stale
            },
        )
    );
    let g = s.galaxy.as_ref().unwrap();
    assert_eq!(
        g.noise_control,
        confirmed(NoiseControl::NoiseReduction, stale)
    );
    assert_eq!(g.eq, confirmed(GalaxyEq::Dynamic, stale));
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "R190XXU0AUA1".to_owned(),
            freshness: stale
        }
    );
    assert!(end.initialised);
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: galaxyBudsSocket.js:postConnectInitialization :220-222: a request for the
// extended status is the empty 0x61 frame; its reply is a snapshot (we asked for it), plan call 1
#[tokio::test(start_paused = true)]
async fn refresh_sends_one_0x61() {
    let mut payload = status_payload();
    payload[2] = 70;
    let fixture = format!(
        "{INIT}3000 out {OUT_STATUS}\n3010 in {}\n",
        frame_hex(0x61, &payload)
    );
    let mut h = start(&fixture, None).await;
    h.until("the last push", |s| {
        s.galaxy.as_ref().is_some_and(|g| {
            g.noise_control.value() == Some(&WriteState::Confirmed(NoiseControl::NoiseReduction))
        })
    })
    .await;
    h.at(3_000).await;
    h.refresh().await;
    let s = h
        .until("the refreshed status", |s| {
            part_battery(s, Part::Left).and_then(Reading::value) == Some(&battery(70))
        })
        .await;
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&snapshot_battery_at(70, 3010))
    );
    // the reply replaces every setting it carries as a snapshot, the push-only firmware stays
    let g = s.galaxy.as_ref().unwrap();
    assert_eq!(
        g.noise_control,
        confirmed(NoiseControl::Ambient, snapshot_at(3010))
    );
    assert_eq!(s.firmware.value().map(String::as_str), Some("R190XXU0AUA1"));
    // lockstep: exactly one more 0x61 went out, and no second manager info
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

fn snapshot_battery_at(percent: u8, t: i64) -> Reading<Battery> {
    Reading::Value {
        value: battery(percent),
        freshness: snapshot_at(t),
    }
}

// our rule A2 (plan call 1 risk): a refresh nobody answers leaves every value as it was, each
// with the time it was read; nothing is shown as newer than it is
#[tokio::test(start_paused = true)]
async fn unanswered_refresh_keeps_values_with_their_own_time() {
    let fixture = format!("{INIT}3000 out {OUT_STATUS}\n");
    let mut h = start(&fixture, None).await;
    h.until("the last push", |s| {
        s.galaxy.as_ref().is_some_and(|g| {
            g.noise_control.value() == Some(&WriteState::Confirmed(NoiseControl::NoiseReduction))
        })
    })
    .await;
    let before = h.state.borrow().clone();
    h.at(3_000).await;
    h.refresh().await;
    h.at(10_000).await;
    assert_eq!(*h.state.borrow(), before);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A2 and plan call 1: while a 0x61 of ours is unanswered a second refresh sends nothing
// (the lockstep fixture has one `out` for both), and the one reply is a snapshot at its own time
#[tokio::test(start_paused = true)]
async fn refresh_while_a_status_is_in_flight_sends_nothing() {
    let mut payload = status_payload();
    payload[2] = 70;
    let fixture = format!(
        "{INIT}3000 out {OUT_STATUS}\n3200 in {}\n",
        frame_hex(0x61, &payload)
    );
    let mut h = start(&fixture, None).await;
    h.until("the last push", |s| {
        s.galaxy.as_ref().is_some_and(|g| {
            g.noise_control.value() == Some(&WriteState::Confirmed(NoiseControl::NoiseReduction))
        })
    })
    .await;
    h.at(3_000).await;
    h.refresh().await;
    h.at(3_100).await;
    h.refresh().await;
    h.at(3_150).await;
    // still the old reading: the reply has not come
    assert_ne!(
        part_battery(&h.state.borrow(), Part::Left).and_then(Reading::value),
        Some(&battery(70))
    );
    let s = h
        .until("the refreshed status", |s| {
            part_battery(s, Part::Left).and_then(Reading::value) == Some(&battery(70))
        })
        .await;
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&snapshot_battery_at(70, 3200))
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A2 and plan call 1: a refresh that arrives before the first status, while the init
// still waits, is moot: nothing extra is sent, and the late reply is a snapshot with the manager
// info after it, as upstream (:165-170)
#[tokio::test(start_paused = true)]
async fn refresh_before_the_first_status_sends_nothing_extra() {
    let fixture = format!(
        "# provenance: derived-upstream\n0 out {OUT_STATUS}\n3000 in {PRO_STATUS}\n3001 out {OUT_MANAGER_INFO}\n3001 out {OUT_ALL_DATA}\n"
    );
    let mut h = start(&fixture, None).await;
    h.at(1_000).await;
    h.refresh().await;
    h.at(2_000).await;
    // nothing is known yet: no reading is shown as a value
    assert_eq!(
        h.state
            .borrow()
            .galaxy
            .as_ref()
            .and_then(|g| g.noise_control.value().cloned()),
        None
    );
    let s = h.init_done().await;
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&snapshot_battery_at(72, 3000))
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A2 and plan call 1: after the init gave up (no reply in 5 s, every reading NoReply) a
// refresh asks again with one 0x61; its reply is a snapshot and releases the manager info
#[tokio::test(start_paused = true)]
async fn refresh_after_no_reply_asks_again_and_reads_as_snapshot() {
    let fixture = format!(
        "# provenance: derived-upstream\n0 out {OUT_STATUS}\n6000 out {OUT_STATUS}\n6040 in {PRO_STATUS}\n6041 out {OUT_MANAGER_INFO}\n6041 out {OUT_ALL_DATA}\n"
    );
    let mut h = start(&fixture, None).await;
    h.until("the no-reply result", |s| {
        s.galaxy
            .as_ref()
            .is_some_and(|g| g.eq == Reading::Error(ReadError::NoReply))
    })
    .await;
    h.at(6_000).await;
    h.refresh().await;
    let s = h.init_done().await;
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&snapshot_battery_at(72, 6040))
    );
    assert_eq!(
        s.galaxy.as_ref().unwrap().noise_control,
        confirmed(NoiseControl::Ambient, snapshot_at(6040))
    );
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: galaxyBudsSocket.js processData :165-172: an extended status is parsed
// whenever it arrives, and the manager info goes out only for the first. A 0x61 nobody asked
// for is a push: Live.
#[tokio::test(start_paused = true)]
async fn an_unrequested_status_is_live() {
    let mut payload = status_payload();
    payload[3] = 60;
    let fixture = format!("{INIT}3000 in {}\n", frame_hex(0x61, &payload));
    let mut h = start(&fixture, None).await;
    let s = h
        .until("the unrequested status", |s| {
            part_battery(s, Part::Right).and_then(Reading::value) == Some(&battery(60))
        })
        .await;
    assert_eq!(
        part_battery(&s, Part::Right),
        Some(&Reading::Value {
            value: battery(60),
            freshness: live_at(3000)
        })
    );
    h.at(5_000).await;
    // no second 0x88: the fixture has no `out` line for one
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A9: a frame that does not decode (bad CRC; a 0x60 too short to hold its battery) is
// logged by id and changes nothing, and the session goes on to the next frame
#[tokio::test(start_paused = true)]
async fn a_bad_frame_changes_nothing() {
    let short_60 = frame_hex(0x60, &[0x00, 0x47, 0x41]);
    let fixture = format!(
        "{INIT}2000 in fd 04 00 77 02 ef 81 dd\n2100 in {short_60}\n2200 in fd 04 00 84 03 3f e7 dd\n"
    );
    let mut h = start(&fixture, None).await;
    let before = h
        .until("the last push", |s| {
            s.galaxy.as_ref().is_some_and(|g| {
                g.noise_control.value()
                    == Some(&WriteState::Confirmed(NoiseControl::NoiseReduction))
            })
        })
        .await;
    let after = h
        .until("the ambient level push", |s| {
            s.galaxy
                .as_ref()
                .is_some_and(|g| g.ambient_level.value() == Some(&WriteState::Confirmed(3)))
        })
        .await;
    // derived-upstream: galaxyBudsSocket.js processData AMBIENT_VOLUME :189-192 (0x84,
    // payload[0] is the level; the frame carries payload [03]), c7d169b
    let mut expected = before;
    expected.galaxy.as_mut().unwrap().ambient_level = confirmed(3, live_at(2200));
    assert_eq!(after, expected);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: galaxyBudsSocket.js processData :150-215: ids 0x81 (ambient on/off) and
// 0x9B (noise reduction on/off) are handled upstream for models without combined noise control
// (`_processAmbientMode`, `_processNCOnOff`); the Pro has it, so they change nothing, c7d169b.
// An unknown id changes nothing either (rule A9).
#[tokio::test(start_paused = true)]
async fn ambient_and_noise_reduction_pushes_are_ignored_on_the_pro() {
    let fixture = format!(
        "{INIT}2000 in {}\n2100 in {}\n2200 in {}\n2300 in fd 04 00 84 03 3f e7 dd\n",
        frame_hex(0x81, &[1]),
        frame_hex(0x9B, &[0]),
        frame_hex(0xEE, &[1, 2, 3]),
    );
    let mut h = start(&fixture, None).await;
    let before = h
        .until("the last push", |s| {
            s.galaxy.as_ref().is_some_and(|g| {
                g.noise_control.value()
                    == Some(&WriteState::Confirmed(NoiseControl::NoiseReduction))
            })
        })
        .await;
    let after = h
        .until("the ambient level push", |s| {
            s.galaxy
                .as_ref()
                .is_some_and(|g| g.ambient_level.value() == Some(&WriteState::Confirmed(3)))
        })
        .await;
    let mut expected = before;
    expected.galaxy.as_mut().unwrap().ambient_level = confirmed(3, live_at(2300));
    assert_eq!(after, expected);
}

// our rule A5: a setting the session refuses sends nothing (lockstep: the fixture has no `out`
// line for it) and leaves nothing pending. (Before writes were ported this asserted the stand-in
// answer; the confirmed writes are in `writes.rs`.)
#[tokio::test(start_paused = true)]
async fn a_setting_is_refused_and_sends_nothing() {
    let mut h = start(INIT, None).await;
    h.init_done().await;
    h.at(2_000).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(9))).await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::InvalidValue {
            what: "ambient level"
        })
    );
    h.at(3_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    // and nothing in the snapshot is pending
    let s = h.state.borrow().clone();
    let g = s.galaxy.as_ref().unwrap();
    assert_eq!(g.ambient_level, confirmed(2, snapshot_at(40)));
    assert_eq!(g.touch_lock, confirmed(false, snapshot_at(40)));
}

// derived-upstream: galaxyBudsSocket.js _parseExtendedStatusUpdate :630-642: stereo balance
// needs revision 5, outside double tap 7, one earbud and custom ambient 8, sidetone 9 (checked
// before the payload length); rev 4 with 29 bytes carries none of them, c7d169b. Plan call 8:
// such a reading is Unsupported, "not reported by this firmware".
#[tokio::test(start_paused = true)]
async fn fields_the_firmware_lacks_are_unsupported() {
    let mut payload = status_payload();
    payload[0] = 4;
    payload.truncate(29);
    let mut h = start(&init_with(&payload, ""), None).await;
    let s = h.init_done().await;
    let g = s.galaxy.as_ref().unwrap();
    assert!(unsupported(&g.stereo_balance));
    assert!(unsupported(&g.outside_double_tap));
    assert!(unsupported(&g.one_earbud));
    assert!(unsupported(&g.ambient_custom));
    assert!(unsupported(&g.sidetone));
    // what the payload does carry is read
    assert_eq!(
        g.noise_control,
        confirmed(NoiseControl::Ambient, snapshot_at(40))
    );
    assert_eq!(part_battery(&s, Part::Left), Some(&snapshot_battery(72)));
}

// derived-upstream: configureWindow.js ambient level range (ambientVolumeMax = 3 on the Pro,
// GalaxyBudsPro.js), c7d169b; our rule A1: a level outside the range is an invalid value, not
// clamped, and the other readings are still read
#[tokio::test(start_paused = true)]
async fn an_out_of_range_byte_is_an_invalid_value() {
    let mut payload = status_payload();
    payload[23] = 9;
    let mut h = start(&init_with(&payload, ""), None).await;
    let s = h.init_done().await;
    let g = s.galaxy.as_ref().unwrap();
    assert_eq!(
        g.ambient_level,
        Reading::Error(ReadError::InvalidValue {
            what: "ambient level",
            raw: 9
        })
    );
    assert_eq!(g.anc_level, confirmed(1, snapshot_at(40)));
}

// our rule A1 (carried from the Task 6 review): the advanced touch lock has no wire form yet
// (`MessageError::NotPorted`), so byte 10 of the status is not read as the lock of a model that
// has it, and the reading says why
#[tokio::test(start_paused = true)]
async fn an_advanced_touch_lock_is_never_read_from_the_status() {
    let mut model = *pro();
    model.caps.advanced_touch_lock = true;
    let model: &'static GalaxyModel = Box::leak(Box::new(model));
    let mut h = start_model(INIT, model, None).await;
    let s = h.init_done().await;
    let g = s.galaxy.unwrap();
    assert_eq!(
        g.touch_lock,
        Reading::Unsupported {
            reason: "the advanced touch lock on Galaxy Buds Pro is not supported yet".to_owned()
        }
    );
    assert_eq!(g.eq, confirmed(GalaxyEq::Dynamic, snapshot_at(40)));
}

// derived-upstream: galaxyBudsSocket.js:_recvDetectConversationsDuration :416-419 folds a value
// above 2 into 1 (10 s); configureWindow.js:249-250 lists only 0, 1 and 2, c7d169b. Our rule A1:
// byte 27 = 3 is shown as the value we cannot name, never as 10 s (docs/upstream-sync.md).
#[tokio::test(start_paused = true)]
async fn a_conversation_timeout_above_2_is_not_folded_into_10_s() {
    let mut payload = status_payload();
    payload[27] = 3;
    let mut h = start(&init_with(&payload, ""), None).await;
    let s = h.init_done().await;
    let g = s.galaxy.as_ref().unwrap();
    assert_eq!(
        g.conversation_timeout,
        confirmed(ConversationTimeout::Unknown(3), snapshot_at(40))
    );
    assert_ne!(
        g.conversation_timeout,
        confirmed(ConversationTimeout::Seconds10, snapshot_at(40))
    );
}

#[tokio::test(start_paused = true)]
async fn close_ends_the_session_and_turns_values_stale() {
    let mut h = start(INIT, None).await;
    h.init_done().await;
    h.at(2_000).await;
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (s, transport, end) = h.ended().await;
    assert!(end.initialised);
    assert_eq!(
        s.link,
        LinkState::NotConnected {
            last_seen: Some(ms(2000))
        }
    );
    for (name, freshness) in freshnesses(&s) {
        assert_eq!(
            freshness,
            Some(Freshness::Stale { since: ms(2000) }),
            "{name}"
        );
    }
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// our rule A1/A2 (plan call 7, final-review m1): firmware only ever comes from a 0x68 push on
// this link. A firmware value left Stale by the previous link is not carried over a new
// extended status; until a 0x68 arrives on this link it is "not reported", so the reading
// can settle.
#[test]
fn a_stale_firmware_from_the_last_link_is_not_reported_after_a_status() {
    use dc_protocol::galaxy::frame::Frame;
    use dc_protocol::galaxy::messages::{Message, decode};

    use super::super::values::{apply_extended, apply_firmware};

    let model = pro();
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(model.name),
        Some(DeviceClass::Earbuds),
    );
    galaxy_unreadable(&mut s, model, &ReadError::NotConnected);
    s.firmware = Reading::Value {
        value: "R190XXU0AUA1".to_owned(),
        freshness: Freshness::Stale { since: ms(2000) },
    };
    let frame = Frame {
        id: 0x61,
        payload: status_payload(),
    };
    let Ok(Message::ExtendedStatus(status)) = decode(&frame, model) else {
        panic!("the fixture status decodes");
    };
    apply_extended(&mut s, model, &status, snapshot_at(3040));
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReported));

    // a firmware that is live (or a snapshot) on this link is kept
    apply_firmware(&mut s, "R190XXU0AUA1".to_owned(), live_at(3050));
    apply_extended(&mut s, model, &status, snapshot_at(3060));
    assert_eq!(s.firmware.value().map(String::as_str), Some("R190XXU0AUA1"));
}

// our rule A1 and A2: the link is up and the device has not answered yet, so no reading is "not
// connected" (that is false on a connected link); each is "not read yet", and a part keeps its
// place. The harness seeds the snapshot as the manager does before a first link.
#[tokio::test(start_paused = true)]
async fn a_session_start_says_not_read_yet_not_not_connected() {
    let mut h = start(INIT, None).await;
    let s = h
        .until("link up", |s| matches!(s.link, LinkState::Connected { .. }))
        .await;
    assert!(
        s.galaxy
            .as_ref()
            .is_some_and(|g| g.noise_control.value().is_none()),
        "the status has not been read yet"
    );
    let g = s.galaxy.as_ref().unwrap();
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReadYet));
    assert!(!s.battery.is_empty(), "the parts keep their place");
    for part in &s.battery {
        assert_eq!(
            part.reading,
            Reading::Error(ReadError::NotReadYet),
            "{:?}",
            part.part
        );
    }
    assert_eq!(g.noise_control, Reading::Error(ReadError::NotReadYet));
    assert_eq!(g.eq, Reading::Error(ReadError::NotReadYet));
}

// our rule A1: a reading that said another app holds the channel is no longer true once this
// session holds it, and it is not "not connected" either: it has not been read on this link yet.
#[test]
fn a_busy_reading_goes_back_to_not_read_yet() {
    use super::super::values::{NotBusy, visit};

    let model = pro();
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(model.name),
        Some(DeviceClass::Earbuds),
    );
    galaxy_unreadable(&mut s, model, &ReadError::ControlChannelBusy);
    visit(&mut s, &mut NotBusy);
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReadYet));
    let g = s.galaxy.as_ref().unwrap();
    assert_eq!(g.noise_control, Reading::Error(ReadError::NotReadYet));
}

// derived-doc: GalaxyBudsClient `DebugGetAllDataDecoder.cs` (`VersionDataToString`, Buds+ to Buds
// Core) and `Constants.cs` (`BuildPrefix` "R190" for the Buds Pro), commit
// 591e7243a676065677c948d85ba343ebeaeeb2a6: version bytes 01 60 01 -> "R190XXU0AUA1". The rest of
// the payload (touch firmware, two fictional addresses) is not read. Not checked on hardware.
const ALL_DATA_REPLY: [u8; 18] = [
    0x01, 0x11, 0x01, 0x60, 0x01, 0x07, 2, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0, 2,
];

// The firmware comes from the reply to the 0x26 sent once after the manager info; it is our
// request, so the reading is a snapshot at the reply's time.
#[tokio::test(start_paused = true)]
async fn the_all_data_reply_reads_the_firmware() {
    let fixture = init_with(
        &status_payload(),
        &format!("60 in {}\n", frame_hex(0x26, &ALL_DATA_REPLY)),
    );
    let mut h = start(&fixture, None).await;
    let s = h
        .until("the firmware", |s| s.firmware.value().is_some())
        .await;
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "R190XXU0AUA1".to_owned(),
            freshness: snapshot_at(60),
        }
    );
    // lockstep: one 0x26 after the manager info, and nothing more
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A reply whose version is past the tables changes nothing: the firmware stays not reported.
#[tokio::test(start_paused = true)]
async fn a_bad_all_data_reply_is_not_a_firmware() {
    let mut reply = ALL_DATA_REPLY;
    reply[4] = 36;
    let fixture = init_with(
        &status_payload(),
        &format!("60 in {}\n", frame_hex(0x26, &reply)),
    );
    let mut h = start(&fixture, None).await;
    h.init_done().await;
    h.at(1_000).await;
    assert_eq!(
        h.state.borrow().firmware,
        Reading::Error(ReadError::NotReported)
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
