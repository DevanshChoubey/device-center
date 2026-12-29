use super::super::models::{MODELS, TRAITS, behind_omni, name_of, traits};
use super::super::{has_battery, left_out};
use super::*;
use crate::input::{Channel, Plug, models};

#[test]
fn what_a_mouse_has_rests_on_a_source() {
    for t in TRAITS {
        assert_eq!(t.basis().lacks(t.product), None, "{:04x}", t.product);
        assert!(name_of(t.product).is_some(), "{:04x}", t.product);
        assert!(traits(t.product).is_some(), "{:04x}", t.product);
    }
    let mut all: Vec<u16> = TRAITS.iter().map(|t| t.product).collect();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), TRAITS.len());
}

#[test]
fn every_mouse_and_receiver_is_known_by_what_it_has() {
    for m in MODELS.iter().filter(|m| m.product != 0x1ACE) {
        assert!(traits(m.product).is_some(), "{:04x}", m.product);
        // One without a battery is listed for its settings.
        let settings = read(m, 0).is_some();
        assert!(has_battery(m) || settings, "{}", m.name);
    }
}

#[test]
fn each_is_on_the_makers_collection_with_its_own_reports() {
    for m in MODELS {
        assert_eq!((m.vendor, m.usage), (0x0B05, (0xFF01, 1)), "{}", m.name);
        let Channel::Interrupt { reports, .. } = m.channel else {
            panic!("{}", m.name);
        };
        let numbers: Vec<u8> = reports.iter().map(|r| r.0).collect();
        let expected: &[u8] = match m.product {
            0x1ACE => &[1, 3],
            0x1AD0 => &[3],
            _ => &[0],
        };
        assert_eq!(numbers, expected, "{}", m.name);
    }
}

#[test]
fn the_receiver_of_two_mice_says_only_the_battery_and_why() {
    let nova = model(0x1AD0);
    assert!(left_out(nova).unwrap().contains("cable"));
    let mut mouse = Mouse::new(3, &["12 07 00 00 64 02 14 a9 10 00 00 01"]);
    assert_eq!(mouse.found(0x1AD0)[0].percent, Some(100));
    assert_eq!(mouse.read(0x1AD0), Settings::default());
    assert_eq!(mouse.asked.len(), 1);
    assert_eq!(left_out(model(0x1C69)), None);
}

#[test]
fn no_other_device_of_this_maker_is_taken_for_one_of_these_mice() {
    // A keyboard, its number behind the receiver, a mouse that starts its firmware anew, an id that two sources give to two mice, and the
    // laptop keyboard.
    for product in [0x1B04, 0x1B06, 0x1A93, 0x189E, 0x1866, 0x9999] {
        assert!(find(0x0B05, product).is_none(), "{product:04x}");
        assert_eq!(behind_omni(product), None);
    }
    // The numbers that only the receiver has are no ids of USB.
    for product in [0x1C0E, 0x1B65, 0x1AD7] {
        assert!(find(0x0B05, product).is_none(), "{product:04x}");
        assert!(behind_omni(product).and_then(traits).is_some());
    }
    let ours = models().filter(|m| m.vendor == 0x0B05);
    assert_eq!(ours.count(), MODELS.len());
    assert!(MODELS.iter().all(|m| m.plug != Plug::Bluetooth));
}
