//! Against a mouse made up here, laid out as the sources of each command say. No real mouse was asked.

use dc_core::ReadError;

use super::*;
use crate::input::razer::settings_tests::{Mood, Mouse, model, talk};
use crate::input::settings::{Settings, change, read};
use crate::input::trial;

const PHANTOM_GREEN: u16 = 0x00D6;
const NAGA: u16 = 0x00A7;
const NOTHING: [u16; 0] = [];

/// One whose logo shines white at full brightness.
fn mouse(mood: Mood, used: u8) -> Mouse {
    let mut mouse = Mouse::new(mood, used);
    for profile in 0..=5 {
        let mut put = |id, a| mouse.says.insert((id, profile, 4), a);
        put(wire::BRIGHTNESS, vec![profile, 4, 0xFF]);
        put(
            wire::LIGHT,
            vec![0, 4, 1, 0, 0, 1, 0xFF, 0xFF, 0xFF, 9, 9, 9],
        );
    }
    mouse
}

fn run(mut talk: Box<dyn Talk>, mouse: &mut Mouse) -> Heard {
    let mut last = Vec::new();
    for _ in 0..200 {
        let Some(next) = talk.next() else {
            return talk.heard();
        };
        if let Some(frame) = next.frame {
            last = mouse.reply(frame.bytes());
        }
        talk.answer(&last);
    }
    panic!("it never ends");
}

pub(super) fn look_at(product: u16, trial: Trial, mouse: &mut Mouse) -> Heard {
    run(trial::look(model(product), 0, trial).unwrap(), mouse)
}

pub(super) fn send_to(product: u16, before: &Before, what: Send, mouse: &mut Mouse) -> Heard {
    run(trial::send(model(product), 0, before, what).unwrap(), mouse)
}

pub(super) fn changes(mouse: &Mouse) -> Vec<u16> {
    mouse
        .got
        .iter()
        .copied()
        .filter(|id| id & 0x80 == 0)
        .collect()
}

fn opened(product: u16, trial: Trial) -> Opened {
    let mut mouse = mouse(Mood::Well, 1);
    look_at(product, trial, &mut mouse)
        .before
        .unwrap()
        .opened(1)
}

pub(super) fn settings(
    product: u16,
    opened: &[Opened],
    mouse: &mut Mouse,
) -> (Settings, Vec<Trial>) {
    let mut dialog = read(model(product), 0).unwrap();
    dialog.open(opened);
    let trials = dialog.trials();
    (talk(dialog, mouse), trials)
}

pub(super) fn has(settings: &Settings, field: InputField) -> bool {
    settings.offers.iter().any(|o| o.field == field)
}

#[test]
fn the_logo_goes_dark_and_back_and_its_colour_too() {
    for (trial, command) in [
        (Trial::LogoBrightness, wire::SET_BRIGHTNESS),
        (Trial::LogoLight, wire::SET_LIGHT),
    ] {
        let mut mouse = mouse(Mood::Well, 1);
        let old = mouse.says.clone();
        let seen = look_at(PHANTOM_GREEN, trial, &mut mouse);
        assert_eq!((seen.sent, changes(&mouse)), (None, vec![]));
        let before = seen.before.unwrap();
        assert_eq!((before.model, before.firmware), (0x00D6, 0x0253));
        let tried = send_to(PHANTOM_GREEN, &before, Send::Try(1), &mut mouse);
        assert!(tried.has_it && tried.sent.is_some());
        assert_eq!(changes(&mouse), [command]);
        assert_ne!(mouse.says, old);
        let back = send_to(PHANTOM_GREEN, &before, Send::Back, &mut mouse);
        assert!(back.has_it);
        assert_eq!(changes(&mouse), [command, command]);
        let now = look_at(PHANTOM_GREEN, trial, &mut mouse);
        assert_eq!(now.before.unwrap(), before);
    }
}

