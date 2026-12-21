//! What the session reads at init, from pushes, on refresh and when the link drops.

use dc_core::{LinkState, ReadError};
use dc_protocol::soundcore::eq::{EqPreset, EqState};
use dc_protocol::soundcore::messages::{
    AmbientMode, CycleSet, GestureAction, NcMode, RefreshRate, SoundcoreAutoPowerOff,
    TransparencyMode, TransportMode,
};
use dc_protocol::soundcore::models::{Button, Flag, Press, Side};

use super::*;

#[expect(
    clippy::too_many_lines,
    reason = "one assertion per reading, each with its own provenance"
)]
#[tokio::test(start_paused = true)]
async fn init_reads_every_reading_as_snapshot() {
    let mut h = start(&init(), None).await;
    let s = h.init_done().await;
    let at = snapshot_at(140);
    // derived-upstream: soundcoreSocket.js _emitBattery :335-347 and the fictional body of
    // `liberty_state_decodes`: left 4, right 3, case 5 on a scale of 5 (20 percent a step),
    // left_charging 0 and right_charging 1; the case has no charging byte, c7d169b
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Value {
            value: battery(80, Some(false)),
            freshness: at
        })
    );
    assert_eq!(
        part_battery(&s, Part::Right),
        Some(&Reading::Value {
            value: battery(60, Some(true)),
            freshness: at
        })
    );
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&Reading::Value {
            value: battery(100, None),
            freshness: at
        })
    );
    // derived-upstream: _readStateString :349-359, "08.61" and "08.60" in the fictional body
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "08.61 / 08.60".to_owned(),
            freshness: at
        }
    );
    let r = s.soundcore.as_ref().unwrap();
    // derived-upstream: decodeSoundModes :89-99 on the body's seven bytes (the same test)
    assert_eq!(r.ambient, confirmed(AmbientMode::NoiseCancelling, at));
    assert_eq!(r.nc_mode, confirmed(NcMode::Adaptive, at));
    assert_eq!(r.manual_level, confirmed(3, at));
    assert_eq!(r.adaptive_level, confirmed(2, at));
    assert_eq!(r.transparency, confirmed(TransparencyMode::Fully, at));
    assert_eq!(r.transport, confirmed(TransportMode::Plane, at));
    assert_eq!(r.wind_noise, confirmed(false, at));
    assert_eq!(r.environment_detection, confirmed(true, at));
    assert_eq!(
        r.equalizer,
        confirmed(EqState::Preset(EqPreset::BassBooster), at)
    );
    let on: Vec<Flag> = r
        .flags
        .iter()
        .filter(|f| f.reading == confirmed(true, at))
        .map(|f| f.flag)
        .collect();
    assert_eq!(
        on,
        [
            Flag::SoundLeakCompensation,
            Flag::TouchTone,
            Flag::AutoPlayPause,
            Flag::LowBatteryPrompt
        ]
    );
    let long_left = r
        .gestures
        .iter()
        .find(|g| {
            g.button
                == Button {
                    press: Press::Long,
                    side: Side::Left,
                }
        })
        .unwrap();
    let Reading::Value { value, .. } = &long_left.reading else {
        panic!("gesture not read");
    };
    assert_eq!(value.shown().action, GestureAction::NoiseControl);
    assert_eq!(r.cycle, confirmed(CycleSet::from_byte(0x33), at));
    assert_eq!(
        r.auto_power_off,
        confirmed(SoundcoreAutoPowerOff::Minutes(30), at)
    );
    let Reading::Value { value, freshness } = &r.volume_limit else {
        panic!("limiter not read");
    };
    assert!(!value.enabled);
    assert_eq!(value.db, 90);
    assert_eq!(value.refresh, RefreshRate::from_wire(0));
    assert_eq!(*freshness, at);
    assert_eq!(
        r.multipoint,
        Reading::Value {
            value: true,
            freshness: at
        }
    );
    // the LDAC reply and the host list are replies to our requests too
    assert_eq!(
        r.ldac,
        Reading::Value {
            value: false,
            freshness: snapshot_at(400)
        }
    );
    let Reading::Value { value, freshness } = &r.hosts else {
        panic!("hosts not read");
    };
    assert_eq!(*freshness, snapshot_at(650));
    let hosts: Vec<(&str, bool)> = value
        .iter()
        .map(|h| (h.name.as_str(), h.connected))
        .collect();
    assert_eq!(hosts, [("Desk Laptop", true), ("Pocket Phone", false)]);
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    let (_, transport, _) = {
        h.at(1_000).await;
        drop(s);
        h.commands.send(SessionCommand::Close).await.unwrap();
        h.ended().await
    };
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn sound_modes_push_is_live() {
    let text = format!("{}700 in {MODES_PUSH}\n", init());
    let mut h = start(&text, None).await;
    h.init_done().await;
    let s = h
        .until("the push", |s| {
            s.soundcore
                .as_ref()
                .is_some_and(|r| r.ambient == confirmed(AmbientMode::Transparency, live_at(700)))
        })
        .await;
    let r = s.soundcore.unwrap();
    assert_eq!(
        r.transparency,
        confirmed(TransparencyMode::Vocal, live_at(700))
    );
    // what the push does not carry keeps its own reading time
    assert_eq!(
        r.equalizer,
        confirmed(EqState::Preset(EqPreset::BassBooster), snapshot_at(140))
    );
}

