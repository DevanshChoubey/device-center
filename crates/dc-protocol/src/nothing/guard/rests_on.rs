//! What the settings opened on the maker's word rest on: one row for each model and command.
//!
//! The owner's rule of 2026-12-25 (`docs/engineering-rules.md`, H2): one official source is enough, and only where there is none two
//! separate ones. The official one here is the list the maker's app carries, `ear_white_list.json`, with one row for each product
//! id. Omega-Destroyer/PairFree (GPL-3.0, commit 629c1344) publishes it as data; lucaciuc/NothingX (95fddeca, `DeviceCapabilities.cs`)
//! read the same file. The commands are the app's too, each at its constant below.
//!
//! What was open before this list has its sources at `lists.rs`.

use super::{Rests, kind};
use crate::wire::{Basis, Source};

const APP: &str = "Nothing X 3.10.5";
/// `F040 01` on, `F040 02` off, one byte, as the app sent it: PairFree `data/nothing/emulator_vectors.json` L156-L170. Its older
/// layer pads a second byte (`docs/nothing/PROTOCOL.md` L180); what was recorded decides.
const LOW_LATENCY: &str =
    "ear_white_list.json, the model's row, lowLatency; written by its low lag screen";
/// `F004 01 01 on`, as the app sent it: the same file, L172-L187.
const EAR_DETECTION: &str =
    "ear_white_list.json, the model's row, earDetection; DeviceExtraFeatureStatus";
/// `F01A 01` on, `F01A 00` off: PairFree `docs/nothing/PROTOCOL.md` L306-L308. Only models whose row has no `dualConnectionReboot`.
const DUAL_CONNECTION: &str =
    "ear_white_list.json, the model's row, dualConnection; TWSDeviceExtKt.dual";
/// The frequencies and Q of the row, for models without an equalizer screen of their own, which has other numbers: PairFree
/// `docs/nothing/PROTOCOL.md` L154-L175, L282-L283. Nine zero bytes follow the bands, as in the writes of the app that were recorded.
const CUSTOM_EQ: &str =
    "ear_white_list.json, the model's row, customEQ; SimpleEqualizerViewModel.setCustomEQ";
/// `F003 01 device button gesture action`: PairFree `docs/nothing/PROTOCOL.md` L198, and as the app sent it, `emulator_vectors.json` L84-L92.
const CONTROLS: &str =
    "ear_white_list.json, the model's row, controls; DeviceProtocol.setGestureData";
/// `F01D preset 00`: PairFree `docs/nothing/PROTOCOL.md` L311-L313.
const DIRAC_OPTEO: &str = "ear_white_list.json, the model's row, diracOpteoSupport; DiracEQMode";
/// `F010 preset 00`, as the app sent it: PairFree `data/nothing/emulator_vectors.json` L36-L58.
const EQ_PRESETS: &str = "ear_white_list.json, the model's row, eq; EQModeEntity";
/// `F00F 01 mode 00`, as the app sent it: the same file, L28-L34.
const ANC_LEVEL: &str = "ear_white_list.json, the model's row, ancLevel; DeviceNoiseReduction";

/// A row on the maker's list. `$line` is the model's row in PairFree's copy of it.
macro_rules! official {
    ($model:literal, $id:expr, $place:expr, $line:literal) => {
        Rests {
            model: $model,
            id: $id,
            on: Basis::Official {
                app: APP,
                place: $place,
                read_in: Source::Command {
                    name: "the model's row",
                    id: $id,
                    url: concat!(
                        "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/nothing/devices.json#",
                        $line
                    ),
                    date: "2026-12-25",
                },
            },
        }
    };
}

