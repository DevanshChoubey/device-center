//! The answers come from the sources named beside them; the others are built from the layouts in
//! `docs/input-id-audit.md`.

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LightZone};
use proptest::prelude::*;

use super::*;

/// Changes the report rate of a Prime Mini and of a Rival 3 Gen 2.
const SET_RATE: u8 = 0x2B;
use crate::input::settings::{Settings, change, read};

fn input(bytes: &[u8]) -> Vec<u8> {
    packet(bytes)
}

fn known(product: u16) -> &'static Model {
    MODELS.iter().find(|m| m.product == product).unwrap()
}

/// Changes `wanted` of `product`, which answers `before` when it is asked, by `answers` to all but the first
/// questions. Returns what it then said, and the change that was sent.
fn changed(
    product: u16,
    before: &[Vec<u8>],
    wanted: &InputSetting,
    after: &[Vec<u8>],
) -> (Settings, Vec<Vec<u8>>) {
    let known_now = asked(product, before);
    let mut talk = change(known(product), 0, &known_now, wanted).expect("it can be changed");
    let field = wanted.field();
    let at = known_now
        .offers
        .iter()
        .position(|o| o.field == field)
        .unwrap();
    let plain = [0x1830, 0x1872].contains(&product);
    let times = if plain { 2 } else { 1 };
    let again = before.chunks(times).nth(at).unwrap().iter();
    let mut answers = again.chain(after);
    let mut written = Vec::new();
    for _ in 0..60 {
        let Some(next) = talk.next() else { break };
        written.extend(
            next.frame
                .filter(|f| f.bytes()[1] & 0x80 == 0)
                .map(|f| f.bytes().to_vec()),
        );
        talk.answer(answers.next().map_or(&[], Vec::as_slice));
    }
    assert!(talk.next().is_none(), "it never ends");
    (talk.settings(), written)
}

