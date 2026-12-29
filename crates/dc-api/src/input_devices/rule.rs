//! The rule for Linux that opens one keyboard to whoever sits at the computer, for that person to read, copy and install. Device Center never
//! installs it, and opens nothing to make it: everything in it is what `sysfs` says.
//!
//! No rule of ours covers these keyboards: the ids of those that speak VIA are reused by others ("Access on Linux" in `docs/input-id-audit.md`), and a
//! magnetic keyboard of Wooting, MCHOSE, Razer, `SteelSeries`, Keychron or Lemokey can tell every program that may open it how deep each key is, and so what is typed ("Magnetic keys of Wooting" there).
//! Of one Razer keyboard no source shows what else its interface sends.
//!
//! The rule is installed with `sudo`, so nothing a device says goes into it as text: the two ids and the number of the interface are numbers
//! ([`digits`]), and its name is not in it.

use std::path::Path;

use dc_protocol::input::{Family, interface_not_shown, rule_comes_along, tells_how_deep};
use dc_transport::input::Interface;

use super::{InputSnapshot, InputState};

/// From here on a usage page is the maker's own.
const OWN_PAGES: u16 = 0xFF00;
/// The file that is in every Flatpak sandbox.
const FLATPAK_INFO: &str = "/.flatpak-info";

/// What a person can do about a keyboard that Linux does not let Device Center open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Access {
    /// There is a rule for it.
    Rule(AccessRule),
    /// There is none, for this reason.
    No(NoRule),
}

/// Why there is no rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoRule {
    /// What is typed comes over the same interface.
    TypedKeys,
    /// The system does not say for certain which interface is only for the settings.
    NotCertain,
    /// The Flatpak version opens no such device, with a rule or without.
    Flatpak,
}

impl NoRule {
    /// The reason in words.
    #[must_use]
    pub fn reason(self) -> &'static str {
        match self {
            Self::TypedKeys => {
                "What you type comes over the same connection as the settings of this keyboard. A rule would let every program you run read it, \
                 so there is none."
            }
            Self::NotCertain => {
                "Linux does not say for certain which connection of this keyboard is only for its settings, so there is no rule."
            }
            Self::Flatpak => {
                "The Flatpak version cannot open this keyboard, also with a rule. The other packages can."
            }
        }
    }
}

/// The rule for one keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessRule {
    vendor: u16,
    product: u16,
    interface: u8,
}

/// `N` hexadecimal digits, as `udev` compares them; `None` for anything else.
fn digits<const N: usize>(number: u16) -> Option<String> {
    let text = format!("{number:0N$x}");
    let sound = text.len() == N && text.bytes().all(|b| b.is_ascii_hexdigit());
    sound.then_some(text)
}

impl AccessRule {
    /// Its file. The number must stay below 73, where systemd acts on the tag.
    #[must_use]
    pub fn file(&self) -> String {
        let Self {
            vendor, product, ..
        } = self;
        format!("/etc/udev/rules.d/61-device-center-{vendor:04x}-{product:04x}.rules")
    }

    /// Whether every program that may open the keyboard can see what is typed on it: it says how deep each key is.
    #[must_use]
    pub fn shows_what_is_typed(&self) -> bool {
        dc_protocol::input::via::tells_how_deep((self.vendor, self.product))
            || dc_protocol::input::find(self.vendor, self.product).is_some_and(tells_how_deep)
    }

    /// What the rule costs: the first sentence, and the rest.
    #[must_use]
    pub fn price(&self) -> (&'static str, &'static str) {
        if self.shows_what_is_typed() {
            (
                "Every program you run can then see how deep each key is pressed, and so what you type.",
                "It can also change how the keys react and what they do. Device Center never asks how deep the keys are.",
            )
        } else {
            (
                "The price: every program you run can then change what the keys do.",
                "With some keyboards it can also read which keys are held down.",
            )
        }
    }

    /// The ids as they are written in lists: `3434:0B10`.
    #[must_use]
    pub fn ids(&self) -> String {
        format!("{:04X}:{:04X}", self.vendor, self.product)
    }

    /// The text of the file. Two rules, because `udev` matches all `ATTRS` of one on one parent: the number is on the interface, the ids are
    /// on the device above it.
    #[must_use]
    pub fn text(&self) -> Option<String> {
        let vendor = digits::<4>(self.vendor)?;
        let product = digits::<4>(self.product)?;
        let interface = digits::<2>(self.interface.into())?;
        let ids = self.ids();
        Some(format!(
            "# Device Center: the settings of the keyboard {ids}, for whoever sits at this computer.\n\
             SUBSYSTEM==\"hidraw\", KERNEL==\"hidraw*\", ATTRS{{bInterfaceNumber}}==\"{interface}\", ENV{{DEVICE_CENTER_KEYBOARD}}=\"{interface}\"\n\
             SUBSYSTEM==\"hidraw\", KERNEL==\"hidraw*\", ENV{{DEVICE_CENTER_KEYBOARD}}==\"{interface}\", ATTRS{{idVendor}}==\"{vendor}\", \
             ATTRS{{idProduct}}==\"{product}\", TAG+=\"uaccess\"\n"
        ))
    }
}

