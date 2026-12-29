//! Confirmed writes: SET once, read back, confirm only what the device reports.

use dc_core::ReadError;
use dc_protocol::oppo::models::{AncLevel, Feature, NoiseMode, OppoEqPreset};
use tokio::sync::oneshot;

use super::nord3::BUDS4_BITMAP;
use super::*;
use crate::oppo::OppoSetting;

/// The Air 7's feature ids in its table order, as the init asks for them.
const AIR7_IDS: [u8; 9] = [0x04, 0x06, 0x11, 0x1a, 0x09, 0x1b, 0x18, 0x1d, 0x08];

fn oppo(s: &DeviceSnapshot) -> &crate::oppo::OppoReadings {
    s.oppo.as_ref().unwrap()
}

fn transparency() -> NoiseMode {
    NoiseMode::Transparency
}

fn high() -> NoiseMode {
    NoiseMode::NoiseCancelling {
        level: Some(AncLevel::High),
    }
}

/// A SET step answered by the acknowledgement `ack`; the first of a write is sent at `at`.
fn set_step(command: u16, payload: &[u8], ack: &[u8], at: Option<u64>) -> Step {
    let mut s = step(command, payload, ack);
    s.at = at;
    s
}

fn noise_get(reply: Option<&[u8]>) -> Step {
    let mut s = step(0x010C, &[1, 1], &[]);
    s.reply = reply.map(<[u8]>::to_vec);
    s
}

/// The Air 7's feature GET with `game` and `spatial` as given and the rest on.
fn air7_features(game: u8, spatial: u8) -> (Vec<u8>, Vec<u8>) {
    let pairs: Vec<(u8, u8)> = AIR7_IDS
        .iter()
        .map(|id| {
            let on = match *id {
                0x06 => game,
                0x1b => spatial,
                _ => 1,
            };
            (*id, on)
        })
        .collect();
    (feature_request(&AIR7_IDS), feature_reply(&pairs))
}

/// The read-back of noise control again, a second after each answer: what it asks for until the 5 s are over.
fn asked_again(
    mut script: Script,
    command: u16,
    request: &[u8],
    reply: &[u8],
    first: u64,
) -> Script {
    for i in 0_u64..4 {
        let mut again = step(command, request, reply);
        again.at = Some(first.saturating_add(i.saturating_mul(1010)));
        script = script.push_step(again);
    }
    script
}

async fn write(
    script: &Script,
    setting: OppoSetting,
) -> (Harness, Result<WriteOutcome, ApiError>, DeviceSnapshot) {
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
    let s = h.state.borrow().clone();
    (h, outcome, s)
}

async fn refused(script: &Script, setting: OppoSetting) -> ApiError {
    let (h, outcome, _) = write(script, setting).await;
    // nothing but the init went out (lockstep)
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    outcome.unwrap_err()
}

