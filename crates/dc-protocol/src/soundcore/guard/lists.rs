// derived-upstream (the BudsLink names): soundcoreConfig.js `Cmd` :21-32, `CmdDual` :34-40 and `flags` in
// deviceConfigs/Liberty-4-NC.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The second sources and the
// denylist are derived-doc: the command table of the vendor's app 3.3.0 as published by PairFree, read 2026-12-05
// (facts only). The entries in MODEL_SENDS that name a capture (all but the Liberty 4 NC's) are from OpenSCQ30, commit
// b9d2bab0ce94dfd4cfe24ecded80b8c50150f817, read 2026-12-18 (facts only); the Q20i's capture is from PairFree, commit
// 46e760b52cf5f172083491f3366afd7da3ee820b. The noise control mode of the Liberty 4 and the Life Q30, and the Life Tune's
// state, are from PairFree, commit 0ebba7871fb916dfbd3cf61c94c54fe7cfde4951, read 2026-12-21 (facts only).
// See docs/soundcore-id-audit.md.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Soundcore guard's lists. They are data; [`super`] checks them.

use super::{
    Carried, FieldSend, ModeFields, ModelSend, ModelSends, NeverSentRange, NotBuilt, OffActions,
    OffFlag, OffModel, OffPowerOff, OffPreset, Sends, SentId,
};
use crate::soundcore::eq::EqPreset;
use crate::soundcore::messages::{GestureAction, ModeField, SoundcoreAutoPowerOff};
use crate::soundcore::models::{Flag, Press, SoundcoreModelId};
use crate::wire::Source;

const fn sent(
    id: u16,
    budslink: &'static str,
    name: &'static str,
    theirs: u16,
    url: &'static str,
) -> SentId {
    SentId {
        id,
        budslink,
        second: Source::Command {
            name,
            id: theirs,
            url,
            date: "2026-12-05",
        },
    }
}

/// The state request (`01 01`): who sends it to the model, and the committed state it answered.
const fn state_request(first: &'static str, capture: &'static str) -> ModelSend {
    ModelSend {
        id: 0x0101,
        first,
        second: Source::Observed { capture },
    }
}

/// A set command that a recording of a session with the device has, with the answer. Who sends it first, and the recording.
const fn recorded(id: u16, first: &'static str, capture: &'static str) -> ModelSend {
    ModelSend {
        id,
        first,
        second: Source::Observed { capture },
    }
}

/// The vendor's app 6.4.0, then `PairFree`, with a Space A40.
const A3936: &str = "crates/dc-protocol/src/soundcore/captures/a3936_06.43.txt";
/// The vendor's app with a P30i.
const A3959: &str = "crates/dc-protocol/src/soundcore/captures/a3959_01.65.txt";
/// The vendor's app with a Q20i.
const A3004: &str = "crates/dc-protocol/src/soundcore/captures/a3004_05.08_app.txt";