// A brightness is kept in percent. Of the 256 bytes a mouse can say, 101 are the byte of a percentage; with any other nothing is tried,
// because its neighbour would come back.
#[test]
fn every_brightness_that_is_tried_comes_back_as_the_same_byte() {
    let mut tried = 0;
    for raw in 0..=0xFF_u8 {
        let mut mouse = mouse(Mood::Well, 1);
        for profile in 0..=5 {
            let says = vec![profile, 4, raw];
            mouse.says.insert((wire::BRIGHTNESS, profile, 4), says);
        }
        let byte = |mouse: &Mouse| mouse.says[&(wire::BRIGHTNESS, 1, 4)][2];
        let Some(before) = look_at(PHANTOM_GREEN, Trial::LogoBrightness, &mut mouse).before else {
            continue;
        };
        tried += 1;
        let sent = send_to(PHANTOM_GREEN, &before, Send::Try(1), &mut mouse);
        assert!(sent.has_it && byte(&mouse) != raw, "{raw}");
        let back = send_to(PHANTOM_GREEN, &before, Send::Back, &mut mouse);
        assert!(back.has_it && byte(&mouse) == raw, "{raw}");
    }
    assert_eq!(tried, 101);
}

#[test]
fn the_old_value_can_be_said_in_words() {
    let old = |product, trial| {
        let mut mouse = mouse(Mood::Well, 1);
        let before = look_at(product, trial, &mut mouse).before.unwrap();
        before.setting().unwrap()
    };
    let bright = InputSetting::Brightness(Logo, 100);
    assert_eq!(old(PHANTOM_GREEN, Trial::LogoBrightness), bright);
    let InputSetting::Light(Logo, light) = old(PHANTOM_GREEN, Trial::LogoLight) else {
        panic!("not a light");
    };
    let white = Colour {
        r: 0xFF,
        g: 0xFF,
        b: 0xFF,
    };
    assert_eq!(
        (light.effect, light.colour),
        (LightEffect::Static, Some(white))
    );
    assert_eq!(old(NAGA, Trial::Profile), InputSetting::Profile(0));
}

#[test]
fn the_next_profile_is_used_and_the_old_one_comes_back() {
    for (used, all, next) in [
        (1, vec![1, 3], 3),
        (3, vec![1, 3], 1),
        (2, vec![1, 2, 5], 5),
    ] {
        let mut mouse = mouse(Mood::Well, used);
        mouse.has = all;
        let before = look_at(NAGA, Trial::Profile, &mut mouse).before.unwrap();
        let tried = send_to(NAGA, &before, Send::Try(1), &mut mouse);
        assert!(tried.has_it);
        assert_eq!(mouse.used, next);
        assert!(send_to(NAGA, &before, Send::Back, &mut mouse).has_it);
        assert_eq!(mouse.used, used);
        assert_eq!(changes(&mouse), [wire::SET_PROFILE; 2]);
    }
}

