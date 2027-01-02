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
    for m in models() {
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

const FIRMWARE: Option<u16> = Some(0x0416);

/// What goes to it, without the number of the reports and the zeros at the end.
fn told(product: u16, lights: Lights) -> Vec<Vec<u8>> {
    let all = tell(model(product), FIRMWARE, lights).unwrap();
    let bytes = |e: Exchange| {
        assert!(!e.read, "nothing answers this");
        let whole = e.frame.unwrap().bytes().to_vec();
        assert_eq!((whole.len(), whole[0]), (65, 0));
        let end = whole.iter().rposition(|b| *b != 0).unwrap();
        whole[1..=end].to_vec()
    };
    all.into_iter().map(bytes).collect()
}

// derived-upstream: milescoviello/steelmc c3555bcf, apex-analog/src/commands.rs L31-L32, keys.rs L173-L180: 113 keys, 15 in a report.
#[test]
fn one_colour_goes_to_every_key_that_has_a_light() {
    let colour = Colour {
        r: 10,
        g: 20,
        b: 30,
    };
    for product in [0x1610, 0x1614, 0x1640] {
        let all = told(product, Lights::One(colour));
        assert_eq!(all.len(), 8);
        assert_eq!(all[0][..10], [0x3A, 15, 4, 10, 20, 30, 5, 10, 20, 30]);
        assert_eq!(all[7][..6], [0x3A, 8, 0xE2, 10, 20, 30]);
        assert_eq!(all[7][30..], [0xFB, 10, 20, 30]);
        let mut keys: Vec<u8> = Vec::new();
        for report in &all {
            let (each, rest) = report[2..].as_chunks::<4>();
            assert!(rest.is_empty() && each.len() == usize::from(report[1]));
            assert!(each.iter().all(|k| k[1..] == [10, 20, 30]));
            keys.extend(each.iter().map(|k| k[0]));
        }
        keys.dedup();
        assert_eq!(keys.len(), 113);
        assert!(keys.is_sorted() && !keys.contains(&0x65) && !keys.contains(&0x86));
        assert_eq!(told(product, Lights::Own), [[0x3B]]);
    }
    assert!(own_lights_tried(model(0x1640)));
    assert!(!own_lights_tried(model(0x1610)) && !own_lights_tried(model(0x1614)));
}

#[test]
fn nothing_that_stores_or_restarts_goes_out_on_the_way_of_the_lights() {
    let apex = model(0x1640);
    for command in 0..=u8::MAX {
        let mut bytes = vec![0; 65];
        bytes[1] = command;
        let passes = Frame::unread(apex, bytes.clone()).is_ok();
        assert_eq!(passes, command == 0x3B, "{command:02X}");
        for more in [1, 2] {
            bytes[2] = more;
            assert_eq!(Frame::unread(apex, bytes.clone()), Err(Refused));
        }
    }
    // Two colours in a report, a key without a light, and another number of keys are not ours.
    let whole = tell(apex, FIRMWARE, Lights::One(Colour { r: 1, g: 2, b: 3 })).unwrap();
    let whole = whole[0].frame.as_ref().unwrap().bytes().to_vec();
    assert!(Frame::unread(apex, whole.clone()).is_ok());
    assert_eq!(Frame::new(Family::SteelSeries, whole.clone()), Err(Refused));
    for at in [2, 3, 7, 8, 63] {
        let mut other = whole.clone();
        other[at] ^= 0x40;
        assert_eq!(Frame::unread(apex, other), Err(Refused), "byte {at}");
    }
}

#[test]
fn only_the_three_keyboards_and_only_the_firmware_that_was_read() {
    let own = [0x1610, 0x1614, 0x1640];
    for m in models() {
        let ours = m.vendor == VENDOR && own.contains(&m.product);
        assert_eq!(only_told(m), ours, "{}", m.name);
        assert_eq!(tell(m, FIRMWARE, Lights::Own).is_some(), ours, "{}", m.name);
    }
    for firmware in [None, Some(0x0408), Some(0x0417)] {
        let why = can_be_told(model(0x1614), firmware).unwrap_err();
        assert!(why.contains("4.16.8"), "{why}");
        assert!(tell(model(0x1614), firmware, Lights::Own).is_none());
    }
}

// derived-upstream: `flozz/rivalcfg` 189ff05f, `devices/aerox3_wireless_wired.py` (`21 01 zone`), and `gort818/aerox3-wireless` aa1020d4,
// `aerox3-wireless.txt` L17-L23: "61 01 00 ff 00 00, first led red".
#[test]
fn an_aerox_3_wireless_gets_the_colour_of_one_light() {
    let receiver = bytes(send(model(0x1838), Unread::TopLight, 1));
    assert_eq!(receiver[..6], [0x61, 1, 0, 255, 0, 0]);
    let cable = bytes(send(model(0x183A), Unread::BottomLight, 6));
    assert_eq!(cable[..6], [0x21, 1, 2, 0, 0, 255]);
    // No other colour than those of the list, and no other model.
    assert!(send(model(0x1838), Unread::TopLight, 10).is_none());
    assert!(send(model(0x1852), Unread::TopLight, 1).is_none());
    assert!(send(model(0x1878), Unread::TopLight, 1).is_none());
}
