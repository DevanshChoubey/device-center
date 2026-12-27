use super::*;
use crate::input::guard::Refused;
use crate::input::{find, models};

const VENDOR: u16 = 0x1038;

fn model(product: u16) -> &'static Model {
    find(VENDOR, product).unwrap()
}

/// The first bytes of the report, without its number.
fn bytes(delivery: Option<Delivery>) -> Vec<u8> {
    let frame = delivery.unwrap().step().unwrap().frame.unwrap();
    assert_eq!((frame.bytes().len(), frame.bytes()[0]), (65, 0));
    let whole = &frame.bytes()[1..];
    assert!(whole[8..].iter().all(|b| *b == 0));
    whole[..8].to_vec()
}

// observed: gort818/aerox3-wireless aa1020d4, aerox3-wireless.txt L62-L67, L73, L88-L96, L101-L108: captures of the maker's app
// with an Aerox 3 Wireless on its receiver. The DPI of 1200 has the value 0D in L41.
#[test]
fn an_aerox_3_wireless_gets_what_the_makers_app_sends() {
    let to = |what, value| bytes(send(model(0x1838), what, value));
    assert_eq!(to(Unread::PollingRate, 125), [0x6B, 3, 0, 0, 0, 0, 0, 0]);
    assert_eq!(to(Unread::PollingRate, 1000), [0x6B, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(to(Unread::SleepAfter, 5), [0x69, 0xE0, 0x93, 4, 0, 0, 0, 0]);
    assert_eq!(
        to(Unread::SleepAfter, 20),
        [0x69, 0x80, 0x4F, 0x12, 0, 0, 0, 0]
    );
    assert_eq!(to(Unread::SleepAfter, 0), [0x69, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(to(Unread::Dpi, 1200), [0x6D, 1, 0, 0x0D, 0, 0, 0, 0]);
    // derived-upstream: steelmc 7f97b20b, devices/families/mice.json `dim_timer`: 63 0F 01 00 00, then milliseconds.
    assert_eq!(
        to(Unread::DimAfter, 60),
        [0x63, 0x0F, 1, 0, 0, 0x60, 0xEA, 0]
    );
    assert_eq!(bytes(keep(model(0x1838)))[..2], [0x51, 0]);
}

#[test]
fn by_cable_the_bit_of_the_receiver_is_not_there() {
    for product in [0x183A, 0x1854, 0x1842] {
        let to = |what, value| bytes(send(model(product), what, value))[0];
        assert_eq!(to(Unread::PollingRate, 500), 0x2B);
        assert_eq!(to(Unread::Dpi, 800), 0x2D);
        assert_eq!(to(Unread::SleepAfter, 1), 0x29);
        assert_eq!(to(Unread::DimAfter, 0), 0x23);
        assert_eq!(bytes(keep(model(product)))[0], 0x11);
    }
    assert_eq!(bytes(keep(model(0x1892)))[0], 0x11);
    // Behind its receiver the sources have `11 00` and `51 00`: closed until one is settled.
    assert!(keep(model(0x1890)).is_none());
    assert_eq!(bytes(keep(model(0x1830)))[0], 9);
}

// Rule H2, for each product and not only for the command.
#[test]
fn every_product_has_two_places_of_its_own() {
    use crate::sources::official;
    let places = crate::input::steelseries::unread::places();
    for (product, proofs) in &places {
        let owner = |p: &crate::input::guard::Proof| p.url.split('/').nth(3).map(str::to_owned);
        let found = proofs.iter().any(|p| official(p.url).is_some());
        assert!(
            found || owner(&proofs[0]) != owner(&proofs[1]),
            "{product:04X}"
        );
        for p in proofs {
            assert!(
                p.url.contains("/blob/") && p.url.contains("#L"),
                "{product:04X}"
            );
        }
    }
    for m in models().filter(|m| m.vendor == VENDOR) {
        let of = |n| usize::from(n);
        let wanted = of(!offers(m).is_empty()) + of(keep(m).is_some());
        let has = places.iter().filter(|(id, _)| *id == m.product);
        assert_eq!(has.count(), wanted, "{:04X}", m.product);
    }
}

#[test]
fn nothing_goes_to_another_model_and_no_other_value() {
    let names = ["Aerox 3 Wireless", "Aerox 5 Wireless", "Prime Wireless"];
    for m in models() {
        let ours = m.vendor == VENDOR && names.iter().any(|n| m.name.starts_with(n));
        let may = ours && !m.name.contains("Gen 2") && m.product != 0x1878;
        assert_eq!(!offers(m).is_empty(), may, "{} {:04X}", m.name, m.product);
        if !may {
            assert!(send(m, Unread::PollingRate, 500).is_none());
        }
    }
    let aerox = model(0x1838);
    assert!(send(aerox, Unread::PollingRate, 2000).is_none());
    assert!(send(aerox, Unread::Dpi, 401).is_none());
    assert!(send(aerox, Unread::SleepAfter, 21).is_none());
    // The one whose DPI made mice unusable gets nothing at all, and the one whose firmware nobody read neither.
    for product in [0x1872, 0x1878] {
        assert!(offers(model(product)).is_empty() && keep(model(product)).is_none());
    }
}

#[test]
fn only_exactly_these_reports_pass_and_saving_never_as_an_ordinary_one() {
    let aerox = model(0x1838);
    let mut delivery = send(aerox, Unread::SleepAfter, 5).unwrap();
    let whole = delivery.step().unwrap().frame.unwrap().bytes().to_vec();
    assert!(Frame::unread(aerox, whole.clone()).is_ok());
    // By cable it is another command.
    assert_eq!(Frame::unread(model(0x183A), whole.clone()), Err(Refused));
    for at in 1..12 {
        let mut other = whole.clone();
        other[at] ^= 0x80;
        assert_eq!(Frame::unread(aerox, other), Err(Refused), "byte {at}");
    }
    for save in [0x09, 0x11, 0x51] {
        let mut bytes = vec![0; 65];
        bytes[1] = save;
        assert_eq!(Frame::new(Family::SteelSeries, bytes), Err(Refused));
    }
}

#[test]
fn it_is_sent_once_and_the_answer_says_only_that_it_came() {
    let answer = |start: &[u8]| {
        let mut report = start.to_vec();
        report.resize(65, 0);
        report
    };
    let run = |answers: &[Vec<u8>]| {
        let mut delivery = send(model(0x1838), Unread::PollingRate, 500).unwrap();
        assert_eq!(delivery.end(), Delivered::NotSent);
        let (mut frames, mut answers) = (0, answers.iter());
        while let Some(next) = delivery.step() {
            frames += usize::from(next.frame.is_some());
            delivery.answer(answers.next().map_or(&[], |a| a));
        }
        assert_eq!(frames, 1);
        delivery.end()
    };
    assert_eq!(run(&[]), Delivered::Silent);
    assert_eq!(run(&[answer(&[0, 0x6B, 0])]), Delivered::Received);
    let asleep = answer(&[0, 0x40, 0xFF]);
    assert_eq!(run(std::slice::from_ref(&asleep)), Delivered::Asleep);
    // That it sleeps can come just before its answer.
    assert_eq!(run(&[asleep, answer(&[0, 0x6B, 0])]), Delivered::Received);
    // The answer to something else.
    assert_eq!(run(&[answer(&[0, 0xD2, 0x14])]), Delivered::Silent);
}

// provenance: derived-upstream, flozz/rivalcfg 77200c92, devices/aerox3_wireless_gen2_wired.py
// L44-70,132-139 and aerox3_wireless_gen2_wireless.py L3-15,29-32. The receiver adds 40.
// A single zone takes one RGB triple. The rainbow command always addresses all three.
#[test]
fn only_gen2_live_lights_pass_the_send_guard() {
    for (product, rgb, rainbow) in [(0x1890, 0x61, 0x62), (0x1892, 0x21, 0x22)] {
        let mouse = model(product);
        for start in [vec![0, rgb, 1, 2, 0xFF, 0x10, 0x84], vec![0, rainbow, 0xFF]] {
            let mut report = start;
            report.resize(65, 0);
            assert!(Frame::unread(mouse, report.clone()).is_ok());
            assert_eq!(
                Frame::new(Family::SteelSeries, report.clone()),
                Err(Refused)
            );
            for other in models().filter(|m| (m.vendor, m.product) != (VENDOR, product)) {
                assert_eq!(Frame::unread(other, report.clone()), Err(Refused));
            }
            for (at, value) in [
                (0, 1),
                (1, report[1] ^ 0x40),
                (2, 3),
                (3, 3),
                (7, 1),
                (64, 1),
            ] {
                let mut wrong = report.clone();
                wrong[at] = value;
                assert_eq!(Frame::unread(mouse, wrong), Err(Refused), "byte {at}");
            }
            report.pop();
            assert_eq!(Frame::unread(mouse, report), Err(Refused));
        }
    }
}

// provenance: derived-upstream, flozz/rivalcfg 77200c92, aerox3_wireless_gen2_wired.py L44-70,
// aerox3_wireless_gen2_wireless.py L3-15. A receipt is a complete report like the ones above.
#[test]
fn one_live_zone_sends_only_its_own_colour_and_needs_a_full_receipt() {
    for (zone, number) in [
        (LiveZone::Top, 0),
        (LiveZone::Middle, 1),
        (LiveZone::Bottom, 2),
    ] {
        let off = LiveLights::Colour {
            zone,
            colour: Colour { r: 0, g: 0, b: 0 },
        };
        let mut deliveries = lights(model(0x1890), off).unwrap();
        assert_eq!(deliveries.len(), 1);
        let mut delivery = deliveries.pop().unwrap();
        let frame = delivery.step().unwrap().frame.unwrap();
        assert_eq!(&frame.bytes()[..7], &[0, 0x61, 1, number, 0, 0, 0]);
        delivery.answer(&[0, 0x61, 0]);
        assert_eq!(delivery.end(), Delivered::Silent);
        assert!(delivery.step().unwrap().frame.is_none());
        let mut ack = vec![0; 65];
        ack[1] = 0x62;
        delivery.answer(&ack);
        assert_eq!(delivery.end(), Delivered::Silent);
        assert!(delivery.step().unwrap().frame.is_none());
        ack[1] = 0x61;
        delivery.answer(&ack);
        assert_eq!(delivery.end(), Delivered::Received);
        assert!(delivery.step().is_none());
    }
}
