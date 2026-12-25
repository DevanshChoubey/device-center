use dc_core::DeviceId;
use proptest::prelude::*;

use super::*;
use crate::{ApiError, Setting, WriteOutcome};

const OLD: [i8; 6] = [2, 2, 3, 0, -1, 1];

fn xm4() -> &'static Offer {
    offer("WH-1000XM4").unwrap()
}

#[expect(clippy::unnecessary_wraps, reason = "as `current` gives it to a job")]
fn eq(preset: EqPreset, bands: [i8; 6]) -> Option<Equalizer> {
    Some(Equalizer { preset, bands })
}

fn manual(bands: [i8; 6]) -> Option<Equalizer> {
    eq(EqPreset::Manual, bands)
}

#[test]
fn only_the_xm4_is_offered_presets_and_every_value_is_a_cut() {
    let models = dc_protocol::sony::models::SONY_MODELS.iter();
    let offered: Vec<&str> = models
        .map(|m| m.name)
        .filter(|n| offer(n).is_some())
        .collect();
    assert_eq!(offered, ["WH-1000XM4"]);
    for (preset, bands) in xm4().presets {
        assert!(bands.iter().all(|b| (-10..=0).contains(b)), "{preset:?}");
        assert_eq!(xm4().named(*bands), Some(*preset));
        assert_eq!(xm4().bands(*preset), Some(*bands));
    }
    assert_eq!(xm4().slot, EqPreset::Manual);
    assert_eq!(xm4().named(OLD), None);
}

#[test]
fn values_are_named_in_the_order_of_the_wire() {
    assert_eq!(
        describe([2, 0, -1, 0, 0, 10]),
        "Clear Bass +2 \u{b7} 400 Hz 0 \u{b7} 1 kHz -1 \u{b7} 2.5 kHz 0 \u{b7} 6.3 kHz 0 \u{b7} 16 kHz +10"
    );
}

fn begun(before: Option<EqPreset>) -> (Job, [i8; 6]) {
    let new = xm4().bands(SoundPreset::Voices).unwrap();
    let (job, first) = Job::begin(xm4(), manual(OLD), OLD, new, before).unwrap();
    assert_eq!(first, Setting::EqBands(new));
    (job, new)
}

const YES: Result<WriteOutcome, ApiError> = Ok(WriteOutcome::Confirmed);
const NO: Result<WriteOutcome, ApiError> = Ok(WriteOutcome::NotConfirmed);

#[test]
fn a_curve_counts_only_after_the_slot_was_loaded_again() {
    let (mut job, new) = begun(None);
    assert!(!job.checking());
    assert_eq!(job.answered(YES, manual(new)), Next::Wait(CHECK_AFTER));
    assert!(job.checking());
    assert_eq!(
        job.waited(manual(new)),
        Next::Send(Setting::EqPreset(EqPreset::Manual))
    );
    assert_eq!(job.answered(YES, manual(new)), Next::Done(End::Kept));
}

// derived-doc: https://github.com/marconvcm/sony-device-center/issues/81, read 2026-12-24: "about 2 s
// later the headset reverts to its previously stored Manual bands".
#[test]
fn a_curve_the_headphones_go_back_from_is_not_kept() {
    let (mut job, new) = begun(Some(EqPreset::Bright));
    assert_eq!(job.answered(YES, manual(new)), Next::Wait(CHECK_AFTER));
    // They said so by themselves: nothing more is sent.
    assert_eq!(job.waited(manual(OLD)), Next::Done(End::NotKept));

    // They say it only once the slot is loaded again.
    let (mut job, new) = begun(Some(EqPreset::Bright));
    job.answered(YES, manual(new));
    job.waited(manual(new));
    assert_eq!(job.answered(YES, manual(OLD)), Next::Done(End::NotKept));
}

