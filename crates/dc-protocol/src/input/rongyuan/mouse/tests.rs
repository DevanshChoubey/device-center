//! Mice made up here, that hold what two real ones answered through their receivers: `captures/ajazz-aj159-apex.json` and
//! `captures/ajazz-aj179-pro.json` of `OpenMouse-Project/mouse-protocol` da38edb5.

use proptest::prelude::*;

use super::super::wire::{FETCH, KEYBOARD, MOUSE, SELECT, STATUS, command_of};
use super::*;
use crate::input::find;
use crate::input::settings::{change, read as read_settings};

/// An AJ159 APEX. Its stages 0 to 2 and 7 are off, and stage 4 is in use.
const APEX: u32 = 1755;
const APEX_OPTIONS: &str = "d30000000000002c008102000000010101000000000000000303040700000000000000000000000014000000140000000000646402";
const APEX_DPI: &str = "d40004080000002b00000000000040066009800c6810000000000000000040066009800c6810\
                        0000ff000000ff000000ff9013feffff00d0021bff00ffffffff";
/// An AJ179 PRO, with five stages at the start.
const PRO: u32 = 1851;
const PRO_OPTIONS: &str = "d30000000000002c0001020000000c0101000000000000000303040700000000000000000000000014000000140000000000646401";
const PRO_DPI: &str = "d40002080000002b58022003e803b004dc0500000000000058022003e803b004dc05\
                       000000000000ff000000ff000000ffbd10e0ffff00ff00ffff00ffffffff";

fn block(hex: &str) -> Block {
    let bytes = hex.as_bytes().chunks(2);
    let mut block = [0; REPORT];
    for (place, two) in block.iter_mut().zip(bytes) {
        *place = u8::from_str_radix(std::str::from_utf8(two).unwrap(), 16).unwrap();
    }
    block
}

struct Fake {
    product: u16,
    id: u32,
    options: Block,
    dpi: Block,
    near: bool,
    /// Whether it ignores changes.
    deaf: bool,
    /// How many times the receiver gives the block as it was before the change.
    old: usize,
    before: Option<Block>,
    selected: bool,
    waiting: Option<Block>,
    held: Block,
    sent: Vec<Vec<u8>>,
}

impl Fake {
    fn new(product: u16, id: u32, options: &str, dpi: &str) -> Self {
        Self {
            product,
            id,
            options: block(options),
            dpi: block(dpi),
            near: true,
            deaf: false,
            old: 0,
            before: None,
            selected: false,
            waiting: None,
            held: [0; REPORT],
            sent: Vec::new(),
        }
    }

    fn apex() -> Self {
        Self::new(0x5007, APEX, APEX_OPTIONS, APEX_DPI)
    }

    fn pro() -> Self {
        Self::new(0x402D, PRO, PRO_OPTIONS, PRO_DPI)
    }

    fn take(&mut self, frame: &[u8]) {
        self.sent.push(frame.to_vec());
        let command = frame[0];
        match command {
            STATUS => {
                let mut status = [0; REPORT];
                let waiting = u8::from(self.waiting.is_some());
                put(
                    &mut status,
                    0,
                    &[waiting, 0, 84, 1, u8::from(!self.near), 1, 2],
                );
                self.held = status;
            }
            SELECT => self.selected = frame[1] == MOUSE,
            FETCH => self.held = self.waiting.take().unwrap_or([0; REPORT]),
            _ if !self.selected => panic!("sent to nobody"),
            INFO => {
                let mut answer = [0; REPORT];
                put(&mut answer, 0, &[INFO]);
                put(&mut answer, 1, &self.id.to_le_bytes());
                self.waiting = Some(answer);
            }
            GET_OPTIONS | GET_DPI => {
                let now = if command == GET_DPI {
                    self.dpi
                } else {
                    self.options
                };
                let old = self.before.filter(|b| b[0] == command && self.old > 0);
                self.old = self.old.saturating_sub(usize::from(old.is_some()));
                self.waiting = Some(old.unwrap_or(now));
            }
            SET_OPTIONS | SET_DPI => {
                assert!(is_ours(frame));
                let mut new = Block::try_from(frame).unwrap();
                put(&mut new, 0, &[command | 0x80]);
                let place = if command == SET_DPI {
                    &mut self.dpi
                } else {
                    &mut self.options
                };
                self.before = Some(*place);
                if !self.deaf {
                    *place = new;
                }
            }
            _ => panic!("{command:02X}"),
        }
    }