#[tokio::test(start_paused = true)]
async fn no_state_reply_is_no_reply_everywhere() {
    // the two repeats: see `repeats.rs`
    let mut h = start(
        &format!(
            "{}100 out {OUT_STATE}\n1600 out {OUT_STATE}\n3100 out {OUT_STATE}\n",
            "# provenance: derived-upstream\n"
        ),
        None,
    )
    .await;
    h.at(5_200).await;
    let s = h
        .until("no reply", |s| {
            s.firmware == Reading::Error(ReadError::NoReply)
        })
        .await;
    let r = s.soundcore.unwrap();
    assert_eq!(r.ambient, Reading::Error(ReadError::NoReply));
    assert!(
        s.battery
            .iter()
            .all(|p| p.reading == Reading::Error(ReadError::NoReply))
    );
}

#[tokio::test(start_paused = true)]
async fn another_state_length_is_unsupported() {
    let state = frame_hex(0x0101, vec![0; 158]);
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {state}\n350 out {OUT_LDAC}\n"
    );
    let mut h = start(&text, None).await;
    let s = h
        .until("the state", |s| {
            matches!(s.firmware, Reading::Unsupported { .. })
        })
        .await;
    let reason = "this firmware's status layout is not supported yet (158 bytes, expected 159)";
    assert_eq!(
        s.firmware,
        Reading::Unsupported {
            reason: reason.to_owned()
        }
    );
    assert!(
        s.battery
            .iter()
            .all(|p| matches!(&p.reading, Reading::Unsupported { reason: r } if r == reason))
    );
    let r = s.soundcore.unwrap();
    assert!(matches!(r.ambient, Reading::Unsupported { .. }));
    assert!(matches!(r.equalizer, Reading::Unsupported { .. }));
}

#[tokio::test(start_paused = true)]
async fn level_zero_is_not_reported_and_above_five_is_invalid() {
    // owner ruling 4: a battery level of 0 shows "not reported", never 0 percent
    let mut body = state_body();
    // offsets 2, 3 and 139 are the two earbuds and the case (the model's layout)
    body[2] = 0;
    body[3] = 6;
    body[139] = 0;
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {}\n350 out {OUT_LDAC}\n",
        frame_hex(0x0101, body)
    );
    let mut h = start(&text, None).await;
    let s = h
        .until("the state", |s| {
            s.soundcore
                .as_ref()
                .is_some_and(|r| r.ambient.value().is_some())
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
            raw: 6
        }))
    );
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&Reading::Error(ReadError::NotReported))
    );
}

#[tokio::test(start_paused = true)]
async fn a_flag_byte_other_than_0_or_1_is_invalid_and_unknown_charging_is_unknown() {
    let mut body = state_body();
    body[141] = 2; // sound leak compensation
    body[4] = 7; // left charging
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {}\n350 out {OUT_LDAC}\n",
        frame_hex(0x0101, body)
    );
    let mut h = start(&text, None).await;
    let s = h.state_done().await;
    let r = s.soundcore.as_ref().unwrap();
    let leak = r
        .flags
        .iter()
        .find(|f| f.flag == Flag::SoundLeakCompensation)
        .unwrap();
    assert_eq!(
        leak.reading,
        Reading::Error(ReadError::InvalidValue {
            what: "setting",
            raw: 2
        })
    );
    // the other flags are read as usual
    assert_eq!(
        r.flags
            .iter()
            .find(|f| f.flag == Flag::TouchTone)
            .unwrap()
            .reading,
        confirmed(true, snapshot_at(140))
    );
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Value {
            value: battery(80, None),
            freshness: snapshot_at(140)
        })
    );
}

