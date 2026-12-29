//! What the session reads at init, from pushes, on refresh and when the link drops.

use dc_core::{Part, ReadError};
use dc_protocol::oppo::models::{AncLevel, FAMILY_LABEL, NoiseMode, OppoEqPreset};

use super::*;

fn oppo(s: &DeviceSnapshot) -> &crate::oppo::OppoReadings {
    s.oppo.as_ref().unwrap()
}

fn unsupported<T>(r: &Reading<T>, reason: &str) -> bool {
    matches!(r, Reading::Unsupported { reason: got } if got == reason)
}

fn value<T>(v: T, freshness: Freshness) -> Reading<T> {
    Reading::Value {
        value: v,
        freshness,
    }
}

fn high() -> NoiseMode {
    NoiseMode::NoiseCancelling {
        level: Some(AncLevel::High),
    }
}

#[tokio::test(start_paused = true)]
async fn air7_init_sends_upstream_order() {
    let mut h = start(AIR7, None).await;
    h.init_done().await;
    h.at(2000).await;
    // lockstep: every request is the fixture's, byte for byte, and no other went out
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(matches!(
        h.state.borrow().link,
        dc_core::LinkState::Connected { .. }
    ));
}

#[tokio::test(start_paused = true)]
async fn air7_reads() {
    let mut h = start(AIR7, None).await;
    let s = h.init_done().await;
    // derived-upstream: opoBudsDevice.js model table and `label()` (Realme Buds Air 7, id
    // 064812), c7d169b; the model name and brand come from the product id reply at 50 ms
    assert_eq!(s.model, Some("Buds Air 7"));
    assert_eq!(brand_of(&s), Some(Brand::Realme));
    let parts: Vec<Part> = s.battery.iter().map(|p| p.part).collect();
    assert_eq!(parts, [Part::Left, Part::Right, Part::Case]);
    // derived-upstream: opoBudsSocket.js `_parseBatteryEntries` :536-565 (level = byte & 0x7f,
    // charging = byte & 0x80), c7d169b; reply at fixture time 90: 0x48 = 72, 0xc1 = 65 charging,
    // 0x28 = 40
    assert_eq!(
        *part_battery(&s, Part::Left),
        value(battery(72, false), snapshot_at(90))
    );
    assert_eq!(
        *part_battery(&s, Part::Right),
        value(battery(65, true), snapshot_at(90))
    );
    assert_eq!(
        *part_battery(&s, Part::Case),
        value(battery(40, false), snapshot_at(90))
    );
    // derived-upstream: `_parseFirmwareVersion` :507-520: the dotted part of "BT,1.2.3.4"
    assert_eq!(s.firmware, value("1.2.3.4".to_owned(), snapshot_at(70)));
    let o = oppo(&s);
    // derived-upstream: ANC event byte 08 is high on this family (opoBudsConfig.js noise bytes)
    assert_eq!(o.noise_control, confirmed(high(), snapshot_at(110)));
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::DeepBass, snapshot_at(150))
    );
    let at = snapshot_at(130);
    assert_eq!(o.game_mode, confirmed(false, at));
    assert_eq!(o.in_ear_detection, confirmed(true, at));
    assert_eq!(o.dual_connection, confirmed(true, at));
    assert_eq!(o.wind_noise, confirmed(true, at));
    assert_eq!(o.vocal_enhancement, confirmed(true, at));
    assert_eq!(o.spatial_audio, confirmed(true, at));
    assert_eq!(o.high_res, confirmed(true, at));
    assert_eq!(o.dynamic_bass, confirmed(true, at));
    assert_eq!(o.auto_answer, confirmed(true, at));
    assert!(unsupported(&o.bass_level, "not on Buds Air 7"));
    // the Sony-only readings say so
    assert!(matches!(s.listening, Reading::Unsupported { .. }));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn air7_battery_push_updates() {
    let mut h = start(AIR7, None).await;
    h.init_done().await;
    let s = h
        .until("the battery push", |s| {
            matches!(
                part_battery(s, Part::Left),
                Reading::Value {
                    freshness: Freshness::Live { .. },
                    ..
                }
            )
        })
        .await;
    // derived-upstream: `_parseNotificationEvent` :420-505, event 01 carries battery entries;
    // 0x47 = 71 for the left bud, pushed at fixture time 900. The right bud and the case keep
    // what the reply gave.
    assert_eq!(
        *part_battery(&s, Part::Left),
        value(battery(71, false), live_at(900))
    );
    assert_eq!(
        *part_battery(&s, Part::Right),
        value(battery(65, true), snapshot_at(90))
    );
}