#[test]
fn a_curve_in_another_slot_or_not_confirmed_is_not_kept() {
    let (mut job, new) = begun(None);
    assert_eq!(
        job.answered(YES, eq(EqPreset::Custom1, new)),
        Next::Done(End::NotKept)
    );
    let (mut job, _) = begun(None);
    assert_eq!(job.answered(NO, manual(OLD)), Next::Done(End::NotKept));
    let (mut job, _) = begun(None);
    assert_eq!(
        job.answered(Err(ApiError::NotConnected), None),
        Next::Done(End::Refused(ApiError::NotConnected))
    );
    // Somebody chose another preset during the wait.
    let (mut job, new) = begun(None);
    job.answered(YES, manual(new));
    assert_eq!(
        job.waited(eq(EqPreset::Bright, [0; 6])),
        Next::Done(End::NotKept)
    );
}

#[test]
fn the_preset_used_before_is_chosen_again_last() {
    for (answer, end) in [
        (YES, End::Kept),
        (NO, End::KeptNotSelected),
        (Err(ApiError::NotConnected), End::KeptNotSelected),
    ] {
        let (mut job, new) = begun(Some(EqPreset::Bright));
        job.answered(YES, manual(new));
        job.waited(manual(new));
        assert_eq!(
            job.answered(YES, manual(new)),
            Next::Send(Setting::EqPreset(EqPreset::Bright))
        );
        assert_eq!(
            job.answered(answer, eq(EqPreset::Bright, [0; 6])),
            Next::Done(end)
        );
    }
}

#[test]
fn nothing_begins_on_a_slot_the_person_did_not_see() {
    let begin = |now| Job::begin(xm4(), now, OLD, [0; 6], None).unwrap_err();
    assert_eq!(begin(None), Refused::SlotNotShown);
    // Filling Custom 1 is not known to work, and the curve could land there.
    assert_eq!(begin(eq(EqPreset::Custom1, OLD)), Refused::SlotNotShown);
    assert_eq!(begin(eq(EqPreset::Bright, OLD)), Refused::SlotNotShown);
    assert_eq!(begin(manual([1; 6])), Refused::Changed);
}

fn id(n: u8) -> DeviceId {
    DeviceId::from_bytes([n; 16])
}

#[test]
fn the_original_is_there_after_a_restart_and_goes_with_put_back() {
    let dir = tempfile::tempdir().unwrap();
    let copies = Originals::in_data_dir(dir.path());
    assert_eq!(copies.load(id(1)), Ok(Original::default()));
    let mut original = Original {
        before: Some(EqPreset::Bright),
        replaced: None,
    };
    original.replace(OLD, [-3; 6]);
    copies.save(id(1), &original).unwrap();

    let after = Originals::in_data_dir(dir.path());
    let read = after.load(id(1)).unwrap();
    assert_eq!(read, original);
    assert_eq!(read.replaced.unwrap().bands, OLD);
    assert_eq!(after.load(id(2)), Ok(Original::default()));
    after.forget(id(1)).unwrap();
    after.forget(id(1)).unwrap();
    assert_eq!(after.load(id(1)), Ok(Original::default()));
}

#[test]
fn our_own_presets_never_become_the_original() {
    let (a, b) = ([-3; 6], [-4; 6]);
    let mut original = Original::default();
    let kept = |o: &Original| o.replaced.as_ref().unwrap().bands;
    original.replace(OLD, a);
    // The first was not kept by the headphones: the slot still has the person's values.
    original.replace(OLD, b);
    assert_eq!(kept(&original), OLD);
    // `a` over it, or `b` not kept after `a` was: what is there now is ours.
    original.replace(a, b);
    original.replace(b, a);
    assert_eq!(kept(&original), OLD);
    // The person set their own since, on a phone for instance: that is what is replaced now.
    original.replace([5; 6], a);
    assert_eq!(kept(&original), [5; 6]);
}