/// The keyboards for which there is such a rule: those that speak VIA and whose keys or settings Device Center knows, and the magnetic ones of which every program can ask how
/// deep their keys are, or of which no source shows what else comes there. For any other the rule would give access for nothing, or one of ours covers it.
fn is_for(interface: &Interface) -> bool {
    match interface.model.family {
        Family::Via => {
            let ids = interface.ids;
            dc_protocol::input::via::is_listed(ids) || dc_protocol::input::via::has_more(ids)
        }
        Family::Wooting | Family::MchoseHe => true,
        // Those that a release did not open already.
        Family::Razer | Family::SteelSeries => !rule_comes_along(interface.model),
        Family::RongYuan
        | Family::Logitech
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula => false,
    }
}

/// What can be done about `interface`, which Linux does not let us open. `twins`: the device has another interface that looks the same.
/// `None` for one that has nothing to do with such a rule.
fn of(interface: &Interface, twins: bool, flatpak: bool) -> Option<Access> {
    if !is_for(interface) {
        return None;
    }
    if flatpak {
        return Some(Access::No(NoRule::Flatpak));
    }
    let Some(layout) = &interface.layout else {
        return Some(Access::No(NoRule::NotCertain));
    };
    let own = |(page, _): &(u16, u16)| *page >= OWN_PAGES;
    // The one place of an MCHOSE keyboard: it was found only because nothing that is typed is in its descriptor. That of a Razer one is called
    // "consumer control" and has nothing but the report for the settings (`protocol.md` L35 of the source of `razer/hall.rs`).
    let alone = |place| layout.collections == [place];
    let named = match interface.model.family {
        Family::MchoseHe => alone((0x01, 0x00)),
        // Of one that no source describes, what Linux shows must be the settings alone.
        Family::Razer if interface_not_shown(interface.model) => alone(interface.model.usage),
        Family::Razer => alone((0x0C, 0x01)),
        Family::Via
        | Family::Wooting
        | Family::RongYuan
        | Family::Logitech
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula => false,
    };
    if !named && !layout.collections.iter().all(own) {
        return Some(Access::No(NoRule::TypedKeys));
    }
    if twins || layout.collections.is_empty() {
        return Some(Access::No(NoRule::NotCertain));
    }
    let (vendor, product) = interface.ids;
    let rule = AccessRule {
        vendor,
        product,
        interface: layout.number,
    };
    Some(
        rule.text()
            .map_or(Access::No(NoRule::NotCertain), |_| Access::Rule(rule)),
    )
}

/// A rule as the service makes it, for tests of the front ends.
#[cfg(feature = "testing")]
#[must_use]
pub fn testing_rule((vendor, product): (u16, u16), interface: u8) -> AccessRule {
    AccessRule {
        vendor,
        product,
        interface,
    }
}

/// [`of`], on this computer.
pub(super) fn here(interface: &Interface, twins: bool) -> Option<Access> {
    let flatpak = || Path::new(FLATPAK_INFO).is_file();
    cfg!(target_os = "linux")
        .then(|| of(interface, twins, flatpak()))
        .flatten()
}

impl InputSnapshot {
    /// What a person can do so that Linux lets Device Center open this keyboard; `None` for one that is open, and for one that no such rule
    /// would help.
    #[must_use]
    pub fn access(&self) -> Option<&Access> {
        self.access
            .as_ref()
            .filter(|_| self.state == InputState::NoAccess)
    }
}

#[cfg(test)]
mod tests {
    use dc_protocol::input::via;
    use dc_transport::input::Layout;

    use super::*;

    /// A Keychron K3 Pro, which the list of keyboards has.
    const LISTED: (u16, u16) = (0x3434, 0x0230);
    const RAW: (u16, u16) = (0xFF60, 0x61);

    fn keyboard(ids: (u16, u16), layout: Option<Layout>) -> Interface {
        Interface {
            model: &via::MODEL,
            ids,
            name: Some("Hobby\"\nRUN+=\"/bin/sh".to_owned()),
            identity: b"RUN+=\"/bin/sh\"".to_vec(),
            node: "hidraw3\", RUN+=\"x".to_owned(),
            layout,
        }
    }

    fn with(number: u8, collections: &[(u16, u16)]) -> Layout {
        Layout {
            number,
            collections: collections.to_vec(),
        }
    }

