//! What a VIA keyboard is sent, with the sources.
//!
//! QMK and the VIA app are one source: they come from the same project. A keyboard whose maker built its firmware from
//! QMK shows what that firmware does, and a program that somebody else wrote for it is the second source when its author
//! says what the keyboard did. PRK Firmware (Ruby), RMK (Rust) and Remap (a web page) took no code from QMK or the VIA
//! app. More on each: "Sources for changes" in `docs/research/input/via.md`.

use crate::input::guard::{Proof, Purpose, Sent};

macro_rules! at {
    ($project:literal, $commit:literal, $place:literal) => {
        concat!(
            "https://github.com/",
            $project,
            "/blob/",
            $commit,
            "/",
            $place
        )
    };
}
macro_rules! qmk {
    ($at:literal) => {
        at!(
            "qmk/qmk_firmware",
            "8994cbebf5784968a835ca128e154bf2ea82a5c5",
            $at
        )
    };
}
macro_rules! vitaly {
    ($at:literal) => {
        at!(
            "bskaplou/vitaly",
            "e851da22228fe29515d0849b2208feb8682dab02",
            $at
        )
    };
}
macro_rules! kbd_signal {
    ($at:literal) => {
        at!(
            "Sora-bluesky/kbd-signal",
            "09a3e26f50a431a961c7d7e6714c39532960edf1",
            $at
        )
    };
}
macro_rules! vial_gui {
    ($at:literal) => {
        at!(
            "vial-kb/vial-gui",
            "aef8222a2d0429a183b2ed692d5f9efcfd383f08",
            $at
        )
    };
}
/// The firmware of Keychron and Lemokey keyboards with magnetic keys, by the maker.
macro_rules! hall {
    ($lines:literal) => {
        concat!(
            at!(
                "Keychron/qmk_firmware",
                "57e682caa0a821e6de1b589e6f983f266151ab02",
                "keyboards/keychron/common/analog_matrix/analog_matrix.c#"
            ),
            $lines
        )
    };
}
/// The same firmware, what all its keyboards have.
macro_rules! common {
    ($at:literal) => {
        concat!(
            at!(
                "Keychron/qmk_firmware",
                "57e682caa0a821e6de1b589e6f983f266151ab02",
                "keyboards/keychron/common/"
            ),
            $at
        )
    };
}
/// Keychron's Q1 HE 8K firmware, version 5. The travel handler takes a
/// global flag or a three-byte mask per row. Per-model switches and limits
/// come from the same commit's `q1_he_8k/*/config.h` and switch curves.
macro_rules! mkf {
    ($lines:literal) => {
        concat!(
            at!(
                "Keychron/MKF",
                "09cef81f882186c3ec70c8220d3236bdf14664ca",
                "apps/keychron/analog_matrix/analog_matrix.c#"
            ),
            $lines
        )
    };
}
/// A reading of Keychron Launcher, the maker's web app.
const LAUNCHER: &str = at!(
    "OpenMouse-Project/keyboard-protocol",
    "518e27c777f96b905e8960cfd5da4227adeb420c",
    "src/keychron/index.ts#L35-L58"
);
/// Firmware in Rust, written apart from QMK.
macro_rules! rumcake {
    ($at:literal) => {
        at!(
            "Univa/rumcake",
            "d73468f7cf7efe4559a9698a4f8fc8c53594b187",
            $at
        )
    };
}
/// For a Phoenix Project No 1.
macro_rules! nazg {
    ($at:literal) => {
        at!(
            "mymakercorner/nazg",
            "f4710d78db3cbde6111e438868213ae800783aa8",
            $at
        )
    };
}
/// For a Keychron K3 Pro.
macro_rules! keychron_control {
    ($at:literal) => {
        at!(
            "puppe1990/keychron-control",
            "068ecf257014710c05f244da641d97b90f11d593",
            $at
        )
    };
}
/// For a DOIO KB03-01.
macro_rules! doio {
    ($at:literal) => {
        at!(
            "daefron-cmd/DOIO-KB03-01-editor",
            "5d17c41880840b33db98862eda32ca86e6457018",
            $at
        )
    };
}
/// For a Lofree Flow 2.
macro_rules! flow2 {
    ($at:literal) => {
        at!(
            "linder3hs/lofree-flow-2",
            "ebf1283358d14427b133aa9c725f710f514d5d98",
            $at
        )
    };
}
/// By Framework, for the keyboards of its own laptop.
macro_rules! qmk_hid {
    ($at:literal) => {
        at!(
            "FrameworkComputer/qmk_hid",
            "621ef71153b118ca5bf81620af2e6a1e7f11786b",
            $at
        )
    };
}
macro_rules! remap {
    ($at:literal) => {
        at!(
            "remap-keys/remap",
            "6f41d2f412e9a6144d2166bb504f620e8bb9e333",
            $at
        )
    };
}
macro_rules! rmk {
    ($at:literal) => {
        at!(
            "HaoboGu/rmk",
            "a7f3bf408193121722dce00477af4b1034a5bd85",
            $at
        )
    };
}
/// The part of PRK Firmware that speaks VIA.
macro_rules! prk {
    ($at:literal) => {
        at!(
            "picoruby/picoruby",
            "3e161879fb6f03486d11b339ebf4d6ca37623d79",
            $at
        )
    };
}

