//! Noise control writes: refused before any byte, sent once, confirmed only by the device.

use dc_core::LinkState;

use super::*;
use crate::GfpsSetting;

fn noise(state: AncState) -> Setting {
    Setting::Gfps(GfpsSetting::NoiseControl(state))
}

// observed: Pixel Buds Pro 2, dc-protocol gfps/captures/noise_control.txt (the notification's version,
// UI toggles and settable byte, the target bit, then 16 zero bytes)
const OUT_SET_TRANSPARENCY: &str =
    "08 12 00 14 01 e8 e8 80 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00";

fn buds_with(tail: &str) -> String {
    let base = BUDS
        .lines()
        .filter(|l| !l.starts_with("80 in"))
        .collect::<Vec<_>>()
        .join("\n");
    format!("{base}\n{tail}")
}

async fn ready(text: &str) -> Harness {
    let mut h = start(text, None).await;
    h.init_done().await;
    h
}

#[tokio::test(start_paused = true)]
async fn write_confirmed_by_notify() {
    let notify = frame_hex(0x08, 0x13, &[0x01, 0xe8, 0xe8, 0x80]);
    let text = buds_with(&format!(
        "100 out {OUT_SET_TRANSPARENCY}\n200 in {notify}\n"
    ));
    let mut h = ready(&text).await;
    h.at(100).await;
    let rx = h.set(noise(AncState::Transparency)).await;
    let s = h
        .until("pending", |s| {
            s.gfps.as_ref().is_some_and(|g| {
                matches!(g.noise_control.value(), Some(WriteState::Pending { .. }))
            })
        })
        .await;
    // the value shown is the last one the device confirmed
    assert_eq!(
        s.gfps
            .as_ref()
            .unwrap()
            .noise_control
            .value()
            .unwrap()
            .shown(),
        &AncState::NoiseCancelling
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.gfps.as_ref().unwrap().noise_control,
        confirmed(AncState::Transparency, live_at(200))
    );
    h.close().await;
    let (_, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// our plan call 4: no 08 13 on this link, no SET
#[tokio::test(start_paused = true)]
async fn write_before_notify_is_refused_and_sends_nothing() {
    let mut h = start(HEADPHONES, None).await;
    h.until("the battery", |s| !s.battery.is_empty()).await;
    let rx = h.set(noise(AncState::Transparency)).await;
    assert_eq!(
        rx.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    h.close().await;
    let (_, transport, _) = h.ended().await;
    // only the init GET went out
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// derived-doc: https://developers.google.com/nearby/fast-pair/specifications/extensions/hearablecontrols
// (the "UI toggles" byte lists the states the device offers), read 2026-12-05; the refusal is our plan
// call 4
#[tokio::test(start_paused = true)]
async fn write_to_unsettable_mode_is_refused() {
    let notify = frame_hex(0x08, 0x13, &[0x01, 0x28, 0x28, 0x08]);
    let text = format!(
        "# provenance: derived-upstream\n10 in {}\n11 out {OUT_GET}\n20 in {notify}\n",
        frame_hex(0x03, 0x03, &[0x57, 0x41, 0x7f])
    );
    let h = ready(&text).await;
    let rx = h.set(noise(AncState::Adaptive)).await;
    assert_eq!(
        rx.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "adaptive noise control",
            model: "Fast Pair device"
        })
    );
    h.close().await;
    let (s, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert!(matches!(
        s.gfps.unwrap().noise_control.value(),
        Some(WriteState::Confirmed(AncState::NoiseCancelling))
    ));
}

// our plan call 4: another state is not confirmation, and the reported one is shown. The device
// reports a state that is neither the request (transparency) nor the last confirmed one
// (noise cancelling), so "shows the reported state" cannot pass as "shows the last confirmed"
#[tokio::test(start_paused = true)]
async fn other_state_is_not_confirmed() {
    let notify = frame_hex(0x08, 0x13, &[0x01, 0xe8, 0xe8, 0x20]);
    let text = buds_with(&format!(
        "100 out {OUT_SET_TRANSPARENCY}\n200 in {notify}\n"
    ));
    let h = ready(&text).await;
    h.at(100).await;
    let rx = h.set(noise(AncState::Transparency)).await;
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.gfps.as_ref().unwrap().noise_control,
        value(
            WriteState::NotConfirmed {
                requested: AncState::Transparency,
                last_confirmed: AncState::Off,
            },
            live_at(200)
        )
    );
}

// our plan call 4: silence is not confirmation and the SET is never sent again
#[tokio::test(start_paused = true)]
async fn silence_is_not_confirmed_and_not_resent() {
    let text = buds_with(&format!("100 out {OUT_SET_TRANSPARENCY}\n"));
    let h = ready(&text).await;
    h.at(100).await;
    let rx = h.set(noise(AncState::Transparency)).await;
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        s.gfps.as_ref().unwrap().noise_control.value(),
        Some(&WriteState::NotConfirmed {
            requested: AncState::Transparency,
            last_confirmed: AncState::NoiseCancelling,
        })
    );
    h.at(20_000).await;
    h.close().await;
    let (_, transport, _) = h.ended().await;
    // a second SET would be a write after the `out` lines ran out
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn second_write_while_pending() {
    let text = buds_with(&format!("100 out {OUT_SET_TRANSPARENCY}\n"));
    let mut h = ready(&text).await;
    h.at(100).await;
    let first = h.set(noise(AncState::Transparency)).await;
    h.until("pending", |s| {
        s.gfps
            .as_ref()
            .is_some_and(|g| matches!(g.noise_control.value(), Some(WriteState::Pending { .. })))
    })
    .await;
    let second = h.set(noise(AncState::Off)).await;
    assert_eq!(second.await.unwrap(), Err(ApiError::WritePending));
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
}

// our plan call 4: the bytes of the last link are never echoed on a new one
#[tokio::test(start_paused = true)]
async fn write_after_reconnect_needs_a_new_notify() {
    let mut h = start(BUDS, Some(300)).await;
    h.init_done().await;
    let (s, transport, _) = h.ended().await;
    assert!(matches!(s.link, LinkState::Lost { .. }));
    // a new session on a new link of the same device, before any notification
    let link = transport
        .open(ADDR, LinkProfile::Rfcomm { service: GFPS_UUID })
        .await
        .unwrap();
    let start_at = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start_at.elapsed().as_millis()).unwrap())
    }));
    let (state_tx, mut state) = watch::channel(s);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_gfps(link, clock, state_tx, rx));
    state
        .wait_for(|s| matches!(s.link, LinkState::Connected { .. }))
        .await
        .unwrap();
    let (tx, answer) = oneshot::channel();
    commands
        .send(SessionCommand::Set(noise(AncState::Transparency), tx))
        .await
        .unwrap();
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    commands.send(SessionCommand::Close).await.unwrap();
    task.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn non_gfps_setting_is_not_on_model() {
    let h = ready(BUDS).await;
    let rx = h.set(Setting::Dsee(true)).await;
    assert_eq!(
        rx.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "Sony headphone settings",
            model: "Fast Pair device"
        })
    );
    h.close().await;
    let (_, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}