    fn run(&mut self, mut talk: Box<dyn Dialog>) -> Settings {
        for _ in 0..400 {
            let Some(exchange) = talk.next() else {
                return talk.settings();
            };
            if let Some(frame) = &exchange.frame {
                self.take(frame.bytes());
            }
            if exchange.read {
                talk.answer(&self.held);
            }
        }
        panic!("it does not end");
    }

    fn read(&mut self) -> Settings {
        let model = find(0x3151, self.product).unwrap();
        self.run(read_settings(model, 1).unwrap())
    }

    fn change(&mut self, setting: &InputSetting) -> Option<Result<InputSetting, ReadError>> {
        let known = self.read();
        self.sent.clear();
        let model = find(0x3151, self.product).unwrap();
        let settings = self.run(change(model, 1, &known, setting)?);
        settings.values.into_iter().next().map(|(_, value)| value)
    }

    fn writes(&self) -> Vec<&Vec<u8>> {
        let sets = |f: &&Vec<u8>| [SET_OPTIONS, SET_DPI].contains(&f[0]);
        self.sent.iter().filter(sets).collect()
    }
}

fn square(all: &[u16], active: u8) -> InputSetting {
    let stages = all.iter().map(|v| Dpi { x: *v, y: *v }).collect();
    InputSetting::DpiStages(DpiStages { stages, active })
}

// captured: the two captures named at the top; the doc of each (`docs/ajazz-*.md`) and `src/drivers/gearhub/hid.test.ts` lines 264 to 310 name the values.
#[test]
fn the_settings_of_two_real_mice_are_read() {
    let settings = Fake::apex().read();
    let values: Vec<_> = settings
        .values
        .iter()
        .map(|(_, v)| v.clone().unwrap())
        .collect();
    let wanted = [
        square(&[1600, 2400, 3200, 4200], 1),
        InputSetting::PollingRate(8000),
        InputSetting::Sleep(SleepTimer::DeepReceiver, 20),
        InputSetting::Sleep(SleepTimer::DeepBluetooth, 20),
        InputSetting::Debounce(2),
        InputSetting::LiftOff(LiftOff::High),
        InputSetting::StraightLines(false),
    ];
    assert_eq!(values, wanted);
    assert!(settings.offers.iter().all(|o| o.read_only.is_none()));
    assert_eq!(settings.not_tried, []);
    let settings = Fake::pro().read();
    assert_eq!(
        settings.values[0].1,
        Ok(square(&[600, 800, 1000, 1200, 1500], 2))
    );
    assert_eq!(settings.values[1].1, Ok(InputSetting::PollingRate(1000)));
}

#[test]
fn every_setting_is_changed_and_nothing_beside_it() {
    for setting in [
        InputSetting::PollingRate(500),
        InputSetting::PollingRate(4000),
        InputSetting::Sleep(SleepTimer::DeepReceiver, 300),
        InputSetting::Sleep(SleepTimer::DeepBluetooth, 0),
        InputSetting::Debounce(10),
        InputSetting::LiftOff(LiftOff::Low),
        InputSetting::StraightLines(true),
    ] {
        for mut fake in [Fake::apex(), Fake::pro()] {
            let (options, dpi) = (fake.options, fake.dpi);
            assert_eq!(fake.change(&setting), Some(Ok(setting.clone())));
            assert_eq!(fake.writes().len(), 1);
            let changed = (8..REPORT).filter(|at| fake.options[*at] != options[*at]);
            // The two bytes the maker's app always writes, and the value.
            assert!(changed.filter(|at| ![17, 18].contains(at)).count() <= 2);
            assert_eq!(fake.dpi, dpi);
        }
    }
}

