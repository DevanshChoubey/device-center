//! Tests with a keyboard that does what the firmware does that the maker published: `Keychron/qmk_firmware` 57e682ca, the files named in
//! `keychron.rs`. The keyboard is made up; the values it starts with are the firmware's own, where it has some.

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Limits};

use super::super::MODEL;
use crate::input::Family;
use crate::input::guard::{self, Frame, Purpose};
use crate::input::settings::{self, Dialog, Settings};

/// A V1 8K, which is built with a rate and a debounce, and a K8 Pro, with a debounce and the time until it sleeps.
const V1: (u16, u16) = (0x3434, 0x0F10);
const K8: (u16, u16) = (0x3434, 0x0280);
/// A K3 Pro, whose firmware has none of it, and one of another maker, both in the list of the VIA project; and one that no list has.
const K3: (u16, u16) = (0x3434, 0x0230);
const OTHER: (u16, u16) = (0x320F, 0x5044);
const UNKNOWN: (u16, u16) = (0x3434, 0xFFFF);

/// Everything there is but the firmware's own two.
const ALL: u8 = 0b1111_1111;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    /// It says that it took a change and keeps the old value.
    Forgetful,
    /// It does not know `A7`, as firmware that is not Keychron's.
    Older,
    /// It sends every question back as it was.
    Echo,
    /// Nothing answers any more.
    Gone,
}

struct Keyboard {
    has: u8,
    version: u8,
    rate: u8,
    rates: u8,
    debounce: [u8; 2],
    light: u16,
    sleep: u16,
    fault: Fault,
    /// What was sent with `A7`, without the zeros at its end.
    asked: Vec<Vec<u8>>,
}

impl Keyboard {
    fn new() -> Self {
        Self {
            has: ALL,
            version: 2,
            rate: 3,
            rates: 0x7F,
            debounce: [4, 5],
            light: 40,
            sleep: 600,
            fault: Fault::None,
            asked: Vec::new(),
        }
    }

    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut said = sent.to_vec();
        match (sent[1], self.fault) {
            (0xA7, Fault::Older) | (0x08, _) => said[1] = 0xFF,
            (0x01, _) => said[3] = 12,
            (0x11, _) => said[2] = 4,
            (0xA7, Fault::Echo) => {}
            (0xA7, _) => self.more(&sent[2..], &mut said[3..]),
            _ => {}
        }
        said
    }

    /// `said` begins where the firmware says whether it took it.
    fn more(&mut self, sent: &[u8], said: &mut [u8]) {
        let keeps = self.fault != Fault::Forgetful;
        let both = || {
            let pair = |low: u8, high: u8| u16::from_le_bytes([low, high]);
            (pair(sent[1], sent[2]), pair(sent[3], sent[4]))
        };
        match sent[0] {
            0x01 => said[..4].copy_from_slice(&[0, self.version, 0, self.has]),
            0x05 => said[..4].copy_from_slice(&[0, 0, self.debounce[0], self.debounce[1]]),
            0x06 => {
                said[0] = u8::from(sent[1] >= 7);
                if keeps {
                    self.debounce = [sent[1], sent[2]];
                }
            }
            0x0B => {
                let [a, b] = self.light.to_le_bytes();
                let [c, d] = self.sleep.to_le_bytes();
                said[..5].copy_from_slice(&[0, a, b, c, d]);
            }
            0x0C => {
                said[0] = u8::from(both().0 < 5 || both().1 < 60);
                if keeps {
                    (self.light, self.sleep) = both();
                }
            }
            0x0D => said[..3].copy_from_slice(&[0, self.rate, self.rates]),
            0x0E => {
                said[0] = u8::from(sent[1] > 6);
                if keeps {
                    self.rate = sent[1];
                }
            }
            other => panic!("{other:02x} is not sent"),
        }
    }

    fn talk(&mut self, ids: (u16, u16), mut dialog: Box<dyn Dialog>) -> Settings {
        dialog.is_of(ids);
        let mut answer = Vec::new();
        for _ in 0..200 {
            let Some(next) = dialog.next() else {
                return dialog.settings();
            };
            if let Some(frame) = &next.frame {
                let sent = frame.bytes();
                if sent[1] == 0xA7 {
                    let end = sent.iter().rposition(|b| *b != 0).unwrap();
                    self.asked.push(sent[2..=end.max(2)].to_vec());
                }
                answer = self.respond(sent);
            }
            if next.read {
                let gone = self.fault == Fault::Gone;
                dialog.answer(if gone { &[] } else { &answer });
            }
        }
        panic!("it never ends");
    }

    fn read(&mut self, ids: (u16, u16)) -> Settings {
        self.talk(ids, settings::read(&MODEL, 0).unwrap())
    }

    /// Reads and then changes it: what it says of the setting afterwards, and what was sent with `A7` for that.
    fn set(&mut self, wanted: &InputSetting) -> (Result<InputSetting, ReadError>, Vec<Vec<u8>>) {
        let sleeps = matches!(wanted, InputSetting::SleepAfter(_));
        let ids = if sleeps { K8 } else { V1 };
        let known = self.read(ids);
        self.asked.clear();
        let dialog = settings::change(&MODEL, 0, &known, wanted).unwrap();
        let after = self.talk(ids, dialog);
        assert_eq!(after.values.len(), 1);
        (after.values[0].1.clone(), self.asked.clone())
    }
}

