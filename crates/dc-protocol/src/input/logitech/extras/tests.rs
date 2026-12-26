//! Against a keyboard and a mouse made up here, which answer as Logitech's papers say (x1C00 version 0, x1814 version 0, x1815 version 2),
//! with the keys that Solaar e7304c4c read of a real Craft (`docs/devices/Craft Advanced Keyboard 4066.txt` L158-L175). derived-doc: no
//! device was asked.

use std::collections::BTreeMap;

use proptest::prelude::*;

use super::super::wire::{LONG_LENGTH, SOFTWARE_ID, extra_command, leaving_command, long, short};
use super::super::{NEVER_SENT, SENT, VENDOR, command_of_feature};
use super::*;
use crate::input::guard::{self, Frame};
use crate::input::{Family, extras as shared, find, unread};

const CALCULATOR: u16 = 0x000A;
const LOCK: u16 = 0x00EA;
const VOLUME_DOWN: u16 = 0x00E8;
const LEFT_CLICK: u16 = 0x0050;
const BLUETOOTH: u16 = 0xB350;
const BOLT: u16 = 0xC548;

struct Device {
    kind: u8,
    can: u16,
    /// What each key was given: action, usage, modifiers, or nothing.
    keys: BTreeMap<u16, Option<(u8, u16, u8)>>,
    order: Vec<u16>,
    /// Whether each place is taken, and the one it is with.
    places: Vec<u8>,
    here: u8,
    /// It takes no change, though it answers.
    deaf: bool,
    gone: bool,
    changes: Vec<Vec<u8>>,
}

impl Device {
    fn craft() -> Self {
        let order = vec![CALCULATOR, LOCK, VOLUME_DOWN, LEFT_CLICK, 0x00D1];
        let mut keys: BTreeMap<_, _> = order.iter().map(|k| (*k, None)).collect();
        keys.insert(VOLUME_DOWN, Some((KEY, 0, 0)));
        Self {
            kind: 0,
            can: CAN_KEY | CAN_MEDIA,
            keys,
            order,
            places: vec![1, 1, 0],
            here: 0,
            deaf: false,
            gone: false,
            changes: Vec::new(),
        }
    }

    /// The parameters of its answer, or nothing at all.
    fn take(&mut self, index: u8, number: u8, params: &[u8]) -> Option<Vec<u8>> {
        let at = |i: usize| params.get(i).copied().unwrap_or(0);
        let key = u16::from_be_bytes([at(0), at(1)]);
        Some(match (index, number) {
            (0, 1) => vec![4, 5, at(2)],
            (0, 0) => vec![match key {
                0x0005 => 3,
                KEYS => 5,
                HOSTS_INFO => 6,
                CHANGE_HOST => 7,
                _ => 0,
            }],
            (3, 0) => vec![5],
            (3, 1) => b"Craft".to_vec(),
            (3, 2) => vec![self.kind],
            (5, 0) => self.can.to_be_bytes().to_vec(),
            (5, 1) => vec![u8::try_from(self.order.len()).unwrap(), 3],
            (5, 2) => self.order[usize::from(at(0))].to_be_bytes().to_vec(),
            (5, 3) => {
                let given = self.keys[&key];
                let (action, usage, modifiers) = given.unwrap_or((MEDIA, 0x192, 0));
                let [high, low] = usage.to_be_bytes();
                let status = u8::from(given.is_some());
                vec![at(0), at(1), 0, action, high, low, modifiers, status]
            }
            (5, 4 | 5) => {
                self.changes.push(params.to_vec());
                let usage = u16::from_be_bytes([at(4), at(5)]);
                let given = (number == 4).then_some((at(3), usage, at(6)));
                if !self.deaf {
                    self.keys.insert(key, given);
                }
                Vec::new()
            }
            (6, 0) => vec![0, 1, u8::try_from(self.places.len()).unwrap(), self.here],
            (6, 1) => vec![at(0), self.places[usize::from(at(0))], 4, 0, 6, 20],
            (7, 1) => {
                self.changes.push(params.to_vec());
                self.gone = true;
                return None;
            }
            _ => panic!("{index} {number} {params:?}"),
        })
    }