const fn listed(
    command: u16,
    name: &'static str,
    purpose: Purpose,
    [real, second]: [&'static str; 2],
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
                url: second,
                real: false,
            },
        ],
    }
}

/// As [`listed`], for a command that nobody was seen to send to a real keyboard. These were opened by the
/// coordinator on 2026-12-24 on the owner's general request, where two sources agree (`docs/research/unblock.md`); the app says that nobody has tried it.
const fn not_seen(
    command: u16,
    name: &'static str,
    purpose: Purpose,
    [first, second]: [&'static str; 2],
) -> Sent {
    let mut sent = listed(command, name, purpose, [first, second]);
    sent.proofs[0].real = false;
    sent
}

const fn asks(command: u16, name: &'static str, proofs: [&'static str; 2]) -> Sent {
    listed(command, name, Purpose::Ask, proofs)
}

const fn changes(
    command: u16,
    name: &'static str,
    read_back: u16,
    proofs: [&'static str; 2],
) -> Sent {
    listed(command, name, Purpose::Change { read_back }, proofs)
}

/// A Vial keyboard told its layout to a program, and firmware that is not from QMK answers in the same way.
const VIAL: [&str; 2] = [
    vitaly!("README.md#L389"),
    rmk!("rmk/src/host/via/vial.rs#L24-L51"),
];

/// Every command we send: the command byte, and its first argument where that is not a place.
///
/// The first proof is of a real keyboard. For the first three, and the light up to version 10, the second is the
/// firmware or client the first was written from: they are weaker, and only ask.
pub static SENT: &[Sent] = &[
    asks(
        0x0100,
        "protocol version",
        [
            kbd_signal!("README.md#L244-L250"),
            qmk!("quantum/via.c#L301-L305"),
        ],
    ),
    asks(
        0x0202,
        "layout options",
        [
            vitaly!("README.md#L428-L440"),
            qmk!("quantum/via.c#L316-L322"),
        ],
    ),
    asks(
        0x1100,
        "layer count",
        [
            vitaly!("README.md#L91-L99"),
            qmk!("quantum/via.c#L451-L454"),
        ],
    ),
    asks(
        0x0400,
        "what one key does",
        [
            doio!("core.py#L15-L22"),
            prk!("mrbgems/picoruby-prk-via/mrblib/via.rb#L408-L411"),
        ],
    ),
    asks(
        0x1200,
        "a part of the key map",
        [
            vitaly!("README.md#L395-L420"),
            rmk!("rmk/src/host/via/mod.rs#L222-L236"),
        ],
    ),
    // The first: keys changed with Remap on a keyboard with PRK Firmware, neither of them from QMK or VIA.
    changes(
        0x0500,
        "set what one key does",
        0x0400,
        [
            "https://github.com/picoruby/prk_firmware/issues/116#issuecomment-1187302191",
            keychron_control!("src-tauri/src/protocol.rs#L79-L95"),
        ],
    ),
    asks(
        0x0803,
        "a value of the RGB matrix (version 11 and up)",
        [
            kbd_signal!("kbd_signal/via.py#L96-L125"),
            keychron_control!("src-tauri/src/protocol.rs#L126-L143"),
        ],
    ),
    changes(
        0x0703,
        "set a value of the RGB matrix (version 11 and up)",
        0x0803,
        [
            kbd_signal!("kbd_signal/via.py#L96-L125"),
            keychron_control!("src-tauri/src/protocol.rs#L145-L172"),
        ],
    ),
    changes(
        0x0903,
        "keep the light of the RGB matrix",
        0x0803,
        [
            doio!("docs/KB03_led_findings.md#L3-L14"),
            keychron_control!("src-tauri/src/protocol.rs#L168-L170"),
        ],
    ),
    asks(
        0x0801,
        "a value of the backlight (version 11 and up)",
        [
            qmk_hid!("README.md#L111-L121"),
            remap!("src/services/hid/Commands.ts#L152-L180"),
        ],
    ),
    changes(
        0x0701,
        "set a value of the backlight (version 11 and up)",
        0x0801,
        [
            flow2!("README.md#L23-L46"),
            remap!("src/services/hid/Commands.ts#L189-L218"),
        ],
    ),
    changes(
        0x0901,
        "keep the backlight",
        0x0801,
        [
            flow2!("README.md#L44-L46"),
            remap!("src/services/hid/Commands.ts#L220-L239"),
        ],
    ),
    asks(0xFE00, "which version of Vial it has", VIAL),
    asks(0xFE01, "how long its definition is", VIAL),
    asks(0xFE02, "a part of its definition", VIAL),
    asks(
        0xFE03,
        "what a knob of a Vial keyboard does",
        [
            vitaly!("README.md#L950-L962"),
            vial_gui!("src/main/python/protocol/keyboard_comm.py#L218-L223"),
        ],
    ),
    changes(
        0xFE04,
        "set what a knob of a Vial keyboard does",
        0xFE03,
        [
            vitaly!("README.md#L964-L972"),
            vial_gui!("src/main/python/protocol/keyboard_comm.py#L323-L331"),
        ],
    ),
    changes(
        0x0302,
        "set the layout options of a Vial keyboard",
        0x0202,
        [
            vitaly!("README.md#L423-L443"),
            vial_gui!("src/main/python/protocol/keyboard_comm.py#L333-L337"),
        ],
    ),
    asks(
        0xFE09,
        "which settings a Vial keyboard has",
        [
            vitaly!("README.md#L161-L228"),
            vial_gui!("src/main/python/protocol/keyboard_comm.py#L288-L305"),
        ],
    ),
    asks(
        0xFE0A,
        "a setting of a Vial keyboard",
        [
            vitaly!("README.md#L161-L228"),
            vial_gui!("src/main/python/protocol/keyboard_comm.py#L306-L313"),
        ],
    ),
    changes(
        0xFE0B,
        "set a setting of a Vial keyboard",
        0xFE0A,
        [
            vitaly!("README.md#L242-L250"),
            vial_gui!("src/main/python/protocol/keyboard_comm.py#L512-L518"),
        ],
    ),
    light_before_11(0x0880, "brightness of the light (up to version 10)"),
    light_before_11(0x0881, "effect of the light (up to version 10)"),
    light_before_11(0x0882, "speed of the light (up to version 10)"),
    light_before_11(0x0883, "colour of the light (up to version 10)"),
    set_before_11(0x0780, "set the brightness (up to version 10)", 0x0880),
    set_before_11(0x0781, "set the effect (up to version 10)", 0x0881),
    set_before_11(0x0782, "set the speed (up to version 10)", 0x0882),
    set_before_11(0x0783, "set the colour (up to version 10)", 0x0883),
    // The first says "persisted" of a Corne v4, not that it was there after a restart.
    changes(
        0x0900,
        "keep the light (up to version 10)",
        0x0880,
        [
            vitaly!("README.md#L897-L914"),
            vial_gui!("src/main/python/protocol/keyboard_comm.py#L366-L367"),
        ],
    ),
    // The first read and wrote the light of a real keyboard. rumcake has the same numbers in its firmware.
    asks(
        0x0802,
        "a value of the light below the keys (version 11 and up)",
        [
            nazg!("CLAUDE.md?plain=1#L186"),
            remap!("src/services/hid/Commands.ts#L250-L280"),
        ],
    ),
    changes(
        0x0702,
        "set a value of the light below the keys (version 11 and up)",
        0x0802,
        [
            nazg!("CLAUDE.md?plain=1#L186"),
            remap!("src/services/hid/Commands.ts#L290-L322"),
        ],
    ),
    changes(
        0x0902,
        "keep the light below the keys",
        0x0802,
        [
            nazg!("CLAUDE.md?plain=1#L186"),
            remap!("src/services/hid/Commands.ts#L324-L345"),
        ],
    ),
    not_seen(
        0x0805,
        "a value of the LED matrix (version 11 and up)",
        Purpose::Ask,
        [
            qmk!("quantum/via.c#L778-L797"),
            rumcake!("rumcake/src/via/protocol_12/mod.rs#L351-L388"),
        ],
    ),
    not_seen(
        0x0705,
        "set a value of the LED matrix (version 11 and up)",
        Purpose::Change { read_back: 0x0805 },
        [
            qmk!("quantum/via.c#L799-L822"),
            rumcake!("rumcake/src/via/protocol_12/mod.rs#L389-L418"),
        ],
    ),
    not_seen(
        0x0905,
        "keep the LED matrix",
        Purpose::Change { read_back: 0x0805 },
        [
            qmk!("quantum/via.c#L824-L826"),
            rumcake!("rumcake/src/via/protocol_12/mod.rs#L419"),
        ],
    ),
    more(
        0xA701,
        "what a Keychron keyboard has",
        Purpose::Ask,
        common!("keychron_raw_hid.h#L50-L59"),
    ),
    more(
        0xA705,
        "the debounce",
        Purpose::Ask,
        common!("debounce/keychron_debounce.c#L193-L198"),
    ),
    more(
        0xA706,
        "set the debounce",
        Purpose::Change { read_back: 0xA705 },
        common!("debounce/keychron_debounce.c#L200-L209"),
    ),
    more(
        0xA707,
        "how many pairs of keys it has room for, of which one counts",
        Purpose::Ask,
        common!("snap_click/snap_click.c#L131-L135"),
    ),
    more(
        0xA708,
        "these pairs",
        Purpose::Ask,
        common!("snap_click/snap_click.c#L137-L145"),
    ),
    more(
        0xA709,
        "set one of these pairs",
        Purpose::Change { read_back: 0xA708 },
        common!("snap_click/snap_click.c#L147-L165"),
    ),
    more(
        0xA70A,
        "store these pairs",
        Purpose::Change { read_back: 0xA708 },
        common!("snap_click/snap_click.c#L167-L171"),
    ),
    more(
        0xA70B,
        "the time until it sleeps",
        Purpose::Ask,
        common!("wireless/wireless.c#L665-L672"),
    ),
    more(
        0xA70C,
        "set the time until it sleeps",
        Purpose::Change { read_back: 0xA70B },
        common!("wireless/wireless.c#L674-L720"),
    ),
    more(
        0xA70D,
        "the polling rate",
        Purpose::Ask,
        common!("usb_report_rate.c#L68-L72"),
    ),
    more(
        0xA70E,
        "set the polling rate",
        Purpose::Change { read_back: 0xA70D },
        common!("usb_report_rate.c#L74-L89"),
    ),
    lights(
        0xA801,
        "the version of the colours of its keys",
        Purpose::Ask,
        common!("rgb/keychron_rgb.c#L132-L137"),
    ),
    lights(
        0xA802,
        "store its lights",
        Purpose::Change { read_back: 0xA809 },
        common!("rgb/keychron_rgb.c#L283-L291"),
    ),
    lights(
        0xA805,
        "how many lights it has",
        Purpose::Ask,
        common!("rgb/keychron_rgb.c#L139-L143"),
    ),
    lights(
        0xA806,
        "which light each key has",
        Purpose::Ask,
        common!("rgb/keychron_rgb.c#L145-L163"),
    ),
    lights(
        0xA809,
        "the colours of a few lights",
        Purpose::Ask,
        common!("rgb/keychron_rgb.c#L181-L194"),
    ),
    lights(
        0xA80A,
        "set the colours of a few lights",
        Purpose::Change { read_back: 0xA809 },
        common!("rgb/keychron_rgb.c#L196-L209"),
    ),
    lights(
        0xA80B,
        "how many zones it has",
        Purpose::Ask,
        common!("rgb/keychron_rgb.c#L212-L217"),
    ),
    lights(
        0xA80C,
        "the zones of a few lights",
        Purpose::Ask,
        common!("rgb/keychron_rgb.c#L219-L227"),
    ),
    lights(
        0xA80D,
        "set the zones of a few lights",
        Purpose::Change { read_back: 0xA80C },
        common!("rgb/keychron_rgb.c#L229-L239"),
    ),
    lights(
        0xA80E,
        "the effects of a zone",
        Purpose::Ask,
        common!("rgb/keychron_rgb.c#L242-L258"),
    ),
    lights(
        0xA80F,
        "set the effects of a zone",
        Purpose::Change { read_back: 0xA80E },
        common!("rgb/keychron_rgb.c#L260-L280"),
    ),
    not_seen(
        0xA901,
        "the version of the magnetic keys",
        Purpose::Ask,
        [hall!("L869-L871"), mkf!("L1503-L1533")],
    ),
    not_seen(
        0xA910,
        "which magnetic profile is in use",
        Purpose::Ask,
        [hall!("L873-L880"), mkf!("L1534-L1540")],
    ),
    not_seen(
        0xA912,
        "a part of a magnetic profile",
        Purpose::Ask,
        [hall!("L882-L887"), mkf!("L1542-L1548")],
    ),
    not_seen(
        0xA914,
        "set how a magnetic key reacts",
        PROFILE,
        [hall!("L899-L915"), mkf!("L1559-L1575")],
    ),
    hall(
        0xA915,
        "set whether a key stays pressed",
        PROFILE,
        hall!("L917-L920"),
    ),
    hall(0xA916, "set a pair of keys", PROFILE, hall!("L922-L925")),
    not_seen(
        0xA91F,
        "store a magnetic profile",
        PROFILE,
        [hall!("L938-L941"), mkf!("L1591-L1594")],
    ),
];

/// The lights of the keys of Keychron and Lemokey: what the maker's firmware does with each command. Nobody was seen to send it.
const fn lights(command: u16, name: &'static str, purpose: Purpose, does: &'static str) -> Sent {
    not_seen(
        command,
        name,
        purpose,
        [common!("keychron_raw_hid.c#L238-L241"), does],
    )
}

/// What the profile shows afterwards.
const PROFILE: Purpose = Purpose::Change { read_back: 0xA912 };

/// Magnetic keys of Keychron and Lemokey: the firmware the maker published, and a reading of the maker's web app. Nobody was seen to send it.
const fn hall(command: u16, name: &'static str, purpose: Purpose, lines: &'static str) -> Sent {
    not_seen(command, name, purpose, [lines, LAUNCHER])
}

/// What every Keychron keyboard can have: where the firmware of the maker takes the command, and what it does with it. Nobody was seen to
/// send it.
const fn more(command: u16, name: &'static str, purpose: Purpose, does: &'static str) -> Sent {
    not_seen(
        command,
        name,
        purpose,
        [common!("keychron_raw_hid.c#L171-L232"), does],
    )
}

/// The first read back what it set, on a Keychron K8 Pro with version 9.
const fn set_before_11(command: u16, name: &'static str, read_back: u16) -> Sent {
    changes(
        command,
        name,
        read_back,
        [
            kbd_signal!("kbd_signal/via.py#L329-L363"),
            vial_gui!("src/main/python/protocol/keyboard_comm.py#L339-L356"),
        ],
    )
}

const fn light_before_11(command: u16, name: &'static str) -> Sent {
    asks(
        command,
        name,
        [
            kbd_signal!("README.md#L244-L250"),
            at!(
                "vial-kb/vial-gui",
                "aef8222a2d0429a183b2ed692d5f9efcfd383f08",
                "src/main/python/protocol/constants.py#L22-L25"
            ),
        ],
    )
}