fn values(settings: &Settings) -> Vec<InputSetting> {
    let all = settings.values.iter().filter_map(|v| v.1.clone().ok());
    let ours = |s: &InputSetting| super::Item::of(s.field()).is_some();
    all.filter(ours).collect()
}

fn limits(settings: &Settings, field: InputField) -> Option<Limits> {
    let mut offers = settings.offers.iter();
    offers.find(|o| o.field == field).map(|o| o.limits.clone())
}

#[test]
fn a_keychron_keyboard_says_what_it_has() {
    let (rate, debounce, sleep) = (
        InputSetting::PollingRate(1000),
        InputSetting::Debounce(5),
        InputSetting::SleepAfter(600),
    );
    for (ids, expected) in [(V1, [rate, debounce.clone()]), (K8, [debounce, sleep])] {
        let known = Keyboard::new().read(ids);
        assert_eq!(values(&known), expected);
        // Nobody is known to have changed any of them.
        assert_eq!(known.not_tried, expected.map(|s| s.field()));
    }
    let rates = Limits::Choices(vec![125, 250, 500, 1000, 2000, 4000, 8000]);
    let known = Keyboard::new().read(V1);
    assert_eq!(limits(&known, InputField::PollingRate), Some(rates));
}

// This made-up one says of every setting that it has it. What it is not built with is not asked for all the same.
#[test]
fn only_what_it_is_built_with_and_says_it_has_is_asked_for() {
    for (ids, asked) in [(V1, [0x0D, 0x05]), (K8, [0x05, 0x0B])] {
        let mut keyboard = Keyboard::new();
        keyboard.read(ids);
        assert_eq!(keyboard.asked, [vec![1], vec![asked[0]], vec![asked[1]]]);
    }
    let mut keyboard = Keyboard::new();
    keyboard.has = 1 << 2;
    let known = keyboard.read(V1);
    assert_eq!(values(&known), [InputSetting::Debounce(5)]);
    assert_eq!(keyboard.asked, [vec![1], vec![5]]);
    // One with a slower chip.
    let mut keyboard = Keyboard::new();
    keyboard.rates = 0b0111_1000;
    let slower = Limits::Choices(vec![125, 250, 500, 1000]);
    let known = keyboard.read(V1);
    assert_eq!(limits(&known, InputField::PollingRate), Some(slower));
}

#[test]
fn the_list_has_each_keyboard_once_with_the_folder_that_says_so() {
    let lines = super::BUILT.lines();
    assert!(super::BUILT.contains("57e682caa0a821e6de1b589e6f983f266151ab02"));
    let mut last = "";
    let mut counts = [0; 3];
    for line in lines.filter(|l| !l.starts_with('#')) {
        let parts: Vec<_> = line.split(' ').collect();
        let [vendor, product, letters, folder] = parts[..] else {
            panic!("{line}");
        };
        let (ids, _) = line.split_at(9);
        assert!(last < ids, "{line}");
        last = ids;
        let id = |text| u16::from_str_radix(text, 16).unwrap();
        let has = super::built_with((id(vendor), id(product)));
        // The last one is no setting: the keys are magnetic (h), or there are pairs that count by letter (c).
        let settings = letters.strip_suffix(['h', 'c']).unwrap_or(letters);
        assert_eq!(has.len(), settings.len(), "{line}");
        let maker = if id(vendor) == 0x362D {
            "lemokey/"
        } else {
            "keychron/"
        };
        assert!(folder.starts_with(maker), "{line}");
        for (count, item) in counts.iter_mut().zip(super::Item::ALL) {
            *count += i32::from(has.contains(&item));
        }
    }
    assert_eq!(counts, [14, 258, 196]);
}