    fn talk(&mut self, mut talk: Box<dyn shared::Talk>) -> End {
        let mut asked = 0_u32;
        while let Some(next) = talk.next() {
            asked = asked.saturating_add(1);
            assert!(asked < 200, "never ends");
            let Some(frame) = next.frame else {
                talk.answer(&[]);
                continue;
            };
            let bytes = frame.bytes();
            let (&[_, device, index, byte], params) = bytes.split_first_chunk().unwrap();
            let answer = (!self.gone).then(|| self.take(index, byte >> 4, params));
            let report = answer.flatten().map(|params| {
                let mut report = vec![0x11, device, index, byte];
                report.extend(params);
                report.resize(LONG_LENGTH, 0);
                report
            });
            talk.answer(&report.unwrap_or_default());
        }
        talk.end()
    }

    fn read(&mut self, product: u16, slot: u8) -> Vec<Item> {
        let talk = shared::read(find(VENDOR, product).unwrap(), slot).unwrap();
        let end = self.talk(talk);
        let End::Read(items) = end else {
            panic!("{end:?}");
        };
        items
    }

    fn set(&mut self, key: u16, old: u32, new: u32) -> End {
        let model = find(VENDOR, BOLT).unwrap();
        self.talk(shared::set(model, 2, Extra::Key(key), old, new).unwrap())
    }

    fn leave(&mut self, to: u8) -> End {
        let model = find(VENDOR, BOLT).unwrap();
        self.talk(shared::leave(model, 2, to).unwrap())
    }
}

fn code(text: KeyChange) -> u32 {
    code_of(text).unwrap()
}

fn mute() -> u32 {
    code(KeyChange::Media(MediaKey::Mute))
}

#[test]
fn it_names_its_keys_and_computers_by_cable_receiver_and_bluetooth() {
    for (product, slot) in [(BOLT, 2), (BLUETOOTH, 0)] {
        let items = Device::craft().read(product, slot);
        let seen: Vec<_> = items
            .iter()
            .map(|i| (i.which, i.label.as_str(), i.value.clone().unwrap()))
            .collect();
        // Not its click, nor the key that leads to a computer.
        assert_eq!(
            seen,
            [
                (Extra::Key(CALCULATOR), "Calculator", 0),
                (Extra::Key(LOCK), "Menu", 0),
                (Extra::Key(VOLUME_DOWN), "Volume down", code(KeyChange::Off)),
                (Extra::Place(0), "", 2),
                (Extra::Place(1), "", 1),
                (Extra::Place(2), "", 0),
            ]
        );
        let all = Takes::Stored {
            keys: true,
            media: true,
        };
        assert_eq!(items[0].takes, all);
        assert_eq!(
            shared::action(&all, items[2].value.clone().unwrap()),
            KeyAction::Off
        );
    }
}

#[test]
fn a_mouse_keeps_its_buttons_and_a_device_with_one_place_has_none_to_go_to() {
    let mut mouse = Device::craft();
    mouse.kind = 3;
    mouse.places = vec![1];
    assert_eq!(mouse.read(BOLT, 1), []);
    let end = mouse.set(CALCULATOR, 0, mute());
    assert_eq!(end, End::Refused(NOT_THERE));
    assert_eq!(mouse.changes, Vec::<Vec<u8>>::new());
}

