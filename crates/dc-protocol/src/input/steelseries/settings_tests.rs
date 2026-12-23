//! The answers come from the sources named beside them; the others are built from the layouts in
//! `docs/input-id-audit.md`.

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting};
use proptest::prelude::*;

use super::*;
use crate::input::settings::{Settings, change, read};

fn input(bytes: &[u8]) -> Vec<u8> {
    packet(bytes)
}

fn known(product: u16) -> &'static Model {
    MODELS.iter().find(|m| m.product == product).unwrap()
}

/// Plays `answers`; after them it is silent. Returns what was learned and the first bytes of what was sent.
fn play(
    mut talk: Box<dyn super::super::settings::Dialog>,
    answers: &[Vec<u8>],
) -> (Settings, Vec<Vec<u8>>) {
    let mut answers = answers.iter();
    let (mut sent, mut exchanges) = (Vec::new(), 0_usize);
    while let Some(next) = talk.next() {
        exchanges = exchanges.saturating_add(1);
        assert!(exchanges < 60, "it never ends");
        sent.extend(next.frame.map(|f| f.bytes()[1..3].to_vec()));
        talk.answer(answers.next().map_or(&[], Vec::as_slice));
    }
    (talk.settings(), sent)
}

fn asked(product: u16, answers: &[Vec<u8>]) -> Settings {
    play(read(known(product), 0).unwrap(), answers).0
}

fn only(settings: &Settings) -> Result<InputSetting, ReadError> {
    assert_eq!((settings.offers.len(), settings.values.len()), (1, 1));
    assert_eq!(settings.offers[0].field, settings.values[0].0);
    settings.values[0].1.clone()
}

fn set_to(rate: u16, answers: &[Vec<u8>]) -> (Settings, Vec<Vec<u8>>) {
    let known_now = asked(0x1870, &[input(&[RATE, 1])]);
    let setting = InputSetting::PollingRate(rate);
    play(
        change(known(0x1870), 0, &known_now, &setting).unwrap(),
        answers,
    )
}

#[test]
fn the_rate_is_read() {
    // derived-upstream: steelseriesgg-rs hid_reports.rs 2812-2815, seen on the mouse: `ab 01` at 1000 Hz and
    // `ab 04` at 125 Hz. 2 and 3: the firmware takes 1 to 4 (rival_re), in rivalcfg's order.
    for (code, rate) in [(1, 1000), (2, 500), (3, 250), (4, 125)] {
        let settings = asked(0x1870, &[input(&[RATE, code])]);
        assert_eq!(only(&settings), Ok(InputSetting::PollingRate(rate)));
        assert_eq!(settings.offers[0].read_only, None);
    }
    for code in [0, 5, 0xFF] {
        let settings = asked(0x1870, &[input(&[RATE, code])]);
        assert!(matches!(
            only(&settings),
            Err(ReadError::InvalidValue { .. })
        ));
    }
}

#[test]
fn a_changed_rate_is_what_the_mouse_says_afterwards() {
    let (settings, sent) = set_to(125, &[input(&[SET_RATE, 0]), input(&[RATE, 4])]);
    assert_eq!(only(&settings), Ok(InputSetting::PollingRate(125)));
    assert_eq!(sent, [[SET_RATE, 4], [RATE, 0]]);
}

#[test]
fn an_echo_is_no_confirmation() {
    // It says that the change arrived, and then nothing more.
    let (settings, sent) = set_to(125, &[input(&[SET_RATE, 0])]);
    assert_eq!(only(&settings), Err(ReadError::NoReply));
    assert_eq!(
        sent.iter().filter(|s| s[0] == SET_RATE).count(),
        1,
        "sent once"
    );
    // It keeps its old rate.
    let old = input(&[RATE, 1]);
    let (settings, sent) = set_to(125, &[input(&[SET_RATE, 0]), old.clone(), old.clone(), old]);
    assert_eq!(only(&settings), Ok(InputSetting::PollingRate(1000)));
    assert_eq!(
        sent.iter().filter(|s| s[0] == SET_RATE).count(),
        1,
        "sent once"
    );
}