/// The noise control write that `PairFree` built with the vendor's own code for the Liberty 4 (app 3.3.0, `A3953CmdService.q1`): each byte.
const A3953_WRITE: Source = Source::Command {
    name: "A3953CmdService.q1, 06 81",
    id: 0x0681,
    url: "https://github.com/Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/docs/soundcore/PROTOCOL_RESEARCH_2026_11_13.md#L97-L122",
    date: "2026-12-21",
};
/// The noise control writes that the vendor's app 2.9.9 sent over Bluetooth to a simulated Life Q30: `PairFree`'s record of them.
const A3028_WRITE: Source = Source::Command {
    name: "vendor_app_bluetooth_tx, Life Q30 / A3028, 0681",
    id: 0x0681,
    url: "https://github.com/Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/data/soundcore/emulator_vectors.json#L285-L324",
    date: "2026-12-21",
};
/// Each noise control mode set on a real Space One Pro with firmware 04.39 and its state read again: `SoundcoreNext`'s record.
const A3062_WRITE: Source = Source::Command {
    name: "06 81 [mode, 51, 01, 01, 00, 05], measured on an A3062",
    id: 0x0681,
    url: "https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/windows-sound-modes/issues/01-sound-mode-core.md#L32-L66",
    date: "2026-12-25",
};
/// The vendor's app 5.0.35: the noise control write of the Space 2 is that of the Space One Pro. `PairFree` read it there, "not from
/// `OpenSCQ30` and not tried on the headphones"; `OpenSCQ30`'s bytes are from real ones.
const D1402_WRITE: Source = Source::Command {
    name: "D1402CmdService, 06 81: the six bytes of the Space One Pro",
    id: 0x0681,
    url: "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/soundcore/devices.json#L7176",
    date: "2026-12-25",
};
/// The places 1, 6 and 11 with their modes, each set on a real Liberty 4 Pro with firmware 04.29 and read back: `SoundcoreNext`'s record.
/// The vendor's app sent the same bodies (`captures/a3954_04.29.txt`, which does not have the answers).
const A3954_WRITE: Source = Source::Command {
    name: "06 81 [mode, place, pressure update, wind noise, FF], set and read back on an A3954",
    id: 0x0681,
    url: "https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/a3954-settings/issues/04-live-acceptance.md#L36-L45",
    date: "2026-12-25",
};

const fn never(first: u16, last: u16, name: &'static str, what: &'static str) -> NeverSentRange {
    NeverSentRange {
        first,
        last,
        name,
        what,
    }
}

/// Every command id this app sends, with BudsLink's name and a second source that gives the same
/// id (`theirs` is copied from that source, not from our constant). Adding one is a safety
/// decision (`docs/engineering-rules.md`, "Wire safety").
pub const SENT_IDS: &[SentId] = &[
    sent(
        0x0101,
        "GET_STATE",
        "x, a0()",
        0x0101,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L9",
    ),
    sent(
        0x017F,
        "GET_LDAC",
        "getDeviceSoundQualityCallBack",
        0x017F,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L20",
    ),
    sent(
        0x0B01,
        "GET_DEVICES",
        "S0, L()",
        0x0B01,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L83",
    ),
    sent(
        0x0681,
        "SET_SOUND_MODES",
        "setAncDetailsCallback",
        0x0681,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L75",
    ),
    sent(
        0x0186,
        "SET_AUTO_POWER_OFF",
        "setMoreAutoPowerOffCallback",
        0x0186,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L24",
    ),
    sent(
        0x0481,
        "SET_BUTTON_ACTION",
        "setCustomBtnDetailsCallback",
        0x0481,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L64",
    ),
    sent(
        0x0682,
        "SET_AMBIENT_CYCLE",
        "setCustomBtnAncSelectedCallback",
        0x0682,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L76",
    ),
    sent(
        0x0387,
        "SET_EQUALIZER",
        "N0, o()",
        0x0387,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L61",
    ),
    sent(
        0x1086,
        "sound-leak-compensation",
        "setLeakySwitchCallback",
        0x1086,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L116",
    ),
    sent(
        0x1085,
        "gaming-mode",
        "setMediaModeSwitchCallback",
        0x1085,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L115",
    ),
    sent(
        0x0183,
        "touch-tone",
        "setMoreTouchToneCallback",
        0x0183,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L22",
    ),
    sent(
        0x0286,
        "surround-sound",
        "set3DEffectCallback",
        0x0286,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L53",
    ),
    sent(
        0x0181,
        "auto-play-pause",
        "setMoreWearDetectionCallback",
        0x0181,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L21",
    ),
    sent(
        0x018C,
        "wearing-tone",
        "setInEarToneCallback",
        0x018C,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L26",
    ),
    sent(
        0x1082,
        "low-battery-prompt",
        "setLowBatteryAlertSwitchCallback",
        0x1082,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L112",
    ),
];

