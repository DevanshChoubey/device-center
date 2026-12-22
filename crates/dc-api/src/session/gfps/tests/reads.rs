//! What the session reads at init, from pushes, on refresh and when the link drops.

use dc_core::{DeviceClass, LinkState};

use super::*;
use crate::SettingsSupport;

const ALL_MODES: [AncState; 4] = [
    AncState::Off,
    AncState::Transparency,
    AncState::Adaptive,
    AncState::NoiseCancelling,
];

// derived-upstream: gfpsSocket.js:_parseData :84-150 and gfpsDevice.js:updateInitDevice :59-85
// (three battery bytes are left, right and case; the noise control notification carries the
// settable modes and the state), c7d169b; the levels, text and ID are our synthetic inputs
#[tokio::test(start_paused = true)]
async fn buds_init_reads_everything() {
    let mut h = start(BUDS, None).await;
    h.until("the firmware", |s| s.firmware.value().is_some())
        .await;
    let s = h.state.borrow().clone();
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    assert_eq!(
        s.battery,
        parts_value(
            value(battery(87, false), live_at(25)),
            value(battery(65, false), live_at(25)),
            // 0x7f: the device does not know; neither 0% nor 100%
            error(ReadError::NotReported),
        )
    );
    let g = s.gfps.as_ref().unwrap();
    // the answer to our GET is a snapshot
    assert_eq!(
        g.noise_control,
        confirmed(AncState::NoiseCancelling, snapshot_at(60))
    );
    assert_eq!(g.noise_modes, value(ALL_MODES.to_vec(), snapshot_at(60)));
    // settable byte e8: all four are accepted now
    assert_eq!(
        g.noise_modes_now,
        value(ALL_MODES.to_vec(), snapshot_at(60))
    );
    assert_eq!(s.firmware, value("1.2.3".to_owned(), live_at(80)));
    assert_eq!(g.model_id, value(0x00aa_bbcc, live_at(20)));
}

// derived-upstream: gfpsSocket.js:_parseData :84-150 (one battery byte), c7d169b; the level is
// our synthetic input; the 5 s wait is our plan call 5
#[tokio::test(start_paused = true)]
async fn headphones_single_battery_and_no_anc_reply() {
    let mut h = start(HEADPHONES, None).await;
    let s = h.until("the battery", |s| !s.battery.is_empty()).await;
    assert_eq!(s.parts, &[Part::Single]);
    assert_eq!(s.class, Some(DeviceClass::Headphones));
    // 0xd2: charging flag and 0x52 = 82 %
    assert_eq!(
        s.battery,
        vec![PartReading {
            part: Part::Single,
            reading: value(battery(82, true), live_at(25)),
        }]
    );
    let g = s.gfps.as_ref().unwrap();
    assert_eq!(g.noise_control, error(ReadError::NotReadYet));
    // the GET went out at 26 ms and nothing answers it
    h.at(5_100).await;
    let s = h
        .until("no reply", |s| {
            s.gfps
                .as_ref()
                .is_some_and(|g| g.noise_control == error(ReadError::NoReply))
        })
        .await;
    let g = s.gfps.as_ref().unwrap();
    assert_eq!(g.noise_modes, error(ReadError::NoReply));
    assert_eq!(g.noise_modes_now, error(ReadError::NoReply));
    // the battery that was read stays
    assert_eq!(s.battery[0].reading, value(battery(82, true), live_at(25)));
}