#[test]
fn an_answer_from_before_the_change_does_not_count() {
    let answers = [
        input(&[RATE, 4]),
        input(&[SET_RATE, 0]),
        input(&[RATE, 1]),
        input(&[RATE, 4]),
    ];
    let (settings, _) = set_to(125, &answers);
    assert_eq!(only(&settings), Ok(InputSetting::PollingRate(125)));
}

#[test]
fn a_change_without_an_echo_is_still_asked_for() {
    let (settings, sent) = set_to(500, &[vec![], input(&[RATE, 2])]);
    assert_eq!(only(&settings), Ok(InputSetting::PollingRate(500)));
    assert_eq!(sent, [[SET_RATE, 2], [RATE, 0]]);
}

#[test]
fn the_stages_of_the_second_aerox_3_are_read() {
    // derived-upstream: an owner's capture in rivalcfg issue 276 (demencia89, 2026-12-13), without its unused slots.
    let answer = input(&[0xAD, 2, 1, 0xE8, 3, 0xE8, 3, 0, 0xD0, 7, 0xD0, 7, 0]);
    for product in [0x1890, 0x1892] {
        let settings = asked(product, &[input(&[0x40, 0xFF]), answer.clone()]);
        let stages = vec![Dpi { x: 1000, y: 1000 }, Dpi { x: 2000, y: 2000 }];
        assert_eq!(
            only(&settings),
            Ok(InputSetting::DpiStages(DpiStages { stages, active: 1 }))
        );
        assert!(settings.offers[0].read_only.is_some());
        let InputSetting::DpiStages(same) = only(&settings).unwrap() else {
            panic!()
        };
        assert!(change(known(product), 0, &settings, &InputSetting::DpiStages(same)).is_none());
    }
}

#[test]
fn the_stages_of_a_rival_pro_are_read() {
    let answer = input(&[
        0xB4, 0, 2, 0, 0x90, 1, 0x20, 3, 3, 3, 0x10, 0xA4, 0x10, 0xA4, 3, 3,
    ]);
    let settings = asked(0x1880, &[answer]);
    let stages = vec![
        Dpi { x: 400, y: 800 },
        Dpi {
            x: 42_000,
            y: 42_000,
        },
    ];
    assert_eq!(
        only(&settings),
        Ok(InputSetting::DpiStages(DpiStages { stages, active: 0 }))
    );
    assert_eq!(
        only(&asked(0x1880, &[input(&[0xB4, 1, 2, 0])])),
        Err(ReadError::NotReported)
    );
}

#[test]
fn stages_that_cannot_be_are_an_error() {
    for bytes in [
        &[0xAD, 0, 0][..],
        &[0xAD, 6, 0],
        &[0xAD, 1, 1, 0xE8, 3, 0xE8, 3, 0],
        // No resolution, and one above the highest.
        &[0xAD, 1, 0, 0, 0, 0xE8, 3, 0],
        &[0xAD, 1, 0, 0xFF, 0xFF, 0xE8, 3, 0],
    ] {
        let value = only(&asked(0x1890, &[input(bytes)]));
        assert!(
            matches!(value, Err(ReadError::InvalidValue { .. })),
            "{bytes:?}"
        );
    }
    assert_eq!(only(&asked(0x1890, &[])), Err(ReadError::NoReply));
}

#[test]
fn only_these_have_settings() {
    let with = MODELS.iter().filter(|m| read(m, 0).is_some());
    assert_eq!(
        with.map(|m| m.product).collect::<Vec<_>>(),
        [0x1890, 0x1892, 0x1870, 0x1880]
    );
    let fields: Vec<_> = [0x1870, 0x1880]
        .map(|p| asked(p, &[]).offers[0].field)
        .to_vec();
    assert_eq!(fields, [InputField::PollingRate, InputField::DpiStages]);
}

proptest! {
    #[test]
    fn any_answers_end_it_and_change_the_rate_at_most_once(
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..80), 0..60),
    ) {
        let (_, sent) = set_to(250, &answers);
        prop_assert_eq!(sent.iter().filter(|s| s[0] == SET_RATE).count(), 1);
        for product in [0x1870, 0x1880, 0x1890] {
            let _ = asked(product, &answers);
        }
    }
}
