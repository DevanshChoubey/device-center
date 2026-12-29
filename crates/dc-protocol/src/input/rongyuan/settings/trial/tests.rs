//! Against a keyboard made up here, laid out as the sources of each command say. No real keyboard was asked.

use std::collections::BTreeMap;

use dc_core::input::{Colour, InputSetting, Light, LightZone};

use super::*;
use crate::input::settings::{self, Settings};
use crate::input::{Exchange, find};

/// A 4211 with firmware 5.01: its sources disagree on the number for one colour.
const M1_V5: u32 = 4211;
const OLD: [u8; 7] = [2, 2, 3, 8, 0xFF, 0x95, 0];
const NOT_YET: Colour = Colour { r: 0, g: 200, b: 0 };

struct Keyboard {
    id: u32,
    firmware: u16,
    answers: BTreeMap<u8, Vec<u8>>,
    /// Takes no change.
    deaf: bool,
    /// Does not answer after a change.
    gone_after: bool,
    changes: Vec<Vec<u8>>,
    said: Vec<u8>,
}

impl Keyboard {
    fn new(id: u32) -> Self {
        let answers = [
            (wire::GET_PROFILE, vec![1]),
            (wire::GET_OPTIONS, vec![0, 0, 0, 0, 1]),
            (wire::GET_LIGHT, OLD.to_vec()),
        ];
        Self {
            id,
            firmware: 0x0501,
            answers: answers.into(),
            deaf: false,
            gone_after: false,
            changes: Vec::new(),
            said: vec![0; 64],
        }
    }

    fn is_untouched(&self) -> bool {
        self.changes.is_empty()
    }

    fn light(&self) -> &[u8] {
        &self.answers[&wire::GET_LIGHT][..7]
    }

    fn take(&mut self, next: &Exchange) -> Option<Vec<u8>> {
        if let Some(frame) = &next.frame {
            let bytes = frame.bytes();
            if bytes[0] & 0x80 == 0 {
                self.changes.push(bytes.to_vec());
                if !self.deaf {
                    let now = bytes[1..8].to_vec();
                    self.answers.insert(bytes[0] | 0x80, now);
                }
            }
            self.said = match (bytes[0], self.answers.get(&bytes[0])) {
                _ if self.gone_after && !self.changes.is_empty() => Vec::new(),
                (wire::INFO, _) => {
                    let id = self.id.to_le_bytes();
                    [
                        &[wire::INFO],
                        &id[..],
                        &[0, 0],
                        &self.firmware.to_le_bytes(),
                    ]
                    .concat()
                }
                (command, Some(answer)) => [&[command], &answer[..]].concat(),
                (_, None) => bytes.to_vec(),
            };
            if !self.said.is_empty() {
                self.said.resize(64, 0);
            }
        }
        next.read.then(|| self.said.clone())
    }

    fn talk(&mut self, mut talk: Box<dyn trial::Talk>) -> Heard {
        for _ in 0..200 {
            let Some(next) = talk.next() else {
                return talk.heard();
            };
            if let Some(answer) = self.take(&next) {
                talk.answer(&answer);
            }
        }
        panic!("it never ends");
    }

    fn look(&mut self) -> Heard {
        self.talk(trial::look(cable(), 0, Trial::LightColour).unwrap())
    }

    fn send(&mut self, before: &Before, what: Send) -> Heard {
        self.talk(trial::send(cable(), 0, before, what).unwrap())
    }

    fn settings(
        &mut self,
        mut talk: Box<dyn settings::Dialog>,
        opened: &[Opened],
    ) -> (Settings, Vec<Trial>) {
        talk.open(opened);
        for _ in 0..500 {
            let Some(next) = talk.next() else {
                return (talk.settings(), talk.trials());
            };
            if let Some(answer) = self.take(&next) {
                talk.answer(&answer);
            }
        }
        panic!("it never ends");
    }

    fn read(&mut self, opened: &[Opened]) -> (Settings, Vec<Trial>) {
        self.settings(settings::read(cable(), 0).unwrap(), opened)
    }
}

const SIDES: InputField = InputField::Brightness(LightZone::Sides);

/// An Attack Shark R85HE, 3123, whose colour is known and whose sides are not.
fn with_sides(light: [u8; 7]) -> Keyboard {
    let mut keyboard = Keyboard::new(3123);
    keyboard.answers.insert(wire::GET_SIDES, light.to_vec());
    keyboard
}