#[tokio::test(start_paused = true)]
async fn an_undecodable_ldac_reply_is_a_typed_error() {
    let empty = frame_hex(0x017f, Vec::new());
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {STATE}\n350 out {OUT_LDAC}\n400 in {empty}\n"
    );
    let mut h = start(&text, None).await;
    let s = h
        .until("the LDAC reply", |s| {
            s.soundcore
                .as_ref()
                .is_some_and(|r| matches!(r.ldac, Reading::Error(ReadError::InvalidValue { .. })))
        })
        .await;
    assert!(s.soundcore.unwrap().ldac.value().is_none());
}

#[tokio::test(start_paused = true)]
async fn host_pages_are_published_only_when_complete_and_in_order() {
    // derived-upstream: soundcoreSocket.js _handleDualDevices :173-181 (index counts from 1; the
    // list is published when index equals total), c7d169b. Pages are built with the same entry
    // layout as the decoder test: length, connected, six address bytes, name, zero.
    fn page(total: u8, index: u8, name: &str) -> String {
        let mut body = vec![total, index];
        let len = u8::try_from(8 + name.len()).unwrap();
        body.extend([len, 1, 0, 0, 0, 0, 0, 0]);
        body.truncate(2 + 8);
        body.splice(2.., [len, 1, 0, 0, 0, 0, 0, 0]);
        body.extend(name.bytes());
        frame_hex(0x0b01, body)
    }
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {STATE}\n350 out {OUT_LDAC}\n400 in {LDAC_OFF}\n600 out {OUT_HOSTS}\n\
         650 in {}\n700 in {}\n",
        page(2, 1, "One"),
        page(2, 2, "Two")
    );
    let mut h = start(&text, None).await;
    h.at(680).await;
    assert!(
        h.state
            .borrow()
            .soundcore
            .as_ref()
            .unwrap()
            .hosts
            .value()
            .is_none()
    );
    let s = h.init_done().await;
    let names: Vec<String> = s
        .soundcore
        .unwrap()
        .hosts
        .value()
        .unwrap()
        .iter()
        .map(|h| h.name.clone())
        .collect();
    assert_eq!(names, ["One", "Two"]);
}

#[tokio::test(start_paused = true)]
async fn a_host_page_out_of_order_discards_the_list() {
    fn page(total: u8, index: u8) -> String {
        let mut body = vec![total, index, 9, 1, 0, 0, 0, 0, 0, 0];
        body.push(b'A');
        frame_hex(0x0b01, body)
    }
    // page 1 of 3, then page 3: page 2 is missing, so nothing is published
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {STATE}\n350 out {OUT_LDAC}\n400 in {LDAC_OFF}\n600 out {OUT_HOSTS}\n\
         650 in {}\n700 in {}\n",
        page(3, 1),
        page(3, 3)
    );
    let h = start(&text, None).await;
    h.at(2_000).await;
    let s = h.state.borrow().clone();
    assert!(s.soundcore.unwrap().hosts.value().is_none());
}

#[tokio::test(start_paused = true)]
async fn link_drop_turns_every_value_stale() {
    let mut h = start(&init(), Some(2_000)).await;
    h.init_done().await;
    let s = h
        .until("the drop", |s| matches!(s.link, LinkState::Lost { .. }))
        .await;
    assert_eq!(s.link, LinkState::Lost { at: ms(2_000) });
    let stale = Freshness::Stale { since: ms(2_000) };
    let r = s.soundcore.as_ref().unwrap();
    assert!(matches!(r.ambient, Reading::Value { freshness, .. } if freshness == stale));
    assert!(matches!(s.firmware, Reading::Value { freshness, .. } if freshness == stale));
    assert!(
        s.battery
            .iter()
            .all(|p| matches!(p.reading, Reading::Value { freshness, .. } if freshness == stale))
    );
    assert!(matches!(r.hosts, Reading::Value { freshness, .. } if freshness == stale));
}

