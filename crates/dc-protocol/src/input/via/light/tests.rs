//! Changes of the light, with synthetic keyboards that do what the sources say of real ones.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use dc_core::input::{Colour, LightZone};
use proptest::prelude::*;

use super::super::read::{colour, nearest};
use super::super::{MESSAGE, MODEL};
use super::*;
use crate::input::{settings, unstored};

const ZONE: LightZone = LightZone::Keys;

/// A keyboard with one light.
#[derive(Clone)]
struct Board {
    version: u8,
    channel: u8,
    /// Brightness, effect, speed, colour.
    values: [Value; 4],
    /// What is there after the power was off.
    kept: [Value; 4],
    /// The brightness it says after it was told one.
    rounds: fn(u8) -> u8,
    /// It says that it does everything and does nothing.
    deaf: bool,
    /// It does not answer once it was told something.
    mute: bool,
    sent: Vec<Vec<u8>>,
}

impl Board {
    fn new() -> Self {
        let values = [[200, 0], [7, 0], [90, 0], [85, 255]];
        Self {
            version: 13,
            channel: 3,
            values,
            kept: values,
            rounds: |v| v,
            deaf: false,
            mute: false,
            sent: Vec::new(),
        }
    }

    fn backlight() -> Self {
        let mut board = Self::new();
        board.channel = 1;
        board.values = [[255, 0], [0, 0], [0, 0], [0, 0]];
        board.kept = board.values;
        board
    }

    /// One with a light below the keys, an LED matrix, or the only light of a version before 11 (`channel` 0).
    fn other(channel: u8) -> Self {
        let mut board = Self::new();
        board.channel = channel;
        if channel == 0 {
            board.version = 9;
        }
        board
    }

    /// Before version 11: the name is one byte, and the value comes right after it.
    fn respond_as_before_11(&mut self, mut answer: Vec<u8>) -> Vec<u8> {
        let place = usize::from(answer[2] & 0x0F);
        match answer[1] {
            7 | 8 if !(0x80..0x84).contains(&answer[2]) => answer[1] = 0xFF,
            7 if !self.deaf => self.values[place] = [answer[3], answer[4]],
            8 => answer[3..5].copy_from_slice(&self.values[place]),
            9 => self.kept = self.values,
            _ => {}
        }
        answer
    }

    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut answer = sent.to_vec();
        let changes = matches!(sent[1], 7 | 9);
        if changes {
            let end = sent.iter().rposition(|b| *b != 0).unwrap();
            self.sent.push(sent[1..=end].to_vec());
        }
        if self.channel == 0 && matches!(sent[1], 7..=9) {
            return self.respond_as_before_11(answer);
        }
        let known = sent[2] == self.channel;
        match sent[1] {
            1 => answer[3] = self.version,
            7 | 8 if !known => answer[1] = 0xFF,
            7 if !self.deaf => {
                let mut value = [sent[4], sent[5]];
                if sent[3] == 1 {
                    value[0] = (self.rounds)(value[0]);
                }
                self.values[usize::from(sent[3]) - 1] = value;
            }
            8 => answer[4..6].copy_from_slice(&self.values[usize::from(sent[3]) - 1]),
            9 => self.kept = self.values,
            _ => {}
        }
        if self.mute && !self.sent.is_empty() {
            return Vec::new();
        }
        answer
    }

    fn hold(&mut self, mut dialog: Box<dyn Dialog>) -> Box<dyn Dialog> {
        let mut answer = Vec::new();
        let mut exchanges = 0;
        while let Some(next) = dialog.next() {
            exchanges += 1;
            assert!(exchanges < 100, "it never ends");
            if let Some(frame) = next.frame {
                assert_eq!(frame.bytes().len(), MESSAGE + 1);
                answer = self.respond(frame.bytes());
            }
            dialog.answer(&std::mem::take(&mut answer));
        }
        dialog
    }

    fn known(&mut self) -> Settings {
        self.hold(settings::read(&MODEL, 0).unwrap()).settings()
    }

    /// Changes it; what it then says, and whether it took the change.
    fn change(&mut self, setting: &InputSetting) -> (Result<InputSetting, ReadError>, bool) {
        let known = self.known();
        let dialog = settings::change(&MODEL, 0, &known, setting).unwrap();
        let dialog = self.hold(dialog);
        let value = dialog.settings().values.remove(0).1;
        let taken = dialog.taken_as();
        assert!(taken.is_none() || taken == value.clone().ok());
        (value, taken.is_some())
    }

    fn takes(&mut self, setting: &InputSetting) -> bool {
        let known = self.known();
        settings::change(&MODEL, 0, &known, setting).is_some()
    }
}