/// Further ids, which only the models that name them in [`MODEL_SENDS`] take: the Liberty 4 NC has other commands for
/// the same settings. The names are `OpenSCQ30`'s (`common/packet/outbound.rs:43` and
/// `outbound/set_equalizer_with_drc.rs:22`, b9d2bab), as `BudsLink` has neither.
pub const OTHER_SENT_IDS: &[SentId] = &[
    sent(
        0x0187,
        "SET_GAMING_MODE_COMMAND",
        "setDeviceGameModeCallback",
        0x0187,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L25",
    ),
    sent(
        0x0283,
        "set_equalizer_with_drc",
        "setEqDetailsCallback",
        0x0283,
        "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L50",
    ),
];

/// What each model may be sent, on top of [`SENT_IDS`]. A model that is not here is sent nothing, so
/// a new row of the model table is silent until its commands are listed with two sources for that
/// model. Adding a command is a safety decision, as for [`SENT_IDS`]. The Liberty 4 NC may be sent every
/// id of that list, so an id for other models goes to [`OTHER_SENT_IDS`].
pub const MODEL_SENDS: &[ModelSends] = &[
    ModelSends {
        model: SoundcoreModelId::Liberty4Nc,
        sends: Sends::EveryListedId,
    },
    // The Space A40, the P30i and the Q20i have recordings of the vendor's app, which change settings. The Liberty 4 and the Life Q30
    // have the noise control write in two independent sources and no recording of that app with a real device (docs/soundcore-id-audit.md, "Two
    // models without a recording of the vendor's app"). For the Life Q30 captures/a3028_05.24.txt has another project's write, of the mode
    // alone, which the headphones took. The others are read only: their captures are state replies.
    ModelSends {
        model: SoundcoreModelId::SpaceA40,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3936.rs:32 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3936_05.33.txt",
            ),
            recorded(
                0x0681,
                "OpenSCQ30 a3936.rs:47 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab. In the recording two frames are from the \
                 vendor's app and five from PairFree's own app",
                A3936,
            ),
            recorded(
                0x0481,
                "OpenSCQ30 a3936.rs:53 and common/packet/outbound/set_button_configuration.rs:19, b9d2bab",
                A3936,
            ),
            recorded(
                0x0183,
                "OpenSCQ30 a3936.rs:61 and common/packet/outbound.rs:44, b9d2bab",
                A3936,
            ),
            recorded(
                0x0187,
                "OpenSCQ30 a3936.rs:62 and common/packet/outbound.rs:43, b9d2bab. In the recording PairFree's own app sends it, not the vendor's",
                A3936,
            ),
            recorded(
                0x0387,
                "OpenSCQ30 a3936.rs:49 and common/packet/outbound/set_equalizer_and_custom_hear_id.rs:51, b9d2bab. The vendor's app sends \
                 the seven in the recording. The two differ on the gender (0 and ff) for earbuds without a hearing test: the recording's is \
                 sent, and with any other hearing test bytes nothing is (eq/hearing.rs)",
                A3936,
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::P40i,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 a3955.rs:27 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/a3955_01.61.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::Liberty3Pro,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 a3952.rs:36 and common/device.rs:73 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/a3952_04.96.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::AeroClip,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 a3388.rs:34 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/a3388_01.49.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::Liberty2Pro,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 a3909.rs:32 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/a3909_01.28.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::Liberty4,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3953.rs:91 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3953_03.23.txt",
            ),
            ModelSend {
                id: 0x0681,
                first: "OpenSCQ30 a3953/structures.rs:14-46 (A3953CmdService.G1 of the vendor's app 6.4.0), b9d2bab",
                second: A3953_WRITE,
            },
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::Liberty5,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 a3957.rs:27 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/a3957_03.90.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::P30i,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3959.rs:27 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3959_01.64.txt",
            ),
            recorded(
                0x0681,
                "OpenSCQ30 a3959.rs:42 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab",
                A3959,
            ),
            recorded(
                0x0481,
                "OpenSCQ30 a3959.rs:46 and common/packet/outbound/set_button_configuration.rs:19, b9d2bab",
                A3959,
            ),
            recorded(
                0x0682,
                "OpenSCQ30 a3959.rs:47 and common/packet/outbound/set_ambient_sound_mode_cycle.rs, b9d2bab",
                A3959,
            ),
            recorded(
                0x0183,
                "OpenSCQ30 a3959.rs:56 and common/packet/outbound.rs:44, b9d2bab",
                A3959,
            ),
            recorded(
                0x0286,
                "OpenSCQ30 a3959.rs:52 and common/packet/outbound.rs:46, b9d2bab",
                A3959,
            ),
            recorded(
                0x0186,
                "OpenSCQ30 a3959.rs:53 and common/packet/outbound/set_auto_power_off.rs:10, b9d2bab",
                A3959,
            ),
            recorded(
                0x0187,
                "OpenSCQ30 a3959.rs:59 and common/packet/outbound.rs:43, b9d2bab",
                A3959,
            ),
            recorded(
                0x1082,
                "OpenSCQ30 a3959.rs:58 and common/packet/outbound.rs:50, b9d2bab",
                A3959,
            ),
            recorded(
                0x0283,
                "OpenSCQ30 a3959.rs:44 and common/packet/outbound/set_equalizer_with_drc.rs:22, b9d2bab",
                A3959,
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::SportX20,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 a3968.rs:34 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/a3968_01.65.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::Liberty4Pro,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3954.rs:93 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3954_04.29.txt",
            ),
            ModelSend {
                id: 0x0681,
                first: "PairFree docs/soundcore/PROTOCOL.md:711-712 (A3954CmdService.M0 of the vendor's app 5.0.35), 629c134",
                second: A3954_WRITE,
            },
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeQ30,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3028.rs:21 and common/device.rs:73 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3028_04.33.txt",
            ),
            ModelSend {
                id: 0x0681,
                first: "OpenSCQ30 a3028.rs:25 and common/packet/outbound/set_sound_modes.rs:9, b9d2bab",
                second: A3028_WRITE,
            },
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeTune,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 device_model.rs:98 (the A3029 as the A3028) and a3028.rs:21 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/a3029_03.50.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::Q20i,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3004.rs:20 and common/device.rs:73 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3004_05.08.txt",
            ),
            recorded(
                0x0681,
                "OpenSCQ30 a3004.rs:24 and common/packet/outbound/set_sound_modes.rs:9, b9d2bab",
                A3004,
            ),
            recorded(
                0x0283,
                "OpenSCQ30 a3004.rs:34 and common/packet/outbound/set_equalizer_with_drc.rs:22, b9d2bab",
                A3004,
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::SpaceOnePro,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3062.rs:24 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3062_03.37.txt",
            ),
            ModelSend {
                id: 0x0681,
                first: "OpenSCQ30 a3062.rs:39 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab",
                second: A3062_WRITE,
            },
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::Space2,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 d1402.rs:24 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/d1402_02.59.txt",
            ),
            ModelSend {
                id: 0x0681,
                first: "OpenSCQ30 d1402.rs:39 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab",
                second: D1402_WRITE,
            },
        ]),
    },
];

