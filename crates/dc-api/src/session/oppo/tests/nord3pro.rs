//! `OnePlus` Nord Buds 3 Pro: Off is reported as `01`, the bit that sets it; a read hides Auto; the
//! presets are 3 to 5; a silent link ends, and the first read is sent once more.
//!
//! provenance: observed, by third parties on their own earbuds: firmware 155.155, S1M0N38/opnb3p
//! `c034d1b`, `docs/wire.md` (Off reads `01`, Transparency `04`); chirag3082/nordbuds `4eba62d`,
//! `ProtocolTests.cs`, `PROTOCOL.md` L44 (with Auto on, the read answers the level and the push
//! `0204 03 01 01 80` names Auto). Presets 3 to 5: GazzasaurusRex/oneplus-buds-omarchy `b85229d`,
//! `docs/devices/oneplus-nord-buds-3-pro.md`. Silent link: `docs/wire.md`. First request unanswered:
//! toreluntang/oneplus-nord-buds-3-pro-protocol `3284e79`, `README.md` L29. The other replies are laid
//! out by hand.

use dc_protocol::oppo::models::{AncLevel, NoiseMode, OppoEqPreset};

use super::*;
use crate::oppo::OppoSetting;

/// The ids we ask for, in the row's order.
const IDS: [u8; 6] = [0x04, 0x11, 0x18, 0x06, 0x1b, 0x1d];

fn nord3pro() -> Script {
    reading(0x04, 0x03)
}

/// The exchange where the earbuds answer the noise read with `noise` and the preset read with `eq`.
fn reading(noise: u8, eq: u8) -> Script {
    let pairs: Vec<(u8, u8)> = IDS.iter().map(|id| (*id, 1)).collect();
    Script::head("OnePlus Nord Buds 3 Pro", [0x14, 0x44, 0x06])
        .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
        .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, noise]))
        .push_step(step(0x010D, &feature_request(&IDS), &feature_reply(&pairs)))
        .push_step(step(0x010F, &[], &[0x00, eq]))
        .with_gestures()
}

#[tokio::test(start_paused = true)]
async fn transparency_is_read_and_off_is_confirmed_by_their_own_bits() {
    let mut off = step(0x0404, &[1, 1, 1], &[0]);
    off.at = Some(1000);
    let script = nord3pro()
        .push_step(off)
        .push_step(step(0x010C, &[1, 1], &[0, 1, 1, 1]));
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Nord Buds 3 Pro"));
    assert_eq!(
        s.oppo.as_ref().unwrap().noise_control,
        confirmed(NoiseMode::Transparency, snapshot_at(110))
    );
    h.at(1000).await;
    let setting = OppoSetting::NoiseControl(NoiseMode::Off);
    let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        h.state.borrow().oppo.as_ref().unwrap().noise_control,
        confirmed(NoiseMode::Off, snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

fn at(command: u16, payload: &[u8], ack: &[u8], ms: u64) -> Step {
    let mut s = step(command, payload, ack);
    s.at = Some(ms);
    s
}

fn noise_push(mode: u8) -> Vec<u8> {
    raw(0x0204, 0, &[3, 1, 1, mode])
}

fn shown_noise(h: &Harness) -> NoiseMode {
    match &h.state.borrow().oppo.as_ref().unwrap().noise_control {
        Reading::Value {
            value: WriteState::Confirmed(mode),
            ..
        } => *mode,
        other @ (Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_)) => {
            panic!("not a confirmed mode: {other:?}")
        }
    }
}

const fn nc(level: Option<AncLevel>) -> NoiseMode {
    NoiseMode::NoiseCancelling { level }
}

#[tokio::test(start_paused = true)]
async fn a_read_level_is_not_shown_as_the_chosen_one_until_a_push_names_the_mode() {
    let mut script = reading(0x40, 0x03);
    script.pushes.push((900, noise_push(0x80)));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    assert_eq!(shown_noise(&h), nc(None));
    h.at(1000).await;
    assert_eq!(shown_noise(&h), nc(Some(AncLevel::Auto)));
}

// With Auto on and the read answering Low, a change to Low is confirmed by the push, not the read.
#[tokio::test(start_paused = true)]
async fn a_level_is_confirmed_by_the_push_not_by_the_read() {
    let mut script = reading(0x40, 0x03)
        .push_step(at(0x0404, &[1, 1, 0x40], &[0], 1000))
        .push_step(step(0x010C, &[1, 1], &[0, 1, 1, 0x40]));
    script.pushes.push((900, noise_push(0x80)));
    script.pushes.push((1500, noise_push(0x40)));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let low = nc(Some(AncLevel::Low));
    let outcome = h.set(Setting::Oppo(OppoSetting::NoiseControl(low))).await;
    h.at(1400).await;
    assert!(matches!(
        &h.state.borrow().oppo.as_ref().unwrap().noise_control,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    ));
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(shown_noise(&h), low);
    h.at(4000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn presets_3_to_5_are_changed_and_preset_4_has_no_name() {
    let script = reading(0x01, 0x04)
        .push_step(at(0x0406, &[5], &[0], 1000))
        .push_step(step(0x010F, &[], &[0, 5]))
        .push_step(step(0x0124, &[], &BASS_ONE));
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        s.oppo.as_ref().unwrap().eq_preset,
        confirmed(OppoEqPreset::Unknown(4), snapshot_at(150))
    );
    h.at(1000).await;
    let bass = OppoSetting::EqPreset(OppoEqPreset::Bass);
    let outcome = h.set(Setting::Oppo(bass)).await.await.unwrap();
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A preset without an agreed name is changed by its number, and only one the model lists.
#[tokio::test(start_paused = true)]
async fn preset_4_is_changed_by_its_number_and_an_unlisted_one_is_refused() {
    let script = reading(0x01, 0x03)
        .push_step(at(0x0406, &[4], &[0], 1000))
        .push_step(step(0x010F, &[], &[0, 4]))
        .push_step(step(0x0124, &[], &BASS_ONE));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let preset = |id| Setting::Oppo(OppoSetting::EqPreset(OppoEqPreset::Unknown(id)));
    let refused = h.set(preset(2)).await.await.unwrap();
    assert_eq!(
        refused,
        Err(crate::ApiError::InvalidValue {
            what: "equalizer preset"
        })
    );
    let outcome = h.set(preset(4)).await.await.unwrap();
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The snapshot of the earbuds before their first link: only the name says which model they are.
fn named() -> DeviceSnapshot {
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("OnePlus Nord Buds 3 Pro".to_owned()),
        Some(FAMILY_LABEL),
        Some(dc_core::DeviceClass::Earbuds),
    );
    oppo_unreadable(&mut seed, &ReadError::NotConnected);
    seed
}

fn unanswered(ms: u64) -> Step {
    let mut s = at(0x0100, &[], &[], ms);
    s.reply = None;
    s
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_first_read_is_sent_once_more() {
    let mut script = nord3pro();
    script.steps[0].at = Some(3000);
    script.steps.insert(0, unanswered(0));
    script.renumber();
    let mut h = start_after(named(), &script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Nord Buds 3 Pro"));
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_silent_link_ends_after_8_s_and_two_reads() {
    let mut script = nord3pro();
    script.steps = vec![unanswered(0), unanswered(3000)];
    script.renumber();
    let h = start_after(named(), &script.text(), None).await;
    let transport = h.transport.clone();
    let end = h.task.await.unwrap();
    assert!(!end.initialised);
    let link = h.state.borrow().link;
    assert_eq!(
        link,
        dc_core::LinkState::Lost {
            at: Timestamp::from_millis(8000)
        }
    );
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}