fn light(effect: LightEffect, colour: Option<Colour>, speed: Option<u8>) -> InputSetting {
    InputSetting::Light(
        ZONE,
        Light {
            effect,
            colour,
            second: None,
            speed,
        },
    )
}

const RED: Colour = Colour { r: 255, g: 0, b: 0 };
const BLUE: Colour = Colour { r: 0, g: 0, b: 255 };

#[test]
fn a_change_is_set_read_and_then_kept_once() {
    let mut board = Board::new();
    let half = InputSetting::Brightness(ZONE, 50);
    assert_eq!(board.change(&half), (Ok(half.clone()), true));
    assert_eq!(board.sent, [vec![7, 3, 1, 127], vec![9, 3]]);
    assert_eq!(board.kept[0], [127, 0]);
    // It is so already: the memory is left alone.
    assert_eq!(board.change(&half), (Ok(half), true));
    assert_eq!(board.sent.len(), 2);
}

#[test]
fn only_what_differs_is_sent() {
    let mut board = Board::new();
    let red = light(LightEffect::Static, Some(RED), None);
    assert_eq!(board.change(&red), (Ok(red), true));
    assert_eq!(
        board.sent,
        [vec![7, 3, 2, 1], vec![7, 3, 4, 0, 255], vec![9, 3]]
    );
    let mut board = Board::new();
    let same = light(LightEffect::Unknown(7), None, Some(20));
    assert!(board.change(&same).1);
    assert_eq!(board.sent, [vec![7, 3, 3, 20], vec![9, 3]]);
    let off = light(LightEffect::Off, None, None);
    assert_eq!(board.change(&off), (Ok(off), true));
    assert_eq!(board.sent[2..], [vec![7, 3, 2], vec![9, 3]]);
}

#[test]
fn a_colour_counts_as_the_keyboard_can_have_it() {
    // It has 256 hues, and none is exactly blue.
    let blue = light(LightEffect::Static, Some(BLUE), None);
    let (value, taken) = Board::new().change(&blue);
    let near = Colour { r: 2, g: 0, b: 255 };
    let near = light(LightEffect::Static, Some(near), None);
    assert_eq!((value, taken), (Ok(near), true));
}

#[test]
fn a_keyboard_that_only_repeats_what_it_is_told_keeps_nothing() {
    let mut board = Board::new();
    board.deaf = true;
    let (value, taken) = board.change(&InputSetting::Brightness(ZONE, 50));
    // 200 of 255.
    assert_eq!(
        (value, taken),
        (Ok(InputSetting::Brightness(ZONE, 79)), false)
    );
    assert_eq!(board.sent, [[7, 3, 1, 127]]);
}

#[test]
fn after_a_change_that_is_not_answered_nothing_is_known() {
    let mut board = Board::new();
    board.mute = true;
    let half = InputSetting::Brightness(ZONE, 50);
    assert_eq!(board.change(&half), (Err(ReadError::NoReply), false));
    // Once, and never again.
    assert_eq!(board.sent, [[7, 3, 1, 127]]);
}

#[test]
fn a_brightness_that_is_rounded_down_counts() {
    // How QMK rounds, with every highest brightness from 100 up: Sora-bluesky/kbd-signal 09a3e26f,
    // `kbd_signal/via.py` L346-L354.
    let rounds: [fn(u8) -> u8; 3] = [|v| round(v, 100), |v| round(v, 180), |v| round(v, 254)];
    for rounds in rounds {
        for percent in (0..=100).step_by(5) {
            let mut board = Board::new();
            board.rounds = rounds;
            let (value, taken) = board.change(&InputSetting::Brightness(ZONE, percent));
            let Ok(InputSetting::Brightness(_, now)) = value else {
                panic!("{value:?}");
            };
            assert!(taken && percent - now <= 2, "{percent} became {now}");
            assert_eq!(now == 0, percent == 0);
        }
    }
}

fn round(value: u8, most: u16) -> u8 {
    let held = u16::from(value) * (most + 1) / 256;
    u8::try_from(held * 255 / most).unwrap()
}

