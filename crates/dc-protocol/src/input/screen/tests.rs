//! derived-upstream: the frames and the three dots of `milescoviello/steelmc` c3555bcf, `apex-oled/src/panel.rs` L245-L332, for 1640, 1610 and 1614, and the
//! order of the dots of each keyboard there (L56-L61); `1F 81` and `1F 82` with its answer: `mdapex` 2d194462 `PROTOCOL.md` L68-L69 and L168-L179.

use super::*;
use crate::input::guard::{Purpose, Refused, never_sent};
use crate::input::{Channel, find, models};
use crate::sources::official;

const FIVE: [u16; 5] = [0x1640, 0x1610, 0x1614, 0x1628, 0x1642];

fn model(product: u16) -> &'static Model {
    find(0x1038, product).unwrap()
}

/// The three dots of the source.
fn dots() -> Picture {
    let mut picture = Picture::default();
    for (x, y) in [(0, 0), (5, 9), (127, 39)] {
        picture.light(x, y);
    }
    picture
}

fn bytes(exchange: Option<Exchange>) -> Vec<u8> {
    exchange.unwrap().frame.unwrap().bytes().to_vec()
}

#[test]
fn a_picture_has_its_dots_where_they_were_put() {
    let mut picture = dots();
    assert!(picture.is_lit(5, 9) && !picture.is_lit(6, 9) && !picture.is_lit(5, 8));
    let rows = picture.rows();
    assert_eq!((rows[0], rows[9 * 16], rows[639]), (0x80, 0x04, 0x01));
    let other = picture.swapped();
    assert!(!other.is_lit(5, 9) && other.is_lit(6, 9));
    // Outside is nothing.
    let before = picture.clone();
    picture.light(128, 0);
    picture.light(0, 40);
    assert_eq!(picture, before);
    assert!(!picture.is_lit(128, 0));
    // What a person shows does not reach a log.
    assert_eq!(format!("{picture:?}"), "Picture { .. }");
}

#[test]
fn each_keyboard_gets_the_dots_in_its_own_order() {
    for product in FIVE {
        let sent = bytes(show(model(product), &dots()));
        let direct = matches!(product, 0x1628 | 0x1642);
        let (head, length): (&[u8], _) = if direct {
            (&[0x1F, 0x81], 644)
        } else {
            (&[0x61], 642)
        };
        assert_eq!(
            (sent.len(), &sent[..head.len()]),
            (length, head),
            "{product:04X}"
        );
        let picture = &sent[head.len()..][..BYTES];
        assert!(sent[head.len() + BYTES..].iter().all(|b| *b == 0));
        let lit: Vec<_> = picture
            .iter()
            .enumerate()
            .filter(|(_, b)| **b != 0)
            .collect();
        let expected = if matches!(product, 0x1640 | 0x1642) {
            [(0, &1), (WIDTH + 5, &2), (639, &0x80)]
        } else {
            [(0, &0x80), (9 * WIDTH / 8, &4), (639, &1)]
        };
        assert_eq!(lit, expected, "{product:04X}");
    }
}

#[test]
fn its_own_screen_comes_back_with_one_short_report_and_two_say_so() {
    for product in FIVE {
        let model = model(product);
        let direct = matches!(product, 0x1628 | 0x1642);
        let next = give_back(model).unwrap();
        assert_eq!(next.read, direct);
        assert_eq!(of(model).unwrap().confirms, direct);
        let sent = bytes(Some(next));
        let start: &[u8] = if direct {
            &[0, 0x1F, 0x82, 0]
        } else {
            &[0, 0x69, 0]
        };
        assert_eq!((sent.len(), &sent[..start.len()]), (65, start));
        assert!(sent[start.len()..].iter().all(|b| *b == 0));
        let mut answer = vec![0, 0x1F, 0, 0x82];
        answer.resize(65, 0);
        assert_eq!(is_back(model, &answer), direct);
        // A status that is no success, another answer, and silence.
        answer[2] = 1;
        assert!(!is_back(model, &answer) && !is_back(model, &[0, 0x90, 0]) && !is_back(model, &[]));
    }
}

