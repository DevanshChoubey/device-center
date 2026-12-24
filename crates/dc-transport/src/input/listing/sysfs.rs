//! Linux: from `sysfs`, which needs no permission. No node in `/dev` is opened.
//!
//! The kernel has an input device for each thing a HID device can do, below that HID device, which is below the USB
//! interface, or below the Bluetooth link. What it can do is in its `capabilities`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use dc_core::peripheral::is_mouse_with_keys;
use dc_protocol::input::Kind;

use super::{Listed, Way};
use crate::hid::hidraw::{identity, names, text, usb_ids};
use crate::hid::{HidError, SystemEntry};
use crate::input::{HidrawInput, InputBus as _, Interface};

/// The most characters of a name that are shown.
const LONGEST_NAME: usize = 64;

// The numbers are those of the kernel's `input-event-codes.h`.
const EV_REL: usize = 0x02;
const REL_X: usize = 0x00;
const REL_Y: usize = 0x01;
const BTN_LEFT: usize = 0x110;
const BTN_TOOL_PEN: usize = 0x140;
const LED_CAPSL: usize = 0x01;
const INPUT_PROP_POINTING_STICK: usize = 0x05;
/// Escape, the digits, and the letters up to S. `udev` takes a device with all of them for a keyboard, too.
const TYPED: std::ops::RangeInclusive<usize> = 1..=31;