#[test]
fn a_backlight_with_few_steps_counts_when_it_moved_the_right_way() {
    // Three steps: 85, 170 and 255. Synthetic.
    let steps = |v: u8| v / 85 * 85;
    let mut board = Board::backlight();
    board.rounds = steps;
    let (value, taken) = board.change(&InputSetting::Brightness(ZONE, 50));
    assert_eq!(
        (value, taken),
        (Ok(InputSetting::Brightness(ZONE, 34)), true)
    );
    assert_eq!(board.sent, [vec![7, 1, 1, 127], vec![9, 1]]);
    // To 60 percent there is no step up, so it did not do what was asked.
    assert!(!board.change(&InputSetting::Brightness(ZONE, 60)).1);
    // Nor when it went off.
    let (value, taken) = board.change(&InputSetting::Brightness(ZONE, 20));
    assert_eq!(
        (value, taken),
        (Ok(InputSetting::Brightness(ZONE, 0)), false)
    );
}

#[test]
fn a_backlight_is_steady_or_breathes() {
    let mut board = Board::backlight();
    let breathing = light(LightEffect::Breathing, None, None);
    assert_eq!(board.change(&breathing), (Ok(breathing), true));
    assert_eq!(board.sent, [vec![7, 1, 2, 1], vec![9, 1]]);
    let steady = light(LightEffect::Static, None, None);
    assert_eq!(board.change(&steady), (Ok(steady), true));
    assert!(!board.takes(&light(LightEffect::Off, None, None)));
    assert!(!board.takes(&light(LightEffect::Static, Some(BLUE), None)));
}

/// What the app asks for when a person picks an effect or a colour (`with_effect` in `dc-app`): every part that can be
/// chosen and that the effect uses, and no other.
#[test]
fn every_effect_a_keyboard_offers_is_sent_and_confirmed() {
    use LightEffect::{Breathing, Reactive, Static, Unknown};
    let mut seen = 0;
    for board in [Board::new(), Board::backlight()] {
        let known = board.clone().known();
        let offer = known
            .offers
            .iter()
            .find(|o| o.field == InputField::Light(ZONE));
        let Limits::Light {
            effects,
            speeds,
            colours,
            ..
        } = offer.unwrap().limits.clone()
        else {
            panic!("the limits of a light are of another kind");
        };
        assert_eq!(colours, board.channel == 3);
        for effect in effects {
            let uses = colours && matches!(effect, Static | Breathing | Reactive);
            let speed = (speeds > 0 && matches!(effect, Breathing | Reactive)).then_some(speeds);
            let mut all = vec![light(effect, uses.then_some(RED), speed)];
            if colours && matches!(effect, Unknown(_)) {
                // It says a colour and a speed, so the app offers other colours beside them.
                all.push(light(effect, Some(RED), Some(90)));
            }
            for wanted in all {
                assert!(offer.unwrap().takes(&wanted), "{wanted:?}");
                let mut board = board.clone();
                let before = board.values;
                let (value, taken) = board.change(&wanted);
                assert!(taken, "{wanted:?} became {value:?}");
                // The last message keeps it. What is so already is not sent.
                let kept = board.sent.last().is_some_and(|m| *m == [9, board.channel]);
                assert_eq!(kept, board.values != before, "{wanted:?}");
                seen += 1;
            }
        }
        if !colours {
            let red = light(Static, Some(RED), None);
            assert!(!offer.unwrap().takes(&red));
        }
    }
    assert_eq!(seen, 6);
}

#[test]
fn what_the_light_cannot_do_is_not_begun() {
    let mut board = Board::new();
    for wrong in [
        InputSetting::Brightness(ZONE, 101),
        InputSetting::Brightness(ZONE, 51),
        InputSetting::Brightness(LightZone::Whole, 50),
        light(LightEffect::Off, Some(BLUE), None),
        light(LightEffect::Static, None, Some(3)),
        light(LightEffect::Unknown(8), None, None),
        light(LightEffect::Breathing, None, None),
        light(LightEffect::Static, Some(Colour { r: 0, g: 0, b: 0 }), None),
    ] {
        assert!(!board.takes(&wrong), "{wrong:?}");
    }
    let known = board.known();
    let half = InputSetting::Brightness(ZONE, 50);
    // It has other firmware since it was read.
    board.version = 9;
    let dialog = settings::change(&MODEL, 0, &known, &half).unwrap();
    assert_eq!(board.hold(dialog).taken_as(), None);
    assert_eq!(board.sent, Vec::<Vec<u8>>::new());
}

