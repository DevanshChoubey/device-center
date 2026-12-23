//! The answers come from the sources named beside them; the others are built from the layouts in
//! `docs/input-id-audit.md`.

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LightZone};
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

/// What was said of `field`.
fn said(settings: &Settings, field: InputField) -> Result<InputSetting, ReadError> {
    let value = settings.values.iter().find(|(f, _)| *f == field);
    value.unwrap().1.clone()
}

fn stages(all: &[u16], active: u8) -> InputSetting {
    let stages = all.iter().map(|d| Dpi { x: *d, y: *d }).collect();
    InputSetting::DpiStages(DpiStages { stages, active })
}

fn only(settings: &Settings) -> Result<InputSetting, ReadError> {
    assert_eq!((settings.offers.len(), settings.values.len()), (1, 1));
    assert_eq!(settings.offers[0].field, settings.values[0].0);
    settings.values[0].1.clone()
}

fn set_to(rate: u16, answers: &[Vec<u8>]) -> (Settings, Vec<Vec<u8>>) {
    let known_now = asked(0x1870, &[input(&[RATE, 1])]);
    let setting = InputSetting::PollingRate(rate);
    // It is asked once more before the change.
    let answers = [&[input(&[RATE, 1])], answers].concat();
    play(
        change(known(0x1870), 0, &known_now, &setting).unwrap(),
        &answers,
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
    assert_eq!(sent, [[RATE, 0], [SET_RATE, 4], [RATE, 0]]);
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
    assert_eq!(sent, [[RATE, 0], [SET_RATE, 2], [RATE, 0]]);
}

/// `ED` and the stages, as an owner recorded them (derived-upstream: webGG `13441a9a`,
/// `docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md` 43-44, 2026-12-10, receiver 1890): before the change 1000, 1600,
/// 2400 and 3000 DPI with the second in use, after it 400 to 3200 with the second in use.
const BEFORE: [u8; 23] = [
    0xED, 4, 1, 0xE8, 3, 0xE8, 3, 0, 0x40, 6, 0x40, 6, 0, 0x60, 9, 0x60, 9, 0, 0xB8, 0x0B, 0xB8,
    0x0B, 0,
];

fn tell(stages: &[u16], active: u8) -> Vec<u8> {
    let mut bytes = vec![0xED, u8::try_from(stages.len()).unwrap(), active];
    for dpi in stages {
        let [low, high] = dpi.to_le_bytes();
        bytes.extend([low, high, low, high, 0]);
    }
    input(&bytes)
}

#[test]
fn the_stages_of_the_second_aerox_3_are_changed_and_read_back() {
    let settings = asked(0x1890, &[input(&BEFORE), input(&[0xEB, 0, 2])]);
    let field = InputField::DpiStages;
    assert_eq!(
        said(&settings, field),
        Ok(stages(&[1000, 1600, 2400, 3000], 1))
    );
    assert_eq!(
        said(&settings, InputField::PollingRate),
        Ok(InputSetting::PollingRate(4000))
    );
    let wanted = [400, 800, 1600, 2400, 3200];
    let setting = stages(&wanted, 1);
    let talk = change(known(0x1890), 0, &settings, &setting).unwrap();
    let answers = [input(&BEFORE), input(&[0x6D, 0]), tell(&wanted, 1)];
    let (after, sent) = play(talk, &answers);
    assert_eq!(only(&after), Ok(setting));
    assert_eq!(sent, [[0xED, 0], [0x6D, 5], [0xED, 0]]);
    assert!(!after.offers[0].kept);
}

#[test]
fn a_change_of_stages_leaves_the_lift_and_the_unused_stages() {
    let settings = asked(0x1890, &[tell(&[400, 800], 0), input(&[0xEB, 2, 2])]);
    let setting = stages(&[400, 900], 1);
    let mut talk = change(known(0x1890), 0, &settings, &setting).unwrap();
    let mut now = tell(&[400, 800, 1600, 2400, 3200], 0);
    // Two are used; the lifts are 1 to 5.
    now[2] = 2;
    for (at, lift) in [(8, 1), (13, 2), (18, 3), (23, 4), (28, 5)] {
        now[at] = lift;
    }
    assert!(talk.next().unwrap().frame.is_some());
    talk.answer(&now);
    let frame = talk.next().unwrap().frame.unwrap();
    let mut expected = now.clone();
    (expected[1], expected[3]) = (0x6D, 1);
    expected[9..13].copy_from_slice(&[0x84, 3, 0x84, 3]);
    assert_eq!(frame.bytes(), expected);
}

#[test]
fn nothing_is_changed_when_it_is_not_known_what_is_set() {
    let settings = asked(0x1890, &[tell(&[400, 800], 0), input(&[0xEB, 2, 2])]);
    let start = || change(known(0x1890), 0, &settings, &stages(&[400], 0)).unwrap();
    let asleep = input(&[0x40, 0xFF]);
    for answers in [vec![], vec![asleep; 3], vec![tell(&[], 0)]] {
        let (after, sent) = play(start(), &answers);
        assert!(only(&after).is_err());
        assert!(sent.iter().all(|s| s == &[0xED, 0]), "{sent:?}");
    }
    // Off the steps, and too many.
    for wrong in [
        stages(&[425], 0),
        stages(&[400; 6], 0),
        stages(&[26_050], 0),
    ] {
        assert!(change(known(0x1890), 0, &settings, &wrong).is_none());
    }
}

#[test]
fn the_rate_of_the_second_aerox_3_is_changed_and_read_back() {
    // derived-upstream: the same record, line 45: `6b 02 02`, `eb 02 02`, `6b 00 02`, `eb 00 02`.
    let settings = asked(0x1890, &[input(&BEFORE), input(&[0xEB, 0, 2])]);
    for (rate, code) in [(1000, 2), (4000, 0)] {
        let setting = InputSetting::PollingRate(rate);
        let talk = change(known(0x1890), 0, &settings, &setting).unwrap();
        let answers = [
            input(&[0xEB, 0, 2]),
            input(&[0x6B, 0]),
            input(&[0xEB, code, 2]),
        ];
        let (after, sent) = play(talk, &answers);
        assert_eq!(only(&after), Ok(setting));
        assert_eq!(sent, [[0xEB, 0], [0x6B, code], [0xEB, 0]]);
    }
}

#[test]
fn by_cable_the_second_aerox_3_is_only_read() {
    // derived-upstream: the capture in rivalcfg issue 276 (demencia89, 2026-12-13), and webGG as above, line 41.
    let stages_now = input(&[0xAD, 2, 1, 0xE8, 3, 0xE8, 3, 0, 0xD0, 7, 0xD0, 7, 0]);
    let settings = asked(0x1892, &[stages_now, input(&[0xAB, 0, 2])]);
    assert_eq!(
        said(&settings, InputField::DpiStages),
        Ok(stages(&[1000, 2000], 1))
    );
    let rate = Ok(InputSetting::PollingRate(1000));
    assert_eq!(said(&settings, InputField::PollingRate), rate);
    assert!(settings.offers.iter().all(|o| o.read_only.is_some()));
    for (_, value) in &settings.values {
        assert!(change(known(0x1892), 0, &settings, value.as_ref().unwrap()).is_none());
    }
}

#[test]
fn a_rival_pro_is_only_read() {
    let settings = asked(
        0x1880,
        &[
            input(&[
                0xB4, 0, 2, 0, 0x90, 1, 0x20, 3, 3, 3, 0x10, 0xA4, 0x10, 0xA4, 3, 3,
            ]),
            input(&[0xAD, 0, 2, 1, 3, 3, 1, 0]),
        ],
    );
    let two = vec![
        Dpi { x: 400, y: 800 },
        Dpi {
            x: 42_000,
            y: 42_000,
        },
    ];
    let expected = InputSetting::DpiStages(DpiStages {
        stages: two,
        active: 0,
    });
    assert_eq!(said(&settings, InputField::DpiStages), Ok(expected));
    let rate = Ok(InputSetting::PollingRate(8000));
    assert_eq!(said(&settings, InputField::PollingRate), rate);
    assert!(settings.offers.iter().all(|o| o.read_only.is_some()));
    let refused = asked(0x1880, &[input(&[0xB4, 1, 2, 0]), input(&[0xAD, 1])]);
    for (_, value) in refused.values {
        assert_eq!(value, Err(ReadError::NotReported));
    }
}

#[test]
fn a_rival_3_wireless_is_only_read_and_each_answer_must_come_twice() {
    // derived-upstream: ssmouse `c515a307`, `src/protocol.rs` 530-545, captured.
    let dpi = input(&[5, 2, 4, 0, 9, 0, 0x0D, 0, 0x12, 0, 0x17, 0]);
    let (rate, power) = (input(&[0]), input(&[0, 0x32, 0xB0, 4, 0x2C, 1]));
    let twice = [&dpi, &dpi, &rate, &rate, &power, &power].map(Clone::clone);
    let (settings, sent) = play(read(known(0x1830), 0).unwrap(), &twice);
    let values: Vec<_> = settings
        .values
        .iter()
        .map(|v| v.1.clone().unwrap())
        .collect();
    let expected = [
        stages(&[400, 800, 1200, 1600, 2000], 1),
        InputSetting::PollingRate(1000),
        InputSetting::SleepAfter(300),
    ];
    assert_eq!(values, expected);
    assert_eq!(sent.len(), 6);
    assert!(settings.offers.iter().all(|o| o.read_only.is_some()));
    // Answers to other questions are not taken: a battery level, a firmware version, a link status.
    for other in [&[0x48, 0, 0][..], &[1, 4], &[4]] {
        let settings = asked(0x1830, &vec![input(other); 40]);
        assert!(settings.values.iter().all(|v| v.1.is_err()), "{other:?}");
    }
    // One that never says the same twice.
    let settings = asked(0x1830, &[dpi, input(&[1, 1, 9]), input(&[1, 1, 4])]);
    assert_eq!(
        said(&settings, InputField::DpiStages),
        Err(ReadError::NotReported)
    );
}

#[test]
fn stages_that_cannot_be_are_an_error() {
    for bytes in [
        &[0xED, 0, 0][..],
        &[0xED, 6, 0],
        &[0xED, 1, 1, 0xE8, 3, 0xE8, 3, 0],
        // No resolution, and one above the highest.
        &[0xED, 1, 0, 0, 0, 0xE8, 3, 0],
        &[0xED, 1, 0, 0xFF, 0xFF, 0xE8, 3, 0],
    ] {
        let value = said(&asked(0x1890, &[input(bytes)]), InputField::DpiStages);
        assert!(
            matches!(value, Err(ReadError::InvalidValue { .. })),
            "{bytes:?}"
        );
    }
}

#[test]
fn a_mouse_that_sleeps_is_asked_for_one_setting_only() {
    let (settings, sent) = play(read(known(0x1890), 0).unwrap(), &[]);
    assert_eq!(settings.values.len(), 2);
    assert!(
        settings
            .values
            .iter()
            .all(|v| v.1 == Err(ReadError::NoReply))
    );
    assert_eq!(sent, [[0xED, 0]; 3]);
}

/// The feature report of an Apex 3 TKL.
fn feature(bytes: &[u8]) -> Vec<u8> {
    let mut report = bytes.to_vec();
    report.resize(FEATURE, 0);
    report
}

#[test]
fn the_brightness_of_an_apex_3_is_set_by_one_report_and_read_by_the_other() {
    let keys = |p| InputSetting::Brightness(LightZone::Keys, p);
    let settings = asked(0x1622, &[feature(&[0xA3, 8])]);
    assert_eq!(only(&settings), Ok(keys(50)));
    for (level, percent) in [(0, 0), (1, 6), (15, 94), (16, 100)] {
        assert_eq!(
            only(&asked(0x1622, &[feature(&[0xA3, level])])),
            Ok(keys(percent))
        );
        assert!(settings.offers[0].takes(&keys(percent)));
    }
    assert!(change(known(0x1622), 0, &settings, &keys(51)).is_none());

    let mut talk = change(known(0x1622), 0, &settings, &keys(25)).unwrap();
    assert_eq!(
        talk.next().unwrap().frame.unwrap().bytes(),
        feature(&[0xA3])
    );
    talk.answer(&feature(&[0xA3, 8]));
    let written = talk.next().unwrap();
    assert_eq!(written.frame.unwrap().bytes(), packet(&[0x23, 4]));
    assert!(!written.read, "it does not answer a change");
    // What the report still holds from before is not an answer, and an old value is asked for again.
    for answer in [feature(&[0x90]), feature(&[0xA3, 8]), feature(&[0xA3, 4])] {
        let next = talk.next().unwrap();
        assert_eq!(next.frame.unwrap().bytes(), feature(&[0xA3]));
        talk.answer(&answer);
    }
    assert!(talk.next().is_none());
    assert_eq!(only(&talk.settings()), Ok(keys(25)));
    assert!(!talk.settings().offers[0].kept);
}

#[test]
fn only_these_have_settings() {
    let with = MODELS.iter().filter(|m| read(m, 0).is_some());
    let products: Vec<_> = with.map(|m| m.product).collect();
    assert_eq!(products, [0x1890, 0x1892, 0x1830, 0x1870, 0x1880, 0x1622]);
}

proptest! {
    #[test]
    fn any_answers_end_it_and_change_something_at_most_once(
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..80), 0..60),
    ) {
        let (_, sent) = set_to(250, &answers);
        prop_assert_eq!(sent.iter().filter(|s| s[0] == SET_RATE).count(), 1);
        for model in MODELS.iter().filter(|m| read(m, 0).is_some()) {
            let _ = asked(model.product, &answers);
        }
        let settings = asked(0x1890, &[input(&BEFORE), input(&[0xEB, 0, 2])]);
        let talk = change(known(0x1890), 0, &settings, &stages(&[400], 0)).unwrap();
        let (_, sent) = play(talk, &answers);
        prop_assert!(sent.iter().filter(|s| s[0] == 0x6D).count() <= 1);
    }
}
