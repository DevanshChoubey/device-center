use super::super::models::MICE;
use super::super::{MODELS, RECEIVERS};
use super::*;
use crate::input::{Plug, models, sends_keys_too, through_helper};
use crate::sources::official;

/// The mice that no list of the maker's is quoted for, because somebody wrote down what a real one says.
const SEEN: [u16; 2] = [0x185A, 0x1870];

#[test]
fn every_mouse_has_a_source() {
    assert_eq!(MICE.len(), RECEIVERS.len());
    for (m, (_, receiver, source)) in MICE.iter().zip(RECEIVERS) {
        assert_eq!(m.receiver, *receiver);
        let source = source.split('`').nth(1).unwrap();
        assert!(
            source.contains("/blob/") && source.contains("#L"),
            "{}",
            m.name
        );
        let seen = SEEN.contains(receiver);
        assert_eq!(official(source).is_none(), seen, "{}", m.name);
        // Without a list of the maker's nothing is changed on it.
        assert_eq!(m.most_dpi == 0, seen, "{}", m.name);
    }
}

#[test]
fn an_id_is_one_mouse_and_a_receiver_is_no_cable() {
    let mut ids: Vec<u16> = MICE.iter().flat_map(|m| [m.receiver, m.cable]).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), MODELS.len());
    let ours = models().filter(|m| m.vendor == 0x24AE);
    assert_eq!(ours.count(), MODELS.len());
    let receivers = MODELS.iter().filter(|m| m.plug == Plug::Receiver);
    assert_eq!(receivers.count(), RECEIVERS.len());
    assert!(MODELS.iter().all(|m| m.plug != Plug::Bluetooth));
}

// observed: `matheusgomes062/rvt` `e0454e07`, `docs/PROTOCOL.md` 29-41, and `baoru0908/rapoo-vt2-hid-protocol` `132cb3c5`,
// `docs/device-vt2.md` 26-46: keys and settings are on one interface.
#[test]
fn what_is_typed_comes_along_so_the_app_does_not_open_them() {
    for m in MODELS {
        assert!(sends_keys_too(m) && through_helper(m), "{}", m.name);
        assert_eq!(m.usage, (0xFF00, 0x0E), "{}", m.name);
    }
    let Channel::Fetched { report, .. } = model(0x1416).channel else {
        panic!("it is fetched");
    };
    assert_eq!(report, (6, 32));
}

// Keyboards, cafe mice, mice of another command set, the receiver of an MT760 that waits for new firmware, and an id of nobody.
#[test]
fn no_other_device_of_this_maker_is_taken_for_one_of_these_mice() {
    for product in [
        0x3026, 0x4814, 0x464D, 0x1227, 0x4427, 0x1A00, 0x1472, 0x3040, 0x9999,
    ] {
        assert!(find(0x24AE, product).is_none(), "{product:04x}");
    }
}