/// Commands that must never be sent. Every one is in the vendor's command table except `0x0189`,
/// which Gadgetbridge names `CMD_POWER_OFF` (`SoundcoreProtocolImplV1.java`, 87c7c32).
pub const NEVER_SENT: &[NeverSentRange] = &[
    never(0x018F, 0x018F, "setPowerOffCallback", "power off"),
    never(0x0189, 0x0189, "CMD_POWER_OFF", "power off"),
    never(
        0x01B0,
        0x01B0,
        "resetSleepTimeCallback",
        "resets the sleep record",
    ),
    never(
        0x01FF,
        0x01FF,
        "setSoundQualityCallBack",
        "switches LDAC; the earbuds reconnect",
    ),
    never(
        0x0382,
        0x0386,
        "setHearIdDetails to the HearID write 03 86",
        "writes, tests or resets the HearID hearing profile",
    ),
    never(
        0x0388,
        0x0389,
        "startOrCancelPersonalAnc, resetPersonalAnc",
        "runs or resets the personal noise cancelling test",
    ),
    never(
        0x0482,
        0x0484,
        "resetCustomBtn, setCustomBtnResponse, setOldCustomBtn",
        "resets or replaces every touch control",
    ),
    never(
        0x0502,
        0x0502,
        "getDeviceReportLogCallback",
        "asks for the earbuds' log",
    ),
    never(0x0581, 0x0582, "deleteUserData", "deletes user data"),
    never(
        0x0B81,
        0x0B85,
        "disconnectMacDevice to makeDeviceSearchedStatus",
        "disconnects, connects or forgets a paired device, switches dual connection, or makes the earbuds discoverable",
    ),
    never(
        0x0D81,
        0x0D89,
        "setDailyCare and setNeckPosture commands",
        "health tracking of other models",
    ),
    never(
        0x0F81,
        0x0F86,
        "editDongleName to setDongleLPWRSwitch",
        "changes the pairing of a dongle",
    ),
    never(
        0x1084,
        0x1084,
        "startInEarCalibrateCallback",
        "starts an in-ear calibration",
    ),
    never(
        0x1089,
        0x1089,
        "setFindDeviceCallback",
        "plays a loud sound from the earbuds",
    ),
    never(
        0x2081,
        0x2086,
        "setHearProtect commands, getWearCheckTest",
        "changes the hearing protection (volume limiter)",
    ),
    never(
        0xFF01,
        0xFFFF,
        "BetaDataCollection, IrSensor and charging box commands",
        "factory and beta test commands",
    ),
];

