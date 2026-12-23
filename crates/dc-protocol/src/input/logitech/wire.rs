//! The reports: what may be sent, byte for byte, and how an answer is matched.
//!
//! A report carries a feature's index, not its id. So a report to a feature is checked with the id beside it
//! ([`command_of_feature`]): its function and parameters must be the ones listed for that feature. That the index
//! is that feature's is up to the conversation, which uses only what the device answered to the lookup.

use crate::input::guard::{Proof, Purpose, Sent};

const SHORT: u8 = 0x10;
const LONG: u8 = 0x11;
pub(super) const SHORT_LENGTH: usize = 7;
pub(super) const LONG_LENGTH: usize = 20;
/// Tells our answers from other programs' ones. 0 is what a device says by itself, 1 the Linux kernel; others
/// are taken by other programs (`docs/input-id-audit.md`).
pub(super) const SOFTWARE_ID: u8 = 0x0C;
/// The device index of a device that is not behind a receiver.
pub(super) const DIRECT: u8 = 0xFF;
/// The slots of a receiver.
pub(super) const SLOTS: std::ops::RangeInclusive<u8> = 1..=6;
/// The index of the root feature, which says where the others are.
pub(super) const ROOT: u8 = 0;
/// No device has more features than this. It keeps every index apart from the receiver's own register
/// commands (0x80 and up), so no report we build can be one.
pub(super) const LAST_INDEX: u8 = 0x3F;
/// The mark a ping carries, to which the slot is added. An answer must give it back.
pub(super) const MARK: u8 = 0x50;

pub(super) const ROOT_FEATURE: u16 = 0x0000;
pub(super) const DEVICE_NAME: u16 = 0x0005;
pub(super) const BATTERY_STATUS: u16 = 0x1000;
pub(super) const UNIFIED_BATTERY: u16 = 0x1004;
pub(super) const SMART_SHIFT: u16 = 0x2110;
pub(super) const SMART_SHIFT_ENHANCED: u16 = 0x2111;
pub(super) const ADJUSTABLE_DPI: u16 = 0x2201;
pub(super) const REPORT_RATE: u16 = 0x8060;
pub(super) const COLOR_LED_EFFECTS: u16 = 0x8070;
pub(super) const ONBOARD_PROFILES: u16 = 0x8100;

/// The features that may be looked up.
const LOOKED_UP: &[u16] = &[
    DEVICE_NAME,
    BATTERY_STATUS,
    UNIFIED_BATTERY,
    SMART_SHIFT,
    SMART_SHIFT_ENHANCED,
    ADJUSTABLE_DPI,
    REPORT_RATE,
    COLOR_LED_EFFECTS,
    ONBOARD_PROFILES,
];

/// The most bytes of a name that are asked for.
pub(super) const NAME_BYTES: u8 = 64;
/// How many bytes of a name one answer holds.
pub(super) const NAME_PART: u8 = 16;
/// The most light zones and effects of one zone that are asked about.
pub(super) const ZONES: u8 = 4;
pub(super) const EFFECTS: u8 = 16;
/// Resolutions from here on are not resolutions: in a list they say the step of a range.
pub(super) const DPI_STEP: u16 = 0xE000;
/// The sensor whose resolution is read and set: the first.
pub(super) const SENSOR: u8 = 0;

/// Light effects whose parameters are built here, by their id.
pub(super) const OFF: u8 = 0x00;
pub(super) const STATIC: u8 = 0x01;
pub(super) const CYCLE: u8 = 0x03;
pub(super) const BREATHE: u8 = 0x0A;