#[test]
fn no_other_keyboard_is_asked() {
    for ids in [K3, OTHER, UNKNOWN, (0xFEED, 1)] {
        let mut keyboard = Keyboard::new();
        assert_eq!(values(&keyboard.read(ids)), []);
        assert_eq!(keyboard.asked, Vec::<Vec<u8>>::new(), "{ids:04x?}");
        // Neither is it changed, by what another one said.
        let known = Keyboard::new().read(V1);
        let wanted = InputSetting::PollingRate(500);
        let dialog = settings::change(&MODEL, 0, &known, &wanted).unwrap();
        keyboard.talk(ids, dialog);
        assert_eq!(keyboard.asked, Vec::<Vec<u8>>::new(), "{ids:04x?}");
    }
}

#[test]
fn firmware_that_does_not_know_it_shows_none_of_them() {
    for fault in [Fault::Older, Fault::Echo] {
        let mut keyboard = Keyboard::new();
        keyboard.fault = fault;
        assert_eq!(values(&keyboard.read(V1)), []);
        assert_eq!(keyboard.asked, [vec![1]]);
    }
    let mut keyboard = Keyboard::new();
    keyboard.version = 3;
    assert_eq!(values(&keyboard.read(V1)), []);
    assert_eq!(keyboard.asked, [vec![1]]);
}

#[test]
fn a_change_is_read_before_and_after_and_leaves_the_rest_as_it_was() {
    for (wanted, sent) in [
        (InputSetting::PollingRate(8000), vec![0x0E]),
        (InputSetting::PollingRate(125), vec![0x0E, 6]),
        // The kind stays 4.
        (InputSetting::Debounce(12), vec![0x06, 4, 12]),
        (InputSetting::Debounce(0), vec![0x06, 4]),
        // The light still goes out after 40 seconds.
        (
            InputSetting::SleepAfter(1800),
            vec![0x0C, 40, 0, 0x08, 0x07],
        ),
    ] {
        let mut keyboard = Keyboard::new();
        let question = sent[0] - 1;
        let (after, asked) = keyboard.set(&wanted);
        assert_eq!(after, Ok(wanted));
        assert_eq!(asked, [vec![1], vec![question], sent, vec![question]]);
    }
}

#[test]
fn what_it_has_already_is_not_sent() {
    let mut keyboard = Keyboard::new();
    let (after, asked) = keyboard.set(&InputSetting::PollingRate(1000));
    assert_eq!(after, Ok(InputSetting::PollingRate(1000)));
    assert_eq!(asked, [vec![1], vec![0x0D]]);
}

#[test]
fn a_change_it_does_not_keep_is_not_shown_and_not_sent_twice() {
    let mut keyboard = Keyboard::new();
    keyboard.fault = Fault::Forgetful;
    let (after, asked) = keyboard.set(&InputSetting::Debounce(9));
    assert_eq!(after, Ok(InputSetting::Debounce(5)));
    let changes = asked.iter().filter(|a| a[0] == 0x06);
    assert_eq!(changes.count(), 1);
}

#[test]
fn a_keyboard_that_is_gone_is_not_changed_and_shows_no_value() {
    let known = Keyboard::new().read(V1);
    let mut keyboard = Keyboard::new();
    keyboard.fault = Fault::Gone;
    let wanted = InputSetting::PollingRate(500);
    let dialog = settings::change(&MODEL, 0, &known, &wanted).unwrap();
    let after = keyboard.talk(V1, dialog);
    let silent = Err(ReadError::NoReply);
    assert_eq!(after.values, [(InputField::PollingRate, silent)]);
    assert_eq!(keyboard.asked, Vec::<Vec<u8>>::new());
}