#[test]
fn nothing_is_sent_where_nobody_could_see_it_or_nothing_could_go_back() {
    let refused = |product, trial, mouse: &mut Mouse| {
        let seen = look_at(product, trial, mouse);
        if let Some(before) = &seen.before {
            let sent = send_to(product, before, Send::Try(1), mouse).sent;
            assert_eq!(sent, None);
        }
        assert_eq!(changes(mouse), NOTHING);
        (seen.before.is_some(), seen.refused)
    };
    // The logo is dark, or switched off.
    let mut dark = mouse(Mood::Well, 1);
    dark.says.insert((wire::BRIGHTNESS, 1, 4), vec![1, 4, 0]);
    let end = refused(PHANTOM_GREEN, Trial::LogoLight, &mut dark);
    assert_eq!(end, (true, Some(NotSent::Unseen)));
    let mut off = mouse(Mood::Well, 1);
    off.says.insert((wire::LIGHT, 1, 4), vec![0, 4, 0]);
    let end = refused(PHANTOM_GREEN, Trial::LogoBrightness, &mut off);
    assert_eq!(end, (true, Some(NotSent::Unseen)));
    // An effect that could not be put back.
    let mut wave = mouse(Mood::Well, 1);
    wave.says
        .insert((wire::LIGHT, 1, 4), vec![0, 4, 4, 1, 0x28]);
    let end = refused(PHANTOM_GREEN, Trial::LogoLight, &mut wave);
    assert_eq!(end, (false, None));
    // Another stored profile than the first.
    let end = refused(PHANTOM_GREEN, Trial::LogoLight, &mut mouse(Mood::Well, 2));
    assert_eq!(end, (false, Some(NotSent::NotInThisProfile)));
    // One profile, and one that is not on its own list.
    let mut one = mouse(Mood::Well, 1);
    one.has = vec![1];
    let end = refused(NAGA, Trial::Profile, &mut one);
    assert_eq!(end, (true, Some(NotSent::OnlyOne)));
    let mut odd = mouse(Mood::Well, 4);
    odd.has = vec![1, 2];
    assert_eq!(refused(NAGA, Trial::Profile, &mut odd), (false, None));
    for mood in [Mood::Silent, Mood::Asleep] {
        let end = refused(NAGA, Trial::Profile, &mut mouse(mood, 1));
        assert_eq!(end, (false, None));
    }
    // No firmware: nobody could say later what it was opened for.
    let mut nameless = mouse(Mood::Well, 1);
    nameless.says.insert((wire::FIRMWARE, 0, 0), vec![0, 0]);
    let end = refused(NAGA, Trial::Profile, &mut nameless);
    assert_eq!(end, (false, None));
}

#[test]
fn only_what_the_mouse_says_counts() {
    for (mood, has_it) in [
        (Mood::Forgetful, false),
        (Mood::Stubborn, false),
        // Someone pressed its profile button: what it does now is of another profile.
        (Mood::Slow, true),
    ] {
        let mut well = mouse(Mood::Well, 1);
        let before = look_at(PHANTOM_GREEN, Trial::LogoLight, &mut well).before;
        let mut mouse = mouse(mood, 1);
        let before = before.unwrap();
        let tried = send_to(PHANTOM_GREEN, &before, Send::Try(1), &mut mouse);
        assert_eq!(tried.has_it, has_it, "{mood:?}");
        assert_eq!(changes(&mouse), [wire::SET_LIGHT], "sent once");
    }
}

#[test]
fn another_mouse_firmware_or_value_gets_nothing() {
    let mut mouse = mouse(Mood::Well, 1);
    let before = look_at(NAGA, Trial::Profile, &mut mouse).before.unwrap();
    let mut end = |change: fn(&mut Before), what| {
        let mut other = before.clone();
        change(&mut other);
        let heard = send_to(NAGA, &other, what, &mut mouse);
        assert_eq!(heard.sent, None);
        heard.refused
    };
    for what in [Send::Try(1), Send::Back] {
        assert_eq!(end(|b| b.model = 1, what), Some(NotSent::AnotherDevice));
        let newer = end(|b| b.firmware = 0x0254, what);
        assert_eq!(newer, Some(NotSent::AnotherDevice));
    }
    let changed = end(|b| b.old = vec![2], Send::Try(1));
    assert_eq!(changed, Some(NotSent::Changed));
    // Only these models.
    let v3_pro = model(0x00AA);
    assert!(trial::look(v3_pro, 0, Trial::LogoLight).is_none());
    assert!(trial::look(model(NAGA), 0, Trial::LogoLight).is_none());
    assert!(trial::look(model(NAGA), 0, Trial::LightColour).is_none());
}

