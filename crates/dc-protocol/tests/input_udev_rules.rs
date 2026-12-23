//! The udev rules for mice and keyboards are made from `dc_protocol::input::models()`, so the list of
//! USB ids is typed once. After a change to the models, write the file again with:
//!
//! ```text
//! UPDATE_UDEV_RULES=1 cargo test -p dc-protocol --test input_udev_rules
//! ```

use std::collections::BTreeSet;
use std::fmt::Write as _;

use dc_protocol::input::models;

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
# Install by hand: copy to /etc/udev/rules.d/, run `sudo udevadm control --reload`, then unplug the
# device or its receiver and plug it in again.
"#;

const NODE: &str = r#"SUBSYSTEM=="hidraw", KERNEL=="hidraw*""#;
const NOTE: &str = "DEVICE_CENTER_USB_INTERFACE";

/// The whole rule file.
fn rules() -> String {
    let mut out = String::from(HEADER);
    out.push_str("\n# The interface number.\n");
    let interfaces: BTreeSet<u8> = models().map(|m| m.interface).collect();
    for n in interfaces {
        writeln!(
            out,
            r#"{NODE}, ATTRS{{bInterfaceNumber}}=="{n:02x}", ENV{{{NOTE}}}="{n:02x}""#
        )
        .unwrap_or_default();
    }
    let devices: BTreeSet<(&str, u16, u16, u8)> = models()
        .map(|m| (m.maker, m.vendor, m.product, m.interface))
        .collect();
    let mut maker = "";
    for (name, vendor, product, n) in devices {
        if name != maker {
            maker = name;
            writeln!(out, "\n# {maker}").unwrap_or_default();
        }
        writeln!(
            out,
            r#"{NODE}, ENV{{{NOTE}}}=="{n:02x}", ATTRS{{idVendor}}=="{vendor:04x}", ATTRS{{idProduct}}=="{product:04x}", TAG+="uaccess""#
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
