//! What each model offers, and those without a battery.

use dc_core::input::{InputField, InputSetting, LightEffect, LightZone};

use super::offers::{Polling, Profiles};
use super::settings::{self as wire, Command};
use super::settings_tests::{Mood, Mouse, V3_PRO, known, light, model, refused, set};
use super::*;
use crate::input::settings::{Settings, change, read as read_settings};
use crate::input::{find, models};

/// What `product` offers to change.
fn changeable(product: u16) -> Vec<InputField> {
    let offers = known(product).offers;
    offers
        .into_iter()
        .filter(|o| o.read_only.is_none())
        .map(|o| o.field)
        .collect()
}

#[test]
fn every_model_reads_and_takes_only_what_it_offers() {
    let mut with = 0;
    for model in models()
        .filter(|m| m.vendor == VENDOR)
        .filter(|m| read_settings(m, 0).is_some())
    {
        with += 1;
        let product = model.product;
        let said = known(product);
        assert_eq!(said.offers.len(), said.values.len(), "{product:04X}");
        for ((_, value), offer) in said.values.iter().zip(&said.offers) {
            let value = value.as_ref().unwrap();
            assert_eq!(value.field(), offer.field, "{product:04X}");
            // The made-up mouse is at 1600, which is too high for some.
            let started = change(model, 0, &said, value).is_some();
            assert_eq!(started, offer.takes(value), "{product:04X} {value:?}");
            if started {
                let mut mouse = Mouse::new(Mood::Well, 1);
                assert_eq!(set(product, value, &mut mouse).0, Ok(value.clone()));
            }
        }
    }
    assert_eq!(with, has::all().map(|h| h.products.len()).sum::<usize>());
}

#[test]
fn no_model_is_described_twice_or_offers_a_setting_twice() {
    let mut ids: Vec<u16> = has::all().flat_map(|h| h.products).copied().collect();
    let all = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), all);
    for model in has::all() {
        assert!(find(VENDOR, model.products[0]).is_some());
        let mut fields = model.fields();
        let all = fields.len();
        fields.dedup();
        assert!(all > 0 && fields.len() == all, "{:04X?}", model.products);
    }
}

#[test]
fn a_model_without_evidence_offers_nothing() {
    // Viper V2 Pro, HyperPolling dongle, DeathStalker V2 Pro.
    for product in [0x00A5, 0x00B3, 0x0290] {
        assert!(read_settings(model(product), 0).is_none(), "{product:04X}");
    }
}

#[test]
fn one_without_a_battery_is_only_asked_whether_it_is_there() {
    for model in wired::MODELS {
        let mut talk = Battery::new(model);
        let asked = talk.next().unwrap().frame.unwrap();
        assert_ne!(asked.bytes()[ID] & 0x80, 0);
        talk.answer(&Mouse::new(Mood::Well, 1).reply(asked.bytes()));
        assert_eq!(talk.next(), None, "{}", model.name);
        let found = talk.found().remove(0);
        assert_eq!((found.presence, found.percent), (Presence::On, None));
        assert!(!has_battery(model) && read_settings(model, 0).is_some());
    }
    assert!(has_battery(model(V3_PRO)));
}

#[test]
fn a_fast_mouse_gets_its_rate_twice_and_is_asked_with_the_newer_question() {
    let mut mouse = Mouse::new(Mood::Well, 1);
    let rate = InputSetting::PollingRate(4000);
    assert_eq!(set(0x0091, &rate, &mut mouse).0, Ok(rate.clone()));
    let expected = [
        wire::SET_HIGH_POLLING,
        wire::SET_HIGH_POLLING,
        wire::HIGH_POLLING,
    ];
    assert_eq!(mouse.got, expected);
    // Nothing more goes to one that sleeps.
    let mut mouse = Mouse::new(Mood::Asleep, 1);
    set(0x0091, &rate, &mut mouse).0.unwrap_err();
    let writes = mouse.got.iter().filter(|id| *id & 0x80 == 0).count();
    assert_eq!(writes, 1);
    // The older ones do not take it.
    assert!(change(model(V3_PRO), 0, &known(V3_PRO), &rate).is_none());
    refused(0x0040, 2, &[2, 8]);
    refused(0x0040, 2, &[0, 3]);
}