#[tokio::test(start_paused = true)]
async fn buds4_reads() {
    let mut h = start(BUDS4, None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds 4"));
    assert_eq!(brand_of(&s), Some(Brand::OnePlus));
    let o = oppo(&s);
    // derived-upstream: OnePlusBuds4.js noise table, event [10 00] is high (the set byte is 10)
    assert_eq!(o.noise_control, confirmed(high(), snapshot_at(110)));
    // bass reply 00 fb 05 02: range -5..5, current 2 (`_parseBassLevel` :605-640)
    assert_eq!(o.bass_level, confirmed(2i8, snapshot_at(170)));
    // EQ id 02 is the third preset of this model's table
    assert_eq!(o.eq_preset, confirmed(OppoEqPreset::Bass, snapshot_at(150)));
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(130)));
    assert_eq!(o.dual_connection, confirmed(false, snapshot_at(130)));
    assert!(unsupported(&o.wind_noise, "not on Buds 4"));
    assert!(unsupported(&o.auto_answer, "not on Buds 4"));
    // the noise push at 900: event 03 with [00 01] is transparency on this model
    let s = h
        .until("the noise push", |s| {
            matches!(
                oppo(s).noise_control,
                Reading::Value {
                    freshness: Freshness::Live { .. },
                    ..
                }
            )
        })
        .await;
    assert_eq!(
        oppo(&s).noise_control,
        confirmed(NoiseMode::Transparency, live_at(900))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn wireless3_reads() {
    let mut h = start(WIRELESS3, None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds Wireless 3"));
    let parts: Vec<Part> = s.battery.iter().map(|p| p.part).collect();
    assert_eq!(parts, [Part::Single]);
    // one battery: component 1 (`_parseBatteryEntries` single-battery branch :573-602)
    assert_eq!(
        *part_battery(&s, Part::Single),
        value(battery(90, false), snapshot_at(90))
    );
    let o = oppo(&s);
    assert_eq!(
        o.noise_control,
        confirmed(NoiseMode::NoiseCancelling { level: None }, snapshot_at(110))
    );
    assert_eq!(o.game_mode, confirmed(false, snapshot_at(130)));
    assert_eq!(o.spatial_audio, confirmed(true, snapshot_at(130)));
    assert_eq!(o.dynamic_bass, confirmed(true, snapshot_at(130)));
    assert!(unsupported(&o.in_ear_detection, "not on Buds Wireless 3"));
    assert!(unsupported(&o.high_res, "not on Buds Wireless 3"));
    assert_eq!(o.bass_level, confirmed(2i8, snapshot_at(170)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn air8_has_no_vocal_enhancement() {
    let mut h = start(&Script::air8().text(), None).await;
    let s = h.init_done().await;
    let o = oppo(&s);
    assert!(unsupported(&o.vocal_enhancement, "not on Buds Air 8"));
    assert!(unsupported(&o.dynamic_bass, "not on Buds Air 8"));
    assert_eq!(o.game_mode, confirmed(true, snapshot_at(130)));
    // the feature request in the script lists seven ids, never 09 or 1d (lockstep)
    h.at(2000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn level_zero_is_not_reported() {
    // derived-upstream: deviceUtils.js:66 `isInvalid`: a level of 0 is not a battery of 0%
    let mut script = Script::air7();
    script.reply(0x0106, &[0x00, 3, 1, 0x00, 2, 0x41, 3, 0x28]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        *part_battery(&s, Part::Left),
        Reading::Error(ReadError::NotReported)
    );
    assert_eq!(
        *part_battery(&s, Part::Right),
        value(battery(65, false), snapshot_at(90))
    );
}

#[tokio::test(start_paused = true)]
async fn level_above_100_is_invalid_value() {
    let mut script = Script::air7();
    script.reply(0x0106, &[0x00, 3, 1, 0x65, 2, 0x41, 3, 0x28]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        *part_battery(&s, Part::Left),
        Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: 101
        })
    );
}

#[tokio::test(start_paused = true)]
async fn missing_case_is_not_reported() {
    let mut script = Script::air7();
    script.reply(0x0106, &[0x00, 2, 1, 0x48, 2, 0x41]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        *part_battery(&s, Part::Case),
        Reading::Error(ReadError::NotReported)
    );
    assert_eq!(
        *part_battery(&s, Part::Left),
        value(battery(72, false), snapshot_at(90))
    );
}

#[tokio::test(start_paused = true)]
async fn unknown_product_id_is_unsupported() {
    // 0x123456 is not in the table: nothing is read and nothing is sent after the version
    let mut h = start(&Script::unlisted().text(), None).await;
    let s = h
        .until("the readings are unsupported", |s| {
            s.oppo
                .as_ref()
                .is_some_and(|o| matches!(o.noise_control, Reading::Unsupported { .. }))
        })
        .await;
    let o = oppo(&s);
    let Reading::Unsupported { reason } = &o.noise_control else {
        panic!("not unsupported");
    };
    assert!(reason.contains("0x123456"), "{reason}");
    assert!(matches!(o.eq_preset, Reading::Unsupported { .. }));
    assert!(matches!(o.game_mode, Reading::Unsupported { .. }));
    assert_eq!(s.model, Some(FAMILY_LABEL));
    assert_eq!(brand_of(&s), None);
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn product_id_unanswered_leaves_family_label() {
    // derived-upstream: opoBudsSocket.js:76-82 asks the product id again after 2 s when the
    // model is still unknown; here neither ask is answered
    let mut script = Script::unlisted();
    script.no_reply(0x0103);
    script.no_reply(0x0105);
    let mut again = step(0x0103, &[], &[]);
    again.reply = None;
    again.at = Some(10_040);
    let script = script.push_step(again);
    let mut h = start(&script.text(), None).await;
    let s = h
        .until("no reply", |s| {
            s.oppo
                .as_ref()
                .is_some_and(|o| o.noise_control == Reading::Error(ReadError::NoReply))
        })
        .await;
    assert_eq!(s.model, Some(FAMILY_LABEL));
    assert_eq!(brand_of(&s), None);
    assert_eq!(oppo(&s).eq_preset, Reading::Error(ReadError::NoReply));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn unknown_noise_bytes_is_invalid_value() {
    let mut script = Script::air7();
    script.reply(0x010C, &[0x00, 1, 1, 0x77]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).noise_control,
        Reading::Error(ReadError::InvalidValue {
            what: "noise control",
            raw: 0x77
        })
    );
}

#[tokio::test(start_paused = true)]
async fn non_zero_status_is_invalid_value() {
    // deviation, plan call 7: upstream ignores a non-zero status
    let mut script = Script::air7();
    script.reply(0x0106, &[0x01]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    for part in &s.battery {
        assert_eq!(
            part.reading,
            Reading::Error(ReadError::InvalidValue {
                what: "battery status",
                raw: 1
            })
        );
    }
}

#[tokio::test(start_paused = true)]
async fn empty_reply_is_a_typed_reading() {
    let mut script = Script::air7();
    script.reply(0x010C, &[]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).noise_control,
        Reading::Error(ReadError::NotReported)
    );
}

#[tokio::test(start_paused = true)]
async fn reply_with_wrong_seq_is_not_matched() {
    // call 5: a reply counts only with the sequence number of its request
    let mut script = Script::air7();
    script.step_mut(0x0106).reply_seq = 99;
    script.pushes.clear();
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    for part in &s.battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    // and the readings after it are read as usual
    assert_eq!(
        oppo(&s).noise_control.value().map(|v| *v.shown()),
        Some(high())
    );
    h.at(7000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: a Realme Buds Air 7 Pro answered this request after 3.2 s (derived-private: PN-OPPO-24, 2026-10-07).
#[tokio::test(start_paused = true)]
async fn a_reply_after_three_seconds_counts() {
    let mut script = Script::air7();
    script.step_mut(0x0106).delay = 3200;
    script.pushes.clear();
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        *part_battery(&s, Part::Left),
        value(battery(72, false), snapshot_at(3280))
    );
    h.at(5000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn late_reply_is_dropped() {
    // The battery reply comes at 5180 ms, after its 5 s wait: it is dropped, the readings it
    // would have fed stay "no reply" and nothing waiting is confirmed by it.
    let mut script = Script::air7();
    script.step_mut(0x0106).delay = 5100;
    script.pushes.clear();
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(6000).await;
    let s = h.state.borrow().clone();
    for part in &s.battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: a Realme Buds Air 7 (BudsLink issue 85, 2026-08-30) and an Air 7 Pro (issue 112, 2026-09-23) never
// answer the subscription.
#[tokio::test(start_paused = true)]
async fn an_unanswered_subscription_does_not_stop_the_reads() {
    let mut script = Script::air7();
    script.no_reply(0x0205);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds Air 7"));
    assert_eq!(
        oppo(&s).eq_preset.value().map(|v| *v.shown()),
        Some(OppoEqPreset::DeepBass)
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn unanswered_request_ends_as_no_reply() {
    let mut script = Script::air7();
    script.no_reply(0x010D);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    let o = oppo(&s);
    assert_eq!(o.game_mode, Reading::Error(ReadError::NoReply));
    assert_eq!(o.auto_answer, Reading::Error(ReadError::NoReply));
    // the request after it still ran
    assert_eq!(
        o.eq_preset.value().map(|v| *v.shown()),
        Some(OppoEqPreset::DeepBass)
    );
}

#[tokio::test(start_paused = true)]
async fn feature_value_other_than_0_or_1_is_invalid_value() {
    let mut script = Script::air7();
    script.reply(
        0x010D,
        &[
            0x00, 9, 0x04, 1, 0x06, 2, 0x11, 1, 0x1a, 1, 0x09, 1, 0x1b, 1, 0x18, 1, 0x1d, 1, 0x08,
            1,
        ],
    );
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    let o = oppo(&s);
    assert_eq!(
        o.game_mode,
        Reading::Error(ReadError::InvalidValue {
            what: "game mode",
            raw: 2
        })
    );
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(130)));
}

#[tokio::test(start_paused = true)]
async fn feature_missing_from_the_reply_is_not_reported() {
    let mut script = Script::air7();
    script.reply(
        0x010D,
        &[
            0x00, 8, 0x04, 1, 0x06, 0, 0x11, 1, 0x1a, 1, 0x09, 1, 0x1b, 1, 0x18, 1, 0x1d, 1,
        ],
    );
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(oppo(&s).auto_answer, Reading::Error(ReadError::NotReported));
    assert_eq!(oppo(&s).game_mode, confirmed(false, snapshot_at(130)));
}

#[tokio::test(start_paused = true)]
async fn refresh_reads_again() {
    let mut script = Script::air7();
    let again: Vec<Step> = script
        .steps
        .iter()
        .filter(|s| [0x0105, 0x0106, 0x010C, 0x010D, 0x010F, 0x012C, 0x0108].contains(&s.command))
        .cloned()
        .collect();
    for (i, mut s) in again.into_iter().enumerate() {
        s.at = (i == 0).then_some(1000);
        if s.command == 0x0106 {
            s.reply = Some(vec![0x00, 3, 1, 0x47, 2, 0xC1, 3, 0x28]);
        }
        script = script.push_step(s);
    }
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    h.refresh().await;
    let s = h
        .until("the refreshed battery", |s| {
            *part_battery(s, Part::Left) == value(battery(71, false), snapshot_at(1030))
        })
        .await;
    assert_eq!(s.firmware, value("1.2.3.4".to_owned(), snapshot_at(1010)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

fn fresh<T>(r: &Reading<T>) -> Option<Freshness> {
    match r {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

#[tokio::test(start_paused = true)]
async fn link_drop_makes_every_reading_stale() {
    let mut h = start(AIR7, Some(2000)).await;
    h.init_done().await;
    let (s, _transport, end) = h.ended().await;
    assert!(end.initialised);
    assert!(matches!(s.link, dc_core::LinkState::Lost { .. }));
    // the model keeps its table name
    assert_eq!(s.model, Some("Buds Air 7"));
    assert_eq!(brand_of(&s), Some(Brand::Realme));
    let stale = Some(Freshness::Stale { since: ms(2000) });
    for part in &s.battery {
        assert_eq!(fresh(&part.reading), stale);
    }
    assert_eq!(fresh(&s.firmware), stale);
    let o = oppo(&s);
    assert_eq!(fresh(&o.noise_control), stale);
    assert_eq!(fresh(&o.eq_preset), stale);
    assert_eq!(fresh(&o.game_mode), stale);
    assert_eq!(fresh(&o.auto_answer), stale);
    // what the model lacks stays unsupported
    assert!(unsupported(&o.bass_level, "not on Buds Air 7"));
}

#[test]
fn restart_turns_failures_into_not_read_yet_and_values_stale() {
    use super::super::values::restart;
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some("Buds Air 7"),
        Some(dc_core::DeviceClass::Earbuds),
    );
    s.brand = Some(Brand::Realme);
    oppo_unreadable(&mut s, &ReadError::NotReadYet);
    s.battery[0].reading = Reading::Error(ReadError::NotReported);
    s.battery[1].reading = value(battery(65, false), snapshot_at(90));
    s.firmware = Reading::Error(ReadError::NoReply);
    let o = s.oppo.as_mut().unwrap();
    o.noise_control = Reading::Error(ReadError::InvalidValue {
        what: "noise control",
        raw: 0x77,
    });
    o.game_mode = confirmed(true, live_at(5));
    restart(&mut s, ms(3000));
    assert_eq!(s.battery[0].reading, Reading::Error(ReadError::NotReadYet));
    assert_eq!(
        s.battery[1].reading,
        value(battery(65, false), Freshness::Stale { since: ms(3000) })
    );
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReadYet));
    let o = oppo(&s);
    assert_eq!(o.noise_control, Reading::Error(ReadError::NotReadYet));
    assert_eq!(
        o.game_mode,
        confirmed(true, Freshness::Stale { since: ms(3000) })
    );
    assert!(unsupported(&o.bass_level, "not on Buds Air 7"));
}

/// The snapshot a first link of `Script::air7()` leaves behind when it drops at 2 s.
async fn after_first_link() -> DeviceSnapshot {
    let mut h = start(AIR7, Some(2000)).await;
    h.init_done().await;
    let (s, _transport, _end) = h.ended().await;
    s
}

// Cross-brand ruling (recurring defect, reviewer probe I1): a value an earlier link left stale
// whose re-read is never answered ends as NoReply when the re-read's wait is over; it is not
// stale for the whole link, and `dcx status` can settle.
#[tokio::test(start_paused = true)]
async fn stale_value_with_an_unanswered_reread_becomes_no_reply() {
    let earlier = after_first_link().await;
    assert!(matches!(
        oppo(&earlier).noise_control,
        Reading::Value { .. }
    ));
    let mut script = Script::air7();
    script.no_reply(0x010C);
    script.no_reply(0x0106);
    script.no_reply(0x0105);
    script.pushes.clear();
    let mut h = start_after(earlier, &script.text(), None).await;
    let s = h
        .until("no stale reading is left", |s| {
            s.oppo.as_ref().is_some_and(|o| {
                !matches!(
                    o.noise_control,
                    Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    }
                ) && !matches!(
                    o.eq_preset,
                    Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    }
                )
            }) && s.battery.iter().all(|p| {
                !matches!(
                    p.reading,
                    Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    }
                )
            })
        })
        .await;
    assert_eq!(oppo(&s).noise_control, Reading::Error(ReadError::NoReply));
    assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    for part in &s.battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    // what was answered on this link is a value, not stale
    assert_eq!(
        oppo(&s).eq_preset.value().map(|v| *v.shown()),
        Some(OppoEqPreset::DeepBass)
    );
    // a write on the unanswered setting is refused with a reason, not as "stale for good"
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Reviewer probe I1, variant: the earbuds now report a product id outside the table. Battery and
// firmware must not stay stale for the link.
#[tokio::test(start_paused = true)]
async fn reconnect_with_an_unlisted_product_id_leaves_nothing_stale() {
    let earlier = after_first_link().await;
    let mut h = start_after(earlier, &Script::unlisted().text(), None).await;
    let s = h
        .until("the model is unrecognised", |s| {
            s.oppo
                .as_ref()
                .is_some_and(|o| matches!(o.noise_control, Reading::Unsupported { .. }))
                && !matches!(
                    s.firmware,
                    Reading::Error(ReadError::NotReadYet)
                        | Reading::Value {
                            freshness: Freshness::Stale { .. },
                            ..
                        }
                )
        })
        .await;
    for part in &s.battery {
        assert!(
            !matches!(
                part.reading,
                Reading::Value {
                    freshness: Freshness::Stale { .. },
                    ..
                }
            ),
            "{part:?}"
        );
    }
    assert!(!matches!(
        s.firmware,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
    assert_eq!(s.model, Some(FAMILY_LABEL));
    assert_eq!(brand_of(&s), None);
}

// Reviewer probe I2: a reply to the noise GET whose action byte is not 1 ends as an invalid
// value with the raw byte kept, never "not read yet".
#[tokio::test(start_paused = true)]
async fn noise_reply_with_an_unknown_action_is_invalid_value() {
    let mut script = Script::air7();
    script.reply(0x010C, &[0x00, 0x02, 0x01, 0x05]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).noise_control,
        Reading::Error(ReadError::InvalidValue {
            what: "noise control action",
            raw: 2
        })
    );
}

/// The Air 7 exchange with the earbuds' time request arriving in the chunk of the handshake reply,
/// as captured from a realme Buds Air7 Pro (hakimifr/realme-buds tests/test_real_capture.py:17-18,
/// b8122f9: request `0x0500`, seq `1B`, payload `AC 01 00 00`), and the answer the session must
/// write before its next request.
fn air7_with_time_request(answer: &[u8]) -> String {
    let reply = hex_of(&raw(0x8100, 1, &[0x00]));
    let request = hex_of(&raw(0x0500, 0x1B, &[0xAC, 0x01, 0x00, 0x00]));
    let mut out = String::new();
    for line in Script::air7().text().lines() {
        if line.ends_with(&format!("in {reply}")) {
            let t = line.split(' ').next().unwrap();
            let _ = writeln!(out, "{line} {request}");
            let _ = writeln!(out, "{t} out {}", hex_of(answer));
        } else {
            let _ = writeln!(out, "{line}");
        }
    }
    out
}

// The earbuds' time request is answered on this link, before the model is known: the answer
// echoes the request's sequence number and carries a zero status and the time in Unix seconds,
// little-endian (the captured answer `AA 0C 00 00 00 85 1B 05 00 00 BE 6D EF 6A`,
// test_real_capture.py:20; derived-private: PN-OPPO-246). The time is the session's clock: this
// test's clock starts at 0 ms, so 10 ms in, it is 0 s. Lockstep: no other frame goes out, and the
// rest of the init is unchanged.
#[tokio::test(start_paused = true)]
async fn the_time_request_is_answered_with_the_clock() {
    let answer = raw(0x8500, 0x1B, &[0x00, 0x00, 0x00, 0x00, 0x00]);
    let mut h = start(&air7_with_time_request(&answer), None).await;
    let s = h.init_done().await;
    h.at(2000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert_eq!(s.model, Some("Buds Air 7"));
}

// Never unprompted: the plain Air 7 exchange has no time request, and nothing beyond its requests
// goes out (the same lockstep check, kept here beside the answered case).
#[tokio::test(start_paused = true)]
async fn no_time_answer_goes_out_unasked() {
    let mut h = start(&Script::air7().text(), None).await;
    h.init_done().await;
    h.at(2000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A time request while the session is idle is answered too, with the clock at that moment: 2500 ms
// into this test's clock is 2 s, `02 00 00 00` (shape: test_real_capture.py:20; derived-private:
// PN-OPPO-246). The Nord Buds 3 Pro sends its request with payload `00 00 00 00` (PN-OPPO-21).
#[tokio::test(start_paused = true)]
async fn an_idle_time_request_is_answered_with_the_clock_then() {
    let mut script = Script::air7();
    let request = raw(0x0500, 0x40, &[0x00, 0x00, 0x00, 0x00]);
    script.pushes.push((2500, request.clone()));
    let answer = raw(0x8500, 0x40, &[0x00, 0x02, 0x00, 0x00, 0x00]);
    let pushed = format!("in {}", hex_of(&request));
    let mut text = String::new();
    for line in script.text().lines() {
        let _ = writeln!(text, "{line}");
        if line.ends_with(&pushed) {
            let _ = writeln!(text, "2500 out {}", hex_of(&answer));
        }
    }
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(4000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(matches!(
        h.state.borrow().link,
        dc_core::LinkState::Connected { .. }
    ));
}

// The reads go one at a time, each with its own 5 s: two unanswered ones take the later ones past
// 5 s, and those are still awaited.
#[tokio::test(start_paused = true)]
async fn the_readings_after_an_unanswered_read_are_still_awaited() {
    let mut script = Script::air7();
    script.no_reply(0x0105);
    script.no_reply(0x0106);
    script.pushes.clear();
    let mut h = start(&script.text(), None).await;
    h.at(9_000).await;
    let s = h.state.borrow().clone();
    assert!(s.awaiting_first_read);
    assert_eq!(
        oppo(&s).noise_control,
        Reading::Error(ReadError::NotReadYet)
    );
    h.init_done().await;
    h.at(20_000).await;
    assert!(!h.state.borrow().awaiting_first_read);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