/// A field that a recording changes.
const fn field(field: ModeField, first: &'static str, capture: &'static str) -> FieldSend {
    FieldSend {
        field,
        first,
        second: Source::Observed { capture },
    }
}

/// The noise control fields of the models with `Sends::Only` that two sources have. Not here: for the Space A40 the type, the levels, the
/// transparency flavour and wind noise, which are `OpenSCQ30`'s alone (the recording carries them unchanged, and `PairFree`'s PROTOCOL.md
/// section 6 and A3936State.kt say that they follow `OpenSCQ30`); for the Q20i wind noise, which is `PairFree`'s alone (section 12, from the
/// vendor's app; `OpenSCQ30`'s a3004 has no such field). Adding one is a safety decision, as for [`SENT_IDS`].
pub const MODE_FIELDS: &[ModeFields] = &[
    ModeFields {
        model: SoundcoreModelId::SpaceA40,
        fields: &[field(
            ModeField::Ambient,
            "OpenSCQ30 a3936/structures/sound_modes.rs:21, b9d2bab",
            A3936,
        )],
        carried: &[],
    },
    ModeFields {
        model: SoundcoreModelId::P30i,
        fields: &[
            field(
                ModeField::Ambient,
                "OpenSCQ30 a3959/structures/sound_modes.rs:22, b9d2bab",
                A3959,
            ),
            field(
                ModeField::ManualLevel,
                "OpenSCQ30 a3959/structures/sound_modes.rs:28, b9d2bab",
                A3959,
            ),
            field(
                ModeField::NcMode,
                "OpenSCQ30 a3959/structures/sound_modes.rs:24, b9d2bab",
                A3959,
            ),
            field(
                ModeField::Transport,
                "OpenSCQ30 a3959/structures/sound_modes.rs:30 (multi_scene_anc), b9d2bab",
                A3959,
            ),
            field(
                ModeField::WindNoise,
                "OpenSCQ30 a3959/structures/sound_modes.rs:36, b9d2bab",
                A3959,
            ),
        ],
        carried: &[],
    },
    ModeFields {
        model: SoundcoreModelId::Q20i,
        fields: &[field(
            ModeField::Ambient,
            "OpenSCQ30 a3004.rs:24, b9d2bab",
            A3004,
        )],
        carried: &[],
    },
    // Both sources limit the manual level (high half of byte 1) to 1 to 6 and the transparency option to 0 to 2. Bytes 3 and 5 go back
    // as they are in OpenSCQ30; PairFree names them and gives no limit.
    ModeFields {
        model: SoundcoreModelId::Liberty4,
        fields: &[FieldSend {
            field: ModeField::Ambient,
            first: "OpenSCQ30 a3953/structures.rs:39, and a3953.rs:287 (states of one device in each mode), b9d2bab",
            second: A3953_WRITE,
        }],
        carried: &[
            Carried {
                at: 1,
                known: &[(0x10, 0x6F)],
            },
            Carried {
                at: 2,
                known: &[(0, 2)],
            },
        ],
    },
    // The vendor's app sends the mode, its place on the scale, the pressure update, wind noise and ff. OpenSCQ30 has four bytes and the
    // scale the other way round (a3954/), which a real one corrected (PairFree PROTOCOL.md:713-719), so it is no source for this.
    ModeFields {
        model: SoundcoreModelId::Liberty4Pro,
        fields: &[FieldSend {
            field: ModeField::Ambient,
            first: "PairFree docs/soundcore/PROTOCOL.md:709-717, 629c134",
            second: A3954_WRITE,
        }],
        carried: &[
            Carried {
                at: 1,
                known: &[(1, 11)],
            },
            Carried {
                at: 2,
                known: &[(0, 1)],
            },
            Carried {
                at: 3,
                known: &[(0, 3)],
            },
            Carried {
                at: 4,
                known: &[(0xFF, 0xFF)],
            },
        ],
    },
    // OpenSCQ30 common/structures/sound_modes.rs:59-98 (b9d2bab) and PairFree docs/soundcore/PROTOCOL.md:402-409 (0ebba78, from the
    // vendor's app 2.9.9 and 5.0.35): the kind of place is 0 to 3, and the level 0 to 10 or 255. For the transparency kind OpenSCQ30
    // has 0 and 1, and the vendor's app 2 as well, so 2 is not carried.
    ModeFields {
        model: SoundcoreModelId::LifeQ30,
        fields: &[FieldSend {
            field: ModeField::Ambient,
            first: "OpenSCQ30 common/structures/sound_modes.rs:51-65, b9d2bab",
            second: A3028_WRITE,
        }],
        carried: &[
            Carried {
                at: 1,
                known: &[(0, 3)],
            },
            Carried {
                at: 2,
                known: &[(0, 1)],
            },
            Carried {
                at: 3,
                known: &[(0, 10), (0xFF, 0xFF)],
            },
        ],
    },
    // The levels are 1 to 5 in OpenSCQ30 (a3062/structures.rs:42-53 and :121-164, b9d2bab), and the recorded state has 0 as the adaptive
    // one. The transparency kind is always 1. The measured headphones reported `11 01 00 00 01` and `51 01 01 00 05`.
    ModeFields {
        model: SoundcoreModelId::SpaceOnePro,
        fields: &[FieldSend {
            field: ModeField::Ambient,
            first: "OpenSCQ30 a3062/structures.rs:42-53, b9d2bab",
            second: A3062_WRITE,
        }],
        carried: &[
            Carried {
                at: 1,
                known: &[
                    (0x10, 0x15),
                    (0x20, 0x25),
                    (0x30, 0x35),
                    (0x40, 0x45),
                    (0x50, 0x55),
                ],
            },
            Carried {
                at: 2,
                known: &[(1, 1)],
            },
            Carried {
                at: 3,
                known: &[(0, 1)],
            },
            Carried {
                at: 4,
                known: &[(0, 1)],
            },
            Carried {
                at: 5,
                known: &[(1, 5)],
            },
        ],
    },
    // Only what real ones were seen to report (OpenSCQ30 d1402/structures.rs:46-56 and d1402.rs:92-108, b9d2bab): the level 1 to 5 with
    // `f` next to it, then `ff 00 00 01`. No source names the last four.
    ModeFields {
        model: SoundcoreModelId::Space2,
        fields: &[FieldSend {
            field: ModeField::Ambient,
            first: "OpenSCQ30 d1402/structures.rs:59-70, b9d2bab",
            second: D1402_WRITE,
        }],
        carried: &[
            Carried {
                at: 1,
                known: &[
                    (0x1F, 0x1F),
                    (0x2F, 0x2F),
                    (0x3F, 0x3F),
                    (0x4F, 0x4F),
                    (0x5F, 0x5F),
                ],
            },
            Carried {
                at: 2,
                known: &[(0xFF, 0xFF)],
            },
            Carried {
                at: 3,
                known: &[(0, 0)],
            },
            Carried {
                at: 4,
                known: &[(0, 0)],
            },
            Carried {
                at: 5,
                known: &[(1, 1)],
            },
        ],
    },
];