/// Checks that a change is sent as `report` and counts when the device says `after`.
fn confirms(
    product: u16,
    before: &[Vec<u8>],
    wanted: &InputSetting,
    report: &[u8],
    after: &[Vec<u8>],
) {
    let (settings, written) = changed(product, before, wanted, after);
    assert_eq!(written, [packet(report)], "{product:04X} {wanted:?}");
    assert_eq!(only(&settings).as_ref(), Ok(wanted), "{product:04X}");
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
        let said = said(&settings, InputField::PollingRate);
        assert_eq!(said, Ok(InputSetting::PollingRate(rate)));
        assert_eq!(settings.offers[0].read_only, None);
    }
    for code in [0, 5, 0xFF] {
        let settings = asked(0x1870, &[input(&[RATE, code])]);
        assert!(matches!(
            said(&settings, InputField::PollingRate),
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
fn the_second_aerox_3_is_changed_by_cable() {
    // derived-upstream: the capture in rivalcfg issue 276 (demencia89, 2026-12-13), and webGG as above, line 41. The
    // change: OpenMouse `da38edb5`, src/steelseries/aerox-3-wireless-gen2.ts 31-48, from the maker's definition.
    let stages_now = input(&[0xAD, 2, 1, 0xE8, 3, 0xE8, 3, 0, 0xD0, 7, 0xD0, 7, 0]);
    let before = [stages_now, input(&[0xAB, 0, 2])];
    let settings = asked(0x1892, &before);
    assert_eq!(
        said(&settings, InputField::DpiStages),
        Ok(stages(&[1000, 2000], 1))
    );
    let rate = Ok(InputSetting::PollingRate(1000));
    assert_eq!(said(&settings, InputField::PollingRate), rate);
    assert!(
        settings
            .offers
            .iter()
            .all(|o| o.read_only.is_none() && !o.kept)
    );
    confirms(
        0x1892,
        &before,
        &stages(&[400, 2000], 0),
        &[0x2D, 2, 0, 0x90, 1, 0x90, 1, 0, 0xD0, 7, 0xD0, 7, 0],
        &[
            input(&[0x2D, 0]),
            input(&[0xAD, 2, 0, 0x90, 1, 0x90, 1, 0, 0xD0, 7, 0xD0, 7, 0]),
        ],
    );
    // 500 Hz by cable goes with 500 Hz by radio; for 1000 Hz the radio keeps its 2000 Hz.
    let hertz = InputSetting::PollingRate;
    let after = [input(&[0x2B, 0]), input(&[0xAB, 3, 3])];
    confirms(0x1892, &before, &hertz(500), &[0x2B, 3, 3], &after);
    let fast = [before[0].clone(), input(&[0xAB, 1, 2])];
    let after = [input(&[0x2B, 0]), input(&[0xAB, 1, 2])];
    confirms(0x1892, &fast, &hertz(1000), &[0x2B, 1, 2], &after);
    // By cable it has no 2000 Hz.
    assert!(change(known(0x1892), 0, &settings, &hertz(2000)).is_none());
}

/// What an Aerox 9 Wireless says, by the question's own command: synthetic, in the layouts of steelmc `e957348f`,
/// `aerox/src/protocol.rs` 243-300, and ratcommander-linux `28793474`, `src/aerocommand/readback.py` 135-180.
fn aerox_9(commands: [u8; 3]) -> [Vec<u8>; 3] {
    let [dpi, rate, light] = commands;
    [
        // 400, 800 and 1600 DPI, the second in use.
        input(&[dpi, 3, 1, 4, 9, 0x12, 7, 7]),
        input(&[rate, 0]),
        // 15 of 15, 1 when idle, smart, after 30 seconds.
        input(&[light, 15, 1, 1, 0, 0x30, 0x75, 0, 0]),
    ]
}

#[test]
fn an_aerox_9_is_changed_by_receiver_and_by_cable() {
    let whole = |p| InputSetting::Brightness(LightZone::Whole, p);
    for (products, commands) in [
        ([0x1858, 0x1874], [0xED, 0xEB, 0xE3]),
        ([0x185A, 0x1876], [0xAD, 0xAB, 0xA3]),
    ] {
        let [dpi, rate, light] = commands;
        for product in products {
            let wow = WOW.contains(&product);
            let mut before = aerox_9(commands).to_vec();
            if wow {
                before.remove(1);
            }
            let settings = asked(product, &before);
            assert_eq!(
                said(&settings, InputField::DpiStages),
                Ok(stages(&[400, 800, 1600], 1))
            );
            if !wow {
                assert_eq!(
                    said(&settings, InputField::PollingRate),
                    Ok(InputSetting::PollingRate(1000))
                );
            }
            assert_eq!(
                said(&settings, InputField::Brightness(LightZone::Whole)),
                Ok(whole(100))
            );
            assert!(
                settings
                    .offers
                    .iter()
                    .all(|o| o.read_only.is_none() && !o.kept)
            );
            // The unused stages go back as they are.
            let new = [4, 2, 4, 9, 0x12, 0xD6, 7];
            let after = [input(&[dpi & 0x7F, 0]), input(&[&[dpi][..], &new].concat())];
            confirms(
                product,
                &before,
                &stages(&[400, 800, 1600, 18_000], 2),
                &[&[dpi & 0x7F][..], &new].concat(),
                &after,
            );
            // It finds its receiver again first, and says so.
            let after = [
                input(&[rate & 0x7F, 0]),
                input(&[0x40, 0xFF]),
                input(&[rate, 1]),
            ];
            let half = InputSetting::PollingRate(500);
            if !wow {
                confirms(product, &before, &half, &[rate & 0x7F, 1], &after);
            }
            let after = [
                input(&[light & 0x7F, 0]),
                input(&[light, 6, 1, 1, 0, 0x30, 0x75, 0, 0]),
            ];
            let report = [light & 0x7F, 6, 1, 1, 0, 0x30, 0x75];
            confirms(product, &before, &whole(40), &report, &after);
            // The sensor has one value for both directions.
            let mut apart = stages(&[400], 0);
            if let InputSetting::DpiStages(s) = &mut apart {
                s.stages[0].y = 800;
            }
            assert!(change(known(product), 0, &settings, &apart).is_none());
        }
    }
}

// derived-upstream: milescoviello/steelmc 7f97b20b, `aerox/README.md` L46: in the firmware 1.5.2 of the WoW Edition the handlers for
// the report rate and the buttons are not those of the plain model.
#[test]
fn the_wow_edition_1874_and_1876_is_not_asked_for_its_report_rate_and_buttons() {
    for (product, commands) in [(0x1874, [0xED, 0xEB, 0xE3]), (0x1876, [0xAD, 0xAB, 0xA3])] {
        let model = known(product);
        let [dpi, _, light] = aerox_9(commands);
        let (settings, asked_for) = play(read(model, 0).unwrap(), &[dpi, light]);
        let fields: Vec<_> = settings.offers.iter().map(|o| o.field).collect();
        assert_eq!(
            fields,
            [
                InputField::DpiStages,
                InputField::Brightness(LightZone::Whole)
            ]
        );
        assert!(settings.values.iter().all(|(_, v)| v.is_ok()));
        // Two questions, and none for the rate.
        let numbers: Vec<_> = asked_for.iter().map(|b| b[0]).collect();
        assert_eq!(numbers, [commands[0], commands[2]]);
        let plain = asked(0x1858, &aerox_9([0xED, 0xEB, 0xE3]));
        let half = InputSetting::PollingRate(500);
        assert!(change(model, 0, &plain, &half).is_none());
        assert!(super::buttons::Buttons::read(model).is_none());
        assert!(super::buttons::layout(model).is_none());
        assert!(super::left_out(model).is_some());
    }
    for product in [0x1858, 0x185A] {
        assert_eq!(super::left_out(known(product)), None);
    }
}

/// Made up, in the layout of steelmc 7f97b20b, `aerox/src/device.rs` L324-L327 and L389-L395: milliseconds, 32 bits, low byte first.
#[test]
fn the_sleep_time_of_an_aerox_9_is_changed_by_receiver_alone() {
    let mut before = aerox_9([0xED, 0xEB, 0xE3]).to_vec();
    before.push(input(&[0xE9, 0xE0, 0x93, 4, 0]));
    let settings = asked(0x1858, &before);
    let sleep = InputSetting::SleepAfter;
    assert_eq!(said(&settings, InputField::SleepAfter), Ok(sleep(300)));
    assert_eq!(settings.not_tried, [] as [InputField; 0]);
    for (seconds, bytes) in [
        (0, [0, 0, 0, 0]),
        (60, [0x60, 0xEA, 0, 0]),
        (1200, [0x80, 0x4F, 0x12, 0]),
    ] {
        let after = [input(&[0x69, 0]), input(&[&[0xE9][..], &bytes].concat())];
        confirms(
            0x1858,
            &before,
            &sleep(seconds),
            &[&[0x69][..], &bytes].concat(),
            &after,
        );
    }
    for wrong in [30, 90, 1260] {
        assert!(change(known(0x1858), 0, &settings, &sleep(wrong)).is_none());
    }
    // By cable nobody has read it, and the WoW Edition has other handlers for it.
    for product in [0x185A, 0x1874, 0x1876] {
        let offers = read(known(product), 0).unwrap().settings().offers;
        assert!(
            offers.iter().all(|o| o.field != InputField::SleepAfter),
            "{product:04X}"
        );
    }
}

#[test]
fn light_settings_that_are_not_understood_are_not_written() {
    let mut before = aerox_9([0xED, 0xEB, 0xE3]);
    before[2] = input(&[0xE3, 15, 1, 7, 0, 0x30, 0x75, 0, 0]);
    let whole = InputSetting::Brightness(LightZone::Whole, 40);
    let (settings, written) = changed(0x1858, &before, &whole, &[]);
    assert_eq!(written.len(), 0);
    assert_ne!(only(&settings), Ok(whole));
}

/// What a Rival Pro says: 400 by 800 and 42000 DPI; 8000 Hz for both, then 1000 Hz with the sensor at 1000 Hz; 5
/// minutes; 8 ms. Synthetic, in the layouts of webGG `13441a9a`, docs/14 97-107.
fn rival_pro() -> [Vec<u8>; 4] {
    [
        input(&[
            0xB4, 0, 2, 0, 0x90, 1, 0x20, 3, 3, 3, 0x10, 0xA4, 0x10, 0xA4, 4, 5,
        ]),
        input(&[0xAD, 0, 2, 1, 0, 0, 3, 3, 1, 1]),
        input(&[0xA9, 0, 0xE0, 0x93, 4, 0]),
        input(&[0x9C, 0, 8]),
    ]
}

#[test]
fn a_rival_pro_is_read_and_changed() {
    let before = rival_pro();
    let settings = asked(0x1880, &before);
    let two = |x, active| {
        InputSetting::DpiStages(DpiStages {
            stages: vec![
                Dpi { x, y: 800 },
                Dpi {
                    x: 42_000,
                    y: 42_000,
                },
            ],
            active,
        })
    };
    assert_eq!(said(&settings, InputField::DpiStages), Ok(two(400, 0)));
    for value in [
        InputSetting::PollingRate(1000),
        InputSetting::SleepAfter(300),
        InputSetting::Debounce(8),
    ] {
        assert_eq!(said(&settings, value.field()), Ok(value));
    }
    assert!(
        settings
            .offers
            .iter()
            .all(|o| o.read_only.is_none() && !o.kept)
    );
    // The lift and the landing of a stage stay.
    let new = [2, 1, 0x91, 1, 0x20, 3, 3, 3, 0x10, 0xA4, 0x10, 0xA4, 4, 5];
    let after = [input(&[0x34, 0]), input(&[&[0xB4, 0][..], &new].concat())];
    let report = [&[0x34][..], &new].concat();
    confirms(0x1880, &before, &two(401, 1), &report, &after);
    // Only the pair in use changes, and the sensor goes with the radio.
    let after = [input(&[0x2D, 0]), input(&[0xAD, 0, 2, 1, 0, 0, 1, 1, 1, 1])];
    confirms(
        0x1880,
        &before,
        &InputSetting::PollingRate(4000),
        &[0x2D, 2, 1, 0, 0, 1, 1, 1, 1],
        &after,
    );
    let after = [input(&[0x29, 0]), input(&[0xA9, 0, 0x60, 0xEA, 0, 0])];
    let minute = InputSetting::SleepAfter(60);
    confirms(0x1880, &before, &minute, &[0x29, 0x60, 0xEA], &after);
    let after = [input(&[0x1C, 0]), input(&[0x9C, 0, 20])];
    let slow = InputSetting::Debounce(20);
    confirms(0x1880, &before, &slow, &[0x1C, 20], &after);
    for wrong in [
        InputSetting::Debounce(21),
        InputSetting::SleepAfter(90),
        InputSetting::PollingRate(750),
        stages(&[0], 0),
        stages(&[65_001], 0),
    ] {
        assert!(change(known(0x1880), 0, &settings, &wrong).is_none());
    }
}

#[test]
fn a_status_other_than_0_is_no_value_of_a_rival_pro() {
    let refused = asked(
        0x1880,
        &[
            input(&[0xB4, 1, 2, 0]),
            input(&[0xAD, 1]),
            input(&[0xA9, 1, 0x60, 0xEA]),
            input(&[0x9C, 1, 8]),
        ],
    );
    for (_, value) in refused.values {
        assert_eq!(value, Err(ReadError::NotReported));
    }
}

/// What a Rival 3 Wireless says, each answer twice.
///
/// derived-upstream: ssmouse `c515a307`, `src/protocol.rs` 530-545, captured.
fn rival_3() -> [Vec<u8>; 6] {
    let dpi = input(&[5, 2, 4, 0, 9, 0, 0x0D, 0, 0x12, 0, 0x17, 0]);
    let (rate, power) = (input(&[0]), input(&[0, 0x32, 0xB0, 4, 0x2C, 1]));
    [&dpi, &dpi, &rate, &rate, &power, &power].map(Clone::clone)
}

#[test]
fn a_rival_3_wireless_is_read_and_each_answer_must_come_twice() {
    let [dpi, ..] = rival_3();
    let (settings, sent) = play(read(known(0x1830), 0).unwrap(), &rival_3());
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
    assert!(
        settings
            .offers
            .iter()
            .all(|o| o.read_only.is_none() && !o.kept)
    );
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
fn a_rival_3_wireless_is_changed_with_the_bytes_of_the_makers_app() {
    let twice = |bytes: &[u8]| [vec![], input(bytes), input(bytes)];
    // derived-upstream: ssmouse `c515a307`, `src/protocol.rs` 567-588: 2 stages with the first in use, 500 Hz, and the
    // power settings with 300 seconds, here with 600.
    let new = [2, 1, 9, 0, 0x17];
    confirms(
        0x1830,
        &rival_3(),
        &stages(&[800, 2000], 0),
        &[&[0x20][..], &new].concat(),
        &twice(&new),
    );
    let half = InputSetting::PollingRate(500);
    let sleep = InputSetting::SleepAfter(600);
    let new = [0, 0x32, 0xB0, 4, 0x58, 2];
    let power = [&[0x2B][..], &new].concat();
    confirms(0x1830, &rival_3(), &half, &[0x17, 1], &twice(&[1]));
    confirms(0x1830, &rival_3(), &sleep, &power, &twice(&new));
    // Its Gen 2 has the last two.
    let before = &rival_3()[2..];
    assert_eq!(asked(0x1872, before).offers.len(), 2);
    confirms(0x1872, before, &half, &[0x17, 1], &twice(&[1]));
    confirms(0x1872, before, &sleep, &power, &twice(&new));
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
    assert_eq!(
        products,
        [
            0x1858, 0x185A, 0x1874, 0x1876, 0x1890, 0x1892, 0x1830, 0x1872, 0x1870, 0x184D, 0x183C,
            0x183E, 0x1880, 0x1622
        ]
    );
}

/// The whole of a Rival 3 Gen 2 in one go. Made up, in the layouts of its firmware (`rival_re` 4f5a3e12, `input/decomp.c`): the
/// rate L3328-L3333; count, active from 0, then five times left-right and forward-back L3543-L3565; brightness L3655-L3660.
fn rival_3_gen_2() -> [Vec<u8>; 3] {
    [
        input(&[RATE, 1]),
        input(&[
            0xB4, 3, 1, 8, 8, 0x12, 0x12, 0x24, 0x24, 0x37, 0x37, 0x49, 0x49,
        ]),
        input(&[0xA3, 100]),
    ]
}

#[test]
fn a_rival_3_gen_2_is_read_and_changed() {
    let before = rival_3_gen_2();
    let settings = asked(0x1870, &before);
    let whole = |p| InputSetting::Brightness(LightZone::Whole, p);
    assert_eq!(
        said(&settings, InputField::DpiStages),
        Ok(stages(&[400, 800, 1600], 1))
    );
    assert_eq!(said(&settings, whole(0).field()), Ok(whole(100)));
    assert!(
        settings
            .offers
            .iter()
            .all(|o| o.read_only.is_none() && o.kept == (o.field == InputField::DpiStages))
    );
    // The report rate and the DPI were changed on a real one, which kept the DPI (steelseriesgg-rs,
    // `.claude/rules/experimental-protocol.md` L85-L88); the brightness on none.
    assert_eq!(settings.not_tried, [whole(0).field()]);
    // The unused stages go back as they are.
    let new = [4, 3, 8, 8, 0x12, 0x12, 0x24, 0x24, 0x49, 0x49, 0x49, 0x49];
    let after = [input(&[0x34, 0]), input(&[&[0xB4][..], &new].concat())];
    let report = [&[0x34][..], &new].concat();
    confirms(
        0x1870,
        &before,
        &stages(&[400, 800, 1600, 3200], 3),
        &report,
        &after,
    );
    // Its sensor takes one number for each direction.
    let apart = InputSetting::DpiStages(DpiStages {
        stages: vec![Dpi { x: 400, y: 8500 }],
        active: 0,
    });
    let new = [
        1, 0, 8, 0xC5, 0x12, 0x12, 0x24, 0x24, 0x37, 0x37, 0x49, 0x49,
    ];
    let after = [input(&[0x34, 0]), input(&[&[0xB4][..], &new].concat())];
    confirms(
        0x1870,
        &before,
        &apart,
        &[&[0x34][..], &new].concat(),
        &after,
    );
    for (percent, level) in [(0, 0), (37, 37), (99, 99)] {
        let after = [input(&[0x23, 0]), input(&[0xA3, level])];
        confirms(0x1870, &before, &whole(percent), &[0x23, level], &after);
    }
    for wrong in [
        stages(&[100], 0),
        stages(&[450], 0),
        stages(&[8600], 0),
        whole(101),
    ] {
        assert!(change(known(0x1870), 0, &settings, &wrong).is_none());
    }
}

#[test]
fn a_rival_3_gen_2_with_unknown_stages_is_not_written() {
    let mut before = rival_3_gen_2();
    // No resolution of the table, a stage in use that is not there, and none at all.
    for odd in [[0xB4, 1, 0, 1, 1], [0xB4, 1, 1, 8, 8], [0xB4, 0, 0, 8, 8]] {
        before[1] = input(&odd);
        let (settings, written) = changed(0x1870, &before, &stages(&[400], 0), &[]);
        assert_eq!(written.len(), 0, "{odd:X?}");
        assert!(only(&settings).is_err());
    }
    before[2] = input(&[0xA3, 101]);
    let dark = InputSetting::Brightness(LightZone::Whole, 0);
    let (_, written) = changed(0x1870, &before, &dark, &[]);
    assert_eq!(written.len(), 0);
}

// derived-doc: both tables, read on 2026-12-25: OpenMouse mouse-protocol da38edb5 `src/steelseries/rival-3-v2.ts` L62-L77 (from GG's
// `rival-3-v2.lisp`), and rivalcfg 189ff05f `rivalcfg/devices/dpi/truemove_core.py`, equal in all 84 values.
#[test]
fn the_sensor_values_of_a_rival_3_gen_2_are_those_of_both_sources() {
    let settings = asked(0x1870, &rival_3_gen_2());
    let offer = settings
        .offers
        .iter()
        .find(|o| o.field == InputField::DpiStages)
        .unwrap();
    for (dpi, value) in [
        (200, 0x04),
        (300, 0x06),
        (500, 0x0B),
        (1000, 0x16),
        (1200, 0x1B),
        (2400, 0x37),
        (3200, 0x49),
        (4000, 0x5C),
        (5000, 0x73),
        (6000, 0x8B),
        (7500, 0xAD),
        (8000, 0xB9),
        (8100, 0xBC),
        (8500, 0xC5),
    ] {
        assert!(offer.takes(&stages(&[dpi], 0)), "{dpi}");
        let mut said_so = rival_3_gen_2();
        said_so[1] = input(&[0xB4, 1, 0, value, value]);
        assert_eq!(
            said(&asked(0x1870, &said_so), InputField::DpiStages),
            Ok(stages(&[dpi], 0))
        );
    }
}

// Known harm: a wrong write of the DPI made a Rival 3 Wireless Gen 2 unusable (rivalcfg 189ff05f, README.rst, 4.16.1). Its name is
// nearly that of the Rival 3 Gen 2 with a cable, so neither may ever get what is for the other.
#[test]
fn the_wireless_rival_3_gen_2_takes_nothing_of_the_one_with_a_cable() {
    let with_cable = asked(0x1870, &rival_3_gen_2());
    let light = InputSetting::Brightness(LightZone::Whole, 50);
    for wanted in [stages(&[800], 0), light] {
        assert!(change(known(0x1870), 0, &with_cable, &wanted).is_some());
        assert!(change(known(0x1872), 0, &with_cable, &wanted).is_none());
    }
    let offers = read(known(0x1872), 0).unwrap().settings().offers;
    assert!(offers.iter().all(|o| o.field != InputField::DpiStages));
    assert!(Frame::steelseries_own(0x1872, packet(&[0x23, 50])).is_err());
    assert!(super::buttons::layout(known(0x1872)).is_none());
}

#[test]
fn a_prime_mini_has_its_report_rate() {
    // Made up, in the layout of GG's `prime_mini.lisp` (OpenMouse `prime-mini.ts` L27-L28): 1 to 4 are 1000 to 125 Hz.
    let before = [input(&[RATE, 1])];
    let settings = asked(0x184D, &before);
    assert_eq!(only(&settings), Ok(InputSetting::PollingRate(1000)));
    assert_eq!(settings.not_tried, [InputField::PollingRate]);
    let after = [input(&[0x2B, 0]), input(&[RATE, 3])];
    confirms(
        0x184D,
        &before,
        &InputSetting::PollingRate(250),
        &[0x2B, 3],
        &after,
    );
}

#[test]
fn the_brightness_of_a_rival_3_gen_2_passes_for_that_mouse_alone() {
    let level = |v| packet(&[0x23, v]);
    // Others stop at 16.
    assert!(Frame::new(Family::SteelSeries, level(17)).is_err());
    for v in 0..=u8::MAX {
        assert_eq!(Frame::steelseries_own(0x1870, level(v)).is_ok(), v <= 100);
        assert!(Frame::steelseries_own(0x1622, level(v)).is_err());
    }
    let mut more = level(50);
    more[3] = 1;
    assert!(Frame::steelseries_own(0x1870, more).is_err());
    assert!(Frame::steelseries_own(0x1870, packet(&[0x11, 0])).is_err());
}

// The command 34 and its question are the same for a Rival Pro, whose stages have another layout. A wrong write of the DPI made a
// sister mouse unusable (rivalcfg 189ff05f, README.rst, 4.16.1).
#[test]
fn what_is_for_a_rival_3_gen_2_reaches_no_other_mouse_and_the_other_way_round() {
    let own = [
        packet(&[0x34, 2, 0, 0x12, 0x12, 0x24, 0x24]),
        packet(&[0x23, 50]),
    ];
    let pro = packet(&[&[0x34, 1, 0][..], &[0x20, 3, 0x20, 3, 1, 1, 1, 1]].concat());
    assert!(Frame::new(Family::SteelSeries, pro.clone()).is_ok());
    assert!(Frame::steelseries_own(0x1870, pro).is_err());
    let all = super::MODELS.iter().map(|m| m.product);
    for product in all.chain([0x1872, 0x1880]) {
        for bytes in &own {
            let passes = Frame::steelseries_own(product, bytes.clone()).is_ok();
            assert_eq!(passes, product == 0x1870, "{product:04X}");
        }
    }
    // Nor without saying for which mouse.
    for bytes in own {
        assert!(Frame::new(Family::SteelSeries, bytes).is_err());
    }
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

// derived-doc: docs/input-id-audit.md, "SteelSeries", "Models", 2026-12-24.
#[test]
fn what_nobody_was_seen_to_change_says_so() {
    for model in MODELS {
        let Some(talk) = read(model, 0) else { continue };
        let settings = talk.settings();
        let expected = match model.product {
            0x1872 | 0x1874 | 0x1876 => settings.offers.iter().map(|o| o.field).collect(),
            0x1892 | 0x184D | 0x183C | 0x183E => vec![InputField::PollingRate],
            0x1870 => vec![InputField::Brightness(LightZone::Whole)],
            _ => Vec::new(),
        };
        assert_eq!(settings.not_tried, expected, "{:04X}", model.product);
    }
}

// derived-upstream: OpenMouse-Project/mouse-protocol ef29e64d, `src/steelseries/rival-5.ts` L31, L67-L82 (SteelSeries GG 121.0.0). The answer is made up, in
// the way of the Rival 3 Gen 2 beside it.
#[test]
fn a_rival_5_tells_its_rate_and_takes_another() {
    let settings = asked(0x183C, &[input(&[RATE, 1])]);
    assert_eq!(only(&settings), Ok(InputSetting::PollingRate(1000)));
    confirms(
        0x183C,
        &[input(&[RATE, 1])],
        &InputSetting::PollingRate(500),
        &[0x2B, 2],
        &[input(&[0x2B, 2]), input(&[RATE, 2])],
    );
}