#[test]
fn the_light_at_the_sides_goes_dark_and_back_with_nothing_else_changed() {
    let old = [2, 4, 3, 7, 9, 8, 7];
    let mut keyboard = with_sides(old);
    let look = trial::look(cable(), 0, Trial::SideLight).unwrap();
    let before = keyboard.talk(look).before.unwrap();
    assert_eq!((before.old(), before.trial), (&old[..], Trial::SideLight));
    let shown = Some(InputSetting::Brightness(LightZone::Sides, 75));
    assert_eq!(before.setting(), shown);
    assert!(keyboard.is_untouched());
    let main = keyboard.light().to_vec();
    assert!(keyboard.send(&before, Send::Try(1)).has_it);
    assert_eq!(keyboard.changes[0][..8], [8, 2, 4, 0, 7, 9, 8, 7]);
    assert_eq!(keyboard.light(), main);
    assert!(keyboard.send(&before, Send::Back).has_it);
    assert_eq!(keyboard.answers[&wire::GET_SIDES][..7], old);
    assert_eq!(keyboard.changes.len(), 2);
    // One that is switched off, or that only a computer can play, could not be seen or not go back.
    for light in [[0, 0, 3, 7, 1, 1, 1], [6, 0, 3, 7, 1, 1, 1]] {
        let look = trial::look(cable(), 0, Trial::SideLight).unwrap();
        assert_eq!(with_sides(light).talk(look).before, None);
    }
}

#[test]
fn a_yes_opens_the_brightness_of_the_sides_and_an_update_closes_it() {
    let mut keyboard = with_sides([1, 2, 4, 7, 1, 2, 3]);
    let has = |s: &Settings| s.offers.iter().any(|o| o.field == SIDES);
    let (closed, trials) = keyboard.read(&[]);
    assert!(
        !has(&closed)
            && trials
                == [
                    Trial::SideLight,
                    Trial::LastWins,
                    Trial::TapHold,
                    Trial::LetGo,
                    Trial::Top
                ]
    );
    let look = trial::look(cable(), 0, Trial::SideLight).unwrap();
    let opened = [keyboard.talk(look).before.unwrap().opened(1)];
    let (open, trials) = keyboard.read(&opened);
    assert!(
        has(&open)
            && trials == [Trial::LastWins, Trial::TapHold, Trial::LetGo, Trial::Top]
            && !open.not_tried.contains(&SIDES)
    );
    let half = InputSetting::Brightness(LightZone::Sides, 50);
    let change = || settings::change(cable(), 0, &open, &half).unwrap();
    let (changed, _) = keyboard.settings(change(), &opened);
    assert_eq!(changed.values, [(SIDES, Ok(half.clone()))]);
    assert_eq!(
        keyboard.changes,
        [wire::set_sides(RawLight {
            effect: 1,
            speed: 2,
            brightness: 2,
            kind: 7,
            rgb: [1, 2, 3],
        })
        .unwrap()]
    );
    // Without the yes, and with another firmware, nothing goes out.
    keyboard.changes.clear();
    keyboard.settings(change(), &[]);
    keyboard.firmware = 0x0502;
    keyboard.settings(change(), &opened);
    assert!(keyboard.is_untouched());
    let (after_update, trials) = keyboard.read(&opened);
    assert!(
        !has(&after_update)
            && trials
                == [
                    Trial::SideLight,
                    Trial::LastWins,
                    Trial::TapHold,
                    Trial::LetGo,
                    Trial::Top
                ]
    );
}

#[test]
fn the_ordinary_way_never_takes_a_change_of_the_sides() {
    let light = wire::raw_light(&[0, 1, 2, 3, 7, 1, 2, 3]).unwrap();
    let report = wire::set_sides(light).unwrap();
    assert!(Frame::new(Family::RongYuan, report.clone()).is_err());
    let other = Permit::new(Trial::LightColour, report.clone());
    assert!(other.frame(Family::RongYuan).is_err());
    assert!(
        Permit::new(Trial::SideLight, report)
            .frame(Family::RongYuan)
            .is_ok()
    );
    let longer = [&[8, 1, 2, 9, 7, 1, 2, 3, 0][..], &[0; 55]].concat();
    assert!(
        Permit::new(Trial::SideLight, longer)
            .frame(Family::RongYuan)
            .is_err()
    );
}

fn cable() -> &'static Model {
    find(0x3151, 0x5030).unwrap()
}