#[test]
fn a_key_is_changed_asked_for_again_and_given_back() {
    let mut craft = Device::craft();
    let escape = code(KeyChange::Key(KeyStroke::new(2, 0x29).unwrap()));
    for (new, bytes) in [
        (mute(), [0, 0x0A, 0xFF, 7, 0, 0xE2, 0]),
        (escape, [0, 0x0A, 0xFF, 1, 0, 0x29, 2]),
        (code(KeyChange::Off), [0, 0x0A, 0xFF, 1, 0, 0, 0]),
    ] {
        let old = craft.key_value(CALCULATOR);
        let End::Confirmed(item) = craft.set(CALCULATOR, old, new) else {
            panic!("not confirmed");
        };
        assert_eq!(item.value, Ok(new));
        let sent = craft.changes.pop().unwrap();
        assert_eq!(sent[..7], bytes);
        assert!(sent[7..].iter().all(|b| *b == 0));
    }
    let old = craft.key_value(CALCULATOR);
    assert!(matches!(craft.set(CALCULATOR, old, 0), End::Confirmed(_)));
    assert_eq!(craft.changes, [[0, 0x0A, 0xFF]]);
    assert_eq!(craft.keys[&CALCULATOR], None);
}

impl Device {
    fn key_value(&mut self, key: u16) -> u32 {
        let items = self.read(BOLT, 2);
        let item = items.into_iter().find(|i| i.which == Extra::Key(key));
        item.unwrap().value.unwrap()
    }
}

#[test]
fn a_change_that_did_not_happen_is_said_and_one_from_elsewhere_stops_it() {
    let mut craft = Device::craft();
    craft.deaf = true;
    let end = craft.set(CALCULATOR, 0, mute());
    assert!(matches!(end, End::Differs(item) if item.value == Ok(0)));
    let mut craft = Device::craft();
    craft.keys.insert(CALCULATOR, Some((KEY, 0x04, 0)));
    assert_eq!(craft.set(CALCULATOR, 0, mute()), End::Refused(CHANGED));
    // It has it already.
    let has = raw(KEY, 0, 4);
    assert!(matches!(craft.set(CALCULATOR, 0, has), End::Confirmed(_)));
    // A mouse button from another program: nothing here could put it back.
    craft.keys.insert(CALCULATOR, Some((2, 1, 0)));
    let click = raw(2, 0, 1);
    assert_eq!(
        craft.set(CALCULATOR, click, mute()),
        End::Refused(NO_WAY_BACK)
    );
    let items = craft.read(BOLT, 2);
    assert_eq!(items[0].read_only, Some(NO_WAY_BACK));
    // A keyboard that says it has no media keys.
    craft.keys.insert(CALCULATOR, None);
    craft.can = CAN_KEY;
    assert_eq!(craft.set(CALCULATOR, 0, mute()), End::Refused(WOULD_NOT));
    assert_eq!(craft.changes, Vec::<Vec<u8>>::new());
}

#[test]
fn it_goes_only_to_a_computer_that_it_says_it_knows() {
    let mut craft = Device::craft();
    assert_eq!(craft.leave(0), End::Refused(IS_HERE));
    assert_eq!(craft.leave(2), End::Refused(NOT_PAIRED));
    craft.places[2] = 9;
    assert_eq!(craft.leave(2), End::NotRead(ReadError::NotReported));
    craft.places.pop();
    assert_eq!(craft.leave(2), End::Refused(NOT_THERE));
    assert_eq!(craft.changes, Vec::<Vec<u8>>::new());
    assert_eq!(craft.leave(1), End::Left);
    assert_eq!(craft.changes, [[1, 0, 0]]);
    // It is gone: nothing more can be sent.
    assert_eq!(craft.leave(1), End::NotRead(ReadError::NoReply));
    assert_eq!(craft.changes.len(), 1);
    let other = crate::input::models().find(|m| m.family == Family::SteelSeries);
    assert!(shared::leave(other.unwrap(), 0, 1).is_none());
}