    fn rule(access: Option<Access>) -> AccessRule {
        match access {
            Some(Access::Rule(rule)) => rule,
            other @ (Some(Access::No(_)) | None) => panic!("{other:?}"),
        }
    }

    // The same two steps as in packaging/linux/60-device-center-input.rules. Read with udevadm verify and on fake devices with
    // scripts/check-input-udev-rules.sh.
    #[test]
    fn the_rule_opens_one_interface_of_one_product() {
        let rule = rule(of(&keyboard(LISTED, Some(with(1, &[RAW]))), false, false));
        assert_eq!(
            rule.file(),
            "/etc/udev/rules.d/61-device-center-3434-0230.rules"
        );
        let text = "\
# Device Center: the settings of the keyboard 3434:0230, for whoever sits at this computer.
SUBSYSTEM==\"hidraw\", KERNEL==\"hidraw*\", ATTRS{bInterfaceNumber}==\"01\", ENV{DEVICE_CENTER_KEYBOARD}=\"01\"
SUBSYSTEM==\"hidraw\", KERNEL==\"hidraw*\", ENV{DEVICE_CENTER_KEYBOARD}==\"01\", ATTRS{idVendor}==\"3434\", ATTRS{idProduct}==\"0230\", TAG+=\"uaccess\"
";
        assert_eq!(rule.text().unwrap(), text);
    }

    // A V1 8K, whose keys are not in the list, and whose polling rate can be changed; and one of which nothing is known.
    #[test]
    fn a_keyboard_of_which_only_settings_are_known_has_a_rule_too() {
        let layout = || Some(with(1, &[RAW]));
        let v1 = rule(of(&keyboard((0x3434, 0x0F10), layout()), false, false));
        assert!(v1.text().unwrap().contains("ATTRS{idProduct}==\"0f10\""));
        let other = of(&keyboard((0x3434, 0xFFFF), layout()), false, false);
        assert!(!matches!(other, Some(Access::Rule(_))));
    }

    #[test]
    fn a_keyboard_that_tells_how_deep_keys_are_has_another_price() {
        let ids = (0x31E3, 0x1340);
        let keyboard = Interface {
            model: dc_protocol::input::find(ids.0, ids.1).unwrap(),
            ..keyboard(ids, Some(with(2, &[(0xFF55, 1)])))
        };
        let wooting = rule(of(&keyboard, false, false));
        assert!(wooting.price().0.ends_with("so what you type."));
        assert!(
            wooting
                .text()
                .unwrap()
                .contains("ATTRS{idProduct}==\"1340\"")
        );
        // The settings of an MCHOSE keyboard are on no page of the maker's, and are alone there.
        let ids = (0x41E4, 0x2132);
        let mchose = |collections| Interface {
            model: dc_protocol::input::find(ids.0, ids.1).unwrap(),
            ..self::keyboard(ids, Some(with(1, collections)))
        };
        let alone = rule(of(&mchose(&[(1, 0)]), false, false));
        assert_eq!(alone.price(), wooting.price());
        let typed = of(&mchose(&[(1, 0), (1, 6)]), false, false);
        assert_eq!(typed, Some(Access::No(NoRule::TypedKeys)));
        // The same of a Razer one that no release opened: nothing else is on the interface with its settings. For the older ones a rule comes along.
        let razer = |product, collections| Interface {
            model: dc_protocol::input::find(0x1532, product).unwrap(),
            ..self::keyboard((0x1532, product), Some(with(3, collections)))
        };
        for product in [0x02B0, 0x02CF, 0x02D0, 0x02D8, 0x02E5, 0x02E6] {
            let alone = rule(of(&razer(product, &[(0x0C, 1)]), false, false));
            assert_eq!(alone.price(), wooting.price());
            let typed = of(&razer(product, &[(0x0C, 1), (1, 6)]), false, false);
            assert_eq!(typed, Some(Access::No(NoRule::TypedKeys)));
        }
        assert_eq!(of(&razer(0x02A6, &[(0x0C, 1)]), false, false), None);
        // One whose interface no source describes: only when Linux shows the settings alone there.
        let plain = rule(of(&razer(0x02F0, &[(1, 0)]), false, false));
        assert!(!plain.shows_what_is_typed() && plain.price() != wooting.price());
        for all in [
            &[(1, 0), (1, 6)],
            &[(1, 0), (0x0C, 1)],
            &[(1, 0), (1, 0x80)],
        ] {
            let typed = of(&razer(0x02F0, all), false, false);
            assert_eq!(typed, Some(Access::No(NoRule::TypedKeys)));
        }
        // An Apex Pro has a place of its own for its settings; one that a rule comes along for has none to copy.
        let apex = |product, collections| Interface {
            model: dc_protocol::input::find(0x1038, product).unwrap(),
            ..self::keyboard((0x1038, product), Some(with(1, collections)))
        };
        for product in [0x1640, 0x1610, 0x1614, 0x1642, 0x1626, 0x1630, 0x1632] {
            let alone = rule(of(&apex(product, &[(0xFFC0, 1)]), false, false));
            assert_eq!(alone.price(), wooting.price());
            let typed = of(&apex(product, &[(0xFFC0, 1), (1, 6)]), false, false);
            assert_eq!(typed, Some(Access::No(NoRule::TypedKeys)));
        }
        for product in [0x1624, 0x1628, 0x1644, 0x1646] {
            assert_eq!(of(&apex(product, &[(0xFFC0, 1)]), false, false), None);
        }
        let via = rule(of(
            &self::keyboard(LISTED, Some(with(1, &[RAW]))),
            false,
            false,
        ));
        assert!(!via.shows_what_is_typed() && via.price() != wooting.price());
    }