#[test]
fn the_lights_that_were_opened_later_are_set_read_and_kept_once() {
    // The forms of the bytes: `sent.rs` names the sources.
    let below = LightZone::Below;
    let whole = LightZone::Whole;
    let red = |zone| {
        InputSetting::Light(
            zone,
            Light {
                effect: LightEffect::Static,
                colour: Some(RED),
                second: None,
                speed: None,
            },
        )
    };
    let cases: [(u8, InputSetting, Vec<Vec<u8>>); 5] = [
        (
            2,
            InputSetting::Brightness(below, 50),
            vec![vec![7, 2, 1, 127], vec![9, 2]],
        ),
        (
            2,
            red(below),
            vec![vec![7, 2, 2, 1], vec![7, 2, 4, 0, 255], vec![9, 2]],
        ),
        (
            5,
            InputSetting::Brightness(ZONE, 50),
            vec![vec![7, 5, 1, 127], vec![9, 5]],
        ),
        (
            0,
            InputSetting::Brightness(whole, 50),
            vec![vec![7, 0x80, 127], vec![9]],
        ),
        (
            0,
            red(whole),
            vec![vec![7, 0x81, 1], vec![7, 0x83, 0, 255], vec![9]],
        ),
    ];
    for (channel, setting, sent) in cases {
        let mut board = Board::other(channel);
        let untried = if channel == 2 { 0 } else { 2 };
        assert_eq!(board.known().not_tried.len(), untried);
        assert_eq!(board.change(&setting), (Ok(setting.clone()), true));
        assert_eq!(board.sent, sent);
        assert_eq!(board.kept, board.values);
        // It is so already.
        assert!(board.change(&setting).1);
        assert_eq!(board.sent.len(), sent.len());
    }
}

#[test]
fn a_change_that_became_something_else_is_put_back_and_never_kept() {
    let half = InputSetting::Brightness(LightZone::Below, 50);
    let mut board = Board::other(2);
    let before = board.values;
    board.rounds = |v| if v == 127 { 9 } else { v };
    let (value, taken) = board.change(&half);
    assert_eq!(
        (value, taken),
        (Ok(InputSetting::Brightness(LightZone::Below, 79)), false)
    );
    assert_eq!(board.sent, [[7, 2, 1, 127], [7, 2, 1, 200]]);
    assert_eq!((board.values, board.kept), (before, before));
    // One that ignored it is not told anything more.
    let mut board = Board::other(2);
    board.deaf = true;
    assert!(!board.change(&half).1);
    assert_eq!(board.sent, [[7, 2, 1, 127]]);
}

#[test]
fn an_led_matrix_has_no_colour_and_no_named_effects() {
    let mut board = Board::other(5);
    assert!(!board.takes(&light(LightEffect::Off, None, None)));
    assert!(!board.takes(&light(LightEffect::Static, None, None)));
    assert!(!board.takes(&light(LightEffect::Unknown(7), Some(RED), None)));
    let faster = light(LightEffect::Unknown(7), None, Some(200));
    assert_eq!(board.change(&faster), (Ok(faster), true));
    assert_eq!(board.sent, [vec![7, 5, 3, 200], vec![9, 5]]);
}

#[test]
fn before_version_11_off_cannot_be_chosen_and_there_are_four_speeds() {
    let whole = |effect, speed| {
        InputSetting::Light(
            LightZone::Whole,
            Light {
                effect,
                colour: None,
                second: None,
                speed,
            },
        )
    };
    let mut board = Board::other(0);
    assert!(!board.takes(&whole(LightEffect::Off, None)));
    assert!(board.takes(&whole(LightEffect::Unknown(7), Some(3))));
    assert!(!board.takes(&whole(LightEffect::Unknown(7), Some(4))));
}

#[test]
fn a_light_is_only_changed_in_the_form_of_its_version() {
    // Version 11 has no LED matrix yet.
    for (channel, other) in [(0, 13), (2, 9), (5, 10), (5, 11)] {
        let mut board = Board::other(channel);
        let known = board.known();
        let zone = known.offers[0].field;
        let InputField::Brightness(zone) = zone else {
            panic!("{zone:?}");
        };
        board.version = other;
        let half = InputSetting::Brightness(zone, 50);
        let dialog = settings::change(&MODEL, 0, &known, &half).unwrap();
        assert_eq!(board.hold(dialog).taken_as(), None);
        assert_eq!(board.sent, Vec::<Vec<u8>>::new());
    }
}

