use dc_core::input::InputField;

use super::super::models::{Lift, MODELS, TRAITS, WITHOUT_KEYS, keys_not_known, name_of, traits};
use super::super::{A5, G3, HUB, V3};
use crate::input::{Family, Plug, find, models};

#[test]
fn what_a_model_can_change_rests_on_a_source() {
    for t in TRAITS {
        assert_eq!(t.basis().lacks(t.product), None, "{:04x}", t.product);
        assert!(name_of(t.product).is_some(), "{:04x}", t.product);
        assert!(traits(t.product).is_some());
    }
}

#[test]
fn a_height_nobody_settled_is_not_said_to_be_tried_but_for_a_real_one() {
    for t in TRAITS.iter().filter(|t| t.lift == Lift::Unknown) {
        assert!(!t.is_tried(InputField::LiftOff), "{:04x}", t.product);
    }
}

#[test]
fn each_protocol_has_its_own_vendors_and_collection() {
    for m in MODELS {
        let (vendors, usage): (&[u16], _) = match m.variant {
            HUB => (&[0x3837, 0x5253], (0xFF01, 1)),
            G3 => (&[0x3837], (0xFF01, 0x10)),
            V3 => (&[0x3837], (0xFF01, 1)),
            A5 => (&[0x2023], (0xFFFF, 0)),
            other => panic!("{other}"),
        };
        assert!(vendors.contains(&m.vendor), "{}", m.name);
        assert_eq!(m.usage, usage, "{}", m.name);
        assert_eq!(m.interface, 2, "{}", m.name);
        assert_ne!(m.plug, Plug::Bluetooth);
    }
}

// An id gets its rule on Linux only for a page that says what is on its interface 2 (`tests/input_udev_rules.rs`).
#[test]
fn what_is_known_to_have_no_keys_names_its_page() {
    for ((vendor, product), page) in WITHOUT_KEYS {
        let model = find(*vendor, *product).unwrap();
        assert_eq!(model.family, Family::Mchose);
        assert!(!keys_not_known(model), "{}", model.name);
        assert!(
            page.starts_with("https://github.com/") && page.contains("#L"),
            "{page}"
        );
    }
    let open = MODELS.iter().filter(|m| !keys_not_known(m));
    assert_eq!(open.count(), WITHOUT_KEYS.len());
    assert!(keys_not_known(find(0x3837, 0x100B).unwrap()));
}

#[test]
fn no_other_device_is_taken_for_one_of_these_mice() {
    // Apple's id, which MCHOSE keyboards are said to use.
    assert!(models().all(|m| m.family != Family::Mchose || m.vendor != 0x05AC));
    // Another product of the same vendors; the charging dock; a G3 V2 Pro, for which two ids are given; and the A5 and
    // AX5 while their firmware is being replaced.
    let others = [
        (0x3837, 0x9999),
        (0x5253, 0x9999),
        (0x3837, 0x1012),
        (0x3837, 0x4042),
        (0x3837, 0x4242),
        (0xA8A5, 0x2255),
        (0xA8A4, 0x2255),
        (0x2023, 0xF012),
        (0x2023, 0xF016),
        (0x2023, 0xF018),
        (0x2023, 0xF021),
        (0x2023, 0xF023),
        (0x2023, 0xF025),
    ];
    for (vendor, product) in others {
        assert!(
            find(vendor, product).is_none(),
            "{vendor:04x}:{product:04x}"
        );
    }
}