#[test]
fn the_guard_knows_these_reports_and_no_wider_ones() {
    let get = |key: [u8; 3]| short(1, 5, 3, key);
    assert_eq!(extra_command(KEYS, &get([0, 0x0A, 0xFF])), Some(KEY_GET));
    for (feature, report) in [
        // Left click, the key to the first computer, another computer's keys.
        (KEYS, get([0, 0x50, 0xFF])),
        (KEYS, get([0, 0xD1, 0xFF])),
        (KEYS, get([0, 0x0A, 1])),
        // All keys back to the factory's; a wheel, a mouse button, a function of the keyboard, power.
        (KEYS, short(1, 5, 6, [1, 0, 0])),
        (KEYS, long(1, 5, 4, &[0, 0x0A, 0xFF, 5, 0, 1])),
        (KEYS, long(1, 5, 4, &[0, 0x0A, 0xFF, 2, 0, 1])),
        (KEYS, long(1, 5, 4, &[0, 0x0A, 0xFF, 8, 0, 1])),
        (KEYS, long(1, 5, 4, &[0, 0x0A, 0xFF, 9, 0, 0x81])),
        (KEYS, long(1, 5, 4, &[0, 0x50, 0xFF, 1, 0, 4])),
        // The power key, and a key without a number of its own.
        (KEYS, long(1, 5, 4, &[0, 0x0A, 0xFF, 1, 0, 0x66])),
        (KEYS, long(1, 5, 4, &[0, 0x0A, 0xFF, 1, 1, 4])),
        // Marks of other programs, moving and deleting a computer.
        (CHANGE_HOST, short(1, 7, 3, [1, 1, 0])),
        (CHANGE_HOST, short(1, 7, 1, [1, 0, 0])),
        (HOSTS_INFO, short(1, 6, 5, [1, 2, 0])),
        (HOSTS_INFO, short(1, 6, 6, [1, 0, 0])),
    ] {
        assert!(
            Frame::logitech_extra(feature, report.clone()).is_err(),
            "{report:?}"
        );
        assert!(
            Frame::logitech(feature, report.clone()).is_err(),
            "{report:?}"
        );
    }
    let go = short(1, 7, 1, [1, 0, 0]);
    assert!(Frame::logitech_leaving(CHANGE_HOST, go.clone()).is_ok());
    assert!(Frame::logitech_leaving(CHANGE_HOST, short(1, 7, 1, [3, 0, 0])).is_err());
    assert!(Frame::logitech_leaving(KEYS, go.clone()).is_err());
    assert_eq!(command_of_feature(CHANGE_HOST, &go), None);
    assert_eq!(
        leaving_command(CHANGE_HOST, &long(0xFF, 7, 1, &[1])),
        Some(SWITCH)
    );
    let listed = |c: u16| SENT.iter().any(|s| s.command == c);
    assert!((FIND_KEYS..=FIND_SWITCH).all(listed) && !listed(SWITCH));
    assert_eq!(unread::sent(Family::Logitech), LEAVES);
    assert!(NEVER_SENT.iter().all(|n| n.command < 0xF000));
    assert_eq!(guard::sent(Family::Logitech).len(), SENT.len());
    assert_eq!(go[3] & 0x0F, SOFTWARE_ID);
}

proptest! {
    #[test]
    fn any_answers_end_it_and_change_nothing_unread(
        reports in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..24), 1..30),
        job in 0_u8..3,
    ) {
        let model = find(VENDOR, BOLT).unwrap();
        let mut talk = match job {
            0 => shared::read(model, 1),
            1 => shared::set(model, 1, Extra::Key(CALCULATOR), 0, mute()),
            _ => shared::leave(model, 1, 1),
        }.unwrap();
        let mut at = 0_usize;
        while let Some(next) = talk.next() {
            if let Some(frame) = next.frame {
                prop_assert_eq!(frame.command().purpose, Purpose::Ask);
            }
            at = at.saturating_add(1);
            prop_assert!(at < 2000);
            let report = reports.get(at.checked_rem(reports.len()).unwrap_or(0));
            talk.answer(report.map_or(&[], Vec::as_slice));
        }
        prop_assert!(!matches!(talk.end(), End::Confirmed(_) | End::Left));
    }
}