proptest! {
    #[test]
    fn a_colour_keeps_its_hue(hue: u8, saturation in 40_u8..) {
        // What is shown is close to what is chosen again from it.
        let [h, s] = hue_and_saturation(colour(hue, saturation)).unwrap();
        let apart = h.wrapping_sub(hue).min(hue.wrapping_sub(h));
        prop_assert!(apart <= 3 && s.abs_diff(saturation) <= 1, "{hue} {saturation}: {h} {s}");
    }

    #[test]
    fn every_colour_but_black_can_be_asked_for(r: u8, g: u8, b: u8) {
        let bytes = hue_and_saturation(Colour { r, g, b });
        prop_assert_eq!(bytes.is_none(), (r, g, b) == (0, 0, 0));
    }

    #[test]
    fn any_answers_end_and_never_panic(
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..40), 64)
    ) {
        let known = Board::new().known();
        let mut dialog = Change::new(&known, &InputSetting::Brightness(ZONE, 50)).unwrap();
        for answer in answers.iter().cycle().take(200) {
            if dialog.next().is_some() {
                dialog.answer(answer);
            }
        }
        prop_assert_eq!(dialog.next(), None);
        prop_assert_eq!(dialog.taken_as(), None);
    }
}

#[test]
fn a_colour_that_was_read_goes_back_to_the_same_one_or_a_hair_beside() {
    // The hue of a faint colour has fewer steps than its red, green and blue.
    for hue in 0..=255 {
        for saturation in 0..=255 {
            let shown = colour(hue, saturation);
            let again = nearest(shown).unwrap();
            let beside = [
                shown.r.abs_diff(again.r),
                shown.g.abs_diff(again.g),
                shown.b.abs_diff(again.b),
            ];
            assert!(
                beside.iter().all(|d| *d <= 3),
                "{hue} {saturation} {beside:?}"
            );
        }
    }
    assert_eq!(nearest(Colour { r: 0, g: 0, b: 0 }), None);
}

/// A change of a game: what was sent for it.
fn for_now(board: &mut Board, setting: &InputSetting) -> (Result<InputSetting, ReadError>, bool) {
    let known = board.known();
    let dialog = unstored::change(&MODEL, 0, &known, setting).unwrap();
    let dialog = board.hold(dialog);
    let value = dialog.settings().values.remove(0).1;
    (value, dialog.taken_as().is_some())
}

#[test]
fn a_change_that_is_gone_with_the_power_never_sends_what_keeps_it() {
    // The last versions, and the only light of a version before 11.
    for (channel, zone) in [(3, ZONE), (2, LightZone::Below), (0, LightZone::Whole)] {
        let mut board = Board::other(channel);
        let kept = board.kept;
        let half = InputSetting::Brightness(zone, 50);
        assert_eq!(for_now(&mut board, &half), (Ok(half.clone()), true));
        let one = Light {
            effect: LightEffect::Static,
            colour: Some(RED),
            second: None,
            speed: None,
        };
        let red = InputSetting::Light(zone, one);
        assert_eq!(for_now(&mut board, &red), (Ok(red.clone()), true));
        // Three writes or more, all of them `07`.
        assert!(board.sent.len() >= 3);
        assert!(board.sent.iter().all(|sent| sent[0] == 7), "{channel}");
        assert_eq!(board.kept, kept);
        // By hand it is kept, as before.
        assert!(board.change(&InputSetting::Brightness(zone, 20)).1);
        assert_eq!(board.sent.last().unwrap()[0], 9);
    }
}

#[test]
fn the_command_that_keeps_a_light_ends_a_change_that_must_not_be_kept() {
    let mut board = Board::new();
    let known = board.known();
    let half = InputSetting::Brightness(ZONE, 50);
    let usual = settings::change(&MODEL, 0, &known, &half).unwrap();
    let dialog = board.hold(unstored::checked(usual));
    assert_eq!(board.sent, [[7, 3, 1, 127]]);
    // What it has now is not known, and it does not count as done.
    assert_eq!(dialog.settings().values[0].1, Err(ReadError::NotReadYet));
    assert_eq!(dialog.taken_as(), None);
}
