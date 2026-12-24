//! The settings: every answer is synthetic.

use dc_core::ReadError;
use dc_core::input::{Dpi, InputField, InputSetting, LightZone};

use super::*;
use crate::input::settings::{Settings, change, read};

fn refused() -> Vec<u8> {
    input(&[1, 2, 5])
}

/// Plays `answers` to a reading of the settings; after them the device is silent.
fn play(answers: &[Vec<u8>]) -> (Settings, Vec<u8>) {
    let mut dialog = read(&MODELS[0], 0).unwrap();
    let mut answers = answers.iter();
    let (mut asked, mut exchanges) = (Vec::new(), 0_usize);
    while let Some(next) = dialog.next() {
        exchanges = exchanges.saturating_add(1);
        assert!(exchanges < 200, "it never ends");
        if let Some(frame) = next.frame {
            assert_eq!(frame.bytes()[1], FIRST);
            asked.push(frame.bytes()[3]);
        }
        if next.read {
            dialog.answer(answers.next().map_or(&[], Vec::as_slice));
        }
    }
    (dialog.settings(), asked)
}

fn values_of(settings: &Settings) -> Vec<Result<InputSetting, ReadError>> {
    settings.values.iter().map(|(_, v)| v.clone()).collect()
}

fn twice(values: &[u16]) -> Vec<Vec<u8>> {
    values.iter().flat_map(|v| [value(*v), value(*v)]).collect()
}

#[test]
fn what_a_device_says_is_shown_and_cannot_be_changed() {
    let (said, asked) = play(&twice(&[4, 305, 800, 1200]));
    assert_eq!(asked, [1, 1, 2, 2, 0x21, 0x21, 0x22, 0x22]);
    assert_eq!(
        values_of(&said),
        [
            Ok(InputSetting::PollingRate(1000)),
            Ok(InputSetting::Brightness(LightZone::Whole, 31)),
            Ok(InputSetting::Dpi(Dpi { x: 800, y: 1200 })),
        ]
    );
    assert_eq!(said.offers.len(), 3);
    for (offer, (field, value)) in said.offers.iter().zip(&said.values) {
        assert_eq!(offer.field, *field);
        assert!(offer.read_only.is_some());
        let value = value.clone().unwrap();
        assert!(!offer.takes(&value));
        assert!(change(&MODELS[0], 0, &said, &value).is_none());
    }
}

#[test]
fn what_a_device_does_not_have_is_left_out() {
    // A rate, no brightness, and no resolution: the other direction is then not asked.
    let mut answers = twice(&[1]);
    answers.extend([refused(), refused()]);
    let (said, asked) = play(&answers);
    assert_eq!(asked, [1, 1, 2, 0x21]);
    assert_eq!(said.offers.len(), 1);
    assert_eq!(said.offers[0].field, InputField::PollingRate);
}

#[test]
fn a_silent_device_has_no_settings() {
    let (said, asked) = play(&[]);
    assert_eq!(said, Settings::default());
    assert_eq!(asked, [1, 2], "the others are not asked");
}

#[test]
fn a_value_that_is_not_said_twice_is_no_value() {
    let (said, _) = play(&[value(1), value(2), value(3)]);
    assert_eq!(said.values[0].1, Err(ReadError::NoReply));
    let (said, _) = play(&[value(1)]);
    assert_eq!(said.values[0].1, Err(ReadError::NoReply));
    // A late answer of another question in between.
    let (said, _) = play(&[value(550), value(2), value(2)]);
    assert_eq!(said.values[0].1, Ok(InputSetting::PollingRate(250)));
}

#[test]
fn impossible_values_are_errors() {
    let (said, _) = play(&twice(&[7, 1001, 0, 800]));
    for value in values_of(&said) {
        assert!(
            matches!(value, Err(ReadError::InvalidValue { .. })),
            "{value:?}"
        );
    }
}

#[test]
fn answers_of_others_are_passed_over() {
    let mut answers = vec![input(&[0, 2, 0, 4]), input(&[1, 1, 0])];
    answers.extend(twice(&[4]));
    let (said, _) = play(&answers);
    assert_eq!(said.values[0].1, Ok(InputSetting::PollingRate(1000)));
}

proptest! {
    #[test]
    fn any_bytes_end_with_read_only_offers(
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..80), 0..60),
    ) {
        let (said, asked) = play(&answers);
        prop_assert!(asked.len() <= 12);
        prop_assert!(said.offers.iter().all(|o| o.read_only.is_some()));
        prop_assert_eq!(said.offers.len(), said.values.len());
    }
}