fn green() -> InputSetting {
    let light = Light {
        effect: LightEffect::Static,
        colour: Some(NOT_YET),
        second: None,
        speed: None,
    };
    InputSetting::Light(LightZone::Keys, light)
}

fn takes_colours(settings: &Settings) -> bool {
    settings.offers.iter().any(|o| o.takes(&green()))
}

#[test]
fn looking_changes_nothing_and_says_what_can_be_put_back() {
    let mut keyboard = Keyboard::new(M1_V5);
    let heard = keyboard.look();
    let before = heard.before.unwrap();
    assert_eq!(
        (before.model, before.firmware, before.profile),
        (4211, 0x0501, 1)
    );
    assert_eq!(before.old(), OLD);
    assert!(keyboard.is_untouched() && heard.sent.is_none() && !heard.has_it);
}

#[test]
fn one_value_is_tried_and_the_old_one_goes_back_byte_for_byte() {
    for way in [7, 8] {
        let mut keyboard = Keyboard::new(M1_V5);
        let before = keyboard.look().before.unwrap();
        let heard = keyboard.send(&before, Send::Try(way));
        // One colour, blue, with the speed and the brightness it had.
        assert_eq!(keyboard.light(), [1, 2, 3, way, 0, 0, 0xFF]);
        assert!(heard.has_it && keyboard.changes.len() == 1);
        assert_eq!(
            heard.sent.as_deref(),
            keyboard.changes.first().map(Vec::as_slice)
        );
        let heard = keyboard.send(&before, Send::Back);
        assert!(heard.has_it && keyboard.changes.len() == 2);
        assert_eq!(keyboard.light(), OLD);
        assert_eq!(heard.after.as_deref(), Some(&OLD[..]));
        // It is there already: nothing more is written.
        assert!(keyboard.send(&before, Send::Back).has_it && keyboard.changes.len() == 2);
    }
}

#[test]
fn a_change_that_is_not_taken_or_not_answered_is_never_called_done() {
    let mut keyboard = Keyboard::new(M1_V5);
    let before = keyboard.look().before.unwrap();
    keyboard.deaf = true;
    let heard = keyboard.send(&before, Send::Try(7));
    assert!(!heard.has_it && heard.sent.is_some());
    assert_eq!(heard.after.as_deref(), Some(&OLD[..]));
    let mut keyboard = Keyboard::new(M1_V5);
    keyboard.gone_after = true;
    let heard = keyboard.send(&before, Send::Try(7));
    assert!(!heard.has_it && heard.sent.is_some() && heard.after.is_none());
}

#[test]
fn nothing_is_sent_to_another_device_profile_or_value() {
    let before = Keyboard::new(M1_V5).look().before.unwrap();
    for what in [Send::Try(7), Send::Back] {
        let mut keyboard = Keyboard::new(M1_V5);
        keyboard.firmware = 0x0502;
        assert_eq!(
            keyboard.send(&before, what).refused,
            Some(NotSent::AnotherDevice)
        );
        assert!(keyboard.is_untouched());
        let mut keyboard = Keyboard::new(4212);
        assert_eq!(
            keyboard.send(&before, what).refused,
            Some(NotSent::AnotherDevice)
        );
        assert!(keyboard.is_untouched());
        let mut keyboard = Keyboard::new(M1_V5);
        keyboard.answers.insert(wire::GET_PROFILE, vec![2]);
        assert_eq!(
            keyboard.send(&before, what).refused,
            Some(NotSent::AnotherProfile)
        );
        assert!(keyboard.is_untouched());
    }
    let mut keyboard = Keyboard::new(M1_V5);
    keyboard
        .answers
        .insert(wire::GET_LIGHT, vec![3, 2, 3, 8, 1, 1, 1]);
    assert_eq!(
        keyboard.send(&before, Send::Try(7)).refused,
        Some(NotSent::Changed)
    );
    assert!(keyboard.is_untouched());
    assert!(trial::send(cable(), 0, &before, Send::Try(6)).is_none());
}