// derived-doc: immortalbob/razer-peripherals-protocol 5813fa91, razer-huntsman-v2.md, section 4.6, read 2026-12-23:
// what the maker's app sent to a Huntsman V2 for 8000 and 1000 Hz.
#[test]
fn the_newer_rates_are_the_ones_of_the_makers_app() {
    for (rate, code) in [(8000, 1), (1000, 8)] {
        let setting = InputSetting::PollingRate(rate);
        let sent = wire::set(Polling::High, &setting, 1).unwrap();
        assert_eq!(sent[1], Command::new(0x0040, 2, vec![1, code]));
    }
}

#[test]
fn a_rate_that_is_kept_per_profile_is_not_written_to_another() {
    let rate = InputSetting::PollingRate(500);
    let mut mouse = Mouse::new(Mood::Well, 1);
    assert_eq!(set(0x00EA, &rate, &mut mouse).0, Ok(rate.clone()));
    let mut mouse = Mouse::new(Mood::Well, 2);
    let (value, offer) = set(0x00EA, &rate, &mut mouse);
    assert_eq!(value, Ok(InputSetting::PollingRate(1000)));
    assert!(offer.read_only.is_some());
    refused(0x000E, 2, &[2, 1]);
}

/// Reads `product` while the mouse answers `id` with `status`.
fn read_with(product: u16, id: u16, status: u8) -> Settings {
    let mut mouse = Mouse::new(Mood::Well, 1);
    let mut dialog = read_settings(model(product), 0).unwrap();
    while let Some(next) = dialog.next() {
        let frame = next.frame.unwrap();
        let mut said = mouse.reply(frame.bytes());
        if frame.bytes()[CLASS..=ID] == id.to_be_bytes() {
            said[STATUS] = status;
        }
        dialog.answer(&said);
    }
    dialog.settings()
}

#[test]
fn one_that_does_not_know_profiles_has_one_and_one_that_refuses_is_not_guessed() {
    assert_eq!(has::of(0x0084).unwrap().profiles, Profiles::Perhaps);
    let free = |s: &Settings| s.offers.iter().filter(|o| o.read_only.is_none()).count();
    let unknown = read_with(0x0084, wire::PROFILE, 5);
    assert_eq!(free(&unknown), unknown.offers.len());
    // Only the polling rate is not kept per profile.
    assert_eq!(free(&read_with(0x0084, wire::PROFILE, 3)), 1);
    // One that is known to have several is never taken for one with a single profile.
    assert_eq!(free(&read_with(0x00CB, wire::PROFILE, 5)), 1);
}

#[test]
fn a_setting_that_cannot_be_read_cannot_be_changed() {
    let said = read_with(0x022A, wire::LIGHT, 3);
    let field = InputField::Light(LightZone::Keys);
    let offer = said.offers.iter().find(|o| o.field == field).unwrap();
    assert!(offer.read_only.is_some());
    let off = InputSetting::Light(LightZone::Keys, light(LightEffect::Off, None));
    assert!(change(model(0x022A), 0, &said, &off).is_none());
}

#[test]
fn each_command_carries_the_id_its_model_answers() {
    let mut dialog = read_settings(model(0x0099), 0).unwrap();
    let mut mouse = Mouse::new(Mood::Well, 1);
    let mut stages = 0;
    while let Some(next) = dialog.next() {
        let frame = next.frame.unwrap();
        let id = frame.bytes()[TRANSACTION];
        if frame.bytes()[CLASS..=ID] == wire::STAGES.to_be_bytes() {
            stages += 1;
            assert_eq!(id, 0xFF);
        } else {
            assert_eq!(id, 0x1F);
        }
        dialog.answer(&mouse.reply(frame.bytes()));
    }
    assert_eq!(stages, 1);
}

#[test]
fn the_models_have_what_their_evidence_shows() {
    let light = |z| [InputField::Light(z), InputField::Brightness(z)];
    let keys = light(LightZone::Keys);
    assert_eq!(changeable(0x0257), keys);
    assert_eq!(changeable(0x0296), keys[1..]);
    let v3 = changeable(0x0099);
    assert!(!v3.contains(&InputField::SleepAfter) && v3.contains(&InputField::Wheel));
    assert!(!changeable(0x00C1).contains(&InputField::PollingRate));
    // A light that stays dark after 0.
    let zero = InputSetting::Brightness(LightZone::Logo, 0);
    assert!(change(model(0x00D4), 0, &known(0x00D4), &zero).is_none());
}
