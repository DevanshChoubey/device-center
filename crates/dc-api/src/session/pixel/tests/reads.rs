//! What the session reads at init, from pushes, on refresh and when the link drops.

use dc_core::LinkState;

use super::*;
use crate::pixel::{AncState, EqBands, NoiseMode, PixelEqPreset};

fn bands(values: [i8; 5]) -> EqBands {
    EqBands::new(values).unwrap()
}

fn known(mode: NoiseMode) -> AncState {
    AncState::Known(mode)
}

const THREE: [NoiseMode; 3] = [
    NoiseMode::Off,
    NoiseMode::Transparency,
    NoiseMode::NoiseCancelling,
];

fn with_adaptive() -> Vec<NoiseMode> {
    let mut modes = THREE.to_vec();
    modes.push(NoiseMode::Adaptive);
    modes
}

/// The same frame with its last CRC byte changed, so its CRC no longer matches.
fn bad_crc(hex: &str) -> String {
    let mut bytes: Vec<&str> = hex.split(' ').collect();
    let at = bytes.len().saturating_sub(2);
    let byte = bytes.get_mut(at).unwrap();
    assert_ne!(*byte, "00");
    *byte = "00";
    bytes.join(" ")
}

// derived-upstream: googleBudsSocket.js:_processPacket :69-196 (the chain of reads) and
// googleBudsDevice.js (:267-325 battery, :291-321 firmware, :197-231 modes, :392-401 preset),
// c7d169b; plan calls 6 to 9 and 13. The fixture's values are fictional.
#[tokio::test(start_paused = true)]
async fn init_reads_every_setting_as_snapshot() {
    let mut h = start(INIT, None).await;
    let s = h.init_done().await;
    // a runtime push is Live (plan call 8); L72 not charging, R65 charging, case 40
    assert_eq!(
        s.battery,
        parts_value(
            value(battery(72, Some(false)), live_at(40)),
            value(battery(65, Some(true)), live_at(40)),
            value(battery(40, Some(false)), live_at(40)),
        )
    );
    // the firmware is the software info's, read at connect
    assert_eq!(s.firmware, value("1.2.300".to_owned(), snapshot_at(0)));
    let p = pixel(&s);
    assert_eq!(
        p.noise_control,
        confirmed(known(NoiseMode::NoiseCancelling), snapshot_at(120))
    );
    assert_eq!(p.noise_modes, value(THREE.to_vec(), snapshot_at(80)));
    assert_eq!(p.volume_eq, confirmed(true, snapshot_at(160)));
    assert_eq!(p.eq, confirmed(bands([5, 3, 0, 0, 0]), snapshot_at(200)));
    assert_eq!(
        p.eq_preset,
        value(PixelEqPreset::BassBoost, snapshot_at(200))
    );
    assert_eq!(
        p.last_saved_eq,
        value(bands([-1, 0, 4, 2, 0]), snapshot_at(240))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:_processSettingsPayload :484-496, c7d169b: the settings
// stream applies the ANC state, `Live`.
#[tokio::test(start_paused = true)]
async fn pushes_are_live() {
    let mut h = start(INIT, None).await;
    let s = h
        .until("the settings push", |s| {
            pixel_noise(s) == Some(known(NoiseMode::Transparency))
        })
        .await;
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(known(NoiseMode::Transparency), live_at(1000))
    );
}

fn pixel_noise(s: &DeviceSnapshot) -> Option<AncState> {
    s.pixel
        .as_ref()
        .and_then(|p| p.noise_control.value())
        .map(|w| *w.shown())
}

// derived-upstream: googleBudsDevice.js:324 merges pushes and keeps the old value of a part the
// push lacks; we do not (plan call 8, rule A2), c7d169b.
#[tokio::test(start_paused = true)]
async fn part_missing_from_a_push_is_not_reported() {
    let mut h = start(INIT, None).await;
    let s = h
        .until("the second battery push", |s| {
            part_battery(s, Part::Case) == Some(&Reading::Error(ReadError::NotReported))
        })
        .await;
    assert_eq!(
        s.battery,
        parts_value(
            value(battery(71, Some(false)), live_at(1100)),
            value(battery(65, Some(true)), live_at(1100)),
            Reading::Error(ReadError::NotReported),
        )
    );
}

// derived-upstream: googleBudsSocket.js:55-58 waits for the buds' software info and sends
// nothing at connect (plan call 2), c7d169b.
#[tokio::test(start_paused = true)]
async fn nothing_is_sent_before_software_info() {
    // Any write over a fixture with no `out` line is a mismatch.
    let h = start("# provenance: derived-upstream\n", None).await;
    h.at(4000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// plan call 2: our 5 s wait (the Galaxy REPLY_WAIT); then every reading is `NoReply`, the session
// goes on listening, and a late software info starts the chain as any other.
#[tokio::test(start_paused = true)]
async fn no_software_info_is_no_reply() {
    let mut h = start(&init(6000, &[], &[]), None).await;
    let s = h
        .until("no reply", |s| {
            s.firmware == Reading::Error(ReadError::NoReply)
        })
        .await;
    assert!(
        s.battery
            .iter()
            .all(|p| p.reading == Reading::Error(ReadError::NoReply))
    );
    let p = pixel(&s);
    assert_eq!(p.noise_control, Reading::Error(ReadError::NoReply));
    assert_eq!(p.noise_modes, Reading::Error(ReadError::NoReply));
    assert_eq!(p.volume_eq, Reading::Error(ReadError::NoReply));
    assert_eq!(p.eq, Reading::Error(ReadError::NoReply));
    assert_eq!(p.eq_preset, Reading::Error(ReadError::NoReply));
    assert_eq!(p.last_saved_eq, Reading::Error(ReadError::NoReply));
    // the late software info runs the chain
    let s = h.init_done().await;
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(known(NoiseMode::NoiseCancelling), snapshot_at(6120))
    );
    assert_eq!(s.firmware, value("1.2.300".to_owned(), snapshot_at(6000)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:_isSoftwareInfoResponse :214-220 accepts only the
// candidate channels (googleBudsConfig.js:92), c7d169b.
#[tokio::test(start_paused = true)]
async fn software_info_on_non_candidate_channel_is_ignored() {
    // the non-candidate frame comes first, the real one at 6 s
    let text = init(6000, &[], &[]).replacen('\n', &format!("\n0 in {SW_NON_CANDIDATE}\n"), 1);
    let mut h = start(&text, None).await;
    let s = h
        .until("no reply", |s| {
            s.firmware == Reading::Error(ReadError::NoReply)
        })
        .await;
    // it did not name the channel: no firmware, nothing asked
    assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    h.init_done().await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// plan call 3: each read waits at most 3 s (upstream has no read timeout); with no reply that
// reading is `NoReply` and the chain goes on with the next read.
#[tokio::test(start_paused = true)]
async fn read_timeout_moves_on() {
    let text = format!(
        "# provenance: derived-upstream\n\
         0 in {SW_INFO}\n1 out {SUB_RUNTIME}\n2 out {SUB_SETTINGS}\n40 in {RUNTIME_FULL}\n\
         41 out {READ_12}\n3041 out {READ_13}\n3100 in {ANC2}\n3101 out {READ_15}\n\
         3102 out {READ_16}\n3103 out {READ_18}\n"
    );
    let mut h = start(&text, None).await;
    let s = h.until("the ANC state", |s| pixel_noise(s).is_some()).await;
    let p = pixel(&s);
    // the gesture-loop read got no reply, so its modes say so; the ANC read went on (call id 2)
    assert_eq!(p.noise_modes, Reading::Error(ReadError::NoReply));
    assert_eq!(
        p.noise_control,
        confirmed(known(NoiseMode::NoiseCancelling), snapshot_at(3100))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// plan call 3: with no runtime info within 3 s of the subscriptions the battery is `NoReply` and
// the chain starts anyway (upstream would never read).
#[tokio::test(start_paused = true)]
async fn no_runtime_info_still_reads() {
    let text = format!(
        "# provenance: derived-upstream\n\
         0 in {SW_INFO}\n1 out {SUB_RUNTIME}\n2 out {SUB_SETTINGS}\n3 out {READ_12}\n\
         3100 in {GESTURE}\n3101 out {READ_13}\n3102 out {READ_15}\n3103 out {READ_16}\n\
         3104 out {READ_18}\n"
    );
    let mut h = start(&text, None).await;
    let s = h
        .until("the gesture loop", |s| {
            pixel(s).noise_modes.value().is_some()
        })
        .await;
    assert!(
        s.battery
            .iter()
            .all(|p| p.reading == Reading::Error(ReadError::NoReply))
    );
    assert_eq!(
        pixel(&s).noise_modes,
        value(THREE.to_vec(), snapshot_at(3100))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// plan call 3 and the battery's own wait: a first push without a battery (no field 6,
// googleBudsProtocol.js:172-174) starts the reads but does not answer the battery, which says
// `NoReply` 3 s after the subscriptions.
#[tokio::test(start_paused = true)]
async fn runtime_push_without_battery_still_times_the_battery_out() {
    let text = init(0, &[(RUNTIME_FULL, RUNTIME_EMPTY)], &[]);
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(known(NoiseMode::NoiseCancelling), snapshot_at(120))
    );
    // the reads did not wait for the battery; it has not been answered yet
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Error(ReadError::NotReadYet))
    );
    let s = h
        .until("the battery wait", |s| {
            part_battery(s, Part::Left) == Some(&Reading::Error(ReadError::NoReply))
        })
        .await;
    assert!(
        s.battery
            .iter()
            .all(|p| p.reading == Reading::Error(ReadError::NoReply))
    );
}

// derived-upstream: googleBudsSocket.js:174-187 (the last saved EQ read; a non-OK status is only logged, `:183-185`,
// c7d169b); ours (plan call 7): the reading says the buds do not report it (the log has the status).
#[tokio::test(start_paused = true)]
async fn refused_last_saved_is_unsupported() {
    let text = init(0, &[(LAST_SAVED, LAST_SAVED_FP)], &[]);
    let mut h = start(&text, None).await;
    let s = h
        .until("the refusal", |s| {
            matches!(pixel(s).last_saved_eq, Reading::Unsupported { .. })
        })
        .await;
    let p = pixel(&s);
    assert_eq!(
        p.last_saved_eq,
        Reading::Unsupported {
            reason: "these earbuds do not report the last saved equalizer".to_owned()
        }
    );
    // a static preset match needs no last saved EQ (googleBudsDevice.js:392-401)
    assert_eq!(
        p.eq_preset,
        value(PixelEqPreset::BassBoost, snapshot_at(200))
    );
}

// derived-upstream: googleBudsDevice.js:258-266 (the gesture loop's adaptive flag) and :333-336
// (an ANC state of adaptive), c7d169b; plan call 6.
#[tokio::test(start_paused = true)]
async fn adaptive_offered_by_gesture_loop() {
    let text = init(0, &[(GESTURE, GESTURE_ADAPTIVE)], &[]);
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(
        pixel(&s).noise_modes,
        value(with_adaptive(), snapshot_at(80))
    );
}

#[tokio::test(start_paused = true)]
async fn adaptive_offered_by_state() {
    let text = init(0, &[(ANC2, ANC4)], &[]);
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    let p = pixel(&s);
    assert_eq!(
        p.noise_control,
        confirmed(known(NoiseMode::Adaptive), snapshot_at(120))
    );
    assert_eq!(p.noise_modes, value(with_adaptive(), snapshot_at(80)));
}

// the modes are derived from the ANC state too, so a push to adaptive adds the mode.
#[tokio::test(start_paused = true)]
async fn push_to_adaptive_adds_the_mode() {
    let text = init(0, &[], &[(1000, Dir::In, STREAM_ANC4)]);
    let mut h = start(&text, None).await;
    let s = h
        .until("adaptive", |s| {
            pixel_noise(s) == Some(known(NoiseMode::Adaptive))
        })
        .await;
    assert_eq!(
        pixel(&s).noise_modes,
        value(with_adaptive(), snapshot_at(80))
    );
}

// derived-upstream: googleBudsDevice.js:392-401: a static preset first, then the last saved
// bands, else custom (c7d169b).
#[tokio::test(start_paused = true)]
async fn last_saved_preset() {
    let text = init(
        0,
        &[(EQ_5300, EQ_11111), (LAST_SAVED, LAST_SAVED_11111)],
        &[],
    );
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(
        pixel(&s).eq,
        confirmed(bands([1, 1, 1, 1, 1]), snapshot_at(200))
    );
    assert_eq!(
        pixel(&s).eq_preset,
        value(PixelEqPreset::LastSaved, snapshot_at(200))
    );
}

#[tokio::test(start_paused = true)]
async fn custom_preset_when_last_saved_differs() {
    let text = init(0, &[(EQ_5300, EQ_11111)], &[]);
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(
        pixel(&s).eq_preset,
        value(PixelEqPreset::Custom, snapshot_at(200))
    );
}

// plan call 13 and rule A1: with no static match and no answer to the last saved read, whether
// the bands are the last saved ones is not known, so the preset says why.
#[tokio::test(start_paused = true)]
async fn preset_is_unknown_while_last_saved_has_no_reply() {
    let text = format!(
        "# provenance: derived-upstream\n\
         0 in {SW_INFO}\n1 out {SUB_RUNTIME}\n2 out {SUB_SETTINGS}\n40 in {RUNTIME_FULL}\n\
         41 out {READ_12}\n80 in {GESTURE}\n81 out {READ_13}\n120 in {ANC2}\n\
         121 out {READ_15}\n160 in {VOL_ON}\n161 out {READ_16}\n200 in {EQ_11111}\n\
         201 out {READ_18}\n"
    );
    let mut h = start(&text, None).await;
    let s = h
        .until("no reply to the last saved read", |s| {
            pixel(s).last_saved_eq == Reading::Error(ReadError::NoReply)
        })
        .await;
    assert_eq!(pixel(&s).eq_preset, Reading::Error(ReadError::NoReply));
    assert_eq!(
        pixel(&s).eq,
        confirmed(bands([1, 1, 1, 1, 1]), snapshot_at(200))
    );
}

// observed: captures/pro2_budslink.txt: the CLIENT_ERROR upstream sends for a stream it did not open
// (googleBudsSocket.js:210-211, :498-508) ends that stream, which can be another program's. We send
// nothing: an `out` line is missing here, so one would be a mismatch.
#[tokio::test(start_paused = true)]
async fn unknown_stream_is_left_alone() {
    let text = init(
        0,
        &[],
        &[
            (1000, Dir::In, UNKNOWN_STREAM),
            (1100, Dir::In, STREAM_ANC4),
        ],
    );
    let mut h = start(&text, None).await;
    let s = h
        .until("the push after the unknown stream", |s| {
            pixel_noise(s) == Some(known(NoiseMode::Adaptive))
        })
        .await;
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(known(NoiseMode::Adaptive), live_at(1100))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// plan call 10: a frame with a bad CRC is dropped (googleBudsProtocol.js:93-113) and changes
// nothing; the next frame is read as usual.
#[tokio::test(start_paused = true)]
async fn bad_crc_frame_changes_nothing() {
    let corrupt = bad_crc(STREAM_ANC3);
    let text = init(
        0,
        &[],
        &[(1000, Dir::In, &corrupt), (1100, Dir::In, STREAM_ANC4)],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1050).await;
    assert_eq!(
        pixel(&h.state.borrow()).noise_control,
        confirmed(known(NoiseMode::NoiseCancelling), snapshot_at(120))
    );
    h.until("the next push", |s| {
        pixel_noise(s) == Some(known(NoiseMode::Adaptive))
    })
    .await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:_refreshWrittenSetting :373-376 (only the awaited call id is
// taken), c7d169b: replies with another call id are ignored. A push is taken whatever its call id:
// the buds report changes to call id 0 (observed: captures/pro2_budslink.txt).
#[tokio::test(start_paused = true)]
async fn stale_reply_is_ignored_and_any_push_is_taken() {
    let text = format!(
        "# provenance: derived-upstream\n\
         0 in {SW_INFO}\n1 out {SUB_RUNTIME}\n2 out {SUB_SETTINGS}\n40 in {RUNTIME_FULL}\n\
         41 out {READ_12}\n80 in {GESTURE}\n81 out {READ_13}\n100 in {ANC2_CALL9}\n\
         120 in {ANC4}\n121 out {READ_15}\n160 in {VOL_ON}\n161 out {READ_16}\n\
         200 in {EQ_5300}\n201 out {READ_18}\n240 in {LAST_SAVED}\n\
         1000 in {STREAM_CALL9}\n1100 in {STREAM_ANC4}\n"
    );
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    // the reply to call 9 was not the one awaited, so the real reply (adaptive) won
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(known(NoiseMode::Adaptive), snapshot_at(120))
    );
    h.at(1050).await;
    assert_eq!(
        pixel(&h.state.borrow()).noise_control,
        confirmed(known(NoiseMode::Transparency), live_at(1000))
    );
}

// cross-brand ruling: a read reply that fails to decode is a typed error, never "not read yet";
// a reply without its setting is `NotReported`; an ANC state outside 1 to 4 is shown as such
// (plan calls 6, 7 and 11).
#[tokio::test(start_paused = true)]
async fn replies_that_do_not_decode_are_typed_errors() {
    let text = init(
        0,
        &[
            (GESTURE, GESTURE_BAD),
            (ANC2, READ13_EMPTY),
            (VOL_ON, VOL_BAD),
        ],
        &[],
    );
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    let p = pixel(&s);
    assert_eq!(
        p.noise_modes,
        Reading::Error(ReadError::InvalidValue {
            what: "noise control gesture loop",
            raw: 2
        })
    );
    assert_eq!(p.noise_control, Reading::Error(ReadError::NotReported));
    assert_eq!(
        p.volume_eq,
        Reading::Error(ReadError::InvalidValue {
            what: "volume EQ",
            raw: 2
        })
    );
    // the chain went on past all three
    assert_eq!(p.eq, confirmed(bands([5, 3, 0, 0, 0]), snapshot_at(200)));
}

#[tokio::test(start_paused = true)]
async fn unrecognised_anc_state_is_kept_raw() {
    let text = init(0, &[(ANC2, ANC9)], &[]);
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(AncState::Unknown(9), snapshot_at(120))
    );
}

// derived-upstream: googleBudsDevice.js:291-321: the most frequent version, the first on a tie
// (c7d169b).
#[tokio::test(start_paused = true)]
async fn firmware_is_the_most_frequent_version() {
    let text = init(0, &[(SW_INFO, SW_TWO_VERSIONS)], &[]);
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(s.firmware, value("1.2.301".to_owned(), snapshot_at(0)));
}

// plan call 3: a refresh runs the five reads again, all `Snapshot`; the battery is push-only.
#[tokio::test(start_paused = true)]
async fn refresh_rereads_the_five_settings() {
    let text = init(
        0,
        &[],
        &[
            (1501, Dir::Out, READ_12),
            (1550, Dir::In, GESTURE_ADAPTIVE),
            (1551, Dir::Out, READ_13),
            (1600, Dir::In, ANC4),
            (1601, Dir::Out, READ_15),
            (1650, Dir::In, VOL_ON),
            (1651, Dir::Out, READ_16),
            (1700, Dir::In, EQ_11111),
            (1701, Dir::Out, READ_18),
            (1750, Dir::In, LAST_SAVED_11111),
        ],
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1500).await;
    h.refresh().await;
    let s = h
        .until("the refreshed last saved EQ", |s| {
            pixel(s).last_saved_eq.value() == Some(&bands([1, 1, 1, 1, 1]))
        })
        .await;
    let p = pixel(&s);
    assert_eq!(p.noise_modes, value(with_adaptive(), snapshot_at(1550)));
    assert_eq!(
        p.noise_control,
        confirmed(known(NoiseMode::Adaptive), snapshot_at(1600))
    );
    assert_eq!(p.volume_eq, confirmed(true, snapshot_at(1650)));
    assert_eq!(p.eq, confirmed(bands([1, 1, 1, 1, 1]), snapshot_at(1700)));
    assert_eq!(
        p.eq_preset,
        value(PixelEqPreset::LastSaved, snapshot_at(1700))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A2: at the drop every value turns stale and keeps what it said.
#[tokio::test(start_paused = true)]
async fn disconnect_makes_values_stale() {
    let mut h = start(INIT, Some(2000)).await;
    h.until("the last push", |s| {
        part_battery(s, Part::Case) == Some(&Reading::Error(ReadError::NotReported))
    })
    .await;
    let (s, transport, end) = h.ended().await;
    assert_eq!(s.link, LinkState::Lost { at: ms(2000) });
    let stale = Freshness::Stale { since: ms(2000) };
    assert_eq!(
        s.battery,
        parts_value(
            value(battery(71, Some(false)), stale),
            value(battery(65, Some(true)), stale),
            Reading::Error(ReadError::NotReported),
        )
    );
    assert_eq!(s.firmware, value("1.2.300".to_owned(), stale));
    let p = pixel(&s);
    assert_eq!(
        p.noise_control,
        confirmed(known(NoiseMode::Transparency), stale)
    );
    assert_eq!(p.noise_modes, value(THREE.to_vec(), stale));
    assert_eq!(p.volume_eq, confirmed(true, stale));
    assert_eq!(p.eq, confirmed(bands([5, 3, 0, 0, 0]), stale));
    assert_eq!(p.eq_preset, value(PixelEqPreset::BassBoost, stale));
    assert_eq!(p.last_saved_eq, value(bands([-1, 0, 4, 2, 0]), stale));
    assert!(end.initialised);
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:183-185 (a refused last saved EQ read is only logged,
// c7d169b); ours (plan call 7, cross-brand ruling): a SERVER_ERROR answer to a read is a typed
// refusal at once, not a `NoReply` after the 3 s wait.
#[tokio::test(start_paused = true)]
async fn server_error_read_reply_is_a_refusal_not_no_reply() {
    let text = init(0, &[(LAST_SAVED, LAST_SAVED_SE)], &[]);
    let mut h = start(&text, None).await;
    let s = h
        .until("the refusal", |s| {
            matches!(pixel(s).last_saved_eq, Reading::Unsupported { .. })
        })
        .await;
    assert_eq!(
        pixel(&s).last_saved_eq,
        Reading::Unsupported {
            reason: "these earbuds do not report the last saved equalizer".to_owned()
        }
    );
    // it answered at 240, long before the 3 s wait could run out
    assert!(h.start.elapsed() < Duration::from_millis(1000));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: googleBudsSocket.js:222-244 (the subscriptions), c7d169b; ours (cross-brand
// ruling): buds that refuse the runtime-info subscription (SERVER_ERROR) answer the battery with a
// typed refusal at once, and the reads start without waiting out the 3 s.
#[tokio::test(start_paused = true)]
async fn refused_runtime_subscription_is_unsupported_battery() {
    let text = init(0, &[(RUNTIME_FULL, RUNTIME_SE)], &[]);
    let mut h = start(&text, None).await;
    let s = h
        .until("the battery refusal", |s| {
            part_battery(s, Part::Left).is_some_and(|r| matches!(r, Reading::Unsupported { .. }))
        })
        .await;
    for part in &s.battery {
        assert_eq!(
            part.reading,
            Reading::Unsupported {
                reason: "the buds refused battery updates".to_owned()
            }
        );
    }
    let s = h.init_done().await;
    // the chain ran at the pace of the replies, not after a 3 s wait
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(known(NoiseMode::NoiseCancelling), snapshot_at(120))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// ours (plan call 7, cross-brand ruling "reset per-link errors at link start"): what the buds
// refused or did not report on an earlier link says nothing about this one. With no reply on
// this link every such reading is `NoReply`, and a write is refused as unknown state, not as
// "these earbuds do not report this".
#[tokio::test(start_paused = true)]
async fn errors_of_an_earlier_link_do_not_survive_into_the_next() {
    let text = format!(
        "# provenance: derived-doc\n\
         0 in {SW_INFO}\n1 out {SUB_RUNTIME}\n2 out {SUB_SETTINGS}\n3 out {READ_12}\n\
         3003 out {READ_13}\n6003 out {READ_15}\n9003 out {READ_16}\n12003 out {READ_18}\n"
    );
    let mut h = start_seeded(&text, None, |s| {
        let p = s.pixel.as_mut().unwrap();
        p.volume_eq = Reading::Unsupported {
            reason: "these earbuds do not report volume EQ".to_owned(),
        };
        p.last_saved_eq = Reading::Error(ReadError::NotReported);
        p.noise_control = Reading::Error(ReadError::InvalidValue {
            what: "noise control",
            raw: 9,
        });
        for part in &mut s.battery {
            part.reading = Reading::Error(ReadError::NotReported);
        }
    })
    .await;
    // right after the link comes up, nothing of the earlier link is left
    let s = h
        .until("the link", |s| {
            matches!(s.link, LinkState::Connected { .. })
        })
        .await;
    assert_eq!(pixel(&s).volume_eq, Reading::Error(ReadError::NotReadYet));
    assert!(
        s.battery
            .iter()
            .all(|p| p.reading == Reading::Error(ReadError::NotReadYet))
    );
    // then each read times out, and says so
    let s = h
        .until("the last read to time out", |s| {
            pixel(s).last_saved_eq == Reading::Error(ReadError::NoReply)
        })
        .await;
    assert_eq!(pixel(&s).volume_eq, Reading::Error(ReadError::NoReply));
    assert!(
        s.battery
            .iter()
            .all(|p| p.reading == Reading::Error(ReadError::NoReply))
    );
    // a write is refused on unknown state, not on another link's refusal
    let reply = h.set(PixelSetting::VolumeEq(true)).await;
    assert!(matches!(
        reply.await.unwrap(),
        Err(ApiError::StateUnknown { .. })
    ));
}

// derived-doc: the cross-brand recurring-defect ruling (exec-brief, "test it in every brand"):
// after a reconnect a value left over from the earlier link whose re-read never answers must end
// as `NoReply`, never stay `Stale` or `NotReadYet` for the whole link.
#[tokio::test(start_paused = true)]
async fn stale_values_of_an_earlier_link_become_no_reply_when_unanswered() {
    let text = format!(
        "# provenance: derived-doc\n\
         0 in {SW_INFO}\n1 out {SUB_RUNTIME}\n2 out {SUB_SETTINGS}\n3 out {READ_12}\n\
         3003 out {READ_13}\n6003 out {READ_15}\n9003 out {READ_16}\n12003 out {READ_18}\n"
    );
    let old = Freshness::Live {
        received_at: ms(-5000),
    };
    let mut h = start_seeded(&text, None, |s| {
        let p = s.pixel.as_mut().unwrap();
        p.noise_control = confirmed(known(NoiseMode::Off), old);
        p.volume_eq = confirmed(true, old);
        p.eq = confirmed(bands([1, 2, 3, 4, 5]), old);
        p.last_saved_eq = value(bands([1, 2, 3, 4, 5]), old);
        p.noise_modes = value(vec![NoiseMode::Off], old);
        p.eq_preset = value(PixelEqPreset::Custom, old);
        for part in &mut s.battery {
            part.reading = value(battery(50, Some(false)), old);
        }
    })
    .await;
    let s = h
        .until("the last read to time out", |s| {
            pixel(s).last_saved_eq == Reading::Error(ReadError::NoReply)
        })
        .await;
    let p = pixel(&s);
    assert_eq!(p.noise_control, Reading::Error(ReadError::NoReply));
    assert_eq!(p.volume_eq, Reading::Error(ReadError::NoReply));
    assert_eq!(p.eq, Reading::Error(ReadError::NoReply));
    assert_eq!(p.noise_modes, Reading::Error(ReadError::NoReply));
    assert_eq!(p.eq_preset, Reading::Error(ReadError::NoReply));
    assert!(
        s.battery
            .iter()
            .all(|b| b.reading == Reading::Error(ReadError::NoReply))
    );
}

// A late software info starts the reads, so what had no reply is awaited again.
#[tokio::test(start_paused = true)]
async fn a_late_software_info_makes_the_readings_awaited_again() {
    let mut h = start(&init(6000, &[], &[]), None).await;
    h.at(5_500).await;
    assert!(!h.state.borrow().awaiting_first_read);
    assert_eq!(
        pixel(&h.state.borrow()).noise_control,
        Reading::Error(ReadError::NoReply)
    );
    h.until("the reads are under way", |s| {
        s.awaiting_first_read && pixel(s).noise_control == Reading::Error(ReadError::NotReadYet)
    })
    .await;
    h.init_done().await;
    h.at(30_000).await;
    assert!(!h.state.borrow().awaiting_first_read);
}