    // `A9 30` asks a magnetic keyboard of Keychron or Lemokey how deep a key is: any program with the rule can. A Q1 HE, a K2 HE and a P1 HE; and two with
    // ordinary switches.
    #[test]
    fn a_magnetic_keyboard_with_via_has_that_price_too() {
        let of = |ids| rule(of(&keyboard(ids, Some(with(1, &[RAW]))), false, false));
        for ids in [(0x3434, 0x0B10), (0x3434, 0x0E20), (0x362D, 0x0610)] {
            let magnetic = of(ids);
            assert!(magnetic.shows_what_is_typed(), "{ids:04X?}");
            assert!(magnetic.price().0.ends_with("so what you type."));
        }
        for ids in [LISTED, (0x3434, 0x0106)] {
            assert!(!of(ids).shows_what_is_typed(), "{ids:04X?}");
        }
    }

    #[test]
    fn there_is_none_where_keys_are_typed_or_it_is_not_certain() {
        let no = |layout, twins, flatpak| match of(&keyboard(LISTED, layout), twins, flatpak) {
            Some(Access::No(why)) => why,
            other @ (Some(Access::Rule(_)) | None) => panic!("{other:?}"),
        };
        // A keyboard, media keys, a mouse, and a page that is no maker's, beside the settings or alone.
        for typed in [(1, 6), (0x0C, 1), (1, 2), (0xFEFF, 1)] {
            for all in [&[RAW, typed][..], &[typed, RAW], &[typed]] {
                assert_eq!(
                    no(Some(with(1, all)), false, false),
                    NoRule::TypedKeys,
                    "{all:?}"
                );
            }
        }
        assert_eq!(no(None, false, false), NoRule::NotCertain);
        assert_eq!(no(Some(with(1, &[])), false, false), NoRule::NotCertain);
        assert_eq!(no(Some(with(1, &[RAW])), true, false), NoRule::NotCertain);
        assert_eq!(no(Some(with(1, &[RAW])), false, true), NoRule::Flatpak);
    }

    #[test]
    fn a_device_that_we_have_no_settings_for_gets_none() {
        let unknown = keyboard((0x3434, 0xFFFF), Some(with(1, &[RAW])));
        assert_eq!(of(&unknown, false, false), None);
        let mouse = Interface {
            model: dc_protocol::input::find(0x1532, 0x00AB).unwrap(),
            ..keyboard((0x1532, 0x00AB), Some(with(0, &[RAW])))
        };
        assert_eq!(of(&mouse, false, false), None);
    }

    // The keyboard above has a name, an identity and a node that would end the string and add a command.
    #[test]
    fn nothing_a_device_says_is_in_the_text_but_digits() {
        for (ids, number) in [(LISTED, 0), (LISTED, 1), (LISTED, 0x0A), (LISTED, u8::MAX)] {
            let text = rule(of(&keyboard(ids, Some(with(number, &[RAW]))), false, false));
            let (text, file) = (text.text().unwrap(), text.file());
            assert_eq!(text.lines().count(), 3);
            for bad in [
                "RUN", "/bin", "Hobby", "PROGRAM", "IMPORT", ";", "$", "%", "`", "\\",
            ] {
                assert!(!text.contains(bad) && !file.contains(bad), "{bad}");
            }
            // Every quoted value is one of ours or hexadecimal digits.
            let ours = ["hidraw", "hidraw*", "uaccess"];
            let quoted = text.split('"').skip(1).step_by(2);
            for value in quoted {
                let hex =
                    matches!(value.len(), 2 | 4) && value.bytes().all(|b| b.is_ascii_hexdigit());
                assert!(hex || ours.contains(&value), "{value}");
            }
        }
        assert_eq!(digits::<4>(0xABCD).as_deref(), Some("abcd"));
        assert_eq!(digits::<4>(1).as_deref(), Some("0001"));
        assert_eq!(digits::<2>(0x100), None, "three digits are no interface");
    }
}