#[test]
fn a_damaged_copy_is_an_error_and_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let copies = Originals::in_data_dir(dir.path());
    copies.save(id(1), &Original::default()).unwrap();
    let folder = dir.path().join("sound-originals");
    let file = folder.join(format!("{}.json", id(1)));
    for text in [
        "",
        "{",
        r#"{"before":null,"replaced":{"bands":[99,0,0,0,0,0],"ours":[]}}"#,
        r#"{"before":{"Unknown":7},"replaced":null}"#,
    ] {
        std::fs::write(&file, text).unwrap();
        assert_eq!(copies.load(id(1)), Err(OriginalsError::Unreadable));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }
    // A folder that cannot be made: the caller hears it before anything is sent.
    let blocked = Originals::in_data_dir(&file);
    assert!(matches!(
        blocked.save(id(1), &Original::default()),
        Err(OriginalsError::Io(_))
    ));
}

/// Two made-up bands over four made-up points; not a model of any headphones.
fn two() -> [Vec<i32>; 2] {
    [vec![1000, 500, 0, 0], vec![0, 0, 500, 1000]]
}

#[test]
fn the_fit_finds_a_curve_the_bands_can_make() {
    // By hand: -2 steps of the first and +1 of the second.
    let wanted = [-2000, -1000, 500, 1000];
    let fit = closest(&wanted, &two(), &(-10..=10)).unwrap();
    assert_eq!(fit.steps, [-2, 1]);
    assert_eq!(fit.remaining, [0; 4]);
    assert_eq!(fit.largest, 0);
    // The overall level does not count.
    let louder = wanted.map(|w| w + 3000);
    assert_eq!(closest(&louder, &two(), &(-10..=10)).unwrap(), fit);
}

#[test]
fn the_fit_says_what_it_leaves() {
    // Whole steps cannot make 0.4 dB: by hand, flat is nearest, and the mean (100) is taken off.
    let fit = closest(&[400, 0, 0, 0], &two(), &(-10..=10)).unwrap();
    assert_eq!(fit.steps, [0, 0]);
    assert_eq!(fit.remaining, [300, -100, -100, -100]);
    assert_eq!(fit.largest, 300);
    // Cuts only: a wanted boost stays missing.
    let fit = closest(&[4000, 0, 0, 0], &two(), &(-10..=0)).unwrap();
    assert!(fit.steps.iter().all(|s| *s <= 0) && fit.largest > 0);
}

#[test]
fn the_fit_refuses_what_it_cannot_use() {
    let all = -10..=10;
    assert_eq!(closest(&[], &two(), &all), Err(FitError::Points));
    assert_eq!(closest(&[0; 3], &two(), &all), Err(FitError::Mismatch));
    let far = [i32::MIN, 0, 0, 0];
    assert_eq!(closest(&far, &two(), &all), Err(FitError::OutOfRange));
    assert_eq!(closest(&[0; 4], &two(), &(1..=2)), Err(FitError::Steps));
}

/// How uneven four values are, computed another way than the fit does.
#[expect(clippy::arithmetic_side_effects, reason = "four small values")]
fn uneven(v: &[i32]) -> i64 {
    let sum: i64 = v.iter().map(|x| i64::from(*x)).sum();
    v.iter().map(|x| (4 * i64::from(*x) - sum).pow(2)).sum()
}

/// What `steps` of the two bands leave of `wanted`.
#[expect(clippy::arithmetic_side_effects, reason = "four small values")]
fn left(wanted: &[i32], steps: [i8; 2]) -> Vec<i32> {
    let [a, b] = two();
    let [x, y] = steps.map(i32::from);
    let made = a.iter().zip(b).map(|(a, b)| a * x + b * y);
    wanted.iter().zip(made).map(|(w, m)| w - m).collect()
}

proptest! {
    #[test]
    fn the_fit_is_never_worse_than_flat_and_stays_in_range(
        wanted in prop::collection::vec(-20_000_i32..=20_000, 4)
    ) {
        let fit = closest(&wanted, &two(), &(-10..=0)).unwrap();
        prop_assert!(fit.steps.iter().all(|s| (-10..=0).contains(s)));
        prop_assert!(uneven(&left(&wanted, fit.steps)) <= uneven(&wanted));
    }
}