#[test]
fn values_that_no_such_keyboard_has_are_not_shown() {
    let mut keyboard = Keyboard::new();
    (keyboard.rate, keyboard.debounce, keyboard.sleep) = (7, [7, 5], 59);
    assert_eq!(values(&keyboard.read(V1)), []);
    assert_eq!(values(&keyboard.read(K8)), []);
}

// Its kind is "none": any time that is set then does nothing.
#[test]
fn a_debounce_that_is_switched_off_is_only_shown() {
    let mut keyboard = Keyboard::new();
    keyboard.debounce = [6, 5];
    let known = keyboard.read(V1);
    let mut offers = known.offers.iter();
    let offer = offers.find(|o| o.field == InputField::Debounce).unwrap();
    assert!(offer.read_only.is_some());
    assert!(values(&known).contains(&InputSetting::Debounce(0)));
    let wanted = InputSetting::Debounce(5);
    assert!(settings::change(&MODEL, 0, &known, &wanted).is_none());
}

#[test]
fn only_these_messages_may_be_sent() {
    let takes = |bytes: &[u8]| {
        let mut report = vec![0, 0xA7];
        report.extend_from_slice(bytes);
        report.resize(33, 0);
        Frame::new(Family::Via, report).is_ok()
    };
    for good in [
        &[1][..],
        &[5],
        &[6, 5, 50],
        &[0x0B],
        &[0x0C, 5, 0, 60, 0],
        &[0x0D],
        &[0x0E, 6],
        &[7],
        &[8, 9, 9],
        &[9, 19, 1, 5, 4, 7],
        &[9, 0, 1],
        &[0x0A],
    ] {
        assert!(takes(good), "{good:02x?}");
    }
    for wrong in [
        &[1, 1][..],
        // A kind that is none, a time that misses keys, and something behind it.
        &[6, 6, 5],
        &[6, 0, 51],
        &[6, 0, 5, 1],
        // Too short, which the firmware refuses, and one that is not offered.
        &[0x0C, 4, 0, 60, 0],
        &[0x0C, 5, 0, 59, 0],
        &[0x0C, 5, 0, 61, 0],
        &[0x0E, 7],
        // The firmware, the language, the switch at the back, the factory reset, and what comes after it.
        &[2],
        &[3],
        &[4],
        // No pairs and too many at once, two at once, a kind that is none, a pair without its second key, and none with keys.
        &[8],
        &[8, 0, 10],
        &[9, 0, 2, 2, 4, 7],
        &[9, 0, 1, 6, 4, 7],
        &[9, 0, 1, 2, 4],
        &[9, 0, 1, 0, 4, 7],
        &[9],
        &[0x0A, 1],
        &[0x0F],
        &[0x10],
        &[0x11],
        &[0x12],
        &[0x13],
        &[0x14],
        &[0],
    ] {
        assert!(!takes(wrong), "{wrong:02x?}");
    }
}

#[test]
fn each_change_is_known_as_one() {
    for (command, read_back) in [
        (0xA706, 0xA705),
        (0xA70C, 0xA70B),
        (0xA70E, 0xA70D),
        (0xA709, 0xA708),
        (0xA70A, 0xA708),
    ] {
        let all = guard::sent(Family::Via).iter();
        let sent = all.clone().find(|s| s.command == command).unwrap();
        assert_eq!(sent.purpose, Purpose::Change { read_back });
    }
}

// The folder of each magnetic keyboard ends in "_he", and only of those. An ordinary one has no command that says how deep a key is.
#[test]
fn it_is_known_of_every_one_whether_its_keys_are_magnetic() {
    let mut magnetic = 0;
    for line in super::BUILT.lines().filter(|l| !l.starts_with('#')) {
        let mut words = line.split(' ');
        let mut number = || u16::from_str_radix(words.next().unwrap(), 16).unwrap();
        let ids = (number(), number());
        let folder = words.nth(1).unwrap().split('/').nth(1).unwrap();
        assert_eq!(super::is_magnetic(ids), folder.ends_with("_he"), "{line}");
        magnetic += usize::from(super::is_magnetic(ids));
        if super::is_magnetic(ids) {
            assert!(crate::input::via::tells_how_deep(ids), "{line}");
        }
    }
    assert_eq!(magnetic, 35);
}
