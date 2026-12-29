//! The three bass levels of the realme models that have them. The frames are typed out from the layout in `PairFree`'s
//! `docs/oneplus/PROTOCOL.md` L255 (629c134): `012C` is answered with `status, count, (lowest, highest, level, tone)…`, and `041B`
//! carries `lowest, highest, level, tone`. The levels are synthetic. One level (`0124`): `writes.rs`.

use dc_protocol::oppo::bass::{BassRange, Tone, Tones};
use dc_protocol::oppo::models::{Feature, OppoEqPreset};

use super::nord3::AIR7_PRO_BITMAP;
use super::*;
use crate::oppo::{BASS_PRESET_NOT_KNOWN, LEVELS_OWN_EQUALIZER, OppoReadings, OppoSetting};

const SAID: Tones = Tones {
    low: 1,
    middle: 0,
    high: -2,
};

fn oppo(s: &DeviceSnapshot) -> &OppoReadings {
    s.oppo.as_ref().unwrap()
}

/// The question for the three levels, answered with these.
fn levels(low: u8, middle: u8, high: u8) -> Step {
    let said = [
        0x00, 0x03, 0xFB, 0x05, low, 0x01, 0xFB, 0x05, middle, 0x02, 0xFB, 0x05, high, 0x03,
    ];
    step(0x012C, &[], &said)
}

fn preset(id: u8) -> Step {
    step(0x010F, &[], &[0x00, id])
}

fn at(mut s: Step, t: u64) -> Step {
    s.at = Some(t);
    s
}

/// An Air 7 on whose preset 1 the middle tones are set to 3: the change itself, answered.
fn middle_to_3() -> Script {
    Script::air7()
        .push_step(at(preset(1), 1000))
        .push_step(step(0x041B, &[0xFB, 0x05, 0x03, 0x02], &[0]))
}

const MIDDLE: OppoSetting = OppoSetting::BassTone(Tone::Middle, 3);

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

async fn only_the_script(h: &Harness) {
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn the_three_levels_and_their_range_are_read() {
    let mut h = start(AIR7, None).await;
    let s = h.init_done().await;
    assert_eq!(oppo(&s).bass_tones, confirmed(SAID, snapshot_at(170)));
    assert_eq!(oppo(&s).bass_range, BassRange::new(-5, 5));
    assert!(matches!(
        &oppo(&s).bass_level,
        Reading::Unsupported { reason } if reason == "not on Buds Air 7"
    ));
}

// The preset in use is asked right before and right after; the two other tones stay as they were.
#[tokio::test(start_paused = true)]
async fn one_level_is_changed_and_all_three_are_read_back() {
    let script = middle_to_3()
        .push_step(levels(1, 3, 0xFE))
        .push_step(preset(1));
    let (h, outcome, s) = write(&script, MIDDLE).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    let now = Tones { middle: 3, ..SAID };
    assert_eq!(oppo(&s).bass_tones, confirmed(now, snapshot_at(1050)));
    only_the_script(&h).await;
}

// A real Buds Air 7 Pro sent no answer to `041B` and took it (hakimifr/realme-buds b8122f9, as `docs/oppo-id-audit.md`
// says): the levels read back decide.
#[tokio::test(start_paused = true)]
async fn a_change_without_an_answer_counts_once_the_levels_say_so() {
    let mut script = middle_to_3();
    script.no_reply(0x041B);
    let mut back = levels(1, 3, 0xFE);
    back.at = Some(3010);
    let script = script.push_step(back).push_step(preset(1));
    let (h, outcome, _) = write(&script, MIDDLE).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    only_the_script(&h).await;
}

// The earbuds answer the change and go on reporting the old level: it is not confirmed, and not sent again.
#[tokio::test(start_paused = true)]
async fn a_level_that_stays_as_it_was_is_not_confirmed() {
    let mut script = middle_to_3().push_step(levels(1, 0, 0xFE));
    for i in 0_u64..4 {
        script = script.push_step(at(levels(1, 0, 0xFE), 2040 + i * 1010));
    }
    let script = script.push_step(preset(1));
    let (h, outcome, s) = write(&script, MIDDLE).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    let shown = oppo(&s).bass_tones.value();
    assert!(
        matches!(shown, Some(WriteState::NotConfirmed { last_confirmed, .. }) if *last_confirmed == SAID),
        "{shown:?}"
    );
    only_the_script(&h).await;
}

// Another preset came into use in between: nobody knows which of them the level went to.
#[tokio::test(start_paused = true)]
async fn a_level_is_not_confirmed_when_the_preset_changed_meanwhile() {
    let script = middle_to_3()
        .push_step(levels(1, 3, 0xFE))
        .push_step(preset(2))
        .push_step(levels(0, 0, 0));
    let (h, outcome, _) = write(&script, MIDDLE).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    only_the_script(&h).await;
    let s = h.state.borrow().clone();
    let of_the_new_one = Tones {
        low: 0,
        middle: 0,
        high: 0,
    };
    assert_eq!(
        oppo(&s).bass_tones.value(),
        Some(&WriteState::Confirmed(of_the_new_one))
    );
}

// A person's own equalizer keeps levels of its own: they are read and shown, and not changed.
#[tokio::test(start_paused = true)]
async fn the_levels_are_only_shown_while_an_own_equalizer_is_in_use() {
    for (listed, why) in [(true, LEVELS_OWN_EQUALIZER), (false, BASS_PRESET_NOT_KNOWN)] {
        let mut script = Script::air7();
        if listed {
            script.reply(0x0100, &AIR7_PRO_BITMAP);
        }
        // `CUSTOM_LIST` has one preset, with the number 4.
        let script = script
            .push_step(at(preset(4), 1000))
            .push_step(levels(4, 4, 4));
        let (h, outcome, _) = write(&script, MIDDLE).await;
        assert_eq!(outcome, Err(ApiError::NotSupported { reason: why }));
        only_the_script(&h).await;
        let s = h.state.borrow().clone();
        assert_eq!(oppo(&s).bass_tones.value().map(|t| t.shown().high), Some(4));
    }
}

// A change on the phone comes as a push of one tone (`0508`, no status).
#[tokio::test(start_paused = true)]
async fn a_pushed_level_changes_that_tone_alone() {
    let mut script = Script::air7();
    script
        .pushes
        .push((1000, raw(0x0508, 3, &[0xFB, 0x05, 0xFC, 0x01])));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1100).await;
    let s = h.state.borrow().clone();
    let now = Tones { low: -4, ..SAID };
    assert_eq!(oppo(&s).bass_tones, confirmed(now, live_at(1000)));
}

