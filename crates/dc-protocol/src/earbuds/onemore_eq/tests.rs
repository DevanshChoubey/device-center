//! derived-upstream: PairFree 67877f47, `docs/1more/PROTOCOL.md`, "Custom EQ": the record layout, and 0 dB as the model's own raw
//! gain (1200 on the Aero) with a hundred for each dB.

use super::*;
use crate::earbuds::models::{all, model_by_name};

fn aero() -> &'static Bands {
    bands(model_by_name("1MORE Aero").expect("a model")).expect("bands")
}

/// An answer with each band at `raw`, on the Aero's frequencies and Qs.
fn answer(raw: [u16; 10]) -> Vec<u8> {
    let b = aero();
    let mut out = Vec::new();
    for ((raw, hz), q) in raw.into_iter().zip(b.hz).zip(b.q) {
        out.push(1);
        for v in [raw, hz, q] {
            out.extend(v.to_be_bytes());
        }
    }
    out
}

#[test]
fn an_answer_reads_as_tenths_above_the_models_zero() {
    let mut raw = [1200; 10];
    raw[0] = 1500;
    raw[1] = 900;
    raw[2] = 1250;
    let (curve, hz) = aero().read(&answer(raw)).expect("a curve");
    assert_eq!(curve.steps()[..3], [30, -30, 5]);
    assert_eq!(hz[0], 690);
}

#[test]
fn only_a_moved_band_changes_its_bytes() {
    let mut raw = [1200; 10];
    raw[2] = 1255;
    let last = answer(raw);
    let (curve, _) = aero().read(&last).expect("a curve");
    let ask = aero().change(&curve.with(0, -20), &last).expect("a change");
    assert_eq!(ask.command, 0x0053);
    raw[0] = 1000;
    assert_eq!(ask.payload, answer(raw));
}

#[test]
fn half_steps_and_more_than_three_db_are_refused() {
    let last = answer([1200; 10]);
    let (curve, _) = aero().read(&last).expect("a curve");
    for gain in [5, 40, -40] {
        assert_eq!(aero().change(&curve.with(0, gain), &last), None, "{gain}");
    }
}

#[test]
fn a_gain_the_app_cannot_have_or_another_shape_is_no_curve() {
    let mut raw = [1200; 10];
    raw[0] = 1600;
    assert_eq!(aero().read(&answer(raw)), None);
    assert_eq!(aero().read(&[0; 69]), None);
    assert_eq!(aero().read(&[0; 70]), None);
}

#[test]
fn the_question_names_the_frequencies() {
    let ask = aero().question();
    assert_eq!((ask.command, ask.payload.len()), (0x0054, 20));
    assert_eq!(ask.payload[..4], [0, 69, 1, 26]);
}

#[test]
fn each_listed_name_is_a_1more_model() {
    for (name, _) in MODELS {
        assert!(model_by_name(name).and_then(bands).is_some(), "{name}");
    }
    assert_eq!(all().filter(|m| bands(m).is_some()).count(), MODELS.len());
}

// A gain between two tenths of a dB (0.29 dB) is shown cut to a tenth, and goes back with its own bytes.
#[test]
fn a_curve_between_tenths_is_put_back_as_read() {
    let mut raw = [1200; 10];
    raw[0] = 1229;
    let before = answer(raw);
    assert_eq!(aero().read(&before).unwrap().0.steps()[0], 2);
    assert_eq!(aero().put_back(&before).unwrap().payload, before);
    // Past 3 dB is not sent, even where it still shows as 3.
    raw[0] = 1501;
    assert_eq!(aero().put_back(&answer(raw)), None);
}
