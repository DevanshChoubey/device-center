//! What is sent to a Razer device, with the sources of each command, and what never is.

use super::{buttons, macros, plain, settings};
use crate::input::guard::{NeverSent, Proof, Purpose, Sent};

/// xp3z41x/OpenRazerProfiler: a Huntsman V2, each command written and read back.
const PROFILER: &str = "https://github.com/xp3z41x/OpenRazerProfiler/blob/d7ac6710d7df47a797f02c4b48ebe02619ad6394/docs/PROTOCOLO.md?plain=1#L70";
/// justinthevoid/uncoil: a `BlackWidow` V4 Pro 75%.
const UNCOIL: &str = "https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md?plain=1#L253-L254";

macro_rules! openrazer {
    ($at:literal) => {
        concat!(
            "https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/",
            $at
        )
    };
}
macro_rules! opensnek {
    ($at:literal) => {
        concat!(
            "https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/",
            $at
        )
    };
}

macro_rules! mouse_control {
    ($at:literal) => {
        concat!(
            "https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/",
            $at
        )
    };
}
macro_rules! uncoil {
    ($at:literal) => {
        concat!(
            "https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/",
            $at
        )
    };
}
macro_rules! profiler {
    ($at:literal) => {
        concat!(
            "https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/docs/",
            $at
        )
    };
}
macro_rules! qdhid {
    ($at:literal) => {
        concat!(
            "https://github.com/geezmolycos/razerqdhid/blob/4363a8836ab970c712fa8f2a9dd530a7e7bc5011/public/py/",
            $at
        )
    };
}
macro_rules! profiler_data {
    ($at:literal) => {
        concat!(
            "https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/data/",
            $at
        )
    };
}

macro_rules! peripherals {
    ($at:literal) => {
        concat!(
            "https://github.com/immortalbob/razer-peripherals-protocol/blob/5813fa91e109840412a4b2d21ce4708375e3b3ab/",
            $at
        )
    };
}
macro_rules! opensnek_research {
    ($at:literal) => {
        concat!(
            "https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/research/",
            $at
        )
    };
}
macro_rules! openrazer_v4 {
    ($at:literal) => {
        concat!(
            "https://github.com/openrazer/openrazer/blob/d9bdbf495a64e6194446ebfe1a6c77342a86b447/driver/",
            $at
        )
    };
}

macro_rules! openrazer_macros {
    ($at:literal) => {
        concat!(
            "https://github.com/openrazer/openrazer/blob/0f267ea86b7cc2652a82d49c96c1044729dd55f9/driver/",
            $at
        )
    };
}
macro_rules! naga_synapse {
    ($at:literal) => {
        concat!(
            "https://github.com/Renari/naga-synapse/blob/75329d1f8452076c951751cb9c23ecc7fb9d32e3/",
            $at
        )
    };
}
macro_rules! freenapse {
    ($at:literal) => {
        concat!(
            "https://github.com/MatthewSaintBull/freenapse/blob/295771690dba4a7ab078297b9306d871a56f403c/src/",
            $at
        )
    };
}

macro_rules! freenapse_doc {
    ($lines:literal) => {
        concat!(
            "https://github.com/MatthewSaintBull/freenapse/blob/295771690dba4a7ab078297b9306d871a56f403c/FEATURES.md?plain=1#",
            $lines
        )
    };
}
macro_rules! rztray {
    ($lines:literal) => {
        concat!(
            "https://github.com/Couiz/rztray/blob/6518c4db9ba1f962c842188df966b8b1fae3b4a8/docs/protocol.md?plain=1#",
            $lines
        )
    };
}
/// The same project as `uncoil!`, later.
macro_rules! uncoil_new {
    ($lines:literal) => {
        concat!(
            "https://github.com/justinthevoid/uncoil/blob/46055f5e474ec2ab33c024f2aa760932bd495eb4/docs/PROTOCOL.md?plain=1#",
            $lines
        )
    };
}