#[tokio::test(start_paused = true)]
async fn refresh_asks_again_without_the_connect_delay() {
    let text = format!(
        "{}1000 out {OUT_STATE}\n1040 in {STATE}\n1250 out {OUT_LDAC}\n1300 in {LDAC_OFF}\n1500 out {OUT_HOSTS}\n1550 in {HOSTS}\n",
        init()
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    h.refresh().await;
    h.until("the second state", |s| {
        s.firmware
            == Reading::Value {
                value: "08.61 / 08.60".to_owned(),
                freshness: snapshot_at(1_040),
            }
    })
    .await;
    h.at(2_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// How many readings of `s` still say "not read yet".
fn not_read_yet(s: &mut DeviceSnapshot) -> usize {
    use super::super::values::{Visitor, visit};
    struct Count(usize);
    impl Visitor for Count {
        fn reading<T>(&mut self, reading: &mut Reading<T>) {
            if matches!(reading, Reading::Error(ReadError::NotReadYet)) {
                self.0 = self.0.saturating_add(1);
            }
        }
    }
    let mut count = Count(0);
    visit(s, &mut count);
    count.0
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_ldac_request_ends_as_no_reply_and_the_host_list_follows_at_1500() {
    // derived-upstream: soundcoreSocket.js _handleState :162-166 (GET_LDAC, then the host list
    // is scheduled 1500 ms after the state when LDAC has not answered), c7d169b. The state came
    // at 140, so the host list is asked for at 1640; the LDAC wait (5000 ms) ends at 5350.
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {STATE}\n350 out {OUT_LDAC}\n\
         1640 out {OUT_HOSTS}\n1690 in {HOSTS}\n"
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    let mut s = h
        .until("the LDAC wait is over", |s| {
            s.soundcore
                .as_ref()
                .is_some_and(|r| r.ldac == Reading::Error(ReadError::NoReply))
        })
        .await;
    assert_eq!(not_read_yet(&mut s), 0);
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_host_list_request_ends_as_no_reply() {
    // the state, LDAC and host list requests of upstream's init; the host list never comes
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {STATE}\n350 out {OUT_LDAC}\n\
         400 in {LDAC_OFF}\n600 out {OUT_HOSTS}\n"
    );
    let mut h = start(&text, None).await;
    let mut s = h
        .until("the host wait is over", |s| {
            s.soundcore
                .as_ref()
                .is_some_and(|r| r.hosts == Reading::Error(ReadError::NoReply))
        })
        .await;
    assert_eq!(not_read_yet(&mut s), 0);
    assert_eq!(
        s.soundcore.unwrap().ldac,
        Reading::Value {
            value: false,
            freshness: snapshot_at(400)
        }
    );
}

/// A host list page with one host, as the decoder test builds it.
fn host_page(total: u8, index: u8) -> String {
    let mut body = vec![total, index, 9, 1, 0, 0, 0, 0, 0, 0];
    body.push(b'A');
    frame_hex(0x0b01, body)
}

#[tokio::test(start_paused = true)]
async fn a_discarded_first_host_list_is_typed() {
    // page 1 of 3, then page 3: page 2 is missing, so nothing is published (soundcoreSocket.js
    // _handleDualDevices :173-181 publishes only at index == total), and the reading says why
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {STATE}\n350 out {OUT_LDAC}\n400 in {LDAC_OFF}\n600 out {OUT_HOSTS}\n\
         650 in {}\n700 in {}\n",
        host_page(3, 1),
        host_page(3, 3)
    );
    let mut h = start(&text, None).await;
    let mut s = h
        .until("the list is discarded", |s| {
            s.soundcore
                .as_ref()
                .is_some_and(|r| matches!(r.hosts, Reading::Error(ReadError::InvalidValue { .. })))
        })
        .await;
    assert_eq!(
        s.soundcore.as_ref().unwrap().hosts,
        Reading::Error(ReadError::InvalidValue {
            what: "host list",
            raw: 3
        })
    );
    assert_eq!(not_read_yet(&mut s), 0);
}

#[tokio::test(start_paused = true)]
async fn a_host_list_of_no_pages_is_typed() {
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {STATE}\n350 out {OUT_LDAC}\n400 in {LDAC_OFF}\n600 out {OUT_HOSTS}\n\
         650 in {}\n",
        host_page(0, 1)
    );
    let mut h = start(&text, None).await;
    let s = h
        .until("the list is discarded", |s| {
            s.soundcore
                .as_ref()
                .is_some_and(|r| matches!(r.hosts, Reading::Error(ReadError::InvalidValue { .. })))
        })
        .await;
    assert_eq!(
        s.soundcore.unwrap().hosts,
        Reading::Error(ReadError::InvalidValue {
            what: "host list",
            raw: 1
        })
    );
}

/// The init exchange with `edit` applied to the state's body.
fn init_with(edit: impl FnOnce(&mut Vec<u8>)) -> String {
    let mut body = state_body();
    edit(&mut body);
    init().replace(STATE, &frame_hex(0x0101, body))
}

#[tokio::test(start_paused = true)]
async fn a_manual_level_above_five_is_invalid() {
    // derived-doc: the plan's call 8 and configureWindow.js:171 (upstream's own range of the
    // manual level is 1 to 5), 2026-11-30: a nibble of 9 is not a level. The adaptive level has
    // no range upstream beyond its nibble, so it is shown as reported.
    let mut h = start(&init_with(|b| b[127] = 0x92), None).await;
    let s = h.init_done().await;
    let r = s.soundcore.unwrap();
    assert_eq!(
        r.manual_level,
        Reading::Error(ReadError::InvalidValue {
            what: "noise cancelling level",
            raw: 9
        })
    );
    assert_eq!(r.adaptive_level, confirmed(2, snapshot_at(140)));
    // the level is level 0 to 5 as upstream stores it: 0 is shown as it is
    assert_eq!(
        r.ambient,
        confirmed(AmbientMode::NoiseCancelling, snapshot_at(140))
    );
}

#[tokio::test(start_paused = true)]
async fn a_wind_or_environment_byte_other_than_0_or_1_is_invalid() {
    // derived-doc: the plan's call 8 (a flag byte other than 0 or 1 is an `InvalidValue`),
    // 2026-11-30; the sound modes block starts at 126, wind is its fifth byte, environment its
    // sixth.
    let mut h = start(
        &init_with(|b| {
            b[130] = 2;
            b[131] = 7;
        }),
        None,
    )
    .await;
    let s = h.init_done().await;
    let r = s.soundcore.unwrap();
    assert_eq!(
        r.wind_noise,
        Reading::Error(ReadError::InvalidValue {
            what: "wind noise",
            raw: 2
        })
    );
    assert_eq!(
        r.environment_detection,
        Reading::Error(ReadError::InvalidValue {
            what: "environment detection",
            raw: 7
        })
    );
    // the neighbours are read as usual
    assert_eq!(
        r.transport,
        confirmed(TransportMode::Plane, snapshot_at(140))
    );
}

#[tokio::test(start_paused = true)]
async fn a_push_does_not_unlock_a_layout_that_is_not_ported() {
    let state = frame_hex(0x0101, vec![0; 158]);
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {state}\n350 out {OUT_LDAC}\n700 in {MODES_PUSH}\n"
    );
    let h = start(&text, None).await;
    h.at(2_000).await;
    let r = h.state.borrow().soundcore.clone().unwrap();
    assert!(matches!(r.ambient, Reading::Unsupported { .. }));
    assert!(matches!(r.transparency, Reading::Unsupported { .. }));
}

#[tokio::test(start_paused = true)]
async fn an_undecodable_sound_modes_push_is_a_typed_error() {
    // a `06 01` body of three bytes, shorter than the seven the sound modes need
    let short = frame_hex(0x0601, vec![1, 2, 3]);
    let text = format!("{}700 in {short}\n", init());
    let mut h = start(&text, None).await;
    h.init_done().await;
    let s = h
        .until("the push", |s| {
            s.soundcore.as_ref().is_some_and(|r| {
                matches!(r.ambient, Reading::Error(ReadError::InvalidValue { .. }))
            })
        })
        .await;
    let r = s.soundcore.unwrap();
    assert_eq!(
        r.nc_mode,
        Reading::Error(ReadError::InvalidValue {
            what: "sound modes push",
            raw: 1
        })
    );
    // what the push does not carry is untouched
    assert_eq!(
        r.equalizer,
        confirmed(EqState::Preset(EqPreset::BassBooster), snapshot_at(140))
    );
}

// The wait starts after the 100 ms connect delay, so it ends when the link is 5.1 s old.
#[tokio::test(start_paused = true)]
async fn the_state_is_awaited_for_its_whole_reply_wait() {
    // asked again after 1.5 s, twice at most (`STATE_REPEAT`); the wait stays that of the first
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n1600 out {OUT_STATE}\n3100 out {OUT_STATE}\n"
    );
    let h = start(&text, None).await;
    h.at(5_050).await;
    let s = h.state.borrow().clone();
    assert!(s.awaiting_first_read);
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReadYet));
    h.at(5_200).await;
    assert!(!h.state.borrow().awaiting_first_read);
}