/// The numbers our commands have in [`SENT`]. They are our own: apart from every feature id on the list of what
/// is never sent.
const LOOK_UP: u16 = 0xF000;
const PING: u16 = 0xF001;
const NAME_LENGTH: u16 = 0xF010;
const NAME_TEXT: u16 = 0xF011;
const NAME_KIND: u16 = 0xF012;
const LEVEL_STATUS: u16 = 0xF020;
const UNIFIED_CAPABILITIES: u16 = 0xF021;
const UNIFIED_STATUS: u16 = 0xF022;
const ONBOARD_MODE: u16 = 0xF030;
const DPI_LIST: u16 = 0xF040;
const DPI_GET: u16 = 0xF041;
const DPI_SET: u16 = 0xF042;
const RATE_LIST: u16 = 0xF050;
const RATE_GET: u16 = 0xF051;
const RATE_SET: u16 = 0xF052;
const WHEEL_GET: u16 = 0xF060;
const WHEEL_SET: u16 = 0xF061;
const WHEEL2_GET: u16 = 0xF062;
const WHEEL2_SET: u16 = 0xF063;
const LIGHT_INFO: u16 = 0xF070;
const LIGHT_ZONE: u16 = 0xF071;
const LIGHT_EFFECT_INFO: u16 = 0xF072;
const LIGHT_GET: u16 = 0xF073;
const LIGHT_SET: u16 = 0xF074;

macro_rules! dump {
    ($at:literal) => {
        concat!(
            "https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/docs/devices/",
            $at
        )
    };
}
macro_rules! linux {
    ($at:literal) => {
        concat!(
            "https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/",
            $at
        )
    };
}
macro_rules! ratbag {
    ($at:literal) => {
        concat!(
            "https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/",
            $at
        )
    };
}
macro_rules! logiops {
    ($at:literal) => {
        concat!(
            "https://github.com/PixlOne/logiops/blob/d3a6685e67415657dba2183685abcdbefaf6e7be/src/logid/",
            $at
        )
    };
}
macro_rules! bolt_uhid {
    ($at:literal) => {
        concat!(
            "https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/",
            $at
        )
    };
}

/// A command with its two sources: one of a real device, then one from code.
const fn sent(
    command: u16,
    name: &'static str,
    purpose: Purpose,
    real: &'static str,
    code: &'static str,
) -> Sent {
    Sent {
        command,
        name,
        purpose,
        proofs: [
            Proof {
                url: real,
                real: true,
            },
            Proof {
                url: code,
                real: false,
            },
        ],
    }
}

const fn ask(command: u16, name: &'static str, real: &'static str, code: &'static str) -> Sent {
    sent(command, name, Purpose::Ask, real, code)
}

const fn set(
    command: u16,
    name: &'static str,
    read_back: u16,
    real: &'static str,
    code: &'static str,
) -> Sent {
    sent(command, name, Purpose::Change { read_back }, real, code)
}