/// The analog keys of the Huntsman V3 Pro family: a reading of the maker's app and of its firmware.
macro_rules! easyrazer {
    ($lines:literal) => {
        concat!(
            "https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/docs/en/devices/huntsman-v3-analog/protocol.md?plain=1#",
            $lines
        )
    };
}
macro_rules! easyrazer_v2 {
    ($lines:literal) => {
        concat!(
            "https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/docs/en/devices/huntsman-v2-analog/protocol.md?plain=1#",
            $lines
        )
    };
}
/// The same in the program of that author.
const EASYRAZER_V2: &str = "https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/crates/core/src/analog.rs#L1-L98";

/// The program of the same author. Its rapid trigger and its pair ran on a real Huntsman V3 Pro Mini.
const EASYRAZER: &str = "https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/crates/core/src/trigger.rs#L1-L60";

/// Couiz/rztray: what its author read from the maker's app, without naming the place in it.
const RZTRAY_ANALOG: &str = "https://github.com/Couiz/rztray/blob/6518c4db9ba1f962c842188df966b8b1fae3b4a8/docs/protocol.md?plain=1#L508";

const fn hall_asks(command: u16, name: &'static str, url: &'static str) -> Sent {
    Sent {
        command,
        name,
        purpose: Purpose::Ask,
        proofs: [code(url), code(EASYRAZER)],
    }
}

const fn hall_changes(command: u16, name: &'static str, read_back: u16, url: &'static str) -> Sent {
    Sent {
        purpose: Purpose::Change { read_back },
        ..hall_asks(command, name, url)
    }
}

/// A source that saw it on a real device.
const fn seen(url: &'static str) -> Proof {
    Proof { url, real: true }
}

/// A source that is program code only.
const fn code(url: &'static str) -> Proof {
    Proof { url, real: false }
}