// OpenMouse, `src/gearhub/index.ts` lines 146 to 157, and d3m3nk0/attack-shark-r2-r3-linux a9e1841, `r2-linux/r2ctl.py` lines 114 and 785:
// a PAW3950 counts 0.7, 1 and 2 mm from 0, a PAW3395 only 1 and 2 mm.
#[test]
fn a_lift_off_distance_is_its_place_in_the_list_of_the_sensor() {
    let height = |h| InputSetting::LiftOff(h);
    let write = |mut fake: Fake, h| {
        fake.options[LIFT_OFF] = u8::from(h == LiftOff::Low);
        assert_eq!(fake.change(&height(h)), Some(Ok(height(h))));
        let write = fake.writes()[0].clone();
        assert_eq!((write[0], write[7]), (0x53, 0xAC));
        write[52]
    };
    assert_eq!(LiftOff::ALL.map(|h| write(Fake::apex(), h)), [0, 1, 2]);
    assert_eq!(
        [LiftOff::Low, LiftOff::High].map(|h| write(Fake::pro(), h)),
        [0, 1]
    );
    assert_eq!(Fake::pro().change(&height(LiftOff::Medium)), None);
    // 2 is no place in a list of two.
    let mut fake = Fake::pro();
    fake.options[LIFT_OFF] = 2;
    let settings = fake.read();
    let said = settings.values.iter().find(|v| v.0 == InputField::LiftOff);
    assert!(matches!(
        said,
        Some((_, Err(ReadError::InvalidValue { raw: 2, .. })))
    ));
    // Another sensor, and records that contradict themselves.
    for id in [1916, 2261, 3441, 3540, 3766, 3897] {
        let mut fake = Fake::pro();
        fake.id = id;
        let offers = fake.read().offers;
        assert!(
            offers.iter().all(|o| o.field != InputField::LiftOff),
            "{id}"
        );
        assert!(offers.iter().any(|o| o.field == InputField::StraightLines));
    }
}

// OpenMouse, `src/gearhub/index.ts`: the codes of the rates; innox2-mac, `Protocol.swift` line 50: the same.
#[test]
fn a_rate_is_written_as_both_sources_write_it() {
    for (rate, code) in RATES {
        let mut fake = Fake::pro();
        fake.options[RATE] = if rate == 125 { 1 } else { 8 };
        assert!(
            fake.change(&InputSetting::PollingRate(rate))
                .unwrap()
                .is_ok()
        );
        let write = fake.writes()[0].clone();
        assert_eq!(write[..7], [0x53, 0, 0, 0, 0, 0, 0]);
        assert_eq!((write[7], write[9]), (0xAC, code));
        assert_eq!(write[17..19], [0xFF, 0x08]);
    }
}

#[test]
fn stages_keep_their_places_and_colours() {
    let mut fake = Fake::apex();
    let wanted = square(&[1600, 800, 3200, 42_000], 1);
    assert_eq!(fake.change(&wanted), Some(Ok(wanted.clone())));
    let write = fake.writes()[0].clone();
    // Place 4 holds the second stage that is on, as in the test of OpenMouse with the same answer.
    assert_eq!(write[..8], [0x54, 0, 4, 8, 0, 0, 0, 0x9F]);
    assert_eq!(write[8..14], [0; 6]);
    assert_eq!(write[16..18], 800_u16.to_le_bytes());
    assert_eq!(write[32..34], 800_u16.to_le_bytes());
    assert_eq!(write[40..], block(APEX_DPI)[40..]);
}

