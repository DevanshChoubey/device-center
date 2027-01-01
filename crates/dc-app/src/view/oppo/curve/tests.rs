//! Every expected text is the mock's (design/mock/index.html `oxChange`). The presets are synthetic.

use dc_api::ApiError;
use dc_api::oppo::CustomBand;
use dc_core::{LinkState, ReadError};

use super::super::tests::{live, readings, trail};
use super::*;
use crate::view::fixtures::{at, live_at};

/// The ten bands of the mock's Trail Buds, a `OnePlus` Nord Buds 4.
const BANDS: [u16; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

fn preset(bands: &[u16]) -> CustomPreset {
    CustomPreset {
        id: 4,
        name: "Gym".to_owned(),
        selected: false,
        min: -6,
        max: 6,
        bands: bands
            .iter()
            .map(|hz| CustomBand { hz: *hz, gain: -2 })
            .collect(),
    }
}

fn buds(bands: &[u16]) -> DeviceSnapshot {
    let mut s = trail();
    readings(&mut s).custom_eq = Reading::Value {
        value: vec![preset(bands)],
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    s
}

fn curve(gain: i8) -> CustomCurve {
    CustomCurve::new(4, &[gain; 10]).unwrap()
}

fn cards(s: &DeviceSnapshot, draft: Option<CustomCurve>) -> Vec<CurveCard> {
    curves(s, &Writes::new(), |_| draft)
}

#[test]
fn the_sliders_start_at_the_list_and_save_waits_for_a_change() {
    let s = buds(&BANDS);
    let [card] = cards(&s, None).try_into().ok().unwrap();
    assert_eq!(card.draft, curve(-2));
    assert!(!card.save && card.enabled);
    assert_eq!(card.flat, Some(curve(0)));
    assert_eq!(card.before, None);
    assert_eq!(card.line, UnreadLine::None);
    assert!(card.footnote.starts_with("Saving also selects this curve."));
    assert!(card.footnote.contains("nobody has tried"));
    let Page::Groups { groups, .. } = &card.page else {
        panic!("groups");
    };
    assert_eq!(groups[0].title, "Change \u{201c}Gym\u{201d}");
    assert_eq!(groups[0].rows.len(), 10);
    let Row::Slider(slider) = &groups[0].rows[5] else {
        panic!("slider");
    };
    assert_eq!(
        (slider.title.as_str(), slider.words.as_str()),
        ("1 kHz", "-2")
    );
    assert_eq!(slider.targets.len(), 13);
    assert_eq!(
        slider.targets[12].gains(),
        [-2, -2, -2, -2, -2, 6, -2, -2, -2, -2]
    );

    // A moved slider is a draft, said to be one.
    let [card] = cards(&s, Some(curve(3))).try_into().ok().unwrap();
    assert!(card.save);
    assert_eq!(card.draft, curve(3));
    assert!(matches!(&card.line, UnreadLine::Failed(t, _) if t.starts_with("Not saved yet")));
}

#[test]
fn the_curve_from_before_can_be_put_back_while_it_differs() {
    let mut s = buds(&BANDS);
    readings(&mut s).custom_before = vec![curve(1)];
    assert_eq!(cards(&s, None)[0].before, Some(curve(1)));
    readings(&mut s).custom_before = vec![curve(-2)];
    assert_eq!(cards(&s, None)[0].before, None);
}

#[test]
fn a_refusal_is_said_at_the_card() {
    let s = buds(&BANDS);
    let mut writes = Writes::new();
    writes.refuse(
        s.id,
        Setting::Oppo(OppoSetting::CustomEq(curve(0))),
        ApiError::NotConnected,
    );
    let cards = curves(&s, &writes, |_| None);
    assert!(matches!(cards[0].line, UnreadLine::Failed(..)));
}

#[test]
fn there_is_no_card_without_a_current_list_the_models_bands_or_a_link() {
    assert!(cards(&buds(&BANDS[..2]), None).is_empty());
    let mut s = buds(&BANDS);
    readings(&mut s).custom_eq = Reading::Error(ReadError::NotReadYet);
    assert!(cards(&s, None).is_empty());
    let mut s = buds(&BANDS);
    let shown = s.oppo.as_ref().unwrap().custom_eq.clone();
    readings(&mut s).custom_eq = shown.make_stale(at("2026-11-25T14:29:00Z"));
    assert!(cards(&s, None).is_empty());
    let mut s = buds(&BANDS);
    s.link = LinkState::NotConnected { last_seen: None };
    assert!(cards(&s, None).is_empty());
    let mut s = trail();
    readings(&mut s).hearing_profile = live(false);
    assert!(cards(&s, None).is_empty());
}