/// Models that are recognised and sent nothing.
pub const OFF_MODELS: &[OffModel] = &[OffModel {
    model: SoundcoreModelId::Liberty5Pro,
    others: "BudsLink c7d169b gives it the Liberty 4 NC's 159-byte state; its own pull request 153, \
             PairFree, DeskHub and soundcore-easychat-pause all have a tagged state of another length \
             and other sound mode bytes",
    reason: "this model uses a newer Soundcore protocol that this app does not have yet",
}];

/// Commands that this app does not build for the model, for a reason of their own.
pub const NOT_BUILT: &[NotBuilt] = &[NotBuilt {
    model: SoundcoreModelId::SpaceA40,
    id: 0x0283,
    others: "OpenSCQ30 (a3936.rs:49, b9d2bab) and the vendor's app in PairFree's recording (A3936_06.43.txt, 46e760b) write the equalizer \
             with 03 87 and 92 bytes, which this app builds (eq/hearing.rs). Neither sends 02 83 to this model",
    reason: "this app sets the equalizer of this model with another command",
}];

/// Equalizer presets that are shown but not written.
pub const OFF_PRESETS: &[OffPreset] = &[OffPreset {
    preset: EqPreset::Rock,
    recorded_for: &[SoundcoreModelId::Q20i],
    others: "the last two bands are +4 and +5 dB in BudsLink, OpenSCQ30 and Gadgetbridge, and +3 and \
             +3 dB in the vendor's app 3.3.0 (PairFree, PROTOCOL_RESEARCH_2026_11_13.md). A recording of the vendor's app with a Q20i has +4 and \
             +5 dB",
    reason: "not confirmed on this model yet, so Device Center does not set it",
}];

