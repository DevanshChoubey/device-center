//! What each model offers, and those without a battery.

use dc_core::input::{Dpi, InputField, InputSetting, LightEffect, LightZone, Limits};

use super::offers::{Polling, Profiles};
use super::settings::{self as wire, Command};
use super::settings_tests::{Mood, Mouse, V3_PRO, known, light, model, refused, set};
use super::*;
use crate::input::settings::{Dialog, Settings, change, read as read_settings};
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
    for model in models().filter(|m| m.family == Family::Razer && read_settings(m, 0).is_some()) {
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
    // Mamba 2012, Naga Epic Chroma, HyperPolling dongle.
    for product in [0x0024, 0x003E, 0x00B3] {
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
        let sent = wire::set(Polling::High, &setting, 1, 1).unwrap();
        assert_eq!(sent[1], Command::new(0x0040, 2, vec![1, code]));
    }
}

// derived-doc: gh123man/OpenSnek 9fc182b, docs/research/BASILISK_V4_HYPERSPEED_USB.md L29-L30: the brightness is set
// with light 00 and read with 0A, as is the effect; a question for 00 is refused.
#[test]
fn one_mouse_alone_is_lit_by_the_number_0() {
    let bytes = |id, length, a: &[u8]| report(0x1F, &Command::new(id, length, a.to_vec()));
    let dim = bytes(wire::SET_BRIGHTNESS, 3, &[1, 0, 84]);
    for product in [0x00EA, 0x00EB] {
        let strip = InputSetting::Brightness(LightZone::Strip, 33);
        let mut mouse = Mouse::new(Mood::Well, 1);
        assert_eq!(set(product, &strip, &mut mouse).0, Ok(strip));
        assert_eq!(
            Frame::razer_light(product, dim.clone()).unwrap().bytes(),
            dim
        );
        for wrong in [
            bytes(wire::SET_BRIGHTNESS, 3, &[1, 0x0A, 84]),
            bytes(wire::SET_BRIGHTNESS, 3, &[1, 0, 85]),
            bytes(wire::SET_BRIGHTNESS, 3, &[0, 0, 84]),
            bytes(wire::BRIGHTNESS, 3, &[1, 0]),
            bytes(wire::SET_LIGHT, 6, &[1, 0, 4, 1, 0x28]),
            bytes(wire::SET_DPI, 7, &[1, 0, 100, 0, 100]),
            dim[..89].to_vec(),
        ] {
            assert!(
                Frame::razer_light(product, wrong.clone()).is_err(),
                "{wrong:02X?}"
            );
        }
    }
    for product in 0..=u16::MAX {
        let taken = Frame::razer_light(product, dim.clone()).is_ok();
        assert_eq!(taken, [0x00EA, 0x00EB].contains(&product), "{product:04X}");
    }
    assert!(Frame::new(Family::Razer, dim).is_err());
}

