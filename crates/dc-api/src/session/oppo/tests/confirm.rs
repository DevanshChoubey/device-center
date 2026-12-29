//! How real earbuds confirm a change (rule H5), and when quiet earbuds are shown as not answering (rule H6).
//!
//! The order and values of the frames are observed: Realme Buds Air 7, firmware 1.1.0.62 (BudsLink issues 85 and 94,
//! 2026-08-30 and 31) and Realme Buds Air 7 Pro, firmware 1.1.0.84 (derived-private: PN-OPPO-24, 2026-10-07), both read
//! 2026-12-05. `docs/oppo-id-audit.md` has the details. Times are shortened to fit the scripts.

use dc_protocol::oppo::models::{Feature, NoiseMode, OppoEqPreset};

use super::*;
use crate::Silence;
use crate::oppo::OppoSetting;

const GAME: OppoSetting = OppoSetting::Switch(Feature::GameMode, true);
const VOCAL: OppoSetting = OppoSetting::EqPreset(OppoEqPreset::Vocal);
const TRANSPARENCY: OppoSetting = OppoSetting::NoiseControl(NoiseMode::Transparency);

/// A change sent at 1 s and what the earbuds answer it with.
fn change(command: u16, payload: &[u8], answer: &[u8]) -> Script {
    let mut set = step(command, payload, answer);
    set.at = Some(1000);
    Script::air7().push_step(set)
}

/// The answer to the question for the switches, with game mode as given.
fn switches(game: u8) -> Step {
    let ids = [0x04, 0x06, 0x11, 0x1a, 0x09, 0x1b, 0x18, 0x1d, 0x08];
    let pairs = ids.map(|id| (id, if id == 0x06 { game } else { 1 }));
    step(0x010D, &feature_request(&ids), &feature_reply(&pairs))
}

fn at(mut s: Step, t: u64) -> Step {
    s.at = Some(t);
    s
}

/// What the write ended with, and when. Nothing but the script's requests went out.
async fn write(script: &Script, setting: OppoSetting) -> (Result<WriteOutcome, ApiError>, u128) {
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
    let ended = h.start.elapsed().as_millis();
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    (outcome, ended)
}

#[tokio::test(start_paused = true)]
async fn an_acknowledgement_alone_confirms_nothing() {
    let mut silent = switches(1);
    silent.reply = None;
    let script = change(0x0403, &[0x06, 1], &[0]).push_step(silent);
    assert_eq!(
        write(&script, GAME).await,
        (Ok(WriteOutcome::NotConfirmed), 6000)
    );
}

// The Air 7 reports game mode before it acknowledges the change, and the equalizer right after.
#[tokio::test(start_paused = true)]
async fn a_report_of_the_value_confirms_without_asking() {
    let mut script = change(0x0403, &[0x06, 1], &[0]);
    script.pushes.push((1005, raw(0x0204, 9, &[0x05, 1])));
    assert_eq!(
        write(&script, GAME).await,
        (Ok(WriteOutcome::Confirmed), 1005)
    );
}

// Game mode changes up to a second after the acknowledgement: the first answer still has the old value.
#[tokio::test(start_paused = true)]
async fn a_late_change_is_confirmed_by_asking_again() {
    let script = change(0x0403, &[0x06, 1], &[0])
        .push_step(switches(0))
        .push_step(at(switches(1), 2030));
    assert_eq!(
        write(&script, GAME).await,
        (Ok(WriteOutcome::Confirmed), 2040)
    );
}

// A Realme Buds Wireless 5 ANC reports an equalizer to other devices, but not to the one that set it.
#[tokio::test(start_paused = true)]
async fn old_values_and_other_settings_do_not_end_a_write() {
    let mut late = step(0x010F, &[], &[0, 2]);
    late.delay = 600;
    let mut script = change(0x0406, &[2], &[0])
        .push_step(late)
        // The new preset has levels of its own.
        .push_step(step(0x012C, &[], &BASS_THREE));
    // the old equalizer, the old noise mode, and a switch someone else changed
    script.pushes.push((1100, raw(0x0504, 9, &[1])));
    script.pushes.push((1200, raw(0x0204, 10, &[3, 1, 1, 8])));
    script.pushes.push((1300, raw(0x0503, 11, &[1, 0x09, 0])));
    assert_eq!(
        write(&script, VOCAL).await,
        (Ok(WriteOutcome::Confirmed), 1620)
    );
}

#[tokio::test(start_paused = true)]
async fn a_refusal_ends_the_write_with_its_reason() {
    // status 0E: no earbud is in an ear. 01: the earbuds lack the switch. 02: not now.
    for (script, setting, why) in [
        (
            change(0x0404, &[1, 1, 2], &[0x0e]),
            TRANSPARENCY,
            "in an ear",
        ),
        (
            change(0x0403, &[0x06, 1], &[1]),
            GAME,
            "do not have this setting",
        ),
        (change(0x0403, &[0x06, 1], &[2]), GAME, "refused the change"),
    ] {
        let (outcome, ended) = write(&script, setting).await;
        let Err(ApiError::Refused { reason }) = outcome else {
            panic!("{outcome:?}");
        };
        assert!(reason.contains(why), "{reason}");
        assert_eq!(ended, 1010);
    }
}

#[tokio::test(start_paused = true)]
async fn what_is_read_only_sends_nothing() {
    for feature in [Feature::HighRes, Feature::DualConnection] {
        let (outcome, _) = write(&Script::air7(), OppoSetting::Switch(feature, false)).await;
        assert!(
            matches!(outcome, Err(ApiError::NotSupported { .. })),
            "{outcome:?}"
        );
    }
    let mut h = start(WIRELESS3, None).await;
    h.init_done().await;
    h.at(1000).await;
    for setting in [GAME, VOCAL, TRANSPARENCY] {
        let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
        assert!(
            matches!(outcome, Err(ApiError::NotSupported { .. })),
            "{outcome:?}"
        );
    }
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

fn unanswered(t: u64) -> Step {
    let mut s = at(switches(0), t);
    s.reply = None;
    s
}

fn quiet() -> Script {
    let mut script = Script::air7();
    script.pushes.clear();
    script
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_never_answered_a_probe_stay_connected() {
    // The init's last frame is the gesture table reply at 190, so the probe goes out at 60 190.
    let script = quiet().push_step(unanswered(60_190));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(300_000).await;
    assert_eq!(h.state.borrow().silence, Silence::Answering);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: a Realme Buds Air 7 Pro answered this question after 106 s without a frame.
#[tokio::test(start_paused = true)]
async fn earbuds_that_answered_one_probe_and_ignore_the_next_are_not_responding() {
    let mut script = quiet()
        .push_step(at(switches(0), 60_190))
        .push_step(unanswered(120_200));
    script
        .pushes
        .push((200_000, raw(0x0204, 1, &[1, 1, 1, 0x47])));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(125_000).await;
    assert_eq!(h.state.borrow().silence, Silence::Answering);
    h.at(126_000).await;
    let last_frame = ms(60_200);
    assert_eq!(h.state.borrow().silence, Silence::Silent { last_frame });
    h.at(200_100).await;
    assert_eq!(h.state.borrow().silence, Silence::Answering);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