/// The rows. A command that only this list opens is refused on a model without one.
pub const RESTS_ON: &[Rests] = &[
    // Opened by the owner on 2027-01-02. The list's rows of the two Headphone (a) name it too, and the reading of the app says
    // that only this model has it: readings disagree, so those stay closed.
    Rests {
        model: 0xB175,
        id: kind::POWER_OFF_SET,
        on: Basis::Official {
            app: APP,
            place: "ear_white_list.json, the model's row, powerOffTime; NtEarPowerTime",
            read_in: Source::Command {
                name: "the model's row",
                id: kind::POWER_OFF_SET,
                url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/nothing/devices.json#L3732",
                date: "2027-01-02",
            },
        },
    },
    official!(0xB157, kind::LATENCY_SET, LOW_LATENCY, "L457"),
    official!(0xB163, kind::LATENCY_SET, LOW_LATENCY, "L2064"),
    official!(0xB164, kind::LATENCY_SET, LOW_LATENCY, "L2165"),
    official!(0xB172, kind::LATENCY_SET, LOW_LATENCY, "L2396"),
    official!(0xB183, kind::LATENCY_SET, LOW_LATENCY, "L1440"),
    official!(0xB186, kind::LATENCY_SET, LOW_LATENCY, "L3992"),
    official!(0xB187, kind::LATENCY_SET, LOW_LATENCY, "L2953"),
    official!(0xB189, kind::LATENCY_SET, LOW_LATENCY, "L4286"),
    official!(0xB192, kind::LATENCY_SET, LOW_LATENCY, "L4140"),
    official!(0xB198, kind::LATENCY_SET, LOW_LATENCY, "L3840"),
    official!(0xB179, kind::IN_EAR_SET, EAR_DETECTION, "L2622"),
    official!(0xB181, kind::IN_EAR_SET, EAR_DETECTION, "L5"),
    official!(0xB192, kind::IN_EAR_SET, EAR_DETECTION, "L4140"),
    official!(0xB174, kind::DUAL_SET, DUAL_CONNECTION, "L1139"),
    official!(0xB189, kind::DUAL_SET, DUAL_CONNECTION, "L4286"),
    official!(0xB192, kind::DUAL_SET, DUAL_CONNECTION, "L4140"),
    official!(0xB173, kind::CUSTOM_EQ_SET, CUSTOM_EQ, "L989"),
    official!(0xB183, kind::CUSTOM_EQ_SET, CUSTOM_EQ, "L1440"),
    official!(0xB186, kind::CUSTOM_EQ_SET, CUSTOM_EQ, "L3992"),
    official!(0xB187, kind::CUSTOM_EQ_SET, CUSTOM_EQ, "L2953"),
    official!(0xB192, kind::CUSTOM_EQ_SET, CUSTOM_EQ, "L4140"),
    official!(0xB198, kind::CUSTOM_EQ_SET, CUSTOM_EQ, "L3840"),
    official!(0xB155, kind::GESTURES_SET, CONTROLS, "L235"),
    official!(0xB157, kind::GESTURES_SET, CONTROLS, "L457"),
    official!(0xB163, kind::GESTURES_SET, CONTROLS, "L2064"),
    official!(0xB168, kind::GESTURES_SET, CONTROLS, "L2293"),
    official!(0xB181, kind::GESTURES_SET, CONTROLS, "L5"),
    official!(0xB183, kind::GESTURES_SET, CONTROLS, "L1440"),
    official!(0xB186, kind::GESTURES_SET, CONTROLS, "L3992"),
    official!(0xB189, kind::GESTURES_SET, CONTROLS, "L4286"),
    official!(0xB192, kind::GESTURES_SET, CONTROLS, "L4140"),
    official!(0xB198, kind::GESTURES_SET, CONTROLS, "L3840"),
    official!(0xB189, kind::LISTENING_MODE_SET, DIRAC_OPTEO, "L4286"),
    official!(0xB192, kind::EQ_SET, EQ_PRESETS, "L4140"),
    official!(0xB192, kind::ANC_SET, ANC_LEVEL, "L4140"),
    // On, then twice the level: the app's class as openbuds read it (80cc97a, `re/vendors/nothing/PROTOCOL.md` L143; it did not read the
    // part of the app that is the Ear (3)'s own, L204). PairFree has the level itself (`docs/nothing/PROTOCOL.md` L183), and a real Ear (3)
    // decides: it read back `01 06` for level 3 (oneydef/EarA-linux ac52783, `LINEUP.md` L36).
    Rests {
        model: 0xB173,
        id: kind::BASS_SET,
        on: Basis::Official {
            app: APP,
            place: "ear_white_list.json, the model's row, bass boost; UltraBassComponents",
            read_in: Source::Command {
                name: "the model's row",
                id: kind::BASS_SET,
                url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/nothing/devices.json#L1021",
                date: "2026-12-29",
            },
        },
    },
    // One byte: a real one answers with one, and takes two bytes without acting on them.
    Rests {
        model: 0xB187,
        id: kind::SPATIAL_SET,
        on: Basis::Separate([
            Source::Command {
                name: "_pair: a bare 00 on a CMF Buds Pro 2",
                id: 0xF052,
                url: "https://github.com/ezvk/nadamas/blob/4b3b3d950f3aa5caac57517864d5981e5dc9a939/nadamas/features.py#L64",
                date: "2026-12-25",
            },
            Source::Command {
                name: "spatialAudioSwitch",
                id: 0xF052,
                url: "https://github.com/maniacx/BudsLink/blob/663e7d1428be3d7daaa96fd602c6c38a269cc2eb/src/lib/devices/nothingBuds/nothingBudsSocket.js#L917",
                date: "2026-12-25",
            },
        ]),
    },
];