/// Every command we send.
pub static SENT: &[Sent] = &[
    Sent {
        command: super::BATTERY,
        name: "battery level",
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: opensnek!("USB_PROTOCOL.md#L468-L475"),
                real: true,
            },
            Proof {
                url: openrazer!("razerchromacommon.c#L1057-L1060"),
                real: false,
            },
        ],
    },
    Sent {
        command: super::CHARGING,
        name: "charging",
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: opensnek!("USB_PROTOCOL.md#L477-L488"),
                real: true,
            },
            Proof {
                url: openrazer!("razerchromacommon.c#L1067-L1070"),
                real: false,
            },
        ],
    },
    Sent {
        command: settings::FIRMWARE,
        name: "firmware version",
        purpose: Purpose::Ask,
        proofs: [
            seen(opensnek!("PARITY.md#L77")),
            code(openrazer!("razerchromacommon.c#L67-L70")),
        ],
    },
    Sent {
        command: settings::PROFILE,
        name: "used profile",
        purpose: Purpose::Ask,
        proofs: [
            seen(opensnek!("USB_PROTOCOL.md#L630-L642")),
            seen(profiler!("basilisk-v3-pro-protocol.md#L131")),
        ],
    },
    Sent {
        command: settings::PROFILES,
        name: "list of profiles",
        purpose: Purpose::Ask,
        proofs: [
            seen(opensnek!("USB_PROTOCOL.md#L658-L675")),
            seen(profiler!("basilisk-v3-pro-protocol.md#L133")),
        ],
    },
    Sent {
        command: settings::SET_PROFILE,
        name: "use another profile",
        purpose: Purpose::Change {
            read_back: settings::PROFILE,
        },
        proofs: [
            seen(opensnek!("USB_PROTOCOL.md#L643-L656")),
            seen(profiler!("basilisk-v3-pro-protocol.md#L132")),
        ],
    },
    Sent {
        command: settings::DPI,
        name: "resolution",
        purpose: Purpose::Ask,
        proofs: [
            seen(mouse_control!("PHASE1.md#L14")),
            code(openrazer!("razerchromacommon.c#L1234-L1241")),
        ],
    },
    Sent {
        command: settings::SET_DPI,
        name: "change resolution",
        purpose: Purpose::Change {
            read_back: settings::DPI,
        },
        proofs: [
            seen(mouse_control!("PHASE2.md#L9")),
            code(openrazer!("razerchromacommon.c#L1211-L1229")),
        ],
    },
    Sent {
        command: settings::STAGES,
        name: "DPI stages",
        purpose: Purpose::Ask,
        proofs: [
            seen(opensnek!("USB_PROTOCOL.md#L376-L391")),
            code(openrazer!("razerchromacommon.c#L1317-L1324")),
        ],
    },
    Sent {
        command: settings::SET_STAGES,
        name: "change DPI stages",
        purpose: Purpose::Change {
            read_back: settings::STAGES,
        },
        proofs: [
            seen(mouse_control!("PHASE2.md#L11")),
            code(openrazer!("razerchromacommon.c#L1281-L1312")),
        ],
    },
    Sent {
        command: settings::POLLING,
        name: "polling rate",
        purpose: Purpose::Ask,
        proofs: [
            seen(mouse_control!("PHASE1.md#L15")),
            code(openrazer!("razerchromacommon.c#L1092-L1095")),
        ],
    },
    Sent {
        command: settings::SET_POLLING,
        name: "change polling rate",
        purpose: Purpose::Change {
            read_back: settings::POLLING,
        },
        proofs: [
            seen(mouse_control!("PHASE2.md#L13")),
            code(openrazer!("razerchromacommon.c#L1104-L1124")),
        ],
    },
    Sent {
        command: settings::SLEEP,
        name: "sleep time",
        purpose: Purpose::Ask,
        proofs: [
            seen(mouse_control!("PHASE2.md#L29")),
            code(openrazer!("razerchromacommon.c#L1329-L1332")),
        ],
    },
    Sent {
        command: settings::SLEEPS,
        name: "whether a keyboard sleeps",
        purpose: Purpose::Ask,
        proofs: [
            seen("https://github.com/infinityInfinite/secbird/issues/37"),
            code(
                "https://github.com/Couiz/rztray/blob/6518c4db9ba1f962c842188df966b8b1fae3b4a8/docs/protocol.md?plain=1#L281",
            ),
        ],
    },
    Sent {
        command: settings::SET_SLEEP,
        name: "change sleep time",
        purpose: Purpose::Change {
            read_back: settings::SLEEP,
        },
        proofs: [
            seen(mouse_control!("PHASE2.md#L15")),
            code(openrazer!("razerchromacommon.c#L1341-L1352")),
        ],
    },
    Sent {
        command: settings::WHEEL,
        name: "scroll wheel mode",
        purpose: Purpose::Ask,
        proofs: [
            seen(mouse_control!("PHASE2.md#L31")),
            code(openrazer!("razerchromacommon.c#L1571-L1578")),
        ],
    },
    Sent {
        command: settings::SET_WHEEL,
        name: "change scroll wheel mode",
        purpose: Purpose::Change {
            read_back: settings::WHEEL,
        },
        proofs: [
            seen(uncoil!("PROTOCOL.md#L117-L125")),
            code(openrazer!("razerchromacommon.c#L1558-L1566")),
        ],
    },
    Sent {
        command: settings::ACCELERATION,
        name: "wheel acceleration",
        purpose: Purpose::Ask,
        proofs: [
            seen(mouse_control!("PHASE2.md#L32")),
            code(openrazer!("razerchromacommon.c#L1600-L1607")),
        ],
    },
    Sent {
        command: settings::SET_ACCELERATION,
        name: "change wheel acceleration",
        purpose: Purpose::Change {
            read_back: settings::ACCELERATION,
        },
        proofs: [
            seen(profiler_data!("session1/session1_rsp.txt#L18")),
            code(openrazer!("razerchromacommon.c#L1587-L1595")),
        ],
    },
    Sent {
        command: settings::SMART_REEL,
        name: "smart reel",
        purpose: Purpose::Ask,
        proofs: [
            seen(mouse_control!("PHASE2.md#L33")),
            code(openrazer!("razerchromacommon.c#L1630-L1637")),
        ],
    },
    Sent {
        command: settings::WHEEL_STAGE,
        name: "wheel stage",
        purpose: Purpose::Ask,
        proofs: [
            seen(
                "https://github.com/anoraknophobia/RazerTux/blob/552afae716f1a95fc28a83593ae28568bdea1116/docs/hardware-notes.md?plain=1#L75-L79",
            ),
            code(
                "https://github.com/jonasthim/razinux/blob/795f88e8ebf1c998741e84387dc441c05049b3ac/docs/research/naga-v2-pro-haptic-wire.md?plain=1#L22",
            ),
        ],
    },
    Sent {
        command: settings::SET_WHEEL_STAGE,
        name: "change wheel stage",
        purpose: Purpose::Change {
            read_back: settings::WHEEL_STAGE,
        },
        proofs: [
            seen(
                "https://github.com/anoraknophobia/RazerTux/blob/552afae716f1a95fc28a83593ae28568bdea1116/docs/hardware-notes.md?plain=1#L75-L79",
            ),
            code(
                "https://github.com/jonasthim/razinux/blob/795f88e8ebf1c998741e84387dc441c05049b3ac/docs/research/naga-v2-pro-haptic-wire.md?plain=1#L22",
            ),
        ],
    },
    Sent {
        command: settings::SET_SMART_REEL,
        name: "change smart reel",
        purpose: Purpose::Change {
            read_back: settings::SMART_REEL,
        },
        proofs: [
            seen(mouse_control!("PHASE2.md#L19")),
            code(openrazer!("razerchromacommon.c#L1617-L1625")),
        ],
    },
    Sent {
        command: settings::BRIGHTNESS,
        name: "brightness",
        purpose: Purpose::Ask,
        proofs: [
            seen(mouse_control!("PHASE2.md#L41-L42")),
            code(openrazer!("razerchromacommon.c#L731-L739")),
        ],
    },
    Sent {
        command: settings::SET_BRIGHTNESS,
        name: "change brightness",
        purpose: Purpose::Change {
            read_back: settings::BRIGHTNESS,
        },
        proofs: [
            seen(mouse_control!("PHASE2.md#L17")),
            code(openrazer!("razerchromacommon.c#L714-L723")),
        ],
    },
    Sent {
        command: settings::LIGHT,
        name: "light effect",
        purpose: Purpose::Ask,
        proofs: [
            seen(opensnek!("USB_PROTOCOL.md#L591-L593")),
            seen(qdhid!("qdrazer/device.py#L225-L228")),
        ],
    },
    Sent {
        command: settings::SET_LIGHT,
        name: "change light effect",
        purpose: Purpose::Change {
            read_back: settings::LIGHT,
        },
        proofs: [
            seen(mouse_control!("PHASE2.md#L18")),
            code(openrazer!("razerchromacommon.c#L481-L521")),
        ],
    },
    // The same command, for the two effects that only keys have.
    Sent {
        command: settings::SET_LIGHT,
        name: "wave, and light when pressed, on a keyboard",
        purpose: Purpose::Change {
            read_back: settings::LIGHT,
        },
        proofs: [
            seen(opensnek!("USB_PROTOCOL.md#L1013")),
            code(openrazer!("razerchromacommon.c#L531-L652")),
        ],
    },
    Sent {
        command: buttons::GET,
        name: "what a button does",
        purpose: Purpose::Ask,
        proofs: [
            seen(opensnek!("USB_PROTOCOL.md#L195-L208")),
            seen(mouse_control!("PHASE3.md#L42-L68")),
        ],
    },
    Sent {
        command: buttons::SET,
        name: "change what a button does",
        purpose: Purpose::Change {
            read_back: buttons::GET,
        },
        proofs: [
            seen(mouse_control!("PHASE3.md#L81-L95")),
            seen(profiler_data!("session2/session2_cmds.txt#L106-L191")),
        ],
    },
    Sent {
        command: buttons::GET_KEY,
        name: "what a key does",
        purpose: Purpose::Ask,
        proofs: [seen(PROFILER), seen(UNCOIL)],
    },
    Sent {
        command: buttons::SET_KEY,
        name: "change what a key does",
        purpose: Purpose::Change {
            read_back: buttons::GET_KEY,
        },
        proofs: [seen(PROFILER), seen(UNCOIL)],
    },
    Sent {
        command: settings::HIGH_POLLING,
        name: "high polling rate",
        purpose: Purpose::Ask,
        proofs: [
            seen(peripherals!("razer-huntsman-v2.md#L331-L345")),
            code(openrazer!("razerchromacommon.c#L1138-L1141")),
        ],
    },
    Sent {
        command: settings::SET_HIGH_POLLING,
        name: "change high polling rate",
        purpose: Purpose::Change {
            read_back: settings::HIGH_POLLING,
        },
        proofs: [
            seen(peripherals!("razer-huntsman-v2.md#L331-L345")),
            code(openrazer!("razerchromacommon.c#L1153-L1186")),
        ],
    },
    Sent {
        command: settings::PROFILE_POLLING,
        name: "polling rate of a profile",
        purpose: Purpose::Ask,
        proofs: [
            seen(opensnek_research!("BASILISK_V4_HYPERSPEED_USB.md#L26")),
            code(openrazer_v4!("razerchromacommon.c#L1200-L1207")),
        ],
    },
    Sent {
        command: settings::SET_PROFILE_POLLING,
        name: "change polling rate of a profile",
        purpose: Purpose::Change {
            read_back: settings::PROFILE_POLLING,
        },
        proofs: [
            seen(opensnek_research!("BASILISK_V4_HYPERSPEED_USB.md#L26")),
            code(openrazer_v4!("razerchromacommon.c#L1216-L1240")),
        ],
    },
    Sent {
        command: macros::STORAGE,
        name: "memory for macros",
        purpose: Purpose::Ask,
        proofs: [
            seen(openrazer_macros!("razerchromacommon.c#L1822-L1830")),
            seen(naga_synapse!("nagasynapse/device.py#L372-L375")),
        ],
    },
    Sent {
        command: macros::COUNT,
        name: "how many macros",
        purpose: Purpose::Ask,
        proofs: [
            seen(openrazer_macros!("razerchromacommon.c#L1783-L1789")),
            seen(naga_synapse!("nagasynapse/device.py#L388-L389")),
        ],
    },
    Sent {
        command: macros::LIST,
        name: "list of macros",
        purpose: Purpose::Ask,
        proofs: [
            seen(openrazer_macros!("razerchromacommon.c#L1791-L1807")),
            seen(naga_synapse!("nagasynapse/device.py#L391-L402")),
        ],
    },
    Sent {
        command: macros::SIZE,
        name: "length of a macro",
        purpose: Purpose::Ask,
        proofs: [
            seen(openrazer_macros!("razerchromacommon.c#L1809-L1820")),
            seen(naga_synapse!("nagasynapse/device.py#L407-L408")),
        ],
    },
    Sent {
        command: macros::READ,
        name: "part of a macro",
        purpose: Purpose::Ask,
        proofs: [
            seen(naga_synapse!("nagasynapse/device.py#L410-L417")),
            seen(freenapse!("macros.rs#L498-L504")),
        ],
    },
    // The next three only with a `MacroUse`: the owner allowed them on 2026-12-25, for macros that this app makes.
    Sent {
        command: macros::CREATE,
        name: "make a macro",
        purpose: Purpose::Change {
            read_back: macros::SIZE,
        },
        proofs: [
            seen(openrazer_macros!("razerchromacommon.c#L1832-L1847")),
            seen(naga_synapse!("nagasynapse/device.py#L429-L432")),
        ],
    },
    Sent {
        command: macros::WRITE,
        name: "part of a macro to store",
        purpose: Purpose::Change {
            read_back: macros::READ,
        },
        proofs: [
            seen(openrazer_macros!("razerchromacommon.c#L1849-L1870")),
            seen(naga_synapse!("nagasynapse/device.py#L433-L437")),
        ],
    },
    // Until that day this was never sent. It is only for a macro that this app made, whose number and bytes were read again
    // as those of the copy it keeps, and that no button of any profile plays. Every other use is refused.
    Sent {
        command: macros::DELETE,
        name: "delete a macro that this app made",
        purpose: Purpose::Change {
            read_back: macros::SIZE,
        },
        proofs: [
            seen(openrazer_macros!("razerchromacommon.c#L1872-L1883")),
            seen(naga_synapse!("nagasynapse/device.py#L426-L427")),
        ],
    },
    // Together with what the key does, on the Huntsman V2 Analog and the Huntsman Mini Analog.
    Sent {
        command: 0x0292,
        name: "how deep one key must go, and what it does",
        purpose: Purpose::Ask,
        proofs: [seen(easyrazer_v2!("L74")), code(EASYRAZER_V2)],
    },
    Sent {
        command: 0x0212,
        name: "set how deep one key must go",
        purpose: Purpose::Change { read_back: 0x0292 },
        proofs: [seen(easyrazer_v2!("L77-L83")), code(EASYRAZER_V2)],
    },
    hall_asks(0x0299, "how deep keys must go", easyrazer!("L73")),
    hall_changes(
        0x0219,
        "set how deep keys must go",
        0x0299,
        easyrazer!("L72"),
    ),
    hall_asks(0x029A, "rapid trigger of keys", easyrazer!("L75")),
    hall_changes(
        0x021A,
        "set rapid trigger of keys",
        0x029A,
        easyrazer!("L74"),
    ),
    // The program of the same author has it as `continuous`; Couiz/rztray read it from the maker's app by itself.
    Sent {
        command: settings::RAPID_ALL,
        name: "rapid trigger all the way",
        purpose: Purpose::Ask,
        proofs: [code(easyrazer!("L76")), code(RZTRAY_ANALOG)],
    },
    Sent {
        command: settings::SET_RAPID_ALL,
        name: "set rapid trigger all the way",
        purpose: Purpose::Change {
            read_back: settings::RAPID_ALL,
        },
        proofs: [code(easyrazer!("L76")), code(RZTRAY_ANALOG)],
    },
    // `plain.rs` says what each of these is.
    Sent {
        command: plain::ROTATION,
        name: "the rotation of the sensor",
        purpose: Purpose::Ask,
        proofs: [seen(freenapse_doc!("L254")), seen(rztray!("L342-L343"))],
    },
    Sent {
        command: plain::SET_ROTATION,
        name: "set the rotation of the sensor",
        purpose: Purpose::Change {
            read_back: plain::ROTATION,
        },
        proofs: [seen(freenapse_doc!("L254")), seen(rztray!("L342-L343"))],
    },
    Sent {
        command: plain::DYNAMIC,
        name: "dynamic sensitivity",
        purpose: Purpose::Ask,
        proofs: [seen(freenapse_doc!("L253")), seen(rztray!("L344-L345"))],
    },
    Sent {
        command: plain::SET_DYNAMIC,
        name: "set dynamic sensitivity",
        purpose: Purpose::Change {
            read_back: plain::DYNAMIC,
        },
        proofs: [seen(freenapse_doc!("L253")), seen(rztray!("L344-L345"))],
    },
    Sent {
        command: plain::CURVE,
        name: "the curve of dynamic sensitivity",
        purpose: Purpose::Ask,
        proofs: [seen(freenapse_doc!("L253")), seen(rztray!("L346-L347"))],
    },
    Sent {
        command: plain::SET_CURVE,
        name: "set the curve of dynamic sensitivity",
        purpose: Purpose::Change {
            read_back: plain::CURVE,
        },
        proofs: [seen(freenapse_doc!("L253")), seen(rztray!("L346-L347"))],
    },
    Sent {
        command: plain::WHEEL_OF_THREE,
        name: "the mode of a wheel with three",
        purpose: Purpose::Ask,
        proofs: [seen(uncoil_new!("L128")), code(rztray!("L497"))],
    },
    Sent {
        command: plain::SET_WHEEL_OF_THREE,
        name: "set the mode of a wheel with three",
        purpose: Purpose::Change {
            read_back: plain::WHEEL_OF_THREE,
        },
        proofs: [seen(uncoil_new!("L128")), code(rztray!("L497"))],
    },
    Sent {
        command: plain::LAMPS,
        name: "the three lamps of the receiver",
        purpose: Purpose::Ask,
        proofs: [
            code(openrazer!("razerchromacommon.c#L1711-L1734")),
            seen(rztray!("L481-L482")),
        ],
    },
    Sent {
        command: plain::SET_LAMPS,
        name: "set the three lamps of the receiver",
        purpose: Purpose::Change {
            read_back: plain::LAMPS,
        },
        proofs: [
            code(openrazer!("razerchromacommon.c#L1711-L1734")),
            seen(rztray!("L481-L482")),
        ],
    },
    Sent {
        command: plain::SCREEN,
        name: "the brightness of the screen",
        purpose: Purpose::Ask,
        proofs: [seen(uncoil_new!("L379-L391")), code(rztray!("L524"))],
    },
    Sent {
        command: plain::SET_SCREEN,
        name: "set the brightness of the screen",
        purpose: Purpose::Change {
            read_back: plain::SCREEN,
        },
        proofs: [seen(uncoil_new!("L379-L391")), code(rztray!("L524"))],
    },
    hall_asks(0x02A1, "the pair of keys", easyrazer!("L92-L93")),
    hall_changes(
        0x0221,
        "set the pair of keys",
        0x02A1,
        easyrazer!("L92-L93"),
    ),
];

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

