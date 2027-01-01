//! The reports: what may be sent, byte for byte, and how an answer is matched.
//!
//! A report carries a feature's index, not its id. So a report to a feature is checked with the id beside it
//! ([`command_of_feature`]): its function and parameters must be the ones listed for that feature. That the index
//! is that feature's is up to the conversation, which uses only what the device answered to the lookup.

use dc_core::input::NEVER_FREED;

use super::macros::is_empty;
use super::sector::{self, Shape};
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
pub(super) const HOSTS_INFO: u16 = 0x1815;
pub(super) const BACKLIGHT: u16 = 0x1982;
pub(super) const SMART_SHIFT: u16 = 0x2110;
pub(super) const SMART_SHIFT_ENHANCED: u16 = 0x2111;
pub(super) const HIRES_WHEEL: u16 = 0x2121;
pub(super) const THUMB_WHEEL: u16 = 0x2150;
pub(super) const ADJUSTABLE_DPI: u16 = 0x2201;
pub(super) const EXTENDED_DPI: u16 = 0x2202;
pub(super) const POINTER_SPEED: u16 = 0x2205;
pub(super) const HAPTICS: u16 = 0x19B0;
/// The big knob of a Craft keyboard.
pub(super) const CROWN: u16 = 0x4600;
pub(super) const DISABLE_KEYS: u16 = 0x4521;
pub(super) const MULTI_PLATFORM: u16 = 0x4531;
pub(super) const FN_KEYS: u16 = 0x40A0;
pub(super) const FN_KEYS_2: u16 = 0x40A2;
pub(super) const FN_KEYS_HOSTS: u16 = 0x40A3;
pub(super) const BRIGHTNESS: u16 = 0x8040;
pub(super) const REPORT_RATE: u16 = 0x8060;
pub(super) const EXTENDED_RATE: u16 = 0x8061;
pub(super) const COLOR_LED_EFFECTS: u16 = 0x8070;
pub(super) const MODE_STATUS: u16 = 0x8090;
pub(super) const ONBOARD_PROFILES: u16 = 0x8100;
/// Which buttons there are, and where they report to (`SpecialKeysMseButtons`). Only [`button_command`] knows it.
pub(super) const SPECIAL_BUTTONS: u16 = 0x1B04;
/// Says that the device is back and was set up anew.
pub(super) const WIRELESS_STATUS: u16 = 0x1D4B;

