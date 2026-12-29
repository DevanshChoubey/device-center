//! The udev rules for mice and keyboards are made from `dc_protocol::input::models()`, so the list of
//! USB ids is typed once. After a change to the models, write the file again with:
//!
//! ```text
//! UPDATE_UDEV_RULES=1 cargo test -p dc-protocol --test input_udev_rules
//! ```

use std::collections::BTreeSet;
use std::fmt::Write as _;

use dc_protocol::input::{
    Family, Model, Plug, atk, interface_not_shown, keys_not_known, logitech, rule_comes_along,
    sends_keys_too, tells_how_deep,
};

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packaging/linux/60-device-center-input.rules"
);

const HEADER: &str = r#"# Device Center: access to mice and keyboards on USB, to read their batteries, for whoever sits at
# the computer.
#
# MADE FILE, do not edit. The ids come from crates/dc-protocol/src/input/. To write it again:
#   UPDATE_UDEV_RULES=1 cargo test -p dc-protocol --test input_udev_rules
#
# Only these USB ids, each listed in docs/input-id-audit.md, and of each only the one USB interface
# that is asked for the battery. "uaccess" gives access to the person logged in at the computer and
# to nobody else. The number in the file name must stay below 73, where systemd acts on the tag.
#
# Two steps, because udev matches all ATTRS of one rule on one parent device: the interface number is
# on the USB interface, the ids are on the USB device above it. The first rules note the number.
#
# A Logitech Unifying receiver that the kernel's own driver runs gets no access: what is typed reaches that
# interface.
#
# A mouse is missing here on purpose when no source shows that what is typed stays off its interface:
# docs/input-id-audit.md.
#
# Install by hand: copy to /etc/udev/rules.d/, run `sudo udevadm control --reload`, then unplug the
# device or its receiver and plug it in again.
"#;

const NODE: &str = r#"SUBSYSTEM=="hidraw", KERNEL=="hidraw*""#;
const NOTE: &str = "DEVICE_CENTER_USB_INTERFACE";
const SPLIT: &str = "DEVICE_CENTER_KERNEL_RECEIVER";
const LOGITECH: u16 = 0x046D;

/// The models that are on USB. One on Bluetooth is not opened through `hidraw`: its only node has what is typed, too.
/// The ATK, VXE and VGN mice get none for the same reason: the interface with their settings also sends keys, and on
/// Linux only the helper program opens it (`dc-mouse-helper`). One of them has it on an interface of its own by its cable.
/// An MCHOSE mouse gets one only when a source shows that nothing typed comes along. A magnetic keyboard of Wooting, MCHOSE or Razer gets none: every program that may open it
/// can see how deep each key is, and so what is typed. Nor does one whose interface no source describes ([`interface_not_shown`]). The person can install one for theirs. Those that a release opened already stay ([`rule_comes_along`]).
fn models() -> impl Iterator<Item = &'static Model> {
    dc_protocol::input::models()
        .filter(|m| m.plug != Plug::Bluetooth && !sends_keys_too(m) && rule_comes_along(m))
}

/// The interface that gets access.
fn interface(model: &Model) -> u8 {
    atk::linux_interface(model).unwrap_or(model.interface)
}