/// Everything we send.
pub static SENT: &[Sent] = &[
    ask(
        PING,
        "ping",
        dump!("MX%20Keys%20S%20B378.text#L8"),
        linux!("hid-logitech-hidpp.c#L982-L1022"),
    ),
    ask(
        LOOK_UP,
        "index of a feature",
        dump!("MX%20Keys%20S%20B378.text#L16-L33"),
        linux!("hid-logitech-hidpp.c#L960-L980"),
    ),
    ask(
        NAME_LENGTH,
        "length of the name",
        dump!("MX%20Keys%20S%20B378.text#L24-L25"),
        linux!("hid-logitech-hidpp.c#L1084-L1110"),
    ),
    ask(
        NAME_TEXT,
        "part of the name",
        dump!("MX%20Keys%20S%20B378.text#L24-L25"),
        linux!("hid-logitech-hidpp.c#L1112-L1138"),
    ),
    ask(
        NAME_KIND,
        "kind of device",
        dump!("MX%20Keys%20S%20B378.text#L26"),
        bolt_uhid!("src/hidpp/raw.rs#L354-L363"),
    ),
    ask(
        LEVEL_STATUS,
        "battery level and status",
        dump!("MX%20Master%203%20Wireless%20Mouse%204082.txt#L33-L34"),
        linux!("hid-logitech-hidpp.c#L1266-L1296"),
    ),
    ask(
        UNIFIED_CAPABILITIES,
        "what the battery can say",
        bolt_uhid!("README.md#L109-L110"),
        linux!("hid-logitech-hidpp.c#L1593-L1641"),
    ),
    ask(
        UNIFIED_STATUS,
        "battery state",
        dump!("MX%20Keys%20S%20B378.text#L32-L33"),
        linux!("hid-logitech-hidpp.c#L1685-L1713"),
    ),
    ask(
        ONBOARD_MODE,
        "whether onboard profiles are on",
        dump!("G502%20Lightspeed%20Wireless%20Gaming%20Mouse%20407F.txt#L40-L41"),
        ratbag!("hidpp20.c#L2058-L2080"),
    ),
    ask(
        DPI_LIST,
        "resolutions of the sensor",
        dump!("G502%20Lightspeed%20Wireless%20Gaming%20Mouse%20407F.txt#L49-L51"),
        ratbag!("hidpp20.c#L1532-L1578"),
    ),
    ask(
        DPI_GET,
        "resolution",
        dump!("G502%20Lightspeed%20Wireless%20Gaming%20Mouse%20407F.txt#L49-L51"),
        ratbag!("hidpp20.c#L1581-L1602"),
    ),
    set(
        DPI_SET,
        "set resolution",
        DPI_GET,
        dump!("G502%20Lightspeed%20Wireless%20Gaming%20Mouse%20407F.txt#L49-L51"),
        ratbag!("hidpp20.c#L1663-L1690"),
    ),
    ask(
        RATE_LIST,
        "report rates",
        dump!("G502%20Lightspeed%20Wireless%20Gaming%20Mouse%20407F.txt#L45-L48"),
        ratbag!("hidpp20.c#L1709-L1733"),
    ),
    ask(
        RATE_GET,
        "report rate",
        dump!("G502%20Lightspeed%20Wireless%20Gaming%20Mouse%20407F.txt#L45-L48"),
        ratbag!("hidpp20.c#L1735-L1759"),
    ),
    set(
        RATE_SET,
        "set report rate",
        RATE_GET,
        dump!("G502%20Lightspeed%20Wireless%20Gaming%20Mouse%20407F.txt#L45-L48"),
        ratbag!("hidpp20.c#L1761-L1786"),
    ),
    ask(
        WHEEL_GET,
        "wheel mode",
        dump!("MX%20Master%203S%20B034.txt#L49-L52"),
        logiops!("backend/hidpp20/features/SmartShift.cpp#L48-L60"),
    ),
    set(
        WHEEL_SET,
        "set wheel mode",
        WHEEL_GET,
        dump!("MX%20Master%203S%20B034.txt#L49-L52"),
        logiops!("backend/hidpp20/features/SmartShift.cpp#L75-L82"),
    ),
    ask(
        WHEEL2_GET,
        "wheel mode, enhanced",
        dump!("MX%20Anywhere%203%204090.txt#L47-L49"),
        logiops!("backend/hidpp20/features/SmartShift.cpp#L95-L105"),
    ),
    set(
        WHEEL2_SET,
        "set wheel mode, enhanced",
        WHEEL2_GET,
        dump!("MX%20Anywhere%203%204090.txt#L47-L49"),
        logiops!("backend/hidpp20/features/SmartShift.cpp#L107-L117"),
    ),
    ask(
        LIGHT_INFO,
        "lights",
        dump!("G733%20Gaming%20Headset%200AFE.text#L22-L28"),
        ratbag!("hidpp20.c#L879-L905"),
    ),
    ask(
        LIGHT_ZONE,
        "light zone",
        dump!("G733%20Gaming%20Headset%200AFE.text#L22-L28"),
        ratbag!("hidpp20.c#L907-L933"),
    ),
    ask(
        LIGHT_EFFECT_INFO,
        "effect a zone can do",
        dump!("G733%20Gaming%20Headset%200AFE.text#L22-L28"),
        ratbag!("hidpp20.c#L995-L1030"),
    ),
    ask(
        LIGHT_GET,
        "effect of a zone",
        dump!("G733%20Gaming%20Headset%200AFE.text#L22-L28"),
        ratbag!("hidpp20.c#L1064-L1105"),
    ),
    set(
        LIGHT_SET,
        "set effect of a zone",
        LIGHT_GET,
        dump!("G502%20Lightspeed%20Wireless%20Gaming%20Mouse%20407F.txt#L36"),
        ratbag!("hidpp20.c#L1032-L1062"),
    ),
];