#[test]
fn fewer_or_more_stages_only_where_the_block_has_room_for_all() {
    for wanted in [
        square(&[800, 1600], 0),
        square(&[100, 200, 300, 400, 500, 600, 700, 800], 7),
    ] {
        let mut fake = Fake::pro();
        assert_eq!(fake.change(&wanted), Some(Ok(wanted.clone())));
    }
    // Fewer places than the block has, as on an Attack Shark R2 (OpenMouse, `src/gearhub/index.ts` line 318: six).
    let mut fake = Fake::pro();
    put(&mut fake.dpi, COUNT, &[5]);
    assert_eq!(fake.change(&square(&[800, 1600], 0)), None);
    assert_eq!(
        fake.change(&square(&[600, 800, 1000, 1200, 1500, 1600], 0)),
        None
    );
    let wanted = square(&[600, 800, 1000, 1200, 2000], 4);
    assert_eq!(fake.change(&wanted), Some(Ok(wanted.clone())));
}

#[test]
fn an_old_answer_of_the_receiver_is_not_the_mouse_saying_no() {
    let setting = InputSetting::Debounce(5);
    let mut fake = Fake::pro();
    fake.old = 2;
    assert_eq!(fake.change(&setting), Some(Ok(setting.clone())));
    assert_eq!(fake.writes().len(), 1);
    // One that does not take it is told so, after one write.
    let mut fake = Fake::pro();
    fake.deaf = true;
    assert_eq!(fake.change(&setting), Some(Ok(InputSetting::Debounce(2))));
    assert_eq!(fake.writes().len(), 1);
}

#[test]
fn what_is_so_already_is_not_written() {
    let mut fake = Fake::pro();
    let setting = InputSetting::Debounce(2);
    assert_eq!(fake.change(&setting), Some(Ok(setting.clone())));
    assert_eq!(fake.writes().len(), 0);
}

#[test]
fn a_mouse_that_is_not_known_or_not_there_is_asked_nothing_more() {
    // 3309 and 3485 are on another chip in the maker's list, 3016 too; 1506 is known from innox2-mac alone.
    for id in [3309, 3310, 3485, 3016, 1506, 4211] {
        let mut fake = Fake::pro();
        fake.id = id;
        assert_eq!(fake.read(), Settings::default());
        let asks = |f: &Vec<u8>| ![STATUS, SELECT, FETCH, INFO].contains(&f[0]);
        assert!(!fake.sent.iter().any(asks), "{id}");
    }
    let mut fake = Fake::pro();
    fake.near = false;
    assert_eq!(fake.read(), Settings::default());
    assert_eq!(fake.sent, [packet(STATUS, 0)]);
    let model = find(0x3151, 0x402D).unwrap();
    assert!(read_settings(model, 0).is_none());
    // The receiver of a keyboard, whose mouse nobody read.
    assert!(read_settings(find(0x38EE, 0x0000).unwrap(), 1).is_none());
}

#[test]
fn nothing_is_written_to_another_mouse_than_the_one_that_was_read() {
    let mut fake = Fake::apex();
    let known = fake.read();
    let mut other = Fake::pro();
    let model = find(0x3151, 0x402D).unwrap();
    let wanted = square(&[1600, 2400, 3200, 40_000], 0);
    other.run(change(model, 1, &known, &wanted).unwrap());
    assert_eq!(other.writes().len(), 0);
}

#[test]
fn what_only_one_source_knows_stays_as_it_is() {
    // 3311 sensor; twice the debounce; the resolution its record gives does not fit its sensor.
    for (id, dpi, debounce) in [
        (1916, false, true),
        (3441, false, false),
        (3053, false, true),
        (3009, true, true),
    ] {
        let mut fake = Fake::pro();
        fake.id = id;
        let settings = fake.read();
        let offer = |f| settings.offers.iter().find(|o| o.field == f);
        let stages = offer(InputField::DpiStages).unwrap();
        assert_eq!(stages.read_only.is_none(), dpi, "{id}");
        assert_eq!(offer(InputField::Debounce).is_some(), debounce, "{id}");
        assert!(
            settings.not_tried.contains(&InputField::PollingRate),
            "{id}"
        );
    }
    let mut fake = Fake::pro();
    fake.options[PROFILE] = 1;
    let settings = fake.read();
    assert_eq!(settings.offers[0].read_only.as_deref(), Some(OTHER_PROFILE));
    assert!(!fake.sent.iter().any(|f| f[0] == GET_DPI));
}