/// Commands next to ours that must never be sent.
#[rustfmt::skip]
pub static NEVER_SENT: &[NeverSent] = &[
    never(0x0004, "device mode", "in driver mode the buttons stop working by themselves; another value starts the bootloader"),
    never(0x0002, "serial number", "it is the device's identity"),
    never(0x0082, "serial number", "it is not read or shown"),
    never(0x0006, "edition", "it is the device's identity"),
    never(0x000B, "device reset", "nobody has shown what it erases"),
    never(0x0041, "pairing", "the device can lose its receiver"),
    never(0x0042, "unpairing", "the device can lose its receiver"),
    never(0x0046, "pairing mode", "the device can lose its receiver"),
    never(0x029C, "how deep a key is now", "it says which keys are held down"),
    never(0x0502, "new profile", "it disturbs what the profile holds"),
    never(0x0503, "delete profile", "it removes what the owner stored"),
    never(0x0508, "profile name", "a partly written one damages the profile"),
    never(0x050B, "profile reset", "it erases what the owner stored"),
    never(0x0604, "macro name", "not needed, and a partly written name of a profile damaged that profile"),
    never(0x060A, "format macro memory", "it erases what the owner stored"),
    never(0x060C, "macro name", "not needed, and a partly written name of a profile damaged that profile"),
    never(0x0701, "low battery threshold", "the sources disagree on its values"),
    never(0x0712, "charge limit", "nobody has shown what it does"),
    never(0x0714, "discharge curve", "nobody has shown what it does"),
    never(0x0B02, "sensor setting", "a wrong value spoils the tracking"),
    never(0x0B04, "sensor setting", "a wrong value spoils the tracking"),
    never(0x0B05, "sensor calibration", "a wrong value spoils the tracking"),
    never(0x0B08, "sensor calibration", "a wrong value spoils the tracking"),
    never(0x0B09, "sensor calibration", "the pointer stops while it runs"),
    never(0x0B0B, "lift-off distance", "waits for the owner: it belongs to the calibration, and the sources disagree on its bytes"),
    never(0x0B0C, "sensor calibration", "a wrong value spoils the tracking"),
    never(0x0B0D, "sensor calibration", "a wrong value spoils the tracking"),
    never(0x0F05, "light calibration", "it changes the colours for good"),
];