// The Buds Air 8 has the three levels in the maker's list and no switch of dynamic bass in any source.
#[tokio::test(start_paused = true)]
async fn a_model_without_the_switch_needs_none() {
    let script = Script::air8()
        .push_step(at(preset(0), 1000))
        .push_step(step(0x041B, &[0xFB, 0x05, 0x03, 0x02], &[0]))
        .push_step(levels(1, 3, 0xFE))
        .push_step(preset(0));
    let (h, outcome, _) = write(&script, MIDDLE).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    only_the_script(&h).await;
}

async fn refused(script: &Script, setting: OppoSetting) -> ApiError {
    let (h, outcome, _) = write(script, setting).await;
    only_the_script(&h).await;
    outcome.unwrap_err()
}

#[tokio::test(start_paused = true)]
async fn what_may_not_go_out_is_refused_before_any_byte() {
    // Dynamic bass off.
    let ids = [0x04, 0x06, 0x11, 0x1a, 0x09, 0x1b, 0x18, 0x1d, 0x08];
    let mut off = Script::air7();
    off.reply(
        0x010D,
        &feature_reply(&ids.map(|id| (id, u8::from(id != 0x1D)))),
    );
    let reason = "the bass level can only be changed while dynamic bass is on";
    assert_eq!(
        refused(&off, MIDDLE).await,
        ApiError::NotSupported { reason }
    );
    // Beyond what the earbuds say.
    for level in [6, -6] {
        assert_eq!(
            refused(&Script::air7(), OppoSetting::BassTone(Tone::Low, level)).await,
            ApiError::InvalidValue { what: "bass level" }
        );
    }
    // The form of another model.
    assert_eq!(
        refused(&Script::buds4(), MIDDLE).await,
        ApiError::FeatureNotOnModel {
            feature: "bass level",
            model: "Buds 4"
        }
    );
    // The levels were not answered, or make no sense.
    let mut silent = Script::air7();
    silent.no_reply(0x012C);
    let mut odd = Script::air7();
    odd.step_mut(0x012C).reply = levels(9, 0, 0).reply;
    for script in [silent, odd] {
        assert!(matches!(
            refused(&script, MIDDLE).await,
            ApiError::StateUnknown { .. } | ApiError::NotSupported { .. }
        ));
    }
}

// Earbuds whose capabilities leave the three levels out (bit 54) are not asked, and nothing is sent.
#[tokio::test(start_paused = true)]
async fn levels_the_earbuds_do_not_list_are_not_asked() {
    let mut bitmap = AIR7_PRO_BITMAP;
    bitmap[7] &= !0x40;
    let mut script = Script::air7();
    script.reply(0x0100, &bitmap);
    let (h, outcome, s) = write(&script, MIDDLE).await;
    assert_eq!(oppo(&s).bass_tones, Reading::Error(ReadError::NotReported));
    assert!(outcome.is_err(), "{outcome:?}");
    only_the_script(&h).await;
}

// The link is lost while the change waits: not confirmed, and the old levels are not shown as current.
#[tokio::test(start_paused = true)]
async fn a_link_lost_during_the_change_confirms_nothing() {
    let mut script = middle_to_3();
    script.no_reply(0x041B);
    let mut h = start(&script.text(), Some(1200)).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Oppo(MIDDLE)).await.await.unwrap();
    assert_ne!(outcome, Ok(WriteOutcome::Confirmed));
    let (s, _, _) = h.ended().await;
    let freshness = match &oppo(&s).bass_tones {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    };
    assert!(
        matches!(freshness, Some(Freshness::Stale { .. })),
        "{freshness:?}"
    );
    assert_eq!(oppo(&s).bass_range, None);
}

// Another preset has levels of its own: they are asked for, and the old ones are not shown meanwhile.
#[tokio::test(start_paused = true)]
async fn the_levels_are_read_again_when_the_preset_changed() {
    let script = Script::air7()
        .push_step(at(step(0x0406, &[2], &[0]), 1000))
        .push_step(preset(2))
        .push_step(levels(0, 1, 2));
    let vocal = OppoSetting::EqPreset(OppoEqPreset::Vocal);
    let (h, outcome, s) = write(&script, vocal).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).bass_tones, Reading::Error(ReadError::NotReadYet));
    only_the_script(&h).await;
    let s = h.state.borrow().clone();
    assert_eq!(oppo(&s).bass_tones.value().map(|t| t.shown().high), Some(2));
    assert!(oppo(&s).switch(Feature::DynamicBass).value().is_some());
}