/// The features that may be looked up.
const LOOKED_UP: &[u16] = &[
    DEVICE_NAME,
    BATTERY_STATUS,
    UNIFIED_BATTERY,
    HOSTS_INFO,
    BACKLIGHT,
    SMART_SHIFT,
    SMART_SHIFT_ENHANCED,
    HIRES_WHEEL,
    THUMB_WHEEL,
    ADJUSTABLE_DPI,
    EXTENDED_DPI,
    POINTER_SPEED,
    HAPTICS,
    DISABLE_KEYS,
    MULTI_PLATFORM,
    CROWN,
    FN_KEYS,
    FN_KEYS_2,
    FN_KEYS_HOSTS,
    BRIGHTNESS,
    REPORT_RATE,
    EXTENDED_RATE,
    COLOR_LED_EFFECTS,
    MODE_STATUS,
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

/// The parts of the list of resolutions of [`EXTENDED_DPI`] that are asked for at most.
pub(super) const DPI_PAGES: u8 = 8;
/// The most own profiles, which are the sectors from 1 on.
pub(super) const PROFILES: u8 = 5;
/// The most steps of resolution in a profile.
pub(super) const LEVELS: u8 = 5;
/// How many bytes of a sector one report holds.
pub(super) const PART: u16 = 16;
/// The last sector that is read. The mice that were seen have 6 or 16 of them.
const LAST_SECTOR: u8 = 0x1F;
/// The profile formats of the mice whose macros two separate sources describe. All of them say macro format 1.
pub(super) const MACRO_FORMATS: std::ops::RangeInclusive<u8> = 1..=5;
/// The lengths of a sector whose layout is known.
pub(super) const SECTORS: [u16; 2] = [255, 256];

/// The quarter turns a second with which a turn frees the wheel, as far as the sources agree; 255 is never. Solaar says
/// 1 of a wheel that turns freely, too, and 255 when 50 is asked for.
pub(super) const RELEASES: std::ops::RangeInclusive<u8> = 2..=49;
/// How strongly the wheel holds, in percent of the most it can.
pub(super) const FORCES: std::ops::RangeInclusive<u8> = 1..=100;
/// The bit of [`MODE_STATUS`] with which a device reacts as fast as it can. Without it, it saves its battery.
pub(super) const PERFORMANCE: u8 = 1;
/// The bits of the wheel's mode that a change of its direction may carry: the direction, and how fine it counts, which
/// stays as it was. Never bit 0, with which its turns go to a program instead of the system.
pub(super) const WHEEL_REVERSED: u8 = 4;
pub(super) const WHEEL_FINE: u8 = 2;
/// The pointer speeds a device takes for certain, where 256 is the usual one.
pub(super) const SPEEDS: std::ops::RangeInclusive<u16> = 0x2E..=0x1FF;
/// The bits of the options of a keyboard's light: at the start, by touch, and off at a critical battery. They go back as
/// they were read.
pub(super) const BACKLIGHT_KEPT: u8 = 0b111;
/// Who decides on it, in bits 3 and 4: the keyboard, its own keys, or a program.
pub(super) const BACKLIGHT_MODE: u8 = 0b11 << 3;
pub(super) const BACKLIGHT_AUTOMATIC: u8 = 1 << 3;
pub(super) const BACKLIGHT_BY_HAND: u8 = 2 << 3;
pub(super) const BACKLIGHT_LEVEL: u8 = 3 << 3;
/// The levels it has at most, with 0.
pub(super) const BACKLIGHT_LEVELS: u8 = 8;
/// How long it stays on, in steps of 5 seconds.
pub(super) const BACKLIGHT_TIMES: std::ops::RangeInclusive<u16> = 1..=0x5A0;
/// "Leave the effect as it is."
pub(super) const BACKLIGHT_SAME: u8 = 0xFF;
/// The computers a device can be paired with, and the number for the one it is with now.
const HOSTS: std::ops::RangeInclusive<u8> = 0..=3;
pub(super) const THIS_HOST: u8 = 0xFF;
/// The highest number of a computer.
pub(super) const LAST_HOST: u8 = *HOSTS.end();
/// The bits of the keys that can be switched off: Caps Lock, Num Lock, Scroll Lock, Insert and Windows.
pub(super) const DISABLED: u8 = 0b1_1111;
/// The most ways of the keys, and parts of them, that are asked for.
pub(super) const WAYS: u8 = 16;
/// The bits of [`HAPTICS`] with a name: it shakes, and it saves the battery with it.
pub(super) const SHAKES: u8 = 0b11;
pub(super) const SHAKING: u8 = 1;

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
const MODE_SET: u16 = 0xF031;
const MEMORY: u16 = 0xF032;
const PROFILE_GET: u16 = 0xF033;
const PROFILE_SET: u16 = 0xF034;
const LEVEL_GET: u16 = 0xF035;
const LEVEL_SET: u16 = 0xF036;
const MEMORY_READ: u16 = 0xF037;
const MEMORY_START: u16 = 0xF038;
const MEMORY_WRITE: u16 = 0xF039;
const MEMORY_END: u16 = 0xF03A;
const MACRO_READ: u16 = 0xF03B;
const MACRO_START: u16 = 0xF03C;
const DPI_LIST: u16 = 0xF040;
const DPI_GET: u16 = 0xF041;
const DPI_SET: u16 = 0xF042;
const DPI2_CAN: u16 = 0xF043;
const DPI2_LIST: u16 = 0xF044;
const DPI2_GET: u16 = 0xF045;
const DPI2_SET: u16 = 0xF046;
const RATE_LIST: u16 = 0xF050;
const RATE_GET: u16 = 0xF051;
const RATE_SET: u16 = 0xF052;
const RATE2_LIST: u16 = 0xF053;
const RATE2_GET: u16 = 0xF054;
const RATE2_SET: u16 = 0xF055;
const WHEEL_GET: u16 = 0xF060;
const WHEEL_SET: u16 = 0xF061;
const WHEEL2_GET: u16 = 0xF062;
const WHEEL2_SET: u16 = 0xF063;
const RELEASE_SET: u16 = 0xF064;
const RELEASE2_SET: u16 = 0xF065;
const SCROLL_CAN: u16 = 0xF066;
const SCROLL_GET: u16 = 0xF067;
const SCROLL_SET: u16 = 0xF068;
const THUMB_GET: u16 = 0xF069;
const THUMB_SET: u16 = 0xF06A;
const LIGHT_INFO: u16 = 0xF070;
const LIGHT_ZONE: u16 = 0xF071;
const LIGHT_EFFECT_INFO: u16 = 0xF072;
/// Where a change of a light says whether it is stored, in the long report: after four bytes and twelve parameters.
const KEEP_AT: usize = 16;
const LIGHT_GET: u16 = 0xF073;
/// Where a change of a button's reporting has its flags, in the long report.
const DIVERT_AT: usize = 6;
/// The flags that keep a diversion in the device, and say that it is meant: never sent.
const KEEP_DIVERTED: u8 = 0x0C;
/// The left and right button of a mouse: never diverted.
pub(super) const CLICKS: [u16; 2] = [0x0050, 0x0051];
/// The most buttons a device is asked about.
pub(super) const BUTTONS: u8 = 64;
/// The flags that are sent: to the app and not, with the movement while it is held too and not. Each bit that counts
/// has its "this one is meant" beside it (0x02, 0x20).
pub(super) const DIVERT: u8 = 0x03;
pub(super) const DIVERT_WITH_MOVEMENT: u8 = 0x33;
pub(super) const GIVE_BACK: u8 = 0x02;
pub(super) const GIVE_BACK_WITH_MOVEMENT: u8 = 0x22;
const LIGHT_SET: u16 = 0xF074;
const BRIGHT_INFO: u16 = 0xF080;
const BRIGHT_GET: u16 = 0xF081;
const BRIGHT_SET: u16 = 0xF082;
const HOST_NOW: u16 = 0xF090;
pub(super) const FIND_KEYS: u16 = 0xF100;
const CONTROLS_COUNT: u16 = 0xF120;
const CONTROL_INFO: u16 = 0xF121;
const CONTROL_GET: u16 = 0xF122;
const CONTROL_SET: u16 = 0xF123;
pub(super) const KEYS_CAN: u16 = 0xF101;
pub(super) const KEYS_COUNT: u16 = 0xF102;
pub(super) const KEY_NUMBER: u16 = 0xF103;
pub(super) const KEY_GET: u16 = 0xF104;
pub(super) const KEY_SET: u16 = 0xF105;
pub(super) const KEY_RESET: u16 = 0xF106;
pub(super) const HOST_INFO: u16 = 0xF107;
pub(super) const FIND_SWITCH: u16 = 0xF108;
const FN_GET: u16 = 0xF091;
const FN_SET: u16 = 0xF092;
const FN2_GET: u16 = 0xF093;
const FN2_SET: u16 = 0xF094;
const FN3_GET: u16 = 0xF095;
const FN3_SET: u16 = 0xF096;
const SPEED_GET: u16 = 0xF0A0;
const SPEED_SET: u16 = 0xF0A1;
const BACKLIGHT_GET: u16 = 0xF0B0;
const BACKLIGHT_SET: u16 = 0xF0B1;
const BACKLIGHT_CAN: u16 = 0xF0B2;
const BACKLIGHT_SWITCH: u16 = 0xF0B3;
const FORCE_CAN: u16 = 0xF06B;
const FORCE_SET: u16 = 0xF06C;
const PERFORMANCE_GET: u16 = 0xF0C0;
const PERFORMANCE_SET: u16 = 0xF0C1;
const PERFORMANCE_CAN: u16 = 0xF0C2;
const DISABLED_CAN: u16 = 0xF0D0;
const DISABLED_GET: u16 = 0xF0D1;
const DISABLED_SET: u16 = 0xF0D2;
const SYSTEM_GET: u16 = 0xF0D3;
const SYSTEM_PART: u16 = 0xF0D4;
const SYSTEM_SET: u16 = 0xF0D5;
const HAPTICS_GET: u16 = 0xF0D6;
const HAPTICS_SET: u16 = 0xF0D7;
const CROWN_GET: u16 = 0xF0D8;
const CROWN_SET: u16 = 0xF0D9;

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

macro_rules! solaar {
    ($at:literal) => {
        concat!(
            "https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/",
            $at
        )
    };
}
macro_rules! perihub {
    ($at:literal) => {
        concat!(
            "https://github.com/hex-dump/perihub/blob/b1e940cd6c88f0019433678065c9f83698b6ae93/",
            $at
        )
    };
}
macro_rules! openlogi {
    ($at:literal) => {
        concat!(
            "https://github.com/AprilNEA/OpenLogi/blob/7e4aa67d828ae9f6e235f3cd90448f5b847ed2ea/crates/openlogi-hidpp/src/feature/",
            $at
        )
    };
}
/// What the maker's app sends to a real MX Master 4, and what that answers.
macro_rules! openmouse {
    ($at:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/src/",
            $at
        )
    };
}
/// Logitech's own papers on its features, one file each.
macro_rules! paper {
    ($name:literal) => {
        concat!(
            "https://github.com/mevdschee/logirgb/blob/210216ec4097dd56aa88ed3858d6c562789af846/research/drive-download.zip#",
            $name
        )
    };
}
macro_rules! perihub_macros {
    ($at:literal) => {
        concat!(
            "https://github.com/hex-dump/perihub/blob/809041bf0780a997fee3afd35d97f734661effb7/crates/perihub-core/",
            $at
        )
    };
}
/// A write to the profile of a real G502 X LIGHTSPEED through its receiver, with its log.
const STORED: &str = "https://github.com/hex-dump/perihub/issues/385";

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