// derived-doc: openrazer d2ef6275, driver/razermouse_driver.c L2258-L2272 and L2336-L2349 (`00:40`, first with 0 and
// then with 1), daemon/openrazer_daemon/hardware/mouse.py L1444 and L2046 (the rates); rztray 6518c4d,
// crates/rzproto/src/catalog/gen/mice.rs L1872 and L2544 (`Hyper40`, the same rates).
#[test]
fn the_rate_of_the_later_wireless_mice_has_the_newer_command() {
    for product in [0x009F, 0x00BE, 0x00BF] {
        let rate = InputSetting::PollingRate(8000);
        let mut mouse = Mouse::new(Mood::Well, 1);
        assert_eq!(set(product, &rate, &mut mouse).0, Ok(rate.clone()));
        assert!(!mouse.got.contains(&wire::SET_POLLING));
        // 250 Hz is in neither list.
        let quarter = InputSetting::PollingRate(250);
        assert!(change(model(product), 0, &known(product), &quarter).is_none());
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
    let dialog = read_settings(model(product), 0).unwrap();
    drive(dialog, &mut Mouse::new(Mood::Well, 1), id, status)
}

/// Runs `dialog` with `mouse`, which answers `id` with `status`.
fn drive(mut dialog: Box<dyn Dialog>, mouse: &mut Mouse, id: u16, status: u8) -> Settings {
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

// derived-doc: MatthewSaintBull/freenapse 2957716, FEATURES.md line 355: a Viper V3 Pro, which holds one
// profile, answers the question for it with a failure.
#[test]
fn one_that_has_a_single_profile_may_refuse_the_question() {
    assert_eq!(has::of(0x00C1).unwrap().profiles, Profiles::Single);
    for status in [3, 5] {
        let said = read_with(0x00C1, wire::PROFILE, status);
        assert!(said.offers.iter().all(|o| o.read_only.is_none()));
    }
    // The change goes to that profile, and is read back from there.
    let faster = InputSetting::Dpi(Dpi { x: 800, y: 800 });
    let mut mouse = Mouse::new(Mood::Well, 1);
    let dialog = change(model(0x00C1), 0, &known(0x00C1), &faster).unwrap();
    let after = drive(dialog, &mut mouse, wire::PROFILE, 3);
    assert_eq!(after.values, [(InputField::Dpi, Ok(faster))]);
    assert_eq!(
        mouse.got.iter().filter(|id| **id == wire::SET_DPI).count(),
        1
    );
    // What it does answer counts.
    let mut mouse = Mouse::new(Mood::Well, 2);
    let (_, offer) = set(
        0x00C1,
        &InputSetting::Dpi(Dpi { x: 800, y: 800 }),
        &mut mouse,
    );
    assert!(offer.read_only.is_some());
    assert!(mouse.got.iter().all(|id| *id != wire::SET_DPI));
}

#[test]
fn what_nobody_was_seen_to_change_here_is_marked() {
    use InputField::{Dpi, DpiStages, PollingRate, SleepAfter};
    assert_eq!(known(0x00B8).not_tried, [DpiStages]);
    assert_eq!(known(0x00A5).not_tried, [Dpi, SleepAfter]);
    assert_eq!(known(V3_PRO).not_tried, []);
    // One colour was seen on many keyboards, but a wave or the light when pressed on few, and the other way or two colours on one.
    let late = [LightEffect::BreathingTwo, LightEffect::WaveBack];
    let and = |first: &[LightEffect]| [first, &late].concat();
    assert_eq!(
        known(0x0244).new_effects,
        and(&[LightEffect::Wave, LightEffect::Reactive])
    );
    assert_eq!(known(0x022A).new_effects, and(&[LightEffect::Reactive]));
    assert_eq!(known(0x0257).new_effects, late);
    assert_eq!(known(0x026C).new_effects, []);
    // Their direction and speed are not read, so what goes back can differ, which "One colour" says before.
    let traits = crate::input::settings::light_traits(model(0x0257), &known(0x0257));
    for effect in [LightEffect::Wave, LightEffect::Reactive] {
        assert!(traits.partly_read.contains(&effect), "{effect:?}");
    }
    assert_eq!(known(V3_PRO).new_effects, []);
    // Also after a change.
    let rate = InputSetting::PollingRate(500);
    let mut mouse = Mouse::new(Mood::Well, 1);
    let mut dialog = change(model(0x0044), 0, &known(0x0044), &rate).unwrap();
    while let Some(next) = dialog.next() {
        let reply = mouse.reply(next.frame.unwrap().bytes());
        dialog.answer(&reply);
    }
    assert_eq!(dialog.settings().not_tried, [PollingRate]);
    // What cannot be changed now has no such mark.
    let refused = read_with(0x0084, wire::PROFILE, 3);
    assert_eq!(refused.not_tried, []);
    for has in has::all() {
        let marked = has.fields().into_iter().filter(|f| has.is_untried(*f));
        for field in marked {
            assert!(has.offer(field, Some(1)).read_only.is_none());
        }
    }
}

#[test]
fn only_rates_that_the_sources_agree_on_are_offered() {
    let rates = |product: u16| {
        let offers = known(product).offers;
        let offer = offers
            .into_iter()
            .find(|o| o.field == InputField::PollingRate);
        offer.unwrap().limits
    };
    assert_eq!(
        rates(0x00C1),
        Limits::Choices(vec![125, 500, 1000, 2000, 4000, 8000])
    );
    assert_eq!(rates(0x02D5), Limits::Choices(vec![125, 250, 500, 1000]));
    assert_eq!(rates(0x00C0), Limits::Choices(vec![125, 500, 1000]));
    let fast = InputSetting::PollingRate(4000);
    assert!(change(model(0x02D5), 0, &known(0x02D5), &fast).is_none());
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
    // openrazer d2ef6275, driver/razermouse_driver.c: a Pro Click's sleep time has another id than the rest.
    let has = has::of(0x0077).unwrap();
    assert_eq!(has.id_for(&Command::new(wire::SLEEP, 2, Vec::new())), 0xFF);
    assert_eq!(has.id_for(&Command::new(wire::DPI, 7, Vec::new())), 0x1F);
}

#[test]
fn the_models_have_what_their_evidence_shows() {
    let light = |z| [InputField::Light(z), InputField::Brightness(z)];
    let keys = light(LightZone::Keys);
    assert_eq!(changeable(0x0257), keys);
    // Two sources dim the light of a BlackWidow V4 Pro 75% now, and nobody was seen to. Its small screen the maker's app was seen to dim.
    let screen = InputField::ScreenBrightness;
    assert_eq!(changeable(0x02B3), [screen, keys[0], keys[1]]);
    assert_eq!(known(0x02B3).not_tried, [screen, keys[1]]);
    // The sources dim a Tartarus V2 by two different numbers.
    assert_eq!(changeable(0x022B), keys[..1]);
    let v3 = changeable(0x0099);
    assert!(!v3.contains(&InputField::SleepAfter) && v3.contains(&InputField::Wheel));
    // A DeathAdder V4 Pro gave two rates to the two questions; the newer one is the one that counts.
    assert_eq!(
        changeable(0x00BE),
        [InputField::Dpi, InputField::PollingRate]
    );
    // A light that stays dark after 0.
    let zero = InputSetting::Brightness(LightZone::Logo, 0);
    assert!(change(model(0x00D4), 0, &known(0x00D4), &zero).is_none());
}

// derived-doc: Couiz/rztray 6518c4d, crates/rzproto/src/catalog/gen/keyboards.rs (02F0), the one source that has it.
#[test]
fn a_model_of_one_source_is_only_read() {
    let said = known(0x02F0);
    assert_eq!(said.offers.len(), 3);
    assert!(said.offers.iter().all(|o| o.read_only.is_some()));
    let bright = InputSetting::Brightness(LightZone::Keys, 50);
    assert!(change(model(0x02F0), 0, &said, &bright).is_none());
}