#[test]
fn a_value_out_of_range_is_refused() {
    for setting in [
        InputSetting::PollingRate(3000),
        InputSetting::Debounce(11),
        InputSetting::Sleep(SleepTimer::DeepReceiver, 7),
        InputSetting::Sleep(SleepTimer::LightsReceiver, 60),
        square(&[600, 800, 1000, 1200, 26_050], 0),
        square(&[600, 800, 1000, 1200, 0], 0),
        square(&[600, 800, 1000, 1200, 1510], 0),
        square(&[600, 800, 1000, 1200, 1500], 5),
    ] {
        assert_eq!(Fake::pro().change(&setting), None, "{setting:?}");
    }
    // A model whose name does not say 8000.
    let mut fake = Fake::pro();
    fake.id = 1916;
    assert_eq!(fake.change(&InputSetting::PollingRate(2000)), None);
}

#[test]
fn every_mouse_is_listed_once_and_can_be_changed() {
    for (at, mouse) in mice::MICE.iter().enumerate() {
        assert!(mice::MICE[..at].iter().all(|m| m.id < mouse.id));
        let mut fake = Fake::pro();
        fake.id = mouse.id;
        let setting = InputSetting::PollingRate(mouse.rate / 2);
        assert_eq!(
            fake.change(&setting),
            Some(Ok(setting.clone())),
            "{}",
            mouse.id
        );
    }
    assert!(mice::SEEN.iter().all(|id| mice::find(*id).is_some()));
}

#[test]
fn the_guard_takes_only_a_sound_block() {
    let mut options = block(PRO_OPTIONS);
    put(&mut options, 0, &[SET_OPTIONS]);
    assert_eq!(command_of(&sealed(options)), None, "without its two bytes");
    put(&mut options, 17, &[0xFF, 0x08]);
    assert_eq!(command_of(&sealed(options)), Some(0x53));
    for (at, value) in [
        (1, 1),
        (6, 1),
        (8, 8),
        (9, 0),
        (9, 3),
        (10, 11),
        (17, 0),
        (52, 3),
        (53, 2),
    ] {
        let mut wrong = options;
        put(&mut wrong, at, &[value]);
        assert_eq!(command_of(&sealed(wrong)), None, "byte {at}");
    }
    let mut dpi = block(PRO_DPI);
    put(&mut dpi, 0, &[SET_DPI]);
    assert_eq!(command_of(&sealed(dpi)), Some(0x54));
    for (at, value) in [
        (1, 1),
        (2, 5),
        (2, 8),
        (3, 0),
        (3, 9),
        (4, 1),
        (8, 0),
        (9, 0xFF),
    ] {
        let mut wrong = dpi;
        put(&mut wrong, at, &[value]);
        assert_eq!(command_of(&sealed(wrong)), None, "byte {at}");
    }
    assert_eq!(command_of(&packet(SELECT, KEYBOARD)), Some(0xF6));
    assert_eq!(command_of(&packet(SELECT, 0)), None);
    // The buttons: a command that is never sent.
    assert_eq!(command_of(&packet(0x50, 0)), None);
}

proptest! {
    #[test]
    fn no_answer_can_break_it(answers in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..70), 0..40)) {
        let model = find(0x3151, 0x402D).unwrap();
        let known = Fake::pro().read();
        for talk in [read_settings(model, 1), change(model, 1, &known, &InputSetting::Debounce(5))] {
            let mut talk = talk.unwrap();
            let mut left = answers.iter();
            for count in 0.. {
                let Some(exchange) = talk.next() else { break };
                prop_assert!(count < 1000);
                if exchange.read {
                    talk.answer(left.next().map_or(&[], Vec::as_slice));
                }
            }
            let _ = talk.settings();
        }
    }
}