/// The whole rule file.
fn rules() -> String {
    let mut out = String::from(HEADER);
    out.push_str("\n# The interface number.\n");
    let interfaces: BTreeSet<u8> = models().map(interface).collect();
    for n in interfaces {
        writeln!(
            out,
            r#"{NODE}, ATTRS{{bInterfaceNumber}}=="{n:02x}", ENV{{{NOTE}}}="{n:02x}""#
        )
        .unwrap_or_default();
    }
    out.push_str("\n# A receiver that the kernel splits into its devices.\n");
    writeln!(
        out,
        r#"{NODE}, DRIVERS=="logitech-djreceiver", ENV{{{SPLIT}}}="1""#
    )
    .unwrap_or_default();
    let devices: BTreeSet<(&str, u16, u16, u8)> = models()
        .map(|m| (m.maker, m.vendor, m.product, interface(m)))
        .collect();
    let mut maker = "";
    for (name, vendor, product, n) in devices {
        if name != maker {
            maker = name;
            writeln!(out, "\n# {maker}").unwrap_or_default();
        }
        let unsplit = if vendor == LOGITECH && logitech::sends_typed_input(product) {
            format!(r#"ENV{{{SPLIT}}}!="1", "#)
        } else {
            String::new()
        };
        writeln!(
            out,
            r#"{NODE}, {unsplit}ENV{{{NOTE}}}=="{n:02x}", ATTRS{{idVendor}}=="{vendor:04x}", ATTRS{{idProduct}}=="{product:04x}", TAG+="uaccess""#
        )
        .unwrap_or_default();
    }
    out
}

#[test]
fn the_udev_rules_are_the_ones_of_the_listed_models() {
    let expected = rules();
    if std::env::var_os("UPDATE_UDEV_RULES").is_some() {
        std::fs::write(FILE, &expected).expect("the rule file is written");
    }
    let file = std::fs::read_to_string(FILE).unwrap_or_default();
    assert!(
        file == expected,
        "packaging/linux/60-device-center-input.rules does not match the models. Write it again with:\n  \
         UPDATE_UDEV_RULES=1 cargo test -p dc-protocol --test input_udev_rules\n\
         --- expected ---\n{expected}"
    );
}

// `uaccess` lets every program of the logged-in user read what the node sends. That must never be
// what is typed, so a model whose listed collection is the keyboard itself (Generic Desktop,
// Keyboard) is refused here.
#[test]
fn no_listed_interface_is_one_a_keyboard_types_on() {
    for model in models() {
        assert_ne!(
            model.usage,
            (0x0001, 0x0006),
            "{:04x}:{:04x} {} would open the typing interface",
            model.vendor,
            model.product,
            model.name
        );
    }
}

// The receivers that are listed, and no access to one that would carry what is typed.
#[test]
fn a_unifying_receiver_is_given_access_only_while_the_kernel_does_not_run_it() {
    let rules = rules();
    for product in [
        "c52b", "c532", "c539", "c53a", "c53d", "c53f", "c541", "c543", "c545", "c547", "c54d",
        "c548",
    ] {
        let line = rules
            .lines()
            .find(|l| {
                l.contains(&format!(r#"ATTRS{{idProduct}}=="{product}""#)) && l.contains("046d")
            })
            .unwrap_or_else(|| panic!("no rule for {product}"));
        let guarded = line.contains(r#"ENV{DEVICE_CENTER_KERNEL_RECEIVER}!="1""#);
        assert_eq!(guarded, ["c52b", "c532"].contains(&product), "{line}");
        assert!(
            line.contains(r#"ENV{DEVICE_CENTER_USB_INTERFACE}=="02""#),
            "{line}"
        );
    }
    assert!(
        rules.contains(r#"DRIVERS=="logitech-djreceiver", ENV{DEVICE_CENTER_KERNEL_RECEIVER}="1""#)
    );
}

// `uaccess` is given before Device Center can look at a descriptor, and to every program of this person.
#[test]
fn no_rule_is_for_a_mouse_whose_interface_nobody_has_shown() {
    let rules = rules();
    let mut without = 0;
    for model in dc_protocol::input::models().filter(|m| m.family == Family::Mchose) {
        let id = format!(
            r#"ATTRS{{idVendor}}=="{:04x}", ATTRS{{idProduct}}=="{:04x}""#,
            model.vendor, model.product
        );
        assert_eq!(rules.contains(&id), !keys_not_known(model), "{id}");
        without += usize::from(keys_not_known(model));
    }
    assert!(without > 0);
}

// On Linux a device on Bluetooth has one node for everything it sends, also for what is typed.
#[test]
fn no_rule_is_for_a_device_on_bluetooth() {
    let rules = rules();
    let on_bluetooth = dc_protocol::input::models().filter(|m| m.plug == Plug::Bluetooth);
    let mut some = false;
    for model in on_bluetooth {
        some = true;
        let id = format!(r#"ATTRS{{idProduct}}=="{:04x}""#, model.product);
        assert!(!rules.contains(&id), "{}", model.name);
    }
    assert!(some);
    assert!(!rules.contains("0005:"));
}

#[test]
fn no_rule_is_for_an_interface_that_a_mouse_types_on() {
    let rules = rules();
    let mice: Vec<_> = dc_protocol::input::models()
        .filter(|m| sends_keys_too(m))
        .collect();
    assert_ne!(mice.len(), 0);
    for model in mice {
        let ids = format!(
            r#"ATTRS{{idVendor}}=="{:04x}", ATTRS{{idProduct}}=="{:04x}""#,
            model.vendor, model.product
        );
        assert!(!rules.contains(&ids), "{}", model.name);
    }
}

// Every program that may open such a keyboard can see how deep each key is, and so what is typed. What version 0.1.30 opened stays for now.
#[test]
fn no_rule_is_for_a_keyboard_that_can_tell_how_deep_its_keys_are() {
    let rules = rules().to_lowercase();
    let mut without = BTreeSet::new();
    let mut released = BTreeSet::new();
    for model in dc_protocol::input::models().filter(|m| tells_how_deep(m)) {
        let id = format!(
            r#"attrs{{idvendor}}=="{:04x}", attrs{{idproduct}}=="{:04x}""#,
            model.vendor, model.product
        );
        assert_eq!(rules.contains(&id), rule_comes_along(model), "{id}");
        let list = if rule_comes_along(model) {
            &mut released
        } else {
            &mut without
        };
        list.insert(model.maker);
    }
    for maker in ["Wooting", "MCHOSE", "Razer"] {
        assert!(without.contains(maker), "{maker}: {without:?}");
    }
    assert!(!released.contains("Wooting") && !released.contains("MCHOSE"));
    // An Apex Pro gets one only when a release had it: these four. By their name, so that a new one can't be forgotten.
    let magnetic = |m: &&Model| m.vendor == 0x1038 && m.name.contains("Apex Pro");
    let all: Vec<_> = dc_protocol::input::models().filter(magnetic).collect();
    assert_eq!(all.len(), 11);
    for model in all {
        assert!(tells_how_deep(model), "{:04x}", model.product);
        let id = format!(r#"attrs{{idproduct}}=="{:04x}""#, model.product);
        let old = [0x1624, 0x1628, 0x1644, 0x1646].contains(&model.product);
        assert_eq!(rules.contains(&id), old, "{id}");
    }
    for vendor in ["31e3", "41e4"] {
        assert!(!rules.contains(vendor), "{vendor}");
    }
}

// A rule is given before Device Center can look at a descriptor. No source has the one of this keyboard.
#[test]
fn no_rule_is_for_a_razer_keyboard_whose_interface_nobody_has_shown() {
    let model = dc_protocol::input::find(0x1532, 0x02F0).expect("it is listed");
    assert!(interface_not_shown(model) && !rule_comes_along(model));
    assert!(!rules().contains(r#"ATTRS{idProduct}=="02f0""#));
    // Its sister was opened by a release.
    let sister = dc_protocol::input::find(0x1532, 0x02A5).expect("it is listed");
    assert!(!interface_not_shown(sister) && rule_comes_along(sister));
}

#[test]
fn every_rule_names_an_interface_by_its_number() {
    assert!(!rules().contains(r#"=="ff""#));
    let alone = r#"=="01", ATTRS{idVendor}=="373b", ATTRS{idProduct}=="124c""#;
    assert!(rules().contains(alone));
}