/// The function of a command, in the high half of a byte, with our software id.
const fn function(number: u8) -> u8 {
    (number << 4) | SOFTWARE_ID
}

/// A short report.
pub(super) fn short(device: u8, index: u8, number: u8, params: [u8; 3]) -> Vec<u8> {
    let [a, b, c] = params;
    vec![SHORT, device, index, function(number), a, b, c]
}

/// A long report; `params` are at most 16 and the rest is 0.
pub(super) fn long(device: u8, index: u8, number: u8, params: &[u8]) -> Vec<u8> {
    let mut report = vec![LONG, device, index, function(number)];
    report.extend(params.iter().take(16));
    report.resize(LONG_LENGTH, 0);
    report
}

/// The parts of a report that is addressed as ours: device, index, function, parameters.
fn parts(bytes: &[u8]) -> Option<(u8, u8, u8, &[u8])> {
    let &[id, device, index, byte, ref params @ ..] = bytes else {
        return None;
    };
    let length = match id {
        SHORT => SHORT_LENGTH,
        LONG => LONG_LENGTH,
        _ => return None,
    };
    let ours = (SLOTS.contains(&device) || device == DIRECT) && byte & 0x0F == SOFTWARE_ID;
    (ours && bytes.len() == length).then_some((device, index, byte >> 4, params))
}

/// The number of a question to the root feature: looking a listed feature up, or the ping.
fn root_command(bytes: &[u8]) -> Option<u16> {
    let (device, index, number, params) = parts(bytes)?;
    let &[a, b, c] = params else { return None };
    if index != ROOT {
        return None;
    }
    match number {
        0 if LOOKED_UP.contains(&u16::from_be_bytes([a, b])) && c == 0 => Some(LOOK_UP),
        1 if (a, b) == (0, 0) && c == MARK.wrapping_add(device) => Some(PING),
        _ => None,
    }
}

/// Function and short parameters of a feature, and what they are.
fn short_command(feature: u16, number: u8, params: [u8; 3]) -> Option<u16> {
    let [a, b, c] = params;
    let none = params == [0; 3];
    let one = b == 0 && c == 0;
    match (feature, number) {
        (DEVICE_NAME, 0) if none => Some(NAME_LENGTH),
        (DEVICE_NAME, 1) if one && a < NAME_BYTES && a % NAME_PART == 0 => Some(NAME_TEXT),
        (DEVICE_NAME, 2) if none => Some(NAME_KIND),
        (BATTERY_STATUS, 0) if none => Some(LEVEL_STATUS),
        (UNIFIED_BATTERY, 0) if none => Some(UNIFIED_CAPABILITIES),
        (UNIFIED_BATTERY, 1) if none => Some(UNIFIED_STATUS),
        (ONBOARD_PROFILES, 2) if none => Some(ONBOARD_MODE),
        (ADJUSTABLE_DPI, 1) if none => Some(DPI_LIST),
        (ADJUSTABLE_DPI, 2) if none => Some(DPI_GET),
        (ADJUSTABLE_DPI, 3)
            if a == SENSOR && (1..DPI_STEP).contains(&u16::from_be_bytes([b, c])) =>
        {
            Some(DPI_SET)
        }
        (REPORT_RATE, 0) if none => Some(RATE_LIST),
        (REPORT_RATE, 1) if none => Some(RATE_GET),
        (REPORT_RATE, 2) if one && (1..=8).contains(&a) => Some(RATE_SET),
        // The mode only; how fast a turn frees the wheel, and its force, stay as they are.
        (SMART_SHIFT, 0) if none => Some(WHEEL_GET),
        (SMART_SHIFT, 1) if one && (1..=2).contains(&a) => Some(WHEEL_SET),
        (SMART_SHIFT_ENHANCED, 1) if none => Some(WHEEL2_GET),
        (SMART_SHIFT_ENHANCED, 2) if one && (1..=2).contains(&a) => Some(WHEEL2_SET),
        (COLOR_LED_EFFECTS, 0) if none => Some(LIGHT_INFO),
        (COLOR_LED_EFFECTS, 1) if one && a < ZONES => Some(LIGHT_ZONE),
        (COLOR_LED_EFFECTS, 2) if c == 0 && a < ZONES && b < EFFECTS => Some(LIGHT_EFFECT_INFO),
        (COLOR_LED_EFFECTS, 0xE) if one && a < ZONES => Some(LIGHT_GET),
        _ => None,
    }
}