#[test]
fn a_yes_opens_the_setting_for_this_firmware_only() {
    for (product, trial, field) in [
        (PHANTOM_GREEN, Trial::LogoLight, LightOf(Logo)),
        (PHANTOM_GREEN, Trial::LogoBrightness, Brightness(Logo)),
        (NAGA, Trial::Profile, InputField::Profile),
    ] {
        let yes = opened(product, trial);
        let (closed, can) = settings(product, &[], &mut mouse(Mood::Well, 1));
        assert!(!has(&closed, field) && can.contains(&trial));
        let (open, _) = settings(
            product,
            std::slice::from_ref(&yes),
            &mut mouse(Mood::Well, 1),
        );
        let offer = open.offers.iter().find(|o| o.field == field).unwrap();
        assert_eq!(offer.read_only, None);
        assert!(open.values.iter().any(|v| v.0 == field && v.1.is_ok()));
        // Everything else is as it was.
        assert_eq!(open.offers.len(), closed.offers.len() + 1);
        let mut newer = mouse(Mood::Well, 1);
        newer.says.insert((wire::FIRMWARE, 0, 0), vec![2, 0x54]);
        let (other, _) = settings(product, std::slice::from_ref(&yes), &mut newer);
        assert!(!has(&other, field));
        assert_eq!(other.offers, closed.offers);
    }
    let both = [
        opened(PHANTOM_GREEN, Trial::LogoLight),
        opened(PHANTOM_GREEN, Trial::LogoBrightness),
    ];
    let (open, _) = settings(PHANTOM_GREEN, &both, &mut mouse(Mood::Well, 1));
    assert!(has(&open, LightOf(Logo)) && has(&open, Brightness(Logo)));
}

#[test]
fn an_opened_setting_can_be_changed_and_no_other_way() {
    let yes = opened(NAGA, Trial::Profile);
    let known = settings(NAGA, std::slice::from_ref(&yes), &mut mouse(Mood::Well, 1)).0;
    let second = InputSetting::Profile(1);
    let ask = |opened: &[Opened], mouse: &mut Mouse| {
        let mut dialog = change(model(NAGA), 0, &known, &second).unwrap();
        dialog.open(opened);
        talk(dialog, mouse)
    };
    let mut open = mouse(Mood::Well, 1);
    let said = ask(std::slice::from_ref(&yes), &mut open);
    assert_eq!(said.values, [(InputField::Profile, Ok(second.clone()))]);
    assert_eq!(open.used, 2);
    // Not opened, or for another firmware.
    let mut newer = mouse(Mood::Well, 1);
    newer.says.insert((wire::FIRMWARE, 0, 0), vec![3, 0]);
    for (opened, mut mouse) in [(vec![], mouse(Mood::Well, 1)), (vec![yes], newer)] {
        let said = ask(&opened, &mut mouse);
        assert_eq!(changes(&mouse), NOTHING);
        let nothing = Err(ReadError::NotReadYet);
        assert_eq!(said.values, [(InputField::Profile, nothing)]);
        assert_eq!(said.offers[0].read_only.as_deref(), Some(NOT_OPEN));
    }
}

#[test]
fn what_a_model_has_after_a_trial_is_what_it_had_and_what_was_tried() {
    for (trials, open) in WITH {
        for product in open.products {
            let plain = has::of(*product).unwrap();
            assert_eq!(plain.products, open.products);
            let new: Vec<_> = trials
                .iter()
                .map(|t| match t {
                    Trial::LogoBrightness => Brightness(Logo),
                    Trial::LogoLight => LightOf(Logo),
                    Trial::Profile => InputField::Profile,
                    Trial::KeyboardProfile | Trial::Value(_) => panic!("on the other list"),
                    Trial::LightColour
                    | Trial::SideLight
                    | Trial::LastWins
                    | Trial::TapHold
                    | Trial::LetGo
                    | Trial::Top => {
                        panic!("not of this maker")
                    }
                })
                .collect();
            let old = plain.fields();
            assert!(new.iter().all(|f| !old.contains(f)));
            let mut both = [old.clone(), new].concat();
            both.sort_unstable();
            assert_eq!(open.fields(), both);
            for field in old {
                assert_eq!(
                    plain.offer(field, Some(FIRST)),
                    open.offer(field, Some(FIRST))
                );
                assert_eq!(plain.is_untried(field), open.is_untried(field));
            }
        }
    }
}