#[test]
fn a_value_that_could_not_go_back_or_was_not_read_is_no_old_value() {
    // White as it cannot be sent, no effect, and one that only a computer can play.
    for light in [
        [1, 2, 3, 8, 0xFF, 0xFF, 0xFF],
        [0, 0, 0, 0, 0, 0, 1],
        [30, 2, 3, 8, 1, 2, 3],
    ] {
        let mut keyboard = Keyboard::new(M1_V5);
        keyboard.answers.insert(wire::GET_LIGHT, light.to_vec());
        assert_eq!(keyboard.look().before, None, "{light:?}");
    }
    let mut keyboard = Keyboard::new(M1_V5);
    keyboard.answers.remove(&wire::GET_LIGHT);
    assert_eq!(keyboard.look().before, None);
}

#[test]
fn a_dark_light_is_made_visible_and_a_blue_one_gets_red() {
    let mut keyboard = Keyboard::new(M1_V5);
    keyboard
        .answers
        .insert(wire::GET_LIGHT, vec![1, 2, 0, 8, 0, 0, 0xFF]);
    let before = keyboard.look().before.unwrap();
    assert!(keyboard.send(&before, Send::Try(7)).has_it);
    assert_eq!(keyboard.light(), [1, 2, 2, 7, 0xFF, 0, 0]);
}

#[test]
fn a_yes_opens_the_colour_for_this_model_and_firmware_only() {
    let mut keyboard = Keyboard::new(M1_V5);
    let (closed, trials) = keyboard.read(&[]);
    assert!(!takes_colours(&closed) && trials == [Trial::LightColour, Trial::LetGo, Trial::Top]);
    let before = keyboard.look().before.unwrap();
    let opened = [before.opened(7)];
    let (open, trials) = keyboard.read(&opened);
    assert!(takes_colours(&open) && trials == [Trial::LetGo, Trial::Top]);
    let change = settings::change(cable(), 0, &open, &green()).unwrap();
    let (changed, _) = keyboard.settings(change, &opened);
    assert_eq!(
        changed.values,
        [(InputField::Light(LightZone::Keys), Ok(green()))]
    );
    assert_eq!(keyboard.light()[3..], [7, 0, 200, 0]);
    // The same request without what was found out, and after an update: nothing is sent.
    keyboard.changes.clear();
    let change = settings::change(cable(), 0, &open, &green()).unwrap();
    keyboard.settings(change, &[]);
    keyboard.firmware = 0x0502;
    let change = settings::change(cable(), 0, &open, &green()).unwrap();
    keyboard.settings(change, &opened);
    assert!(keyboard.is_untouched());
    let (after_update, trials) = keyboard.read(&opened);
    assert!(
        !takes_colours(&after_update) && trials == [Trial::LightColour, Trial::LetGo, Trial::Top]
    );
}

// 0 is what is kept for a keyboard that does not say its firmware: a yes would count after every update.
#[test]
fn without_a_firmware_nothing_is_tried_and_nothing_is_open() {
    let mut keyboard = Keyboard::new(M1_V5);
    let before = keyboard.look().before.unwrap();
    keyboard.firmware = 0;
    let (_, trials) = keyboard.read(&[]);
    assert_eq!(trials, []);
    assert_eq!(keyboard.look().before, None);
    let unsaid = Before {
        firmware: 0,
        ..before.clone()
    };
    let heard = keyboard.send(&unsaid, Send::Try(7));
    assert!(heard.sent.is_none() && keyboard.is_untouched());
    let opened = [unsaid.opened(7)];
    let (settings, _) = keyboard.read(&opened);
    assert!(!takes_colours(&settings));
}

#[test]
fn it_is_not_offered_where_the_colour_is_known_or_harm_is() {
    let all = super::super::super::boards::all();
    for board in all {
        let trials = of(board, Plug::Cable);
        // 1151 gets darker with each change; 2299 has no light.
        let never = [1151, 2299].contains(&board.id);
        assert!(!never || trials.is_empty(), "{}", board.id);
        let known = board.may.lights.colours.is_some();
        assert!(
            !known || !trials.contains(&Trial::LightColour),
            "{}",
            board.id
        );
        assert_eq!(of(board, Plug::Receiver).len(), 0);
    }
    let offered = |id| !of(super::super::super::boards::board(id).unwrap(), Plug::Cable).is_empty();
    assert!([4211, 4212, 2268].into_iter().all(offered));
    // Asked all the same, such a keyboard is sent no change.
    let mut keyboard = Keyboard::new(2307);
    let before = Before {
        model: 2307,
        ..Keyboard::new(M1_V5).look().before.unwrap()
    };
    assert_eq!(keyboard.send(&before, Send::Try(7)), Heard::default());
    assert!(keyboard.is_untouched());
}