/// The text of a HID device's `uevent`. A name in it may be in any encoding.
pub(in crate::input) fn uevent(hid: &Path) -> Option<String> {
    let bytes = fs::read(hid.join("uevent")).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The name in a HID device's `uevent`, made safe to show.
pub(in crate::input) fn hid_name(uevent: &str) -> Option<String> {
    clean(uevent.lines().find_map(|l| l.strip_prefix("HID_NAME="))?)
}

/// A name on one line, without characters that are not seen or that turn the text around, and not too long: it
/// comes from the device. The kernel puts the maker before the product, which often starts with the maker again.
fn clean(name: &str) -> Option<String> {
    let visible: String = name
        .chars()
        .map(|c| match c {
            '\u{ad}'
            | '\u{61c}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let mut words: Vec<&str> = visible.split_whitespace().collect();
    let twice = (1..=words.len() / 2).find(|n| {
        let (maker, rest) = words.split_at(*n);
        let again = rest.iter().take(*n);
        maker
            .iter()
            .zip(again)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    });
    words.drain(..twice.unwrap_or(0));
    let name = words.join(" ");
    let short: String = name.chars().take(LONGEST_NAME).collect();
    let short = short.trim_end();
    (!short.is_empty()).then(|| short.to_owned())
}

/// A set of the kernel's numbers, as a file in `capabilities` has it.
struct Bits(Vec<u64>);

impl Bits {
    /// Empty when the file is missing or is not one.
    fn read(dir: &Path, name: &str) -> Self {
        // Words of this program's width, the highest first.
        let words: Option<Vec<u64>> = text(dir, name)
            .unwrap_or_default()
            .split_whitespace()
            .rev()
            .map(|word| u64::from_str_radix(word, 16).ok())
            .collect();
        Self(words.unwrap_or_default())
    }

    fn has(&self, number: usize) -> bool {
        let width = usize::BITS as usize;
        let (word, bit) = (
            number.checked_div(width),
            number.checked_rem(width).unwrap_or(0),
        );
        word.and_then(|at| self.0.get(at))
            .and_then(|word| word.checked_shr(u32::try_from(bit).ok()?))
            .is_some_and(|word| word & 1 == 1)
    }
}

/// What an input device can do.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, each from its own bits of the kernel"
)]
#[derive(Debug, Clone, Copy, Default)]
struct Can {
    point: bool,
    write: bool,
    /// It has the light of the Caps Lock key.
    caps_light: bool,
    /// It is a drawing tablet.
    pen: bool,
}

impl Can {
    fn read(input: &Path) -> Self {
        let set = |name: &str| Bits::read(&input.join("capabilities"), name);
        let (ev, key, rel) = (set("ev"), set("key"), set("rel"));
        let stick = Bits::read(input, "properties").has(INPUT_PROP_POINTING_STICK);
        Self {
            point: ev.has(EV_REL)
                && rel.has(REL_X)
                && rel.has(REL_Y)
                && key.has(BTN_LEFT)
                && !stick,
            write: TYPED.into_iter().all(|k| key.has(k)),
            caps_light: set("led").has(LED_CAPSL),
            pen: key.has(BTN_TOOL_PEN),
        }
    }

    fn with(self, other: Self) -> Self {
        Self {
            point: self.point || other.point,
            write: self.write || other.write,
            caps_light: self.caps_light || other.caps_light,
            pen: self.pen || other.pen,
        }
    }

    /// Mice have keys for their macros, and keyboards move the pointer. The light tells: a mouse has none.
    fn kind(self) -> Option<Kind> {
        match (self.point, self.write) {
            (true, true) if self.caps_light => Some(Kind::Keyboard),
            (true, _) => Some(Kind::Mouse),
            (false, true) => Some(Kind::Keyboard),
            (false, false) => None,
        }
    }
}

/// Where a HID device is.
struct Place {
    /// The directory that all parts of one device share.
    device: PathBuf,
    way: Way,
    /// Which USB interface it is on.
    interface: u8,
}

/// One HID device that is a mouse or a keyboard, or both.
struct Function {
    hid: PathBuf,
    uevent: String,
    ids: (u16, u16),
    can: Can,
}

/// The ids of a HID device on `bus`, by the kernel's number of that.
pub(in crate::input) fn ids_on(uevent: &str, bus: &str) -> Option<(u16, u16)> {
    let id = uevent.lines().find_map(|l| l.strip_prefix("HID_ID="))?;
    let (found, ids) = id.trim().split_once(':')?;
    let (vendor, product) = ids.split_once(':')?;
    let number = |hex: &str| u16::try_from(u32::from_str_radix(hex, 16).ok()?).ok();
    (found == bus).then_some((number(vendor)?, number(product)?))
}

fn place(hid: &Path, uevent: &str) -> Option<(Place, (u16, u16))> {
    // Below a USB adapter: not a USB device.
    if let Some(ids) = ids_on(uevent, "0005") {
        let place = Place {
            device: hid.to_owned(),
            way: Way::Bluetooth,
            interface: 0,
        };
        return Some((place, ids));
    }
    let ids = usb_ids(uevent)?;
    let above = hid.parent()?;
    // The driver of a receiver makes a HID device for each device behind it, below its own.
    if above.join("report_descriptor").exists() {
        let place = Place {
            device: hid.to_owned(),
            way: Way::Receiver,
            interface: 0,
        };
        return Some((place, ids));
    }
    // One that a program made has no interface.
    let interface = u8::from_str_radix(&text(above, "bInterfaceNumber")?, 16).ok()?;
    let place = Place {
        device: above.parent()?.to_owned(),
        way: Way::Usb,
        interface,
    };
    Some((place, ids))
}

/// The USB device that a HID device is on.
fn usb_of(hid: &Path) -> Option<&Path> {
    hid.ancestors()
        .find(|dir| dir.join("bInterfaceNumber").exists())?
        .parent()
}

/// Whether it is a part of the computer: it, and every hub up to the computer, cannot be unplugged.
fn built_in(usb: &Path) -> bool {
    let root = |dir: &&Path| {
        dir.file_name()
            .is_none_or(|n| n.to_string_lossy().starts_with("usb"))
    };
    usb.ancestors()
        .take_while(|dir| !root(dir))
        .all(|dir| text(dir, "removable").as_deref() == Some("fixed"))
}

/// Whether a USB device plays or records sound or pictures: a headset or a webcam, which may say that it has all
/// keys. A keyboard with a sound card still says that it is one before the system starts (the boot protocol).
fn only_media(usb: &Path, functions: &BTreeMap<u8, Vec<Function>>) -> bool {
    const SOUND: &str = "01";
    const PICTURES: &str = "0e";
    const BOOT: &str = "01";
    let class = |i: &String| text(&usb.join(i), "bInterfaceClass");
    let media = names(usb)
        .iter()
        .any(|i| class(i).is_some_and(|c| c == SOUND || c == PICTURES));
    let boot = |f: &Function| {
        let interface = f.hid.parent();
        interface
            .and_then(|i| text(i, "bInterfaceSubClass"))
            .as_deref()
            == Some(BOOT)
    };
    media && !functions.values().flatten().any(boot)
}

/// The slot of the device `hid` at the receiver that it is below. The driver gives it the path of the receiver's own
/// HID device, `:` and the slot (torvalds/linux 204d9a62, `drivers/hid/hid-logitech-dj.c`,
/// `logi_dj_recv_add_djhid_device`); the slot is the number in the receiver's reports, from 1 to 7
/// (`DJ_DEVICE_INDEX_MAX`).
pub(in crate::input) fn slot_of(hid: &Path, own: &str) -> Option<u8> {
    const SLOTS: std::ops::RangeInclusive<u8> = 1..=7;
    fn path(uevent: &str) -> Option<&str> {
        uevent.lines().find_map(|l| l.strip_prefix("HID_PHYS="))
    }
    let above = uevent(hid.parent()?)?;
    let above = path(&above).filter(|p| !p.is_empty())?;
    let slot = path(own)?.strip_prefix(above)?.strip_prefix(':')?;
    slot.parse().ok().filter(|s| SLOTS.contains(s))
}

/// The entries of a HID device in the kernel's list of batteries.
pub(in crate::input) fn batteries(hid: &Path, unique: Option<&String>) -> Vec<SystemEntry> {
    let supplies = hid.join("power_supply");
    let mut found: Vec<SystemEntry> = names(&supplies)
        .into_iter()
        .map(|name| {
            let serial = text(&supplies.join(&name), "serial_number");
            let serials = match serial {
                Some(serial) => vec![serial],
                None => unique.cloned().into_iter().chain([String::new()]).collect(),
            };
            SystemEntry { name, serials }
        })
        .collect();
    // The system also lists Bluetooth devices whose battery the kernel does not know, by their address.
    if found.is_empty()
        && let Some(unique) = unique
    {
        found.push(SystemEntry {
            name: String::new(),
            serials: vec![unique.clone()],
        });
    }
    found
}

/// The number the kernel has from the device: a serial number, or a Bluetooth address.
pub(in crate::input) fn unique(uevent: &str) -> Option<String> {
    let line = uevent.lines().find_map(|l| l.strip_prefix("HID_UNIQ="))?;
    let number = line.trim();
    (!number.is_empty()).then(|| number.to_owned())
}

/// [`Listed::identity`] of a device on Bluetooth.
pub(in crate::input) fn own_identity((vendor, product): (u16, u16), uevent: &str) -> Vec<u8> {
    let number = unique(uevent).unwrap_or_default();
    format!("bluetooth {vendor:04x}:{product:04x} place  serial {number}").into_bytes()
}

/// The parts of one device, by their interface.
struct Group {
    way: Way,
    functions: BTreeMap<u8, Vec<Function>>,
}

impl Group {
    fn listed(&self, device: &Path, known: &[Interface]) -> Option<Listed> {
        let on_usb = match self.way {
            Way::Bluetooth => None,
            Way::Usb | Way::Receiver => {
                Some(usb_of(&self.functions.values().flatten().next()?.hid)?)
            }
        };
        let media = |usb| self.way == Way::Usb && only_media(usb, &self.functions);
        if on_usb.is_some_and(|usb| built_in(usb) || media(usb)) {
            return None;
        }
        if self.functions.values().flatten().any(|f| f.can.pen) {
            return None;
        }
        // A receiver of a mouse and a keyboard, a mouse with macro keys and a keyboard that moves the pointer look
        // the same: the first interface is the best the system says.
        let (first, kind) = self.functions.values().find_map(|on_one| {
            let can = on_one.iter().fold(Can::default(), |all, f| all.with(f.can));
            Some((on_one.first()?, can.kind()?))
        })?;
        let number = unique(&first.uevent);
        let (vendor, product) = first.ids;
        let above = match self.way {
            Way::Usb | Way::Bluetooth => None,
            Way::Receiver => Some(usb_ids(&uevent(device.parent()?)?)?),
        };
        let receiver = match above {
            Some((vendor, product)) => Some(identity(vendor, product, on_usb?)?),
            None => None,
        };
        let points = self.functions.values().flatten().any(|f| f.can.point);
        let kind = match above {
            Some(above) if points && is_mouse_with_keys(above, product) => Kind::Mouse,
            Some(_) | None => kind,
        };
        let slot = above.and_then(|_| slot_of(&first.hid, &first.uevent));
        let identity = match self.way {
            Way::Usb => identity(vendor, product, device)?,
            Way::Bluetooth => own_identity(first.ids, &first.uevent),
            Way::Receiver => {
                // Behind a receiver the end of the path is the device's place there.
                let path = first
                    .uevent
                    .lines()
                    .find_map(|l| l.strip_prefix("HID_PHYS="));
                let place = path.and_then(|p| p.rsplit_once(':')).map_or("", |(_, p)| p);
                let number = number.as_deref().unwrap_or_default();
                let mut own = receiver.clone()?;
                own.extend_from_slice(
                    format!(" {vendor:04x}:{product:04x} place {place} serial {number}").as_bytes(),
                );
                own
            }
        };
        let usb_identity = receiver.as_ref().unwrap_or(&identity);
        let model = known
            .iter()
            .find(|i| on_usb.is_some() && i.identity == *usb_identity)
            .map(|i| i.model);
        let address = number.filter(|_| on_usb.is_none());
        Some(Listed {
            name: hid_name(&first.uevent),
            kind: match (model, self.way) {
                (Some(model), Way::Usb) => model.kind,
                (Some(_) | None, _) => kind,
            },
            way: self.way,
            ids: first.ids,
            identity,
            receiver,
            slot,
            model,
            batteries: self
                .functions
                .values()
                .flatten()
                .flat_map(|f| batteries(&f.hid, address.as_ref()))
                .collect(),
        })
    }
}

/// The parts of every device below `inputs`, by the directory of the device.
fn groups(inputs: &Path) -> BTreeMap<PathBuf, Group> {
    let mut functions: BTreeMap<PathBuf, Can> = BTreeMap::new();
    for name in names(inputs) {
        if !name.starts_with("input") {
            continue;
        }
        let Ok(input) = fs::canonicalize(inputs.join(&name)) else {
            continue;
        };
        // `<HID device>/input/input<number>`.
        let Some(hid) = input.parent().and_then(Path::parent) else {
            continue;
        };
        let can = Can::read(&input);
        if can.kind().is_some() || can.pen {
            let all = functions.entry(hid.to_owned()).or_default();
            *all = all.with(can);
        }
    }
    let mut groups: BTreeMap<PathBuf, Group> = BTreeMap::new();
    for (hid, can) in functions {
        let Some(uevent) = uevent(&hid) else { continue };
        let Some((place, ids)) = place(&hid, &uevent) else {
            continue;
        };
        let group = groups.entry(place.device).or_insert_with(|| Group {
            way: place.way,
            functions: BTreeMap::new(),
        });
        let on_one = group.functions.entry(place.interface).or_default();
        on_one.push(Function {
            hid,
            uevent,
            ids,
            can,
        });
    }
    groups
}

/// The mice and keyboards of the `sysfs` at `sys`.
pub(super) fn connected_at(sys: &Path) -> Result<Vec<Listed>, HidError> {
    let inputs = sys.join("class/input");
    match fs::read_dir(&inputs) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(HidError::Os(e.kind().to_string())),
    }
    // Without `/dev`: nothing is opened here.
    let known = HidrawInput::at(sys, "").interfaces()?;
    let mut found: Vec<Listed> = groups(&inputs)
        .iter()
        .filter_map(|(device, group)| group.listed(device, &known))
        .collect();
    // A receiver is not a device beside those behind it.
    let receivers: Vec<Vec<u8>> = found.iter().filter_map(|d| d.receiver.clone()).collect();
    found.retain(|d| !receivers.contains(&d.identity));
    found.sort_by(|a, b| (&a.name, &a.identity).cmp(&(&b.name, &b.identity)));
    Ok(found)
}

#[cfg(test)]
mod tests;