/// The one long report: a zone's effect. The last byte asked of the device is where to keep it: 0, not stored.
fn long_command(feature: u16, number: u8, params: &[u8]) -> Option<u16> {
    let &[zone, effect, ref rest @ ..] = params else {
        return None;
    };
    if feature != COLOR_LED_EFFECTS || number != 3 || zone >= ZONES {
        return None;
    }
    let (values, after) = rest.split_at_checked(10)?;
    let zero = |from: usize, to: usize| {
        values
            .get(from..to)
            .is_some_and(|v| v.iter().all(|b| *b == 0))
    };
    let shape = match effect {
        OFF => zero(0, 10),
        // Colour.
        STATIC => zero(3, 10),
        // Period.
        CYCLE => zero(0, 5) && zero(7, 10),
        // Colour, period.
        BREATHE => zero(5, 10),
        _ => false,
    };
    (shape && after.iter().all(|b| *b == 0)).then_some(LIGHT_SET)
}

/// The number in [`SENT`] of `bytes`, a report to `feature`, when it is one as the builder makes it.
#[must_use]
pub fn command_of_feature(feature: u16, bytes: &[u8]) -> Option<u16> {
    if feature == ROOT_FEATURE {
        return root_command(bytes);
    }
    let (_, index, number, params) = parts(bytes)?;
    if !(1..=LAST_INDEX).contains(&index) {
        return None;
    }
    match *params {
        [a, b, c] => short_command(feature, number, [a, b, c]),
        _ => long_command(feature, number, params),
    }
}

/// The number in [`SENT`] of `bytes` for any feature it can be a report of.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    std::iter::once(ROOT_FEATURE)
        .chain(LOOKED_UP.iter().copied())
        .find_map(|feature| command_of_feature(feature, bytes))
}

/// What the report that came is to the question that was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Heard<'a> {
    /// The answer: its parameters.
    Params(&'a [u8]),
    /// HID++ 1.0 error: the receiver, or an old device, refuses.
    Error10(u8),
    /// HID++ 2.0 error.
    Error20,
    /// Something else: an event, or another program's answer.
    Other,
}

/// Reads `report` as the answer to a question to `device` at `index`, whose fourth byte was `byte`.
pub(super) fn read(report: &[u8], device: u8, index: u8, byte: u8) -> Heard<'_> {
    let length = match report.first() {
        Some(&SHORT) => SHORT_LENGTH,
        Some(&LONG) => LONG_LENGTH,
        _ => return Heard::Other,
    };
    // A device that is not behind a receiver may answer as index 0.
    let from = report.get(1).copied();
    let ours = from == Some(device) || (device == DIRECT && from == Some(0));
    let (Some(rest), true) = (report.get(2..), ours && report.len() == length) else {
        return Heard::Other;
    };
    match *rest {
        [0x8F, i, f, code, ..] if (i, f) == (index, byte) && length == SHORT_LENGTH => {
            Heard::Error10(code)
        }
        [0xFF, i, f, ..] if (i, f) == (index, byte) => Heard::Error20,
        [i, f, ..] if (i, f) == (index, byte) => rest.get(2..).map_or(Heard::Other, Heard::Params),
        _ => Heard::Other,
    }
}
