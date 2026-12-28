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

// derived-upstream: OpenMouse-Project/mouse-protocol ef29e64d, `src/steelseries/rival-5.ts` L105-L129 (SteelSeries GG 121.0.0); flozz/rivalcfg 189ff05f,
// `rivalcfg/devices/{aerox3,aerox5,rival3}.py` with `handlers/multidpi_range_choice.py` L111-L161 and `devices/dpi/*.py`.
#[test]
fn the_older_mice_with_a_cable_have_words_of_their_own() {
    let to = |product, what, value| bytes(send(model(product), what, value));
    let rate = Unread::PollingRate;
    assert_eq!(to(0x1836, rate, 1000), [0x2B, 1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(to(0x1850, rate, 125), [0x2B, 4, 0, 0, 0, 0, 0, 0]);
    assert_eq!(to(0x1836, Unread::Dpi, 800), [0x2D, 1, 1, 0x12, 0, 0, 0, 0]);
    assert_eq!(to(0x1850, Unread::Dpi, 800), [0x2D, 1, 0, 9, 0, 0, 0, 0]);
    for product in [0x1824, 0x184C] {
        assert_eq!(to(product, rate, 500), [4, 0, 2, 0, 0, 0, 0, 0]);
        let dpi = to(product, Unread::Dpi, 1600);
        assert_eq!(dpi, [0x0B, 0, 1, 1, 0x24, 0, 0, 0]);
        assert_eq!(bytes(keep(model(product)))[..2], [9, 0]);
    }
    for product in [0x183C, 0x183E] {
        let dpi = to(product, Unread::Dpi, 1600);
        assert_eq!(dpi, [0x2D, 1, 0, 0x12, 0x12, 0x12, 0x12, 0x12]);
        assert!(
            send(model(product), rate, 500).is_none(),
            "it says its rate"
        );
        assert_eq!(bytes(keep(model(product)))[..2], [0x11, 0]);
    }
    for product in [0x1836, 0x1850, 0x1824, 0x184C, 0x183C, 0x183E] {
        assert!(send(model(product), Unread::SleepAfter, 5).is_none());
        assert!(send(model(product), Unread::DimAfter, 60).is_none());
    }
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
    let keyboards = [0x1628, 0x1642];
    for m in models().filter(|m| m.vendor != VENDOR || !keyboards.contains(&m.product)) {
        let older = [0x1836, 0x1850, 0x1824, 0x184C, 0x183C, 0x183E].contains(&m.product);
        let ours = m.vendor == VENDOR && (older || names.iter().any(|n| m.name.starts_with(n)));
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

// observed: Ven0m0/steelseriesgg-rs 15572915, `docs/development/apex-pro-tkl-2023-gg-capture.md` L411-L414, L445, what the maker's app sends an Apex Pro TKL (2023):
// all keys at 0.1 mm, at 4.0 mm, and rapid trigger on and off. `.claude/rules/experimental-protocol.md` L41 for the other one, felt on it.
#[test]
fn a_magnetic_keyboard_gets_one_report_with_all_its_keys_and_answers_nothing() {
    let sent = |product, what, value| {
        let mut delivery = send(model(product), what, value).unwrap();
        let first = delivery.step().unwrap();
        assert!(!first.read, "an old report would be taken for an answer");
        assert_eq!(delivery.step(), None);
        assert_eq!(delivery.end(), Delivered::Sent);
        let frame = first.frame.unwrap();
        assert_eq!(frame.bytes().len(), 644);
        assert_eq!(
            Frame::unread(model(product), frame.bytes().to_vec()),
            Ok(frame.clone())
        );
        assert_eq!(
            Frame::new(Family::SteelSeries, frame.bytes().to_vec()),
            Err(Refused)
        );
        frame.bytes().to_vec()
    };
    for product in [0x1628, 0x1642] {
        let steps = if product == 0x1628 {
            [(100, 21, 18), (180, 47, 42), (400, 224, 219)]
        } else {
            [(100, 17, 15), (180, 40, 37), (400, 219, 213)]
        };
        for (depth, press, release) in steps {
            let bytes = sent(product, Unread::PressDepth, depth);
            assert_eq!(bytes[..7], [0x38, 0x61, 0x44, 0, 4, press, release]);
            let keys: Vec<&[u8]> = bytes[4..].chunks(3).take(68).collect();
            assert!(keys.iter().all(|k| k[1..] == [press, release]));
            assert!(keys.is_sorted_by_key(|k| k[0]));
            assert_eq!(keys[67][0], 0xF0);
            assert!(bytes[4 + 68 * 3..].iter().all(|b| *b == 0));
        }
        let on = sent(product, Unread::RapidTrigger, 1);
        assert_eq!(on[..7], [0x38, 0x62, 0x44, 4, 2, 5, 2]);
        assert!(on[3 + 68 * 2..].iter().all(|b| *b == 0));
        let off = sent(product, Unread::RapidTrigger, 0);
        assert_eq!(off[..7], [0x38, 0x62, 0x44, 4, 0, 5, 0]);
        for (what, value) in [
            (Unread::PressDepth, 0),
            (Unread::PressDepth, 410),
            (Unread::PressDepth, 185),
            (Unread::RapidTrigger, 2),
            (Unread::PollingRate, 500),
        ] {
            assert!(send(model(product), what, value).is_none());
        }
        assert!(keep(model(product)).is_none(), "nothing stores it");
    }
    // The steps of one are not those of the other.
    let other = sent(0x1628, Unread::PressDepth, 180);
    assert_eq!(Frame::unread(model(0x1642), other), Err(Refused));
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
