use super::super::models::{GLORIOUS_SOURCES, MICE, has_only_battery, is_shared, mouse, that_is};
use super::super::{SOURCES, models};
use super::*;
use crate::input::{Channel, Plug, sends_keys_too, through_helper};
use crate::sources::official;

#[test]
fn every_mouse_has_a_source() {
    assert_eq!(MICE.len(), SOURCES.len());
    for (m, source) in MICE.iter().zip(SOURCES) {
        assert!(
            official(source).is_some() && source.contains("#L"),
            "{}",
            m.name
        );
        assert_eq!(that_is((m.vendor, m.product)), Some(m));
        assert!((26_000..=50_000).contains(&m.most_dpi), "{}", m.name);
    }
}

#[test]
fn an_id_is_one_mouse_and_a_receiver_has_a_known_one_or_says_it() {
    let mut ids: Vec<(u16, u16)> = models().map(|m| (m.vendor, m.product)).collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!((ids.len(), count), (103, 103));
    for m in models().filter(|m| !has_only_battery(m)) {
        assert_eq!(
            mouse(m).is_some(),
            !is_shared(m),
            "{} {:04x}",
            m.name,
            m.product
        );
        assert!(m.plug != Plug::Cable || !is_shared(m));
    }
}

// `Ryu-CZ/hid-glorious-battery` `b13c2a2f`, `README.md` (a Model O Wireless by both), and `docs/glorious-series-one-pro.md` in `OpenMouse` `ef29e64d`:
// the same interface. Nobody can read their settings, so nothing is offered.
#[test]
fn of_a_glorious_mouse_only_the_battery_is_read() {
    let all: Vec<_> = models().filter(|m| has_only_battery(m)).collect();
    assert_eq!((all.len(), GLORIOUS_SOURCES.len()), (22, 11));
    for (cable, receiver) in all[..11].iter().zip(&all[11..]) {
        assert_eq!((cable.plug, receiver.plug), (Plug::Cable, Plug::Receiver));
        assert_eq!((cable.name, cable.maker), (receiver.name, "Glorious"));
    }
    for m in all {
        assert!(mouse(m).is_none() && !is_shared(m), "{}", m.name);
        assert!(read(m, 0).is_none(), "{}", m.name);
    }
}

// observed: `DenzoNL/lamzuctl` `d16e85ae`, `PROTOCOL.md` 85-105, and `ARTJ1/WLMouseHub` `3166992d`, `docs/PROTOCOL.md` 8-10: the settings are on an
// interface of their own, so the app opens it on every system.
#[test]
fn the_settings_are_alone_on_their_interface() {
    for m in models() {
        assert!(!sends_keys_too(m) && !through_helper(m), "{}", m.name);
        assert_eq!((m.interface, m.usage), (2, (0xFFFF, 0)), "{}", m.name);
        assert_eq!(m.channel, Channel::Feature(64), "{}", m.name);
    }
}

// Mice and receivers while their firmware is replaced, a keyboard, and numbers of nobody.
#[test]
fn no_other_device_of_these_makers_is_taken_for_one_of_these_mice() {
    for (vendor, product) in [
        (0x373E, 0xB01C),
        (0x373E, 0xB01E),
        (0x36A7, 0xB864),
        (0x36A7, 0xB881),
        (0x37B0, 0x000A),
        (0x37B0, 0x0002),
        (0x36A7, 0x9999),
        (0x373E, 0x0046),
    ] {
        assert!(
            find(vendor, product).is_none(),
            "{vendor:04x}:{product:04x}"
        );
    }
}