/// On/off settings that are shown but not written.
pub const OFF_FLAGS: &[OffFlag] = &[OffFlag {
    flag: Flag::TouchLock,
    others: "04 86 is in BudsLink, OpenSCQ30 and PairFree (which follows OpenSCQ30), not in the vendor's \
             command table; Gadgetbridge sets a touch lock with 04 83. A captured Liberty 4 NC answers \
             04 86, but no capture shows the setting change",
    reason: "not confirmed on this model yet, so Device Center only shows it",
}];

/// Values of automatic power off that are not set, as no recording has them.
pub const OFF_POWER_OFF: &[OffPowerOff] = &[OffPowerOff {
    model: SoundcoreModelId::P30i,
    value: SoundcoreAutoPowerOff::Minutes(60),
    others: "the recording (captures/a3959_01.65.txt) sets 10, 20 and 30 minutes, 01 00 to 01 02, and has index 3 only in 00 03 for off. \
                 OpenSCQ30 b9d2bab has 60 minutes as index 3. PairFree 0ebba78 offers it and names the recording as its source \
                 (SoundcoreSession.kt:598), which has no 01 03",
    reason: "not confirmed on this model yet, so Device Center does not set it",
}];

/// Touch actions that are not set for one kind of press.
pub const OFF_ACTIONS: &[OffActions] = &[OffActions {
    model: SoundcoreModelId::SpaceA40,
    press: Press::Single,
    actions: &[GestureAction::NoiseControl, GestureAction::VoiceAssistant],
    others: "OpenSCQ30 b9d2bab gives a single tap only volume, track and play (a3936.rs:104, COMMON_ACTIONS_MINIMAL), and PairFree follows it",
    reason: "not confirmed on this model yet, so Device Center does not set it",
}];