// derived-upstream: gfpsSocket.js:_initialize :161-165 (the GET follows the battery, nothing is
// sent on open), c7d169b; the 5 s wait is our plan call 5
#[tokio::test(start_paused = true)]
async fn nothing_sent_before_first_battery() {
    let notify = frame_hex(0x08, 0x13, &[0x01, 0xe8, 0xe8, 0x08]);
    let text = format!("# provenance: derived-upstream\n60 in {notify}\n");
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    // a push is live, not a snapshot
    assert_eq!(
        s.gfps.as_ref().unwrap().noise_control,
        confirmed(AncState::NoiseCancelling, live_at(60))
    );
    // no battery arrived: no part is known, so none is shown, and nothing is invented
    assert_eq!(s.battery.len(), 0);
    assert_eq!(s.class, None);
    h.at(5_100).await;
    let (_, transport, _) = {
        // end the link to read the transport's record
        h.close().await;
        h.ended().await
    };
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// our plan call 5: with no battery within 5 s of the open, the readings nothing has filled say
// the device did not reply
#[tokio::test(start_paused = true)]
async fn no_battery_within_five_seconds_is_no_reply() {
    let mut h = start("# provenance: derived-upstream\n", None).await;
    let s = h
        .until("started", |s| matches!(s.link, LinkState::Connected { .. }))
        .await;
    let g = s.gfps.as_ref().unwrap();
    assert_eq!(g.noise_control, error(ReadError::NotReadYet));
    assert_eq!(s.firmware, error(ReadError::NotReadYet));
    h.at(5_100).await;
    let s = h
        .until("no reply", |s| {
            s.gfps
                .as_ref()
                .is_some_and(|g| g.noise_control == error(ReadError::NoReply))
        })
        .await;
    // firmware and model ID are only ever pushed: once init has settled without them they are
    // "not reported" (rule 3: nothing stays "not read yet" for the link)
    assert_eq!(s.firmware, error(ReadError::NotReported));
    assert_eq!(
        s.gfps.as_ref().unwrap().model_id,
        error(ReadError::NotReported)
    );
}

// our plan calls 2 and 3: a message with another number of bytes than the first is invalid
#[tokio::test(start_paused = true)]
async fn battery_count_change_is_invalid() {
    let buds = frame_hex(0x03, 0x03, &[0x57, 0x41, 0x7f]);
    let single = frame_hex(0x03, 0x03, &[0x52]);
    let text =
        format!("# provenance: derived-upstream\n10 in {buds}\n11 out {OUT_GET}\n20 in {single}\n");
    let mut h = start(&text, None).await;
    let s = h
        .until("the count change", |s| {
            part_battery(s, Part::Left)
                .is_some_and(|r| matches!(r, Reading::Error(ReadError::InvalidValue { .. })))
        })
        .await;
    let invalid = || {
        error(ReadError::InvalidValue {
            what: "battery count",
            raw: 1,
        })
    };
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(s.battery, parts_value(invalid(), invalid(), invalid()));
}

// our plan calls 2 and 3: the parts are learned once per link, so a later message with the
// original count restores the levels (nothing from the invalid message is kept)
#[tokio::test(start_paused = true)]
async fn battery_count_restored_shows_the_new_levels() {
    let buds = frame_hex(0x03, 0x03, &[0x57, 0x41, 0x7f]);
    let single = frame_hex(0x03, 0x03, &[0x52]);
    let again = frame_hex(0x03, 0x03, &[0x50, 0xc0, 0x7f]);
    let text = format!(
        "# provenance: derived-upstream\n10 in {buds}\n11 out {OUT_GET}\n20 in {single}\n30 in {again}\n"
    );
    let mut h = start(&text, None).await;
    h.until("the count change", |s| {
        part_battery(s, Part::Left)
            .is_some_and(|r| matches!(r, Reading::Error(ReadError::InvalidValue { .. })))
    })
    .await;
    let s = h
        .until("the restored count", |s| {
            part_battery(s, Part::Left).is_some_and(|r| matches!(r, Reading::Value { .. }))
                && part_battery(s, Part::Left) != Some(&value(battery(87, false), live_at(10)))
        })
        .await;
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(
        s.battery,
        parts_value(
            value(battery(80, false), live_at(30)),
            // 0xc0: charging flag set, 64%
            value(battery(64, true), live_at(30)),
            error(ReadError::NotReported),
        )
    );
}

// derived-upstream: gfpsSocket.js:_parseData :84-150 (0x7f is unknown; the charging flag is
// bit 7), c7d169b; the value above 100 is our plan call 3
#[tokio::test(start_paused = true)]
async fn battery_unknown_and_above_100() {
    let unknown = frame_hex(0x03, 0x03, &[0xff]);
    let over = frame_hex(0x03, 0x03, &[0x65]);
    let text = format!(
        "# provenance: derived-upstream\n10 in {unknown}\n11 out {OUT_GET}\n20 in {over}\n"
    );
    let mut h = start(&text, None).await;
    let s = h
        .until("the first battery", |s| !s.battery.is_empty())
        .await;
    // 0xff is the charging flag and 0x7f: the level is unknown
    assert_eq!(s.battery[0].reading, error(ReadError::NotReported));
    let s = h
        .until("the second battery", |s| {
            part_battery(s, Part::Single)
                .is_some_and(|r| matches!(r, Reading::Error(ReadError::InvalidValue { .. })))
        })
        .await;
    assert_eq!(
        s.battery[0].reading,
        error(ReadError::InvalidValue {
            what: "battery level",
            raw: 0x65,
        })
    );
    h.at(15).await;
    let (stale, _, _) = {
        h.close().await;
        h.ended().await
    };
    assert_eq!(stale.parts, &[Part::Single]);
}

// our plan calls 6 and 7: an acknowledgement and a too short notification change nothing
#[tokio::test(start_paused = true)]
async fn unknown_and_bad_frames_change_nothing() {
    let buds = frame_hex(0x03, 0x03, &[0x57, 0x41, 0x7f]);
    let ack = frame_hex(0xff, 0x01, &[0x08, 0x12]);
    let short = frame_hex(0x08, 0x13, &[0x01, 0xe8, 0xe8]);
    let good = frame_hex(0x08, 0x13, &[0x01, 0xe8, 0xe8, 0x20]);
    let text = format!(
        "# provenance: derived-upstream\n10 in {buds}\n11 out {OUT_GET}\n20 in {ack}\n30 in {short}\n40 in {good}\n"
    );
    let mut h = start(&text, None).await;
    h.at(35).await;
    let s = h.state.borrow().clone();
    let g = s.gfps.as_ref().unwrap();
    assert_eq!(g.noise_control, error(ReadError::NotReadYet));
    assert_eq!(s.battery.len(), 3);
    let s = h.init_done().await;
    assert_eq!(
        s.gfps.as_ref().unwrap().noise_control,
        confirmed(AncState::Off, snapshot_at(40))
    );
}

// our plan call 5: a refresh is one GET, never two in flight
#[tokio::test(start_paused = true)]
async fn refresh_sends_one_get() {
    let single = frame_hex(0x03, 0x03, &[0x52]);
    let notify = frame_hex(0x08, 0x13, &[0x01, 0xe8, 0xe8, 0x08]);
    // the init GET is answered; two refreshes in a row send one more GET, answered at 600
    let text = format!(
        "# provenance: derived-upstream\n10 in {single}\n11 out {OUT_GET}\n20 in {notify}\n500 out {OUT_GET}\n600 in {notify}\n"
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(500).await;
    h.refresh().await;
    h.refresh().await;
    let s = h
        .until("the refreshed state", |s| {
            s.gfps.as_ref().is_some_and(|g| {
                g.noise_control == confirmed(AncState::NoiseCancelling, snapshot_at(600))
            })
        })
        .await;
    drop(s);
    h.at(1_000).await;
    let (_, transport, _) = {
        h.close().await;
        h.ended().await
    };
    // a second GET would be a write after the `out` lines ran out
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// our rule A2: when the link drops every value is stale from that moment, parts and class stay
#[tokio::test(start_paused = true)]
async fn drop_makes_everything_stale() {
    let mut h = start(BUDS, Some(200)).await;
    h.until("the firmware", |s| s.firmware.value().is_some())
        .await;
    let (s, _, end) = h.ended().await;
    assert!(end.initialised);
    assert_eq!(s.link, LinkState::Lost { at: ms(200) });
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    let stale = Freshness::Stale { since: ms(200) };
    assert_eq!(
        s.battery,
        parts_value(
            value(battery(87, false), stale),
            value(battery(65, false), stale),
            error(ReadError::NotReported),
        )
    );
    let g = s.gfps.as_ref().unwrap();
    assert_eq!(g.noise_control, confirmed(AncState::NoiseCancelling, stale));
    assert_eq!(g.noise_modes, value(ALL_MODES.to_vec(), stale));
    assert_eq!(g.noise_modes_now, value(ALL_MODES.to_vec(), stale));
    assert_eq!(g.model_id, value(0x00aa_bbcc, stale));
    assert_eq!(s.firmware, value("1.2.3".to_owned(), stale));
}

// review M5 / rule 3: firmware and model ID that the device never pushes end as a typed
// NotReported once init settles; nothing stays NotReadYet for the link
#[tokio::test(start_paused = true)]
async fn unpushed_firmware_and_model_id_become_not_reported() {
    let single = frame_hex(0x03, 0x03, &[0x52]);
    let notify = frame_hex(0x08, 0x13, &[0x01, 0xe8, 0xe8, 0x08]);
    let text = format!(
        "# provenance: derived-upstream\n10 in {single}\n11 out {OUT_GET}\n20 in {notify}\n"
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    let s = h
        .until("firmware settled", |s| {
            s.firmware != error(ReadError::NotReadYet)
        })
        .await;
    assert_eq!(s.firmware, error(ReadError::NotReported));
    assert_eq!(
        s.gfps.as_ref().unwrap().model_id,
        error(ReadError::NotReported)
    );
}

// observed: Redmi Buds 5 (dc-protocol gfps/captures/battery.txt). They are earbuds, and the one byte they
// send is no level, so it must not make them headphones with one battery.
#[tokio::test(start_paused = true)]
async fn one_byte_that_is_no_level_does_not_name_the_parts() {
    let text = format!(
        "# provenance: observed\n10 in {}\n20 in {}\n21 out {OUT_GET}\n",
        frame_hex(0x03, 0x03, &[0xfe]),
        frame_hex(0x03, 0x03, &[0x57, 0x41, 0x7f])
    );
    let mut h = start(&text, None).await;
    h.at(15).await;
    let s = h.state.borrow().clone();
    assert_eq!((s.class, s.parts.len(), s.battery.len()), (None, 0, 0));
    let s = h.until("the battery", |s| !s.battery.is_empty()).await;
    assert_eq!(s.class, Some(dc_core::DeviceClass::Earbuds));
}

// rule H6: no capture shows the GET answered on an idle link, and several devices never answer it
// (docs/gfps-id-audit.md), so a quiet device is asked nothing and is never shown as not responding
#[tokio::test(start_paused = true)]
async fn a_quiet_device_is_not_asked_and_not_called_silent() {
    for text in [BUDS, HEADPHONES] {
        let mut h = start(text, None).await;
        h.until("the battery", |s| !s.battery.is_empty()).await;
        h.at(400_000).await;
        let s = h.state.borrow().clone();
        assert_eq!(s.silence, crate::Silence::Answering);
        assert!(matches!(s.link, dc_core::LinkState::Connected { .. }));
        h.close().await;
        let (_, transport, _) = h.ended().await;
        // a request would be a mismatch
        assert_eq!(transport.mismatches(), Vec::<String>::new());
    }
}

// rule A1: only a device that reports noise control has a setting `dcx` can change
#[tokio::test(start_paused = true)]
async fn only_a_device_with_noise_control_has_settings() {
    for (text, settings) in [
        (BUDS, SettingsSupport::CliOnly),
        (HEADPHONES, SettingsSupport::ReadingsOnly),
    ] {
        let h = start(text, None).await;
        h.at(10_000).await;
        assert_eq!(h.state.borrow().settings, settings);
        h.close().await;
    }
}

// The GET follows the battery, so its 5 s end later than the link's first 5 s; after a battery
// that came too late the noise control is awaited again.
#[tokio::test(start_paused = true)]
async fn the_noise_control_is_awaited_for_5_s_after_a_late_battery() {
    let battery = frame_hex(0x03, 0x03, &[0xd2]);
    let text = format!("# provenance: derived-upstream\n6000 in {battery}\n6001 out {OUT_GET}\n");
    let h = start(&text, None).await;
    let noise = |s: &DeviceSnapshot| s.gfps.as_ref().unwrap().noise_control.clone();
    for (at, awaited, reading) in [
        (4_900, true, ReadError::NotReadYet),
        (5_500, false, ReadError::NoReply),
        (10_500, true, ReadError::NotReadYet),
        (11_500, false, ReadError::NoReply),
    ] {
        h.at(at).await;
        let s = h.state.borrow().clone();
        assert_eq!(s.awaiting_first_read, awaited, "at {at}");
        assert_eq!(noise(&s), error(reading), "at {at}");
    }
}