#[tokio::test(start_paused = true)]
async fn air7_transparency_confirms_on_read_back() {
    let script = Script::air7()
        .push_step(set_step(0x0404, &[1, 1, 2], &[0], Some(1000)))
        .push_step(noise_get(Some(&[0, 1, 1, 2])));
    // derived-upstream: opoBudsSocket.js noise setter :761-856; SET payload [01 01 02] with seq 11
    // (the init's ninth request is our bass read, the tenth our gesture table read, derived-private: PN-OPPO-248)
    assert!(
        script
            .text()
            .contains("out aa 0a 00 00 04 04 0b 03 00 01 01 02")
    );
    let (h, outcome, s) = write(&script, OppoSetting::NoiseControl(transparency())).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).noise_control,
        confirmed(transparency(), snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn buds4_transparency_confirms_on_event_bytes() {
    // the SET carries 04, the earbuds report [00 01]
    let script = Script::buds4()
        .push_step(set_step(0x0404, &[1, 1, 4], &[0], Some(1000)))
        .push_step(noise_get(Some(&[0, 1, 1, 0, 1])));
    let (h, outcome, s) = write(&script, OppoSetting::NoiseControl(transparency())).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).noise_control,
        confirmed(transparency(), snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// An OPPO Enco X3 (`067410`; PN-OPPO-195) in Off, which it reports as `08`.
fn enco_x3() -> Script {
    enco_x3_on(4)
}

/// The same with this preset; 4 is the owner's own curve, which no list has a name for.
fn enco_x3_on(preset: u8) -> Script {
    let ids = [0x04, 0x11, 0x18, 0x1B];
    Script::head("OPPO Enco X3", [0x10, 0x74, 0x06])
        .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
        .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
        .push_step(step(
            0x010D,
            &feature_request(&ids),
            &feature_reply(&ids.map(|id| (id, 0))),
        ))
        .push_step(step(0x010F, &[], &[0, preset]))
        .with_gestures()
}

// observed, second hand: the numbers a real pair took and then reported (JonathanChan-geek/EncoX3-Mac
// docs/evidence/2026-09-23-audio-verified.md:11-16, 1aec5e6); the names are the maker's (Omega-Destroyer/PairFree
// data/oneplus/devices.json:8398-8419, 629c134).
#[tokio::test(start_paused = true)]
async fn an_enco_x3_takes_the_presets_that_were_read_back() {
    for (preset, id) in [
        (OppoEqPreset::UltimateSound, 0),
        (OppoEqPreset::HdClarity, 1),
        (OppoEqPreset::Vocal, 2),
        (OppoEqPreset::ThunderingBass, 3),
        (OppoEqPreset::Dynaudio, 7),
    ] {
        let before = u8::from(id == 0);
        let script = enco_x3_on(before)
            .push_step(set_step(0x0406, &[id], &[0], Some(1000)))
            .push_step(step(0x010F, &[], &[0, id]));
        let (h, outcome, s) = write(&script, OppoSetting::EqPreset(preset)).await;
        assert_eq!(outcome, Ok(WriteOutcome::Confirmed), "{preset:?}");
        let now = &oppo(&s).eq_preset;
        assert!(
            matches!(now, Reading::Value { value: WriteState::Confirmed(p), .. } if *p == preset)
        );
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
    // One of another model, and the owner's own curve.
    for other in [OppoEqPreset::Balanced, OppoEqPreset::Unknown(4)] {
        let (_h, outcome, _) = write(&enco_x3_on(0), OppoSetting::EqPreset(other)).await;
        assert!(outcome.is_err(), "{other:?}: {outcome:?}");
    }
    // While a curve of the owner's own is selected nothing is sent: it could not be selected again here.
    let own = OppoSetting::EqPreset(OppoEqPreset::Vocal);
    let (h, outcome, _) = write(&enco_x3(), own).await;
    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed, second hand: the bytes a real pair took and then reported. The Enco Free4 Dynaudio:
// biu-ykxl/oppo-enco-controller docs/VERIFIED.md:18-34, 4cfd976 (`04` gives `00 01`, `01` gives `08`). The Enco X3:
// JonathanChan-geek/EncoX3-Mac docs/evidence/2026-09-23-anc-verified.md:9-14, 1aec5e6 (`00 01` gives `00 01`).
#[tokio::test(start_paused = true)]
async fn an_unconfirmed_model_takes_the_noise_modes_that_were_read_back() {
    let deep = NoiseMode::NoiseCancelling {
        level: Some(AncLevel::High),
    };
    for (script, mode, set, reported) in [
        (
            Script::enco_free4_dynaudio(),
            NoiseMode::Off,
            &[1][..],
            &[8][..],
        ),
        (Script::enco_free4_dynaudio(), transparency(), &[4], &[0, 1]),
        (Script::enco_free4_dynaudio(), deep, &[0x10], &[0x10, 0]),
        (enco_x3(), transparency(), &[0, 1], &[0, 1]),
        (enco_x3(), deep, &[0x10], &[0x10]),
    ] {
        let script = script
            .push_step(set_step(0x0404, &[&[1, 1], set].concat(), &[0], Some(1000)))
            .push_step(noise_get(Some(&[&[0, 1, 1], reported].concat())));
        let (h, outcome, s) = write(&script, OppoSetting::NoiseControl(mode)).await;
        assert_eq!(outcome, Ok(WriteOutcome::Confirmed), "{mode:?}");
        assert_eq!(
            oppo(&s).noise_control,
            confirmed(mode, snapshot_at(1030)),
            "{mode:?}"
        );
        h.at(3000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// observed, second hand: `00 02`, the other transparency of a real Enco X3 (2026-09-23-anc-verified.md:15, 1aec5e6), is not the one that was asked for.
#[tokio::test(start_paused = true)]
async fn another_transparency_on_an_enco_x3_is_not_a_confirmation() {
    let script = enco_x3()
        .push_step(set_step(0x0404, &[1, 1, 0, 1], &[0], Some(1000)))
        .push_step(noise_get(Some(&[0, 1, 1, 0, 2])));
    let (_h, outcome, _) = write(&script, OppoSetting::NoiseControl(transparency())).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
}

#[tokio::test(start_paused = true)]
async fn buds4_read_back_of_the_set_bytes_is_not_a_confirmation() {
    // [04] is what we sent, not what Buds 4 report: it names no mode
    let script = Script::buds4()
        .push_step(set_step(0x0404, &[1, 1, 4], &[0], Some(1000)))
        .push_step(noise_get(Some(&[0, 1, 1, 4])));
    let (_h, outcome, s) = write(&script, OppoSetting::NoiseControl(transparency())).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        oppo(&s).noise_control,
        Reading::Error(ReadError::InvalidValue {
            what: "noise control",
            raw: 4
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_read_back_of_another_value_is_not_confirmed_and_shown() {
    let script = Script::air7()
        .push_step(set_step(0x0404, &[1, 1, 2], &[0], Some(1000)))
        .push_step(noise_get(Some(&[0, 1, 1, 8])));
    let script = asked_again(script, 0x010C, &[1, 1], &[0, 1, 1, 8], 2030);
    let (h, outcome, s) = write(&script, OppoSetting::NoiseControl(transparency())).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        oppo(&s).noise_control,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: transparency(),
                last_confirmed: high(),
            },
            freshness: snapshot_at(5070),
        }
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn empty_ack_payload_still_reads_back() {
    let script = Script::air7()
        .push_step(set_step(0x0404, &[1, 1, 2], &[], Some(1000)))
        .push_step(noise_get(Some(&[0, 1, 1, 2])));
    let (h, outcome, _) = write(&script, OppoSetting::NoiseControl(transparency())).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn no_read_back_within_5s_is_not_confirmed_and_nothing_is_resent() {
    let script = Script::air7()
        .push_step(set_step(0x0404, &[1, 1, 2], &[0], Some(1000)))
        .push_step(noise_get(None));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let rx = h
        .set(Setting::Oppo(OppoSetting::NoiseControl(transparency())))
        .await;
    // during the window the reading shows the last confirmed value and the pending request
    let s = h
        .until("the write is pending", |s| {
            matches!(
                s.oppo.as_ref().map(|o| &o.noise_control),
                Some(Reading::Value {
                    value: WriteState::Pending { .. },
                    ..
                })
            )
        })
        .await;
    let Reading::Value { value, .. } = &oppo(&s).noise_control else {
        panic!("not a value");
    };
    assert_eq!(
        *value,
        WriteState::Pending {
            requested: transparency(),
            last_confirmed: high(),
            since: ms(1000)
        }
    );
    assert_eq!(*value.shown(), high());
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        oppo(&s).noise_control,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: transparency(),
                last_confirmed: high()
            },
            freshness: snapshot_at(110)
        }
    );
    h.at(9000).await;
    // a re-sent SET or GET would be an extra write: a mismatch
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn push_within_window_confirms() {
    let mut script = Script::air7()
        .push_step(set_step(0x0404, &[1, 1, 2], &[0], Some(1000)))
        .push_step(noise_get(None));
    // derived-upstream: `_parseNotificationEvent` :420-505, event 03 [01 01 02] reports
    // transparency on this family
    script.pushes.push((1200, raw(0x0204, 0, &[3, 1, 1, 2])));
    let (_h, outcome, s) = write(&script, OppoSetting::NoiseControl(transparency())).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).noise_control,
        confirmed(transparency(), live_at(1200))
    );
}

// The write is decided once, after its read-back, by the value the earbuds report last (the
// read-back is matched to the SET by its sequence number and comes after it): an old value pushed
// while the SET waits for its acknowledgement does not end the write. Our deviation, recorded in
// the report (review M1).
#[tokio::test(start_paused = true)]
async fn an_old_value_pushed_before_the_read_back_does_not_end_the_write() {
    let mut script = Script::air7()
        .push_step(set_step(0x0404, &[1, 1, 2], &[0], Some(1000)))
        .push_step(noise_get(Some(&[0, 1, 1, 2])));
    // the earbuds still report noise cancelling high (event 08) 5 ms after the SET
    script.pushes.push((1005, raw(0x0204, 0, &[3, 1, 1, 0x08])));
    let (h, outcome, s) = write(&script, OppoSetting::NoiseControl(transparency())).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).noise_control,
        confirmed(transparency(), snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

fn air7_ids_with(game: u8, spatial: u8) -> Step {
    let (request, reply) = air7_features(game, spatial);
    step(0x010D, &request, &reply)
}

#[tokio::test(start_paused = true)]
async fn feature_write_reads_back_model_list() {
    let script = Script::air7()
        .push_step(set_step(0x0403, &[0x06, 1], &[0], Some(1000)))
        .push_step(air7_ids_with(1, 1));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::GameMode, true)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).game_mode, confirmed(true, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn spatial_sends_the_switch_alone() {
    // observed: a Realme Buds Air 7 Pro takes 0x0403 [1b v] alone (derived-private: PN-OPPO-24, 2026-10-07); upstream
    // also sends 0x041E (opoBudsSocket.js :954-961)
    let mut script = Script::air7();
    let (request, reply) = air7_features(1, 0);
    script.reply(0x010D, &reply);
    assert_eq!(request, feature_request(&AIR7_IDS));
    let script = script
        .push_step(set_step(0x0403, &[0x1b, 1], &[0], Some(1000)))
        .push_step(air7_ids_with(1, 1));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::SpatialAudio, true)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).spatial_audio, confirmed(true, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The Air 7's feature GET with these switches as given and the rest on.
fn air7_switches(given: &[(u8, u8)]) -> (Vec<u8>, Vec<u8>) {
    let pairs: Vec<(u8, u8)> = AIR7_IDS
        .iter()
        .map(|id| {
            let on = given.iter().find(|(g, _)| g == id).map_or(1, |(_, v)| *v);
            (*id, on)
        })
        .collect();
    (feature_request(&AIR7_IDS), feature_reply(&pairs))
}

/// An Air 7 whose init reports 3D audio `1B` off and high-res `18` on; then `0403 [1b 01]` at
/// 1000, acknowledged with `ack`, and, if acknowledged with 0, the switch read answered with
/// `back`.
fn spatial_on_then(ack: u8, back: &[(u8, u8)]) -> Script {
    let mut script = Script::air7();
    let (_, reply) = air7_switches(&[(0x06, 0), (0x1b, 0)]);
    script.reply(0x010D, &reply);
    let script = script.push_step(set_step(0x0403, &[0x1b, 1], &[ack], Some(1000)));
    if ack != 0 {
        return script;
    }
    let (request, reply) = air7_switches(back);
    script.push_step(step(0x010D, &request, &reply))
}

// High-res `18` and 3D audio `1B` may exclude each other, and the earbuds decide that, not
// this app. A write of `1B` reads every switch of the model back (`010D` with the model's list), so
// `18` is shown as the earbuds report it after the change: here they turned it off. The answer is
// synthetic; that some earbuds turn one off when the other goes on is derived-private: PN-OPPO-422.
#[tokio::test(start_paused = true)]
async fn spatial_on_shows_high_res_as_the_earbuds_report_it() {
    let script = spatial_on_then(0, &[(0x06, 0), (0x1b, 1), (0x18, 0)]);
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::SpatialAudio, true)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).spatial_audio, confirmed(true, snapshot_at(1030)));
    assert_eq!(oppo(&s).high_res, confirmed(false, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Earbuds that keep both on are shown with both on: this app does not turn either off itself.
#[tokio::test(start_paused = true)]
async fn spatial_and_high_res_both_on_are_shown_as_reported() {
    let script = spatial_on_then(0, &[(0x06, 0), (0x1b, 1), (0x18, 1)]);
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::SpatialAudio, true)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).spatial_audio, confirmed(true, snapshot_at(1030)));
    assert_eq!(oppo(&s).high_res, confirmed(true, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Earbuds that refuse `1B` with status `02` (the status codec-list models refuse `18 01` with,
// derived-private: PN-OPPO-423; for `1B` the frame is synthetic): a refusal, nothing read back or
// sent again, and high-res keeps the value of the init.
#[tokio::test(start_paused = true)]
async fn a_refused_spatial_write_leaves_high_res_as_read() {
    let script = spatial_on_then(2, &[]);
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::SpatialAudio, true)).await;
    assert!(
        matches!(&outcome, Err(ApiError::Refused { reason }) if *reason == "the earbuds refused the change"),
        "{outcome:?}"
    );
    assert!(
        matches!(
            &oppo(&s).high_res,
            Reading::Value {
                value: WriteState::Confirmed(true),
                ..
            }
        ),
        "{:?}",
        oppo(&s).high_res
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn eq_preset_write_confirms() {
    let script = Script::air7()
        .push_step(set_step(0x0406, &[2], &[0], Some(1000)))
        .push_step(step(0x010F, &[], &[0, 2]))
        // The new preset has levels of its own.
        .push_step(step(0x012C, &[], &BASS_THREE));
    let (_h, outcome, s) = write(&script, OppoSetting::EqPreset(OppoEqPreset::Vocal)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).eq_preset,
        confirmed(OppoEqPreset::Vocal, snapshot_at(1030))
    );
}

#[tokio::test(start_paused = true)]
async fn bass_level_write_confirms() {
    // derived-upstream: opoBudsSocket.js `setBassLevel` :625-640: [fb 05 level]
    let script = Script::buds4()
        .push_step(preset_read(2, Some(1000)))
        .push_step(set_step(0x041B, &[0xfb, 5, 3], &[0], None))
        .push_step(step(0x0124, &[], &[0, 0xfb, 5, 3]))
        .push_step(preset_read(2, None));
    let (h, outcome, s) = write(&script, OppoSetting::BassLevel(3)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).bass_level, confirmed(3i8, snapshot_at(1050)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The read of the equalizer preset in use (`010F`), answered with `id`.
fn preset_read(id: u8, at: Option<u64>) -> Step {
    set_step(0x010F, &[], &[0, id], at)
}

// The earbuds keep the bass with the equalizer in use, a person's own one too. provenance: observed by others on a realme Buds
// Air 5 (rorcoder999/budtune 3c1c12f, `docs/protocol-vectors/air5-realmelink-capture1.jsonl` lines 124, 131 and 716): with the own
// equalizer 5 they report `FB 05 00`, with 4 `FB 05 04`, with a ready-made preset `FB 05 FF`. The Buds 4's own ones are 4 to 6
// (TheMridul/LeyMelody 4f88c54, `reference/docs/OPPO-PROTOCOL.md` L1183).
#[tokio::test(start_paused = true)]
async fn the_bass_is_not_changed_while_an_own_equalizer_is_in_use() {
    // Known as the person's own by the earbuds' list, or a number nothing names: no change goes out.
    for (list, why) in [
        (true, crate::oppo::BASS_OWN_EQUALIZER),
        (false, crate::oppo::BASS_PRESET_NOT_KNOWN),
    ] {
        let mut script = Script::buds4();
        if list {
            script.reply(0x0100, &BUDS4_BITMAP);
        }
        // The one preset of `CUSTOM_LIST` has the number 4.
        // Its bass is read then: the page shows it, and does not change it.
        let script = script.push_step(preset_read(4, Some(1000))).push_step(step(
            0x0124,
            &[],
            &[0, 0xfb, 5, 4],
        ));
        let (h, outcome, _) = write(&script, OppoSetting::BassLevel(3)).await;
        assert_eq!(outcome, Err(ApiError::NotSupported { reason: why }));
        h.at(3000).await;
        let s = h.state.borrow().clone();
        assert_eq!(oppo(&s).bass_level.value(), Some(&WriteState::Confirmed(4)));
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// No answer to the question which preset is in use: no change goes out.
#[tokio::test(start_paused = true)]
async fn the_bass_is_not_changed_while_the_preset_is_not_read() {
    let mut asked = preset_read(2, Some(1000));
    asked.reply = None;
    let script = Script::buds4().push_step(asked);
    let (h, outcome, _) = write(&script, OppoSetting::BassLevel(3)).await;
    assert_eq!(
        outcome,
        Err(ApiError::StateUnknown {
            feature: "equalizer"
        })
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The preset is another one right after the change: nobody knows which of them the level went to.
#[tokio::test(start_paused = true)]
async fn a_bass_change_during_which_the_preset_changed_is_not_confirmed() {
    let script = Script::buds4()
        .push_step(preset_read(2, Some(1000)))
        .push_step(set_step(0x041B, &[0xfb, 5, 3], &[0], None))
        .push_step(step(0x0124, &[], &[0, 0xfb, 5, 3]))
        .push_step(preset_read(1, None))
        .push_step(step(0x0124, &[], &[0, 0xfb, 5, 0xff]));
    let (h, outcome, _) = write(&script, OppoSetting::BassLevel(3)).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    h.at(3000).await;
    let s = h.state.borrow().clone();
    assert_eq!(
        oppo(&s).bass_level.value(),
        Some(&WriteState::Confirmed(-1))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Another preset has a bass of its own: the old one's is not shown for it, and the earbuds are asked.
#[tokio::test(start_paused = true)]
async fn the_bass_is_read_again_when_the_preset_changed() {
    let script = Script::buds4()
        .push_step(set_step(0x0406, &[1], &[0], Some(1000)))
        .push_step(preset_read(1, None))
        .push_step(step(0x0124, &[], &[0, 0xfb, 5, 0xff]));
    let (h, outcome, s) = write(&script, OppoSetting::EqPreset(OppoEqPreset::Vocal)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).bass_level, Reading::Error(ReadError::NotReadYet));
    h.at(3000).await;
    let s = h.state.borrow().clone();
    assert_eq!(
        oppo(&s).bass_level.value(),
        Some(&WriteState::Confirmed(-1))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn bass_refused_while_dynamic_bass_is_off() {
    // opoBudsDevice.js:790-796: the bass level needs dynamic bass on
    let mut script = Script::buds4();
    script.reply(
        0x010D,
        &feature_reply(&[
            (0x04, 1),
            (0x06, 1),
            (0x11, 0),
            (0x1b, 1),
            (0x18, 1),
            (0x1d, 0),
        ]),
    );
    assert_eq!(
        refused(&script, OppoSetting::BassLevel(2)).await,
        ApiError::NotSupported {
            reason: "the bass level can only be changed while dynamic bass is on"
        }
    );
}

#[tokio::test(start_paused = true)]
async fn bass_refused_while_dynamic_bass_is_unknown() {
    let mut script = Script::buds4();
    script.no_reply(0x010D);
    assert_eq!(
        refused(&script, OppoSetting::BassLevel(2)).await,
        ApiError::StateUnknown {
            feature: "dynamic bass"
        }
    );
}

// A change of dynamic bass that got no answer: what the earbuds last reported (on) still counts.
// provenance: switch id 1D as in `bass_refused_while_dynamic_bass_is_off`, the bass frames as in the test
// of a confirmed bass level; the refusal is synthetic.
#[tokio::test(start_paused = true)]
async fn bass_follows_the_last_reported_dynamic_bass_after_a_failed_change() {
    let script = Script::buds4()
        .push_step(set_step(0x0403, &[0x1d, 0], &[1], Some(1000)))
        .push_step(preset_read(2, Some(2000)))
        .push_step(set_step(0x041B, &[0xfb, 5, 3], &[0], None))
        .push_step(step(0x0124, &[], &[0, 0xfb, 5, 3]))
        .push_step(preset_read(2, None));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let dynamic = OppoSetting::Switch(Feature::DynamicBass, false);
    let failed = h.set(Setting::Oppo(dynamic)).await.await.unwrap();
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert_ne!(failed, Ok(WriteOutcome::Confirmed));
    let shown = h.state.borrow().oppo.clone().unwrap().dynamic_bass;
    assert_eq!(
        shown.value(),
        Some(&WriteState::NotConfirmed {
            requested: false,
            last_confirmed: true
        })
    );
    h.at(2000).await;
    let bass = h.set(Setting::Oppo(OppoSetting::BassLevel(3))).await;
    assert_eq!(bass.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

#[tokio::test(start_paused = true)]
async fn bass_refused_on_a_model_without_it() {
    assert_eq!(
        refused(&Script::air7(), OppoSetting::BassLevel(2)).await,
        ApiError::FeatureNotOnModel {
            feature: "bass level",
            model: "Buds Air 7"
        }
    );
}

// provenance: derived-doc, Sony-Sound-Studio docs/research/bass-controls.md L34-36 (c089ec8): the write
// carries the minimum and maximum that the earbuds reported, whatever they are. Synthetic ranges.
#[tokio::test(start_paused = true)]
async fn the_bass_range_is_the_one_the_earbuds_report() {
    for (min, max) in [(0xf6, 10), (0xfb, 6), (0xfa, 5), (0, 5)] {
        let mut script = Script::buds4();
        script.reply(0x0124, &[0, min, max, 2]);
        let script = script
            .push_step(preset_read(2, Some(1000)))
            .push_step(set_step(0x041B, &[min, max, max], &[0], None))
            .push_step(step(0x0124, &[], &[0, min, max, max]))
            .push_step(preset_read(2, None));
        let level = max.cast_signed();
        let (h, outcome, _) = write(&script, OppoSetting::BassLevel(level)).await;
        assert_eq!(outcome, Ok(WriteOutcome::Confirmed), "{min:02x} {max}");
        h.at(3000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// A range that makes no sense (all above 0, all below, or wider than any source has seen): the level is shown and
// nothing goes out.
#[tokio::test(start_paused = true)]
async fn a_bass_range_that_makes_no_sense_leaves_the_bass_alone() {
    for (min, max, level) in [
        (1, 5, 2),
        (0xfb, 0xff, 0xfe),
        (0xf5, 11, 2),
        (0x80, 0x7f, 2),
    ] {
        let mut script = Script::buds4();
        script.reply(0x0124, &[0, min, max, level]);
        assert_eq!(
            refused(&script, OppoSetting::BassLevel(2)).await,
            ApiError::NotSupported {
                reason: "these earbuds do not say how far their bass goes, so Device Center only shows it"
            },
            "{min:02x} {max:02x}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn bass_out_of_range_refused() {
    for level in [6, -6, i8::MAX, i8::MIN] {
        assert_eq!(
            refused(&Script::buds4(), OppoSetting::BassLevel(level)).await,
            ApiError::InvalidValue { what: "bass level" }
        );
    }
}

#[tokio::test(start_paused = true)]
async fn eq_unknown_preset_refused() {
    assert_eq!(
        refused(
            &Script::air7(),
            OppoSetting::EqPreset(OppoEqPreset::Unknown(9))
        )
        .await,
        ApiError::InvalidValue {
            what: "equalizer preset"
        }
    );
}

#[tokio::test(start_paused = true)]
async fn eq_preset_not_on_model_refused() {
    assert_eq!(
        refused(
            &Script::buds4(),
            OppoSetting::EqPreset(OppoEqPreset::DeepBass)
        )
        .await,
        ApiError::InvalidValue {
            what: "equalizer preset"
        }
    );
}

#[tokio::test(start_paused = true)]
async fn noise_mode_not_on_model_refused() {
    assert_eq!(
        refused(
            &Script::air7(),
            OppoSetting::NoiseControl(NoiseMode::Adaptive)
        )
        .await,
        ApiError::InvalidValue {
            what: "noise control mode"
        }
    );
}

#[tokio::test(start_paused = true)]
async fn feature_not_on_model_refused() {
    assert_eq!(
        refused(
            &Script::air8(),
            OppoSetting::Switch(Feature::VocalEnhancement, true)
        )
        .await,
        ApiError::FeatureNotOnModel {
            feature: "vocal enhancement",
            model: "Buds Air 8"
        }
    );
}

#[tokio::test(start_paused = true)]
async fn write_on_unknown_model_refused() {
    let mut h = start(&Script::unlisted().text(), None).await;
    h.until("unsupported", |s| {
        s.oppo
            .as_ref()
            .is_some_and(|o| matches!(o.game_mode, Reading::Unsupported { .. }))
    })
    .await;
    let outcome = h
        .set(Setting::Oppo(OppoSetting::Switch(Feature::GameMode, true)))
        .await
        .await
        .unwrap();
    assert_eq!(
        outcome,
        Err(ApiError::NotSupported {
            reason: "this OPPO-family model is not in the model table"
        })
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn write_on_an_unread_setting_refused() {
    let mut script = Script::air7();
    script.no_reply(0x010C);
    assert_eq!(
        refused(&script, OppoSetting::NoiseControl(transparency())).await,
        ApiError::StateUnknown {
            feature: "noise control"
        }
    );
}

#[tokio::test(start_paused = true)]
async fn another_brands_setting_refused() {
    let mut h = start(&Script::air7().text(), None).await;
    h.init_done().await;
    let outcome = h.set(Setting::Dsee(true)).await.await.unwrap();
    assert_eq!(
        outcome,
        Err(ApiError::FeatureNotOnModel {
            feature: "Sony headphone settings",
            model: "Buds Air 7"
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_second_write_is_refused_while_one_waits() {
    let script = Script::air7()
        .push_step(set_step(0x0404, &[1, 1, 2], &[0], Some(1000)))
        .push_step(noise_get(Some(&[0, 1, 1, 2])));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h
        .set(Setting::Oppo(OppoSetting::NoiseControl(transparency())))
        .await;
    let second = h
        .set(Setting::Oppo(OppoSetting::Switch(Feature::GameMode, true)))
        .await;
    assert_eq!(second.await.unwrap(), Err(ApiError::WritePending));
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

#[tokio::test(start_paused = true)]
async fn late_reply_does_not_confirm_a_later_write() {
    // A refresh at 1000 asks for the EQ at 1080; the reply comes at 6180, after its 5 s wait, and
    // says "vocal". The write of "vocal" is sent at 6080 (held until the refresh ended), its
    // read-back is answered at 6300 with "deep bass". The late frame lands while the write waits:
    // it is dropped, so the write is not confirmed by it.
    let mut script = Script::air7();
    let again: Vec<Step> = script
        .steps
        .iter()
        .filter(|s| [0x0105, 0x0106, 0x010C, 0x010D, 0x010F, 0x012C, 0x0108].contains(&s.command))
        .cloned()
        .collect();
    for (i, mut s) in again.into_iter().enumerate() {
        s.at = (i == 0).then_some(1000);
        if s.command == 0x010F {
            s.reply = Some(vec![0, 2]);
            s.delay = 5100;
        }
        script = script.push_step(s);
    }
    let mut read_back = step(0x010F, &[], &[0, 1]);
    read_back.delay = 200;
    let script = script
        .push_step(set_step(0x0406, &[2], &[0], None))
        .push_step(read_back);
    let script = asked_again(script, 0x010F, &[], &[0, 1], 7300);
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    h.refresh().await;
    h.at(3000).await;
    let rx = h
        .set(Setting::Oppo(OppoSetting::EqPreset(OppoEqPreset::Vocal)))
        .await;
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        oppo(&s).eq_preset,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: OppoEqPreset::Vocal,
                last_confirmed: OppoEqPreset::DeepBass,
            },
            freshness: snapshot_at(10_340),
        }
    );
    h.at(13_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn link_drop_during_a_write_is_not_confirmed() {
    let script = Script::air7()
        .push_step(set_step(0x0404, &[1, 1, 2], &[0], Some(1000)))
        .push_step(noise_get(None));
    let mut h = start(&script.text(), Some(1200)).await;
    h.init_done().await;
    h.at(1000).await;
    let rx = h
        .set(Setting::Oppo(OppoSetting::NoiseControl(transparency())))
        .await;
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let (s, _, _) = h.ended().await;
    assert!(matches!(
        oppo(&s).noise_control,
        Reading::Value {
            value: WriteState::NotConfirmed { .. },
            freshness: Freshness::Stale { .. }
        }
    ));
}

/// A frame that waited on the link before the write began is handled before the write is marked
/// pending, so it cannot confirm it: here the only report of the setting is such a frame.
#[tokio::test(start_paused = true)]
async fn a_frame_waiting_before_the_write_does_not_confirm_it() {
    use super::super::{Link, Session, values};
    use dc_protocol::oppo::models::model_by_product_id;

    let model = model_by_product_id(0x06_4812).unwrap();
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(FAMILY_LABEL),
        Some(dc_core::DeviceClass::Earbuds),
    );
    oppo_unreadable(&mut seed, &ReadError::NotReadYet);
    values::identify(&mut seed, model);
    seed.oppo.as_mut().unwrap().noise_control = confirmed(high(), snapshot_at(0));
    let (state_tx, state) = watch::channel(seed);
    let (_commands_tx, commands_rx) = mpsc::channel(COMMAND_CAPACITY);
    let (to_session, rx) = mpsc::channel::<Vec<u8>>(8);
    let (tx, mut from_session) = mpsc::channel::<Vec<u8>>(8);
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let mut session = Session::new(Link { rx, tx }, OPPO_UUID, clock, state_tx, commands_rx);
    // a push reporting the value we are about to ask for is already waiting
    to_session
        .send(raw(0x0204, 0, &[3, 1, 1, 2]))
        .await
        .unwrap();
    let (reply, outcome) = oneshot::channel();
    let device = async {
        // the SET is acknowledged; the read-back is never answered
        let set = from_session.recv().await.unwrap();
        assert_eq!(set.get(4..6), Some(&[0x04, 0x04][..]));
        let seq = *set.get(6).unwrap();
        to_session.send(raw(0x8404, seq, &[0])).await.unwrap();
        let get = from_session.recv().await.unwrap();
        assert_eq!(get.get(4..6), Some(&[0x0c, 0x01][..]));
    };
    let setting = Setting::Oppo(OppoSetting::NoiseControl(transparency()));
    let (result, ()) = tokio::join!(session.set(setting, reply), device);
    result.unwrap();
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = state.borrow().clone();
    assert_eq!(
        oppo(&s).noise_control,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: transparency(),
                last_confirmed: transparency()
            },
            freshness: live_at(0)
        }
    );
}

// Cross-brand ruling (Amendment 2 (b), (c); review M2): a setting that has to wait for the
// session has a 5 s deadline and ends in a typed result, even when the work ahead of it takes
// longer. Two settings are asked for before the init is over. The first runs and waits its 5 s
// window out (no read-back reply); the second, held since the start, is refused when its own
// 5 s are over, not after the first has finished.
#[tokio::test(start_paused = true)]
async fn a_held_setting_is_refused_when_its_deadline_passes() {
    let script = Script::air7()
        .push_step(set_step(0x0404, &[1, 1, 2], &[0], None))
        .push_step(noise_get(None));
    let h = start(&script.text(), None).await;
    let begun = tokio::time::Instant::now();
    let mut first = h
        .set(Setting::Oppo(OppoSetting::NoiseControl(transparency())))
        .await;
    let second = h
        .set(Setting::Oppo(OppoSetting::EqPreset(OppoEqPreset::Vocal)))
        .await;
    assert_eq!(second.await.unwrap(), Err(ApiError::WritePending));
    let waited = begun.elapsed();
    assert!(
        waited >= Duration::from_secs(5) && waited < Duration::from_millis(5500),
        "{waited:?}"
    );
    // the first write was still running when the second was refused
    assert!(first.try_recv().is_err());
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
}

// Review M2: a refresh asked for while a write is under way is not dropped: it runs when the
// write is over.
#[tokio::test(start_paused = true)]
async fn a_refresh_asked_during_a_write_runs_after_it() {
    let mut script = Script::air7()
        .push_step(set_step(0x0404, &[1, 1, 2], &[0], Some(1000)))
        .push_step(noise_get(Some(&[0, 1, 1, 2])));
    let again: Vec<Step> = script
        .steps
        .iter()
        .filter(|s| [0x0105, 0x0106, 0x010C, 0x010D, 0x010F, 0x012C, 0x0108].contains(&s.command))
        .cloned()
        .collect();
    for mut s in again {
        if s.command == 0x0106 {
            s.reply = Some(vec![0x00, 3, 1, 0x47, 2, 0xC1, 3, 0x28]);
        }
        if s.command == 0x010C {
            s.reply = Some(vec![0x00, 1, 1, 2]);
        }
        script = script.push_step(s);
    }
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let rx = h
        .set(Setting::Oppo(OppoSetting::NoiseControl(transparency())))
        .await;
    h.refresh().await;
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h
        .until("the refreshed battery", |s| {
            matches!(
                part_battery(s, Part::Left),
                Reading::Value { value, .. } if value.percent.get() == 71
                    && matches!(part_battery(s, Part::Left), Reading::Value { freshness: Freshness::Snapshot { .. }, .. })
            )
        })
        .await;
    assert!(matches!(s.link, dc_core::LinkState::Connected { .. }));
    h.at(5000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