#[test]
fn each_report_goes_the_way_it_is_opened_for() {
    for product in FIVE {
        let model = model(product);
        let (picture, back) = ways(model).unwrap();
        for way in [picture, back] {
            assert_eq!(
                (way.product, way.interface, way.usage),
                (product, 1, model.usage)
            );
        }
        let kind = |of: &Model, bytes: &[u8]| of.channel.kind_of(bytes);
        assert!(matches!(picture.channel, Channel::Feature(642 | 644)));
        assert!(kind(picture, &bytes(show(model, &dots()))).is_some());
        assert!(matches!(back.channel, Channel::Interrupt { .. }));
        assert!(kind(back, &bytes(give_back(model))).is_some());
    }
    // What nobody read was not opened: the first three only with the firmware that was.
    for product in [0x1640, 0x1610, 0x1614] {
        assert!(can(model(product), Some(0x0416)).is_ok());
        assert!(can(model(product), Some(0x0417)).is_err() && can(model(product), None).is_err());
    }
    assert!(can(model(0x1628), None).is_ok());
}

#[test]
fn no_other_keyboard_gets_one_and_nothing_else_passes() {
    for m in models() {
        let ours = m.vendor == 0x1038 && FIVE.contains(&m.product);
        assert_eq!(of(m).is_some(), ours, "{:04X}:{:04X}", m.vendor, m.product);
        assert_eq!(show(m, &dots()).is_some(), ours);
        assert_eq!(give_back(m).is_some(), ours);
        assert_eq!(ways(m).is_some(), ours);
        assert_eq!(can(m, Some(0x0416)).is_ok(), ours);
    }
    for product in FIVE {
        let whole = bytes(show(model(product), &dots()));
        // Any dots are a picture; what is around them, and its length, are fixed.
        let mut other = whole.clone();
        other[100] ^= 0xFF;
        assert!(Frame::screen(model(product), other).is_ok());
        for at in [0, whole.len() - 1] {
            let mut other = whole.clone();
            other[at] ^= 0x10;
            assert_eq!(Frame::screen(model(product), other), Err(Refused), "{at}");
        }
        let short = whole[..whole.len() - 1].to_vec();
        assert_eq!(Frame::screen(model(product), short), Err(Refused));
        assert!(Frame::new(Family::SteelSeries, whole.clone()).is_err());
        assert!(Frame::unread(model(product), whole).is_err());
    }
    // One kind is not the other's.
    let plain = bytes(show(model(0x1640), &dots()));
    assert!(Frame::screen(model(0x1628), plain).is_err());
}

/// The picture that is stored in the keyboard is never touched (the coordinator, 2026-12-29).
#[test]
fn storing_a_picture_is_never_sent() {
    assert!(
        never_sent(Family::SteelSeries)
            .iter()
            .any(|n| n.command == 0x3883)
    );
    for product in FIVE {
        for head in [&[0x38, 0x83, 0][..], &[0x65], &[0, 0x38, 0x83, 0]] {
            for length in [642, 643, 644, 645] {
                let mut store = head.to_vec();
                store.resize(length, 0);
                assert!(Frame::screen(model(product), store.clone()).is_err());
                assert!(Frame::new(Family::SteelSeries, store).is_err());
            }
        }
    }
}

#[test]
fn each_command_rests_on_the_makers_own_description() {
    for sent in &crate::input::steelseries::screen::SENT {
        assert_eq!(sent.purpose, Purpose::Unread);
        let known = sent.proofs.iter().find_map(|p| official(p.url));
        assert!(
            known.is_some_and(|o| o.app.contains("SteelSeries GG")),
            "{}",
            sent.name
        );
        assert!(sent.proofs.iter().any(|p| p.real), "{}", sent.name);
    }
}