/// A command from Logitech's own paper, which is enough, with code beside it. Nobody was seen to send it.
const fn official(
    command: u16,
    name: &'static str,
    purpose: Purpose,
    paper: &'static str,
    code: &'static str,
) -> Sent {
    let mut sent = sent(command, name, purpose, paper, code);
    sent.proofs[0].real = false;
    sent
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
    set(
        MODE_SET,
        "switch onboard profiles on or off",
        ONBOARD_MODE,
        "https://github.com/AprilNEA/OpenLogi/pull/1729",
        solaar!("settings_templates.py#L550-L585"),
    ),
    ask(
        MEMORY,
        "what the memory for profiles is like",
        perihub!(
            "crates/perihub-core/tests/fixtures/transcripts/logitech-g502x-wireless-receiver.json#L92-L99"
        ),
        ratbag!("hidpp20.c#L1855-L1884"),
    ),
    ask(
        PROFILE_GET,
        "profile in use",
        perihub!(
            "crates/perihub-core/tests/fixtures/transcripts/logitech-g502x-wireless-receiver.json#L801-L808"
        ),
        ratbag!("hidpp20.c#L2109-L2140"),
    ),
    set(
        PROFILE_SET,
        "use a profile",
        PROFILE_GET,
        STORED,
        ratbag!("hidpp20.c#L2197-L2222"),
    ),
    ask(
        LEVEL_GET,
        "step of resolution in use",
        perihub!("crates/perihub-core/src/mouse.rs#L323-L324"),
        ratbag!("hidpp20.c#L2172-L2195"),
    ),
    set(
        LEVEL_SET,
        "use a step of resolution",
        LEVEL_GET,
        perihub!("crates/perihub-core/src/mouse.rs#L323-L324"),
        ratbag!("hidpp20.c#L2142-L2170"),
    ),
    ask(
        MEMORY_READ,
        "part of a stored profile",
        perihub!(
            "crates/perihub-core/tests/fixtures/transcripts/logitech-g502x-wireless-receiver.json#L627-L788"
        ),
        ratbag!("hidpp20.c#L1885-L1930"),
    ),
    set(
        MEMORY_START,
        "start to store a profile",
        MEMORY_READ,
        STORED,
        ratbag!("hidpp20.c#L1947-L1971"),
    ),
    set(
        MEMORY_WRITE,
        "part of a profile to store",
        MEMORY_READ,
        STORED,
        ratbag!("hidpp20.c#L1992-L2013"),
    ),
    set(
        MEMORY_END,
        "end of a profile to store",
        MEMORY_READ,
        STORED,
        ratbag!("hidpp20.c#L1973-L1990"),
    ),
    ask(
        MACRO_READ,
        "part of a sector for macros",
        perihub_macros!("tests/g502_macro.rs#L1-L4"),
        ratbag!("hidpp20.c#L1885-L1930"),
    ),
    set(
        MACRO_START,
        "start to store a macro, or to empty the place of one",
        MACRO_READ,
        perihub_macros!("src/hidpp/macros.rs#L8-L18"),
        ratbag!("hidpp20.c#L1947-L1971"),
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
        DPI2_CAN,
        "what the sensor can do",
        dump!("PRO%20X%202%20Superstrike%2040BD.txt#L31-L32"),
        openlogi!("extended_dpi.rs#L85-L112"),
    ),
    ask(
        DPI2_LIST,
        "resolutions of the sensor, extended",
        dump!("PRO%20X%202%20Superstrike%2040BD.txt#L31-L32"),
        openlogi!("extended_dpi.rs#L114-L148"),
    ),
    ask(
        DPI2_GET,
        "resolution, extended",
        dump!("PRO%20X%202%20Superstrike%2040BD.txt#L31-L32"),
        openlogi!("extended_dpi.rs#L196-L219"),
    ),
    set(
        DPI2_SET,
        "set resolution, extended",
        DPI2_GET,
        dump!("PRO%20X%202%20Superstrike%2040BD.txt#L31-L32"),
        openlogi!("extended_dpi.rs#L221-L242"),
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
        RATE2_LIST,
        "report rates, extended",
        dump!("PRO%20X%202%20Superstrike%2040BD.txt#L42-L43"),
        openlogi!("extended_report_rate.rs#L99-L105"),
    ),
    ask(
        RATE2_GET,
        "report rate, extended",
        dump!("PRO%20X%202%20Superstrike%2040BD.txt#L42-L43"),
        openlogi!("extended_report_rate.rs#L107-L118"),
    ),
    set(
        RATE2_SET,
        "set report rate, extended",
        RATE2_GET,
        dump!("PRO%20X%202%20Superstrike%2040BD.txt#L42-L43"),
        openlogi!("extended_report_rate.rs#L120-L127"),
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
    set(
        RELEASE_SET,
        "set how fast a turn frees the wheel",
        WHEEL_GET,
        dump!("MX%20Master%203%20Wireless%20Mouse%20B023.txt#L44-L46"),
        logiops!("backend/hidpp20/features/SmartShift.cpp#L75-L82"),
    ),
    set(
        RELEASE2_SET,
        "set how fast a turn frees the wheel, enhanced",
        WHEEL2_GET,
        dump!("MX%20Anywhere%203%20B025.txt#L48-L50"),
        logiops!("backend/hidpp20/features/SmartShift.cpp#L107-L117"),
    ),
    ask(
        SCROLL_CAN,
        "what the wheel can do",
        dump!("MX%20Master%203%20Wireless%20Mouse%20B023.txt#L47-L50"),
        logiops!("backend/hidpp20/features/HiresScroll.cpp#L26-L34"),
    ),
    ask(
        SCROLL_GET,
        "direction of the wheel",
        dump!("MX%20Master%203%20Wireless%20Mouse%20B023.txt#L53-L54"),
        logiops!("backend/hidpp20/features/HiresScroll.cpp#L36-L40"),
    ),
    set(
        SCROLL_SET,
        "set direction of the wheel",
        SCROLL_GET,
        dump!("MX%20Master%203%20Wireless%20Mouse%20B023.txt#L53-L54"),
        linux!("hid-logitech-hidpp.c#L2085-L2107"),
    ),
    ask(
        THUMB_GET,
        "direction of the thumb wheel",
        dump!("MX%20Master%203%20Wireless%20Mouse%20B023.txt#L59-L61"),
        logiops!("backend/hidpp20/features/ThumbWheel.cpp#L44-L55"),
    ),
    set(
        THUMB_SET,
        "set direction of the thumb wheel",
        THUMB_GET,
        dump!("MX%20Master%203%20Wireless%20Mouse%20B023.txt#L59-L61"),
        logiops!("backend/hidpp20/features/ThumbWheel.cpp#L57-L68"),
    ),
    ask(
        HOST_NOW,
        "which of its computers it is with",
        dump!("MX%20Keys%20S%20B378.text#L39-L42"),
        openlogi!("hosts_info.rs#L235-L245"),
    ),
    // The buttons of a mouse: only `button_command` makes these, and only a diversion that the device does not keep.
    official(
        CONTROLS_COUNT,
        "how many buttons can be told apart",
        Purpose::Ask,
        paper!("x1b04_specialkeysmsebuttons_v6.pdf"),
        solaar!("hidpp20.py#L529-L558"),
    ),
    official(
        CONTROL_INFO,
        "one button, and what it allows",
        Purpose::Ask,
        paper!("x1b04_specialkeysmsebuttons_v6.pdf"),
        logiops!("backend/hidpp20/features/ReprogControls.cpp#L176-L186"),
    ),
    official(
        CONTROL_GET,
        "where one button reports to",
        Purpose::Ask,
        paper!("x1b04_specialkeysmsebuttons_v6.pdf"),
        solaar!("hidpp20.py#L529-L558"),
    ),
    official(
        CONTROL_SET,
        "have one button report to this app until it is off",
        Purpose::Change {
            read_back: CONTROL_GET,
        },
        paper!("x1b04_specialkeysmsebuttons_v6.pdf"),
        solaar!("hidpp20.py#L560-L616"),
    ),
    // What a keyboard keeps for its own keys, and its other computers: only `extra_command` makes these.
    ask(
        FIND_KEYS,
        "find the keys it keeps",
        dump!("Craft%20Advanced%20Keyboard%204066.txt#L158-L175"),
        paper!("x1c00_persistentremappableaction_v0.pdf"),
    ),
    ask(
        KEYS_CAN,
        "what these keys can be given",
        dump!("Craft%20Advanced%20Keyboard%204066.txt#L158-L175"),
        paper!("x1c00_persistentremappableaction_v0.pdf"),
    ),
    ask(
        KEYS_COUNT,
        "how many of these keys it has",
        dump!("Craft%20Advanced%20Keyboard%204066.txt#L158-L175"),
        paper!("x1c00_persistentremappableaction_v0.pdf"),
    ),
    ask(
        KEY_NUMBER,
        "the number of one of these keys",
        dump!("Craft%20Advanced%20Keyboard%204066.txt#L158-L175"),
        paper!("x1c00_persistentremappableaction_v0.pdf"),
    ),
    ask(
        KEY_GET,
        "what one of these keys does",
        dump!("Craft%20Advanced%20Keyboard%204066.txt#L158-L175"),
        paper!("x1c00_persistentremappableaction_v0.pdf"),
    ),
    official(
        KEY_SET,
        "set what one of these keys does",
        Purpose::Change { read_back: KEY_GET },
        paper!("x1c00_persistentremappableaction_v0.pdf"),
        solaar!("hidpp20.py#L667-L678"),
    ),
    official(
        KEY_RESET,
        "give one of these keys back what it did",
        Purpose::Change { read_back: KEY_GET },
        paper!("x1c00_persistentremappableaction_v0.pdf"),
        solaar!("hidpp20.py#L667-L678"),
    ),
    ask(
        HOST_INFO,
        "whether a place for a computer is taken",
        dump!("Craft%20Advanced%20Keyboard%204066.txt#L38-L41"),
        paper!("x1815_hostsinfo_v2.pdf"),
    ),
    ask(
        FIND_SWITCH,
        "find the way to another computer",
        dump!("Craft%20Advanced%20Keyboard%204066.txt#L36-L41"),
        paper!("x1814_change_host_v0.pdf"),
    ),
    ask(
        FN_GET,
        "what F1 to F12 do",
        dump!("Wireless%20Keyboard%20K360%204004.txt#L32-L34"),
        openlogi!("fn_inversion.rs#L211-L220"),
    ),
    set(
        FN_SET,
        "set what F1 to F12 do",
        FN_GET,
        dump!("Wireless%20Keyboard%20K360%204004.txt#L32-L34"),
        openlogi!("fn_inversion.rs#L222-L232"),
    ),
    ask(
        FN2_GET,
        "what F1 to F12 do, with a default",
        dump!("Bluetooth%20Multi-Device%20Keyboard%20K380%20B342.txt#L39-L43"),
        openlogi!("fn_inversion.rs#L177-L181"),
    ),
    set(
        FN2_SET,
        "set what F1 to F12 do, with a default",
        FN2_GET,
        dump!("Bluetooth%20Multi-Device%20Keyboard%20K380%20B342.txt#L39-L43"),
        openlogi!("fn_inversion.rs#L183-L195"),
    ),
    ask(
        FN3_GET,
        "what F1 to F12 do, for one computer",
        dump!("MX%20Keys%20S%20B378.text#L46-L48"),
        openlogi!("fn_inversion.rs#L77-L90"),
    ),
    set(
        FN3_SET,
        "set what F1 to F12 do, for one computer",
        FN3_GET,
        dump!("MX%20Keys%20S%20B378.text#L46-L48"),
        openlogi!("fn_inversion.rs#L92-L117"),
    ),
    ask(
        SPEED_GET,
        "pointer speed",
        dump!("MX%20Ergo%20Multi-Device%20Trackball%20406F.txt#L44-L47"),
        openlogi!("pointer_motion_scaling.rs#L66-L70"),
    ),
    set(
        SPEED_SET,
        "set pointer speed",
        SPEED_GET,
        dump!("MX%20Ergo%20Multi-Device%20Trackball%20406F.txt#L44-L47"),
        openlogi!("pointer_motion_scaling.rs#L72-L86"),
    ),
    ask(
        BACKLIGHT_GET,
        "light of the keys",
        "https://github.com/AprilNEA/OpenLogi/blob/de4fc41326a13a1a03ae641763286ae140bd7602/fixtures/devices/mx-keys-s-001/cases/backlight-state.json#L21-L22",
        solaar!("hidpp20.py#L1141-L1154"),
    ),
    ask(
        BACKLIGHT_CAN,
        "levels of the light of the keys",
        "https://github.com/AprilNEA/OpenLogi/blob/de4fc41326a13a1a03ae641763286ae140bd7602/fixtures/devices/mx-keys-s-001/cases/backlight-state.json#L27-L28",
        solaar!("settings_templates.py#L378-L382"),
    ),
    set(
        BACKLIGHT_SET,
        "set the light of the keys",
        BACKLIGHT_GET,
        "https://github.com/ByYay/peripheral-studio/blob/a7a746b302fdf28e51acd1358c31e7e249463aa4/hardware/write-experiment.json#L15",
        solaar!("hidpp20.py#L1156-L1161"),
    ),
    official(
        BACKLIGHT_SWITCH,
        "switch the light of the keys on or off",
        Purpose::Change {
            read_back: BACKLIGHT_GET,
        },
        paper!("x1982_backlight_v2.pdf"),
        solaar!("settings_templates.py#L311-L355"),
    ),
    official(
        FORCE_CAN,
        "whether the force of the wheel can be chosen",
        Purpose::Ask,
        paper!("x2111_smartshift_tunable_torque_v0.pdf"),
        solaar!("settings_templates.py#L768-L772"),
    ),
    official(
        FORCE_SET,
        "set the force of the wheel",
        Purpose::Change {
            read_back: WHEEL2_GET,
        },
        paper!("x2111_smartshift_tunable_torque_v0.pdf"),
        solaar!("settings_templates.py#L750-L779"),
    ),
    official(
        PERFORMANCE_GET,
        "whether it is in performance mode",
        Purpose::Ask,
        paper!("x8090_modestatus_v1.pdf"),
        openlogi!("mode_status.rs#L63-L70"),
    ),
    official(
        PERFORMANCE_CAN,
        "what changes its performance mode",
        Purpose::Ask,
        paper!("x8090_modestatus_v1.pdf"),
        openlogi!("mode_status.rs#L100-L106"),
    ),
    official(
        PERFORMANCE_SET,
        "switch performance mode on or off",
        Purpose::Change {
            read_back: PERFORMANCE_GET,
        },
        paper!("x8090_modestatus_v1.pdf"),
        openlogi!("mode_status.rs#L72-L98"),
    ),
    ask(
        DISABLED_CAN,
        "which keys can be switched off",
        dump!("MX%20Keys%20S%20B378.text"),
        paper!("x4521_disable_key_v0.pdf"),
    ),
    ask(
        DISABLED_GET,
        "which keys are switched off",
        dump!("MX%20Keys%20S%20B378.text"),
        paper!("x4521_disable_key_v0.pdf"),
    ),
    official(
        DISABLED_SET,
        "switch keys off",
        Purpose::Change {
            read_back: DISABLED_GET,
        },
        paper!("x4521_disable_key_v0.pdf"),
        solaar!("settings_templates.py#L1207-L1222"),
    ),
    ask(
        SYSTEM_GET,
        "the system the keys are for",
        dump!("MX%20Keys%20S%20B378.text"),
        paper!("x4531_multiplatform_v1.pdf"),
    ),
    ask(
        SYSTEM_PART,
        "which systems its keys can be for",
        dump!("MX%20Keys%20S%20B378.text"),
        paper!("x4531_multiplatform_v1.pdf"),
    ),
    official(
        SYSTEM_SET,
        "set the system the keys are for",
        Purpose::Change {
            read_back: SYSTEM_GET,
        },
        paper!("x4531_multiplatform_v1.pdf"),
        solaar!("settings_templates.py#L1225-L1290"),
    ),
    ask(
        HAPTICS_GET,
        "how strongly it shakes",
        openmouse!("logitech/haptics.ts#L1-L60"),
        solaar!("settings_templates.py#L4369-L4408"),
    ),
    set(
        HAPTICS_SET,
        "set how strongly it shakes",
        HAPTICS_GET,
        openmouse!("logitech/haptics.ts#L1-L60"),
        solaar!("settings_templates.py#L4369-L4408"),
    ),
    official(
        CROWN_GET,
        "how the crown turns",
        Purpose::Ask,
        paper!("x4600_crown_v0.pdf"),
        solaar!("settings_templates.py#L664-L669"),
    ),
    official(
        CROWN_SET,
        "set how the crown turns",
        Purpose::Change {
            read_back: CROWN_GET,
        },
        paper!("x4600_crown_v0.pdf"),
        solaar!("settings_templates.py#L664-L669"),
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
    ask(
        BRIGHT_INFO,
        "brightness it can have",
        dump!("G515%20LS%20TKL%2040B4.text#L49-L51"),
        openlogi!("brightness_control.rs#L49-L53"),
    ),
    ask(
        BRIGHT_GET,
        "brightness",
        dump!("G515%20LS%20TKL%2040B4.text#L49-L51"),
        openlogi!("brightness_control.rs#L55-L59"),
    ),
    set(
        BRIGHT_SET,
        "set brightness",
        BRIGHT_GET,
        dump!("G515%20LS%20TKL%2040B4.text#L49-L51"),
        openlogi!("brightness_control.rs#L61-L66"),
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
        (ONBOARD_PROFILES, _) => onboard_command(number, params),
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
        _ => newer_command(feature, number, params)
            .or_else(|| office_command(feature, number, params)),
    }
}

/// The same for the profiles stored on a device.
fn onboard_command(number: u8, params: [u8; 3]) -> Option<u16> {
    let [a, b, c] = params;
    let none = params == [0; 3];
    let one = b == 0 && c == 0;
    match number {
        0 if none => Some(MEMORY),
        1 if one && (1..=2).contains(&a) => Some(MODE_SET),
        2 if none => Some(ONBOARD_MODE),
        // Only a profile of its own: a factory profile is never chosen.
        3 if a == 0 && (1..=PROFILES).contains(&b) && c == 0 => Some(PROFILE_SET),
        4 if none => Some(PROFILE_GET),
        8 if none => Some(MEMORY_END),
        0xB if none => Some(LEVEL_GET),
        0xC if one && a < LEVELS => Some(LEVEL_SET),
        _ => None,
    }
}

/// The same for the features of newer devices.
fn newer_command(feature: u16, number: u8, params: [u8; 3]) -> Option<u16> {
    let [a, b, c] = params;
    let none = params == [0; 3];
    let one = b == 0 && c == 0;
    match (feature, number) {
        (EXTENDED_DPI, 1) if none => Some(DPI2_CAN),
        (EXTENDED_DPI, 2) if (a, b) == (SENSOR, 0) && c < DPI_PAGES => Some(DPI2_LIST),
        (EXTENDED_DPI, 5) if none => Some(DPI2_GET),
        (EXTENDED_RATE, 1) if none => Some(RATE2_LIST),
        (EXTENDED_RATE, 2) if one && a <= 1 => Some(RATE2_GET),
        (EXTENDED_RATE, 3) if one && a <= 6 => Some(RATE2_SET),
        (BRIGHTNESS, 0) if none => Some(BRIGHT_INFO),
        (BRIGHTNESS, 1) if none => Some(BRIGHT_GET),
        (BRIGHTNESS, 2) if a == 0 && b <= 100 && c == 0 => Some(BRIGHT_SET),
        _ => None,
    }
}

/// The same for what mice and keyboards of offices have.
fn office_command(feature: u16, number: u8, params: [u8; 3]) -> Option<u16> {
    let [a, b, c] = params;
    let none = params == [0; 3];
    let one = b == 0 && c == 0;
    // How the wheel turns, and its force, stay as they are: 0.
    let release = a == 0 && c == 0 && (RELEASES.contains(&b) || b == NEVER_FREED);
    match (feature, number) {
        (SMART_SHIFT, 1) if release => Some(RELEASE_SET),
        (SMART_SHIFT_ENHANCED, 2) if release => Some(RELEASE2_SET),
        (SMART_SHIFT_ENHANCED, 0) if none => Some(FORCE_CAN),
        // With how it turns now, which an MX Master 4 wants. The speed stays as it is: 0.
        (SMART_SHIFT_ENHANCED, 2) if (1..=2).contains(&a) && b == 0 && FORCES.contains(&c) => {
            Some(FORCE_SET)
        }
        (HIRES_WHEEL, 0) if none => Some(SCROLL_CAN),
        (HIRES_WHEEL, 1) if none => Some(SCROLL_GET),
        (HIRES_WHEEL, 2) if one && a & !(WHEEL_REVERSED | WHEEL_FINE) == 0 => Some(SCROLL_SET),
        (THUMB_WHEEL, 1) if none => Some(THUMB_GET),
        // The first byte would send its turns to a program instead of the system.
        (THUMB_WHEEL, 2) if a == 0 && b <= 1 && c == 0 => Some(THUMB_SET),
        // The names of the computers are not asked for.
        (HOSTS_INFO, 0) if none => Some(HOST_NOW),
        (FN_KEYS, 0) if none => Some(FN_GET),
        (FN_KEYS, 1) if one && a <= 1 => Some(FN_SET),
        (FN_KEYS_2, 0) if none => Some(FN2_GET),
        (FN_KEYS_2, 1) if one && a <= 1 => Some(FN2_SET),
        (FN_KEYS_HOSTS, 0) if one && a == THIS_HOST => Some(FN3_GET),
        (FN_KEYS_HOSTS, 1) if (HOSTS.contains(&a) || a == THIS_HOST) && b <= 1 && c == 0 => {
            Some(FN3_SET)
        }
        (BACKLIGHT, 0) if none => Some(BACKLIGHT_GET),
        (BACKLIGHT, 1) if a <= 1 && b & !BACKLIGHT_KEPT == 0 && c == BACKLIGHT_SAME => {
            Some(BACKLIGHT_SWITCH)
        }
        (BACKLIGHT, 2) if none => Some(BACKLIGHT_CAN),
        (MODE_STATUS, 0) if none => Some(PERFORMANCE_GET),
        (MODE_STATUS, 2) if none => Some(PERFORMANCE_CAN),
        (POINTER_SPEED, 0) if none => Some(SPEED_GET),
        (POINTER_SPEED, 1) if SPEEDS.contains(&u16::from_be_bytes([a, b])) && c == 0 => {
            Some(SPEED_SET)
        }
        _ => office_more(feature, number, params),
    }
}

/// The same for what they have besides.
fn office_more(feature: u16, number: u8, params: [u8; 3]) -> Option<u16> {
    let [a, b, c] = params;
    let none = params == [0; 3];
    let one = b == 0 && c == 0;
    match (feature, number) {
        (DISABLE_KEYS, 0) if none => Some(DISABLED_CAN),
        (DISABLE_KEYS, 1) if none => Some(DISABLED_GET),
        (DISABLE_KEYS, 2) if one && a & !DISABLED == 0 => Some(DISABLED_SET),
        (MULTI_PLATFORM, 0) if none => Some(SYSTEM_GET),
        (MULTI_PLATFORM, 1) if one && a < WAYS => Some(SYSTEM_PART),
        (MULTI_PLATFORM, 3) if HOSTS.contains(&a) && b < WAYS && c == 0 => Some(SYSTEM_SET),
        (CROWN, 1) if none => Some(CROWN_GET),
        // The first byte would send its turns to a program instead of the system: 0 leaves that as it is.
        (CROWN, 2) if a == 0 && (1..=2).contains(&b) && c == 0 => Some(CROWN_SET),
        (HAPTICS, 1) if none => Some(HAPTICS_GET),
        (HAPTICS, 2) if a & !SHAKES == 0 && b <= 100 && c == 0 => Some(HAPTICS_SET),
        _ => None,
    }
}

/// Function and long parameters of a feature, and what they are.
fn long_command(feature: u16, number: u8, params: &[u8]) -> Option<u16> {
    match (feature, number) {
        (COLOR_LED_EFFECTS, 3) => light_command(params),
        (ONBOARD_PROFILES, 5) => {
            let (&[sector_high, sector, high, low], rest) = params.split_first_chunk()?;
            // The list of its own profiles and those profiles, or of the factory; no macro.
            let known = sector_high <= 1 && sector <= PROFILES;
            let last = SECTORS.iter().max()?.checked_sub(PART)?;
            let fits = u16::from_be_bytes([high, low]) <= last;
            (known && fits && rest.iter().all(|b| *b == 0)).then_some(MEMORY_READ)
        }
        (ONBOARD_PROFILES, 6) => {
            let (&[sector_high, sector, from_high, from, high, low], rest) =
                params.split_first_chunk()?;
            // A whole profile of its own. Never the list of them, a factory profile or a macro.
            let own = sector_high == 0 && (1..=PROFILES).contains(&sector);
            let whole =
                (from_high, from) == (0, 0) && SECTORS.contains(&u16::from_be_bytes([high, low]));
            (own && whole && rest.iter().all(|b| *b == 0)).then_some(MEMORY_START)
        }
        (ONBOARD_PROFILES, 7) => Some(MEMORY_WRITE),
        (BACKLIGHT, 1) => backlight_command(params),
        (MODE_STATUS, 1) => {
            // The modes, then which of their bits change: that one alone.
            let (&[on, second, bit, other], rest) = params.split_first_chunk()?;
            let alone = on & !PERFORMANCE == 0 && (second, bit, other) == (0, PERFORMANCE, 0);
            (alone && rest.iter().all(|b| *b == 0)).then_some(PERFORMANCE_SET)
        }
        (EXTENDED_DPI, 6) => {
            let (&[sensor, xh, xl, yh, yl, lift], rest) = params.split_first_chunk()?;
            let x = (1..DPI_STEP).contains(&u16::from_be_bytes([xh, xl]));
            let y = u16::from_be_bytes([yh, yl]) < DPI_STEP;
            (sensor == SENSOR && x && y && lift <= 3 && rest.iter().all(|b| *b == 0))
                .then_some(DPI2_SET)
        }
        _ => None,
    }
}

/// What a conversation may do with the sectors beyond the profiles. Only the checks here make one that writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroUse(May);

#[derive(Debug, Clone, PartialEq, Eq)]
enum May {
    Read,
    /// This sector may be written, whole.
    Write {
        sector: u8,
        size: u16,
    },
}

impl MacroUse {
    /// Reading any of them.
    pub(super) fn to_read() -> Self {
        Self(May::Read)
    }

    /// Writing a macro to sector `number`, which holds `now`: only one that is empty and that no button plays
    /// (the owner, 2026-12-25). `used`: a button, or a macro that goes on there, points to it.
    pub(super) fn to_fill(shape: Shape, number: u8, now: &[u8], used: bool) -> Option<Self> {
        let free = !used && is_empty(now);
        free.then(|| Self::to_write(shape, number, now)).flatten()
    }

    /// Emptying sector `number`, which holds `now`: only one that is byte for byte, with its checksum, the `copy` we keep of
    /// a macro this app made, and that no button plays (the owner, 2026-12-25: "Allow reuse").
    pub(super) fn to_empty(
        shape: Shape,
        number: u8,
        now: &[u8],
        copy: &[u8],
        used: bool,
    ) -> Option<Self> {
        let ours = !used && now == copy && sector::is_whole(copy) && !is_empty(copy);
        ours.then(|| Self::to_write(shape, number, now)).flatten()
    }

    fn to_write(shape: Shape, number: u8, now: &[u8]) -> Option<Self> {
        let beyond = number > shape.profiles && number < shape.sectors && number <= LAST_SECTOR;
        let known = MACRO_FORMATS.contains(&shape.format)
            && SECTORS.contains(&shape.size)
            && now.len() == usize::from(shape.size);
        (beyond && known).then_some(Self(May::Write {
            sector: number,
            size: shape.size,
        }))
    }
}

/// The number in [`SENT`] of `bytes`, a report about a sector for macros, when `may` allows it.
#[must_use]
pub(in crate::input) fn macro_command(bytes: &[u8], may: &MacroUse) -> Option<u16> {
    let (_, index, number, params) = parts(bytes)?;
    let (head, rest) = params.split_first_chunk::<6>()?;
    if !(1..=LAST_INDEX).contains(&index) || rest.iter().any(|b| *b != 0) {
        return None;
    }
    match (number, *head, &may.0) {
        (5, [0, sector, high, low, 0, 0], May::Read) => {
            let last = SECTORS.iter().max()?.checked_sub(PART)?;
            let fits = u16::from_be_bytes([high, low]) <= last;
            (fits && (1..=LAST_SECTOR).contains(&sector)).then_some(MACRO_READ)
        }
        (6, [0, to, 0, 0, high, low], May::Write { sector, size }) => {
            let whole = to == *sector && u16::from_be_bytes([high, low]) == *size;
            whole.then_some(MACRO_START)
        }
        _ => None,
    }
}

/// The light of the keys: always on, automatic without a level or a level, the effect as it is, and times that the maker
/// allows.
fn backlight_command(params: &[u8]) -> Option<u16> {
    let (&[on, options, effect, level], rest) = params.split_first_chunk()?;
    let (times, rest) = rest.split_at_checked(6)?;
    let known = options & !(BACKLIGHT_KEPT | BACKLIGHT_MODE) == 0;
    let mode = match options & BACKLIGHT_MODE {
        BACKLIGHT_AUTOMATIC => level == 0,
        BACKLIGHT_LEVEL => level < BACKLIGHT_LEVELS,
        _ => false,
    };
    let (times, _) = times.as_chunks::<2>();
    let lasts = times
        .iter()
        .all(|t| BACKLIGHT_TIMES.contains(&u16::from_le_bytes(*t)));
    let whole = on == 1 && effect == BACKLIGHT_SAME && rest.iter().all(|b| *b == 0);
    (whole && known && mode && lasts).then_some(BACKLIGHT_SET)
}

/// A zone's effect. The last byte asked of the device is where to keep it: 0, not stored.
fn light_command(params: &[u8]) -> Option<u16> {
    let &[zone, effect, ref rest @ ..] = params else {
        return None;
    };
    if zone >= ZONES {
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

/// `report` for a device that takes long reports only, which is every one on Bluetooth: the same parameters, and zeros
/// up to the end. One that is long already stays as it is.
pub(super) fn stretched(mut report: Vec<u8>) -> Vec<u8> {
    if let Some(number) = report.first_mut() {
        *number = LONG;
    }
    report.resize(LONG_LENGTH, 0);
    report
}

/// The short report that `bytes` are a long form of, for a device without a receiver: then only the first three
/// parameters may say something.
fn shortened(bytes: &[u8]) -> Option<Vec<u8>> {
    let (head, rest) = bytes.split_at_checked(SHORT_LENGTH)?;
    let long = bytes.len() == LONG_LENGTH && head.starts_with(&[LONG, DIRECT]);
    if !long || rest.iter().any(|b| *b != 0) {
        return None;
    }
    let mut report = head.to_vec();
    *report.first_mut()? = SHORT;
    Some(report)
}

/// The number in [`SENT`] of `bytes`, a report to `feature`, when it is one as the builder makes it: short, or
/// for Bluetooth in the same words as a long one.
#[must_use]
pub fn command_of_feature(feature: u16, bytes: &[u8]) -> Option<u16> {
    let stretched = || exact_command(feature, &shortened(bytes)?);
    exact_command(feature, bytes).or_else(stretched)
}

/// Whether the change `command` with these bytes stores nothing in the device: it chooses a step or a profile that is stored already,
/// it is a light whose last byte says "volatile", or a brightness, of which the device says itself that it does not store it.
pub(in crate::input) fn is_not_stored(command: u16, bytes: &[u8]) -> bool {
    match command {
        LEVEL_SET | PROFILE_SET | BRIGHT_SET => true,
        // The bits that keep it in the device are never set ([`button_command`]).
        CONTROL_SET => bytes.get(DIVERT_AT).is_some_and(|b| b & KEEP_DIVERTED == 0),
        LIGHT_SET => bytes.get(KEEP_AT) == Some(&0),
        // An open list: every other number may store something.
        _ => false,
    }
}

fn exact_command(feature: u16, bytes: &[u8]) -> Option<u16> {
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

/// The number in [`SENT`] of `bytes`, a report to `feature` about the buttons of a mouse. [`command_of_feature`] knows
/// none of these.
pub(in crate::input) fn button_command(feature: u16, bytes: &[u8]) -> Option<u16> {
    let find = |bytes: &[u8]| {
        let (_, index, number, params) = parts(bytes)?;
        if feature == ROOT_FEATURE {
            let &[high, low, 0, ..] = params else {
                return None;
            };
            let known =
                [SPECIAL_BUTTONS, WIRELESS_STATUS].contains(&u16::from_be_bytes([high, low]));
            let zeros = params.iter().skip(3).all(|b| *b == 0);
            return (index == ROOT && number == 0 && known && zeros).then_some(LOOK_UP);
        }
        if feature != SPECIAL_BUTTONS || !(1..=LAST_INDEX).contains(&index) {
            return None;
        }
        let rest_zero = |from: usize| params.iter().skip(from).all(|b| *b == 0);
        match (number, params) {
            (0, _) if rest_zero(0) => Some(CONTROLS_COUNT),
            (1, &[at, ..]) if at < BUTTONS && rest_zero(1) => Some(CONTROL_INFO),
            (2, &[_, _, ..]) if rest_zero(2) => Some(CONTROL_GET),
            (3, &[high, low, flags, 0, 0, ..]) if rest_zero(3) => {
                let cid = u16::from_be_bytes([high, low]);
                let flags_known = [
                    DIVERT,
                    DIVERT_WITH_MOVEMENT,
                    GIVE_BACK,
                    GIVE_BACK_WITH_MOVEMENT,
                ]
                .contains(&flags);
                (cid != 0 && !CLICKS.contains(&cid) && flags_known).then_some(CONTROL_SET)
            }
            _ => None,
        }
    };
    find(bytes).or_else(|| find(&shortened(bytes)?))
}

/// The number in [`SENT`] of `bytes`, a report to `feature` about the keys a keyboard keeps or its computers. [`command_of_feature`] knows
/// none of these.
pub(in crate::input) fn extra_command(feature: u16, bytes: &[u8]) -> Option<u16> {
    of_feature(feature, bytes, super::extras::command)
}

/// The number in [`super::extras::LEAVES`] of `bytes`, a report to `feature` that sends the device to another computer.
pub(in crate::input) fn leaving_command(feature: u16, bytes: &[u8]) -> Option<u16> {
    of_feature(feature, bytes, super::extras::leaving)
}

/// Checks the parts of a report to `feature`, in its short form too where Bluetooth made it a long one.
fn of_feature(
    feature: u16,
    bytes: &[u8],
    check: impl Fn(u16, u8, &[u8]) -> Option<u16>,
) -> Option<u16> {
    let command = |bytes: &[u8]| {
        let (_, index, number, params) = parts(bytes)?;
        let fits = if feature == ROOT_FEATURE {
            index == ROOT
        } else {
            (1..=LAST_INDEX).contains(&index)
        };
        fits.then(|| check(feature, number, params))?
    };
    command(bytes).or_else(|| command(&shortened(bytes)?))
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
