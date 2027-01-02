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
    OffFlag, OffModel, OffNcMode, OffOwnCurve, OffPowerOff, OffPreset, Sends, SentId, SourceKind,
};
use crate::soundcore::eq::EqPreset;
use crate::soundcore::messages::{GestureAction, ModeField, NcMode, SoundcoreAutoPowerOff};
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
        kind: SourceKind::Seen,
    }
}

// PairFree's reading of the maker's app describes the state parser and noise command.
const A3951_APP_URL: &str = "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/PROTOCOL.md#L395-L421";
const A3951_OFFICIAL: SourceKind = SourceKind::Official {
    app: "Soundcore 2.9.9 and 5.0.35",
    place: "A3951DeviceManager state parsers and m1 noise control write",
};
/// The state request of a model that the app builds with another model's classes, and that nobody recorded.
const fn app_read(place: &'static str) -> ModelSend {
    official(
        0x0101,
        "Soundcore app 5.0.35, its model registry (PairFree data/soundcore/devices.json)",
        "Soundcore state request",
        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/PROTOCOL.md#L640-L645",
        SourceKind::Official {
            app: "Soundcore 5.0.35",
            place,
        },
    )
}

/// The noise control block of the P30i family, as the app's own A3958 classes write it (`06 81`).
const A3958_APP_URL: &str = "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/PROTOCOL.md#L721-L722";
const A3958_OFFICIAL: SourceKind = SourceKind::Official {
    app: "Soundcore 5.0.35",
    place: "A3958AnalysisService.y3 and A3958CmdService.M0",
};
const fn a3958_noise() -> ModelSend {
    official(
        0x0681,
        "Soundcore app 5.0.35, its model registry (PairFree data/soundcore/devices.json)",
        "A3958CmdService.M0 noise control",
        A3958_APP_URL,
        A3958_OFFICIAL,
    )
}
const fn read_today(name: &'static str, url: &'static str) -> Source {
    Source::Command {
        name,
        id: 0x0681,
        url,
        date: "2027-01-02",
    }
}
/// What a write of the P30i family's block carries back beside what it changes: the transparency option, 0 to 2, and the sixth
/// byte, 0 or 1. An unset `ff` there goes back as 0 (`ModesFormat::unset_as_zero`), as the app writes it: it reads the byte as
/// on when it is 1 and writes 1 or 0 (PairFree 67877f47 `docs/soundcore/PROTOCOL.md` L721-L722).
const A3958_CARRIED: &[Carried] = &[
    Carried {
        at: 2,
        known: &[(0, 2)],
    },
    Carried {
        at: 5,
        known: &[(0, 1), (0xFF, 0xFF)],
    },
];
const fn a3958_field(field: ModeField) -> FieldSend {
    FieldSend {
        field,
        first: "Soundcore app 5.0.35, its model registry (PairFree data/soundcore/devices.json)",
        second: read_today("A3958CmdService.M0 noise control", A3958_APP_URL),
        kind: A3958_OFFICIAL,
    }
}

const fn family_read(first: &'static str) -> ModelSend {
    official(
        0x0101,
        first,
        "Soundcore state request and family parser",
        A3951_APP_URL,
        SourceKind::Official {
            app: "Soundcore 2.9.9 and 5.0.35",
            place: "A3933DeviceManager and A3951DeviceManager state parsers",
        },
    )
}
const fn a3951_noise() -> ModelSend {
    official(
        0x0681,
        "OpenSCQ30 common set_sound_modes.rs, b9d2bab",
        "A3951DeviceManager.m1 noise control",
        A3951_APP_URL,
        A3951_OFFICIAL,
    )
}
const fn a3951_field(field: ModeField) -> FieldSend {
    FieldSend {
        field,
        first: "OpenSCQ30 common/structures/sound_modes.rs, b9d2bab",
        second: at_line(0x0681, "A3951DeviceManager.m1 noise control", A3951_APP_URL),
        kind: A3951_OFFICIAL,
    }
}
const SCENES_FIELDS: &[FieldSend] = &[
    a3951_field(ModeField::Ambient),
    a3951_field(ModeField::NcMode),
];
const EARBUD_FIELDS: &[FieldSend] = &[
    a3951_field(ModeField::Ambient),
    a3951_field(ModeField::NcMode),
    a3951_field(ModeField::Transparency),
];
const AIR2_FIELDS: &[FieldSend] = &[
    a3951_field(ModeField::Ambient),
    a3951_field(ModeField::NcMode),
    a3951_field(ModeField::Transparency),
    a3951_field(ModeField::ManualLevel),
];
const A3951_CARRIED: &[Carried] = &[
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
        known: &[(0, 10), (0xff, 0xff)],
    },
];

/// A set command that a recording of a session with the device has, with the answer. Who sends it first, and the recording.
const fn recorded(id: u16, first: &'static str, capture: &'static str) -> ModelSend {
    ModelSend {
        id,
        first,
        second: Source::Observed { capture },
        kind: SourceKind::Seen,
    }
}

/// A set command that a second source has at this line. Who sends it first; the second source's name for it; the line, read 2026-12-25.
const fn read_at_line(
    id: u16,
    first: &'static str,
    name: &'static str,
    url: &'static str,
) -> ModelSend {
    ModelSend {
        id,
        first,
        second: at_line(id, name, url),
        kind: SourceKind::Separate,
    }
}

/// The same for a line that reads the maker's app and names the place in it.
const fn official(
    id: u16,
    first: &'static str,
    name: &'static str,
    url: &'static str,
    kind: SourceKind,
) -> ModelSend {
    ModelSend {
        kind,
        ..read_at_line(id, first, name, url)
    }
}

/// An official line read on 2027-01-01.
const fn read_2027_01_01(mut entry: ModelSend) -> ModelSend {
    if let Source::Command { name, id, url, .. } = entry.second {
        entry.second = Source::Command {
            name,
            id,
            url,
            date: "2027-01-01",
        };
    }
    entry
}

/// An official line read on 2026-12-31.
const fn read_2026_12_31(mut entry: ModelSend) -> ModelSend {
    if let Source::Command { name, id, url, .. } = entry.second {
        entry.second = Source::Command {
            name,
            id,
            url,
            date: "2026-12-31",
        };
    }
    entry
}

const fn at_line(id: u16, name: &'static str, url: &'static str) -> Source {
    Source::Command {
        name,
        id,
        url,
        date: "2026-12-25",
    }
}

/// The vendor's app 6.4.0, then `PairFree`, with a Space A40.
const A3936: &str = "crates/dc-protocol/src/soundcore/captures/a3936_06.43.txt";
/// The vendor's app with a P30i.
const A3959: &str = "crates/dc-protocol/src/soundcore/captures/a3959_01.65.txt";
/// The vendor's app with a Q20i.
const A3004: &str = "crates/dc-protocol/src/soundcore/captures/a3004_05.08_app.txt";

/// The A3969 has no parser or command service of its own.
const A3969_REGISTRY: &str = "the maker's app 5.0.35 builds the A3969 with the classes and data source of the A3949: PairFree \
     docs/soundcore/PROTOCOL.md:642, 67877f4";

/// The equalizer write of the A3949 and the A3969: the maker's app takes `02 83` with the curve after correction for them.
const fn a3949_equalizer(first: &'static str) -> ModelSend {
    read_2026_12_31(official(
        0x0283,
        first,
        "setEqDetailsCallback, 02 83",
        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/CMM2_COMMANDS.md#L50",
        SourceKind::Official {
            app: "Soundcore 5.0.35",
            place: "CmmBtCmdService.q6 through A3948CmdService (PairFree data/completeness.json soundcore-openscq30-layouts-vs-app)",
        },
    ))
}
const A3949_STATE: SourceKind = SourceKind::Official {
    app: "Soundcore 3.3.0 and 5.0.35",
    place: "the switch read by A3948AnalysisService.e1, the command in the table of Cmm2CmdData",
};
const fn a3949_gaming_mode(first: &'static str) -> ModelSend {
    read_2026_12_31(official(
        0x0187,
        first,
        "setDeviceGameModeCallback, 01 87",
        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/CMM2_COMMANDS.md#L25",
        A3949_STATE,
    ))
}
const fn a3949_touch_tone(first: &'static str) -> ModelSend {
    read_2026_12_31(official(
        0x0183,
        first,
        "setMoreTouchToneCallback, 01 83",
        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/CMM2_COMMANDS.md#L22",
        A3949_STATE,
    ))
}
const fn a3949_buttons(first: &'static str) -> ModelSend {
    read_2026_12_31(official(
        0x0481,
        first,
        "setCustomBtnDetailsCallback, 04 81",
        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/CMM2_COMMANDS.md#L64",
        SourceKind::Official {
            app: "Soundcore 3.3.0 and 5.0.35",
            place: "the touch block read by A3948AnalysisService.e1, the command in the table of Cmm2CmdData",
        },
    ))
}

/// Where the maker's app reads and writes the noise control of the P31i.
const P31I_APP: &str = "D1202AnalysisService.y3 and D1202CmdService.M0 (PairFree docs/soundcore/PROTOCOL.md section 14)";
const P31I_URL: &str = "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/PROTOCOL.md#L733-L739";
const P31I_KIND: SourceKind = SourceKind::Official {
    app: "Soundcore 5.0.35",
    place: P31I_APP,
};
const fn p31i_noise(first: &'static str) -> ModelSend {
    read_2027_01_01(official(
        0x0681,
        first,
        "D1202CmdService.M0, 06 81",
        P31I_URL,
        P31I_KIND,
    ))
}
const fn p31i_field(field: ModeField) -> FieldSend {
    FieldSend {
        field,
        first: "OpenSCQ30 d1202/structures.rs:31-46, b9d2bab",
        second: Source::Command {
            name: "D1202CmdService.M0, 06 81",
            id: 0x0681,
            url: P31I_URL,
            date: "2027-01-01",
        },
        kind: P31I_KIND,
    }
}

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
    // The maker's app alone is enough (H2); OpenSCQ30 sends it too.
    sent(
        0x1281,
        "SET_IMMERSIVE_EXPERIENCE",
        "set_immersive_experience (a3955/packets/outbound.rs)",
        0x1281,
        "https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3955/packets/outbound.rs#L15-L17",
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
/// `outbound/set_equalizer_with_drc.rs:22` and `outbound/set_equalizer.rs:3`, b9d2bab), as `BudsLink` has none of them.
pub const OTHER_SENT_IDS: &[SentId] = &[
    SentId {
        id: 0x0281,
        budslink: "SET_EQUALIZER_COMMAND",
        second: at_line(
            0x0281,
            "presetEQprofile",
            "https://github.com/DamienStaebler/SoundcoreDesktop/blob/afbcb0c1585dd132e20c5410030c30ef5b3047b1/SoundcoreAPI.py#L16-L37",
        ),
    },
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
        model: SoundcoreModelId::LifeNote3s,
        sends: Sends::Only(&[family_read("OpenSCQ30 a3945.rs RequestState, b9d2bab")]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeNote3,
        sends: Sends::Only(&[family_read("OpenSCQ30 a3933.rs RequestState, b9d2bab")]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeDot2s,
        sends: Sends::Only(&[family_read("OpenSCQ30 a3926.rs RequestState, b9d2bab")]),
    },
    ModelSends {
        model: SoundcoreModelId::Liberty2ProPlus,
        sends: Sends::Only(&[family_read("OpenSCQ30 a3930.rs RequestState, b9d2bab")]),
    },
    ModelSends {
        model: SoundcoreModelId::Life2Neo,
        sends: Sends::Only(&[family_read("OpenSCQ30 a3033.rs RequestState, b9d2bab")]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeQ35,
        sends: Sends::Only(&[
            family_read("OpenSCQ30 a3027.rs RequestState, b9d2bab"),
            a3951_noise(),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeTunePro,
        sends: Sends::Only(&[
            family_read("OpenSCQ30 a3027.rs RequestState, b9d2bab"),
            a3951_noise(),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::LibertyAir2Pro,
        sends: Sends::Only(&[
            family_read("OpenSCQ30 a3951.rs RequestState, b9d2bab"),
            a3951_noise(),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeDot2Nc,
        sends: Sends::Only(&[
            family_read("OpenSCQ30 a3931.rs RequestState, b9d2bab"),
            a3951_noise(),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeA2Nc,
        sends: Sends::Only(&[
            family_read("OpenSCQ30 a3931.rs RequestState, b9d2bab"),
            a3951_noise(),
        ]),
    },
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
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3955.rs:27 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3955_01.61.txt",
            ),
            official(
                0x1281,
                "OpenSCQ30 a3955/packets/outbound.rs:15-17, b9d2bab",
                "CmmBtCmdService.Z immersive experience",
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/PROTOCOL.md#L1051",
                SourceKind::Official {
                    app: "Soundcore 5.0.35",
                    place: "CmmBtCmdService.Z and HomeImmersiveItemBinder.r",
                },
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::Liberty3Pro,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3952.rs:36 and common/device.rs:73 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3952_04.96.txt",
            ),
            read_at_line(
                0x0681,
                "OpenSCQ30 a3952/structures.rs:41-53 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab",
                "encodeAdvancedAudioMode",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L782-L828",
            ),
            read_at_line(
                0x0481,
                "OpenSCQ30 a3952.rs:47 and common/packet/outbound/set_button_configuration.rs:14-28, b9d2bab",
                "CMD_SET_TAP_CONTROLS_FUNCTION",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L756-L758",
            ),
            read_at_line(
                0x0183,
                "OpenSCQ30 a3952.rs:54 and common/packet/outbound.rs:44, b9d2bab",
                "CMD_SET_TOUCH_TONE",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L141-L142",
            ),
            read_at_line(
                0x0181,
                "OpenSCQ30 a3952.rs:55 and common/packet/outbound.rs:51, b9d2bab",
                "CMD_SET_WEARING_DETECTION",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L143-L144",
            ),
            read_at_line(
                0x018C,
                "OpenSCQ30 a3952.rs:56 and common/packet/outbound.rs:48, b9d2bab",
                "CMD_SET_WEARING_TONE",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L145-L146",
            ),
        ]),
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
                kind: SourceKind::Official {
                    app: "Soundcore 6.4.0 and 3.3.0",
                    place: "A3953CmdService, the noise control write",
                },
            },
            official(
                0x0481,
                "OpenSCQ30 a3953.rs:30-39, b9d2bab: CmmBtCmdService.t2 and BaseControllerSelectVM.sendClickTypeCmd of the vendor's app 6.4.0",
                "BUTTON_CONFIGURATION_SETTINGS, each press run on a real Liberty 4, 2026-09-14",
                "https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3953.rs#L30-L84",
                SourceKind::Official {
                    app: "Soundcore 6.4.0",
                    place: "CmmBtCmdService.t2, called by BaseControllerSelectVM.sendClickTypeCmd",
                },
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::Liberty5,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3957.rs:27 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3957_03.90.txt",
            ),
            read_at_line(
                0x0681,
                "OpenSCQ30 a3957/structures/sound_modes.rs:44-57 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab",
                "06 81, set on a real one and read back with 06 01",
                "https://github.com/ncr/omarchy-headphones/blob/beb14a25716bac4aa62151943801deb31547f534/docs/captures/soundcore-liberty-5.txt#L46-L69",
            ),
            read_at_line(
                0x1085,
                "OpenSCQ30 a3957/modules/flag.rs:22, b9d2bab",
                "0x8510 Game Mode, recorded from the vendor's app and sent to a real one",
                "https://github.com/Hazaru65/soundcore-liberty5-windows/blob/66b6848bc509adb506eaf79e11c7ba685ced3eec/docs/protocol-notes.md#L19-L43",
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::A30i,
        sends: Sends::Only(&[
            app_read("A3958AnalysisService and A3958CmdService"),
            a3958_noise(),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeNoteC,
        sends: Sends::Only(&[app_read("A3948AnalysisService and A3948CmdService")]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeQ20Plus,
        sends: Sends::Only(&[app_read("A3951DeviceManager"), a3951_noise()]),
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
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3968.rs:34 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3968_01.65.txt",
            ),
            read_at_line(
                0x0481,
                "OpenSCQ30 a3968.rs:53 and common/packet/outbound/set_button_configuration.rs:14-28, b9d2bab",
                "CMD_SET_TAP_CONTROLS_FUNCTION",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L756-L758",
            ),
            read_at_line(
                0x0186,
                "OpenSCQ30 a3968.rs:56 and common/packet/outbound/set_auto_power_off.rs, b9d2bab",
                "CMD_SET_AUTO_POWER_OFF",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L708-L718",
            ),
            read_at_line(
                0x0286,
                "OpenSCQ30 a3968.rs:57 and common/packet/outbound.rs:46, b9d2bab",
                "CMD_SET_3D_SURROUND",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L149-L150",
            ),
            read_at_line(
                0x0183,
                "OpenSCQ30 a3968.rs:58 and common/packet/outbound.rs:44, b9d2bab",
                "CMD_SET_TOUCH_TONE",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L141-L142",
            ),
        ]),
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
                kind: SourceKind::Seen,
            },
            read_at_line(
                0x1082,
                "OpenSCQ30 a3954.rs:75 and common/packet/outbound.rs:50, b9d2bab",
                "low battery prompt, 10 82, set and read back on an A3954",
                "https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/a3954-settings/issues/04-live-acceptance.md#L52",
            ),
            read_at_line(
                0x0186,
                "OpenSCQ30 a3954.rs:72-74 and common/packet/outbound/set_auto_power_off.rs, b9d2bab",
                "auto power off, 01 86, set and read back on an A3954",
                "https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/a3954-settings/issues/04-live-acceptance.md#L53",
            ),
            read_at_line(
                0x0181,
                "OpenSCQ30 a3954.rs:79 and common/packet/outbound.rs:51, b9d2bab",
                "wearing detection, 01 81, set and read back on an A3954",
                "https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/a3954-settings/issues/04-live-acceptance.md#L57",
            ),
            read_at_line(
                0x0387,
                "OpenSCQ30 a3954/packets/outbound.rs:24-108, b9d2bab",
                "two 03 87 of the vendor's app to a Liberty 4 Pro, firmware 04.29",
                "https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/core/data/a3954-eq-presets.json#L1-L40",
            ),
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
                kind: SourceKind::Official {
                    app: "Soundcore 2.9.9",
                    place: "its own 06 81 frames, sent over Bluetooth",
                },
            },
            read_at_line(
                0x0281,
                "OpenSCQ30 a3028.rs:38 and common/packet/outbound/set_equalizer.rs:3-26, b9d2bab",
                "presetEQprofile and EQGain, 02 81",
                "https://github.com/DamienStaebler/SoundcoreDesktop/blob/afbcb0c1585dd132e20c5410030c30ef5b3047b1/SoundcoreAPI.py#L16-L185",
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeTune,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 device_model.rs:98 (the A3029 as the A3028) and a3028.rs:21 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3029_03.50.txt",
            ),
            a3951_noise(),
        ]),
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
                kind: SourceKind::Seen,
            },
            read_at_line(
                0x0186,
                "OpenSCQ30 a3062.rs:51-53 and common/packet/outbound/set_auto_power_off.rs, b9d2bab",
                "auto power off, 01 86, moved and restored on an A3062",
                "https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/windows-complete/issues/05-live-acceptance.md#L111-L118",
            ),
            read_at_line(
                0x0387,
                "OpenSCQ30 a3062/packets/outbound.rs:24-60, b9d2bab",
                "03 87, set on a real one, with the state before and after",
                "https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/core/data/a3062-eq-custom.json#L1-L40",
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::Space2,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 d1402.rs:24 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/d1402_02.59.txt",
            ),
            read_at_line(
                0x0681,
                "OpenSCQ30 d1402/structures.rs:60-69 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab",
                "SetSoundModes, 06 81, on a real one",
                "https://github.com/ncr/omarchy-headphones/blob/beb14a25716bac4aa62151943801deb31547f534/PROTOCOL.md#L1747-L1761",
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeP2Mini,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 a3944.rs and common/device.rs:73 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/a3944_02.27.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::A20i,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3948.rs and common/device.rs:73 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3948_24.56.txt",
            ),
            a3949_equalizer(
                "OpenSCQ30 a3948.rs equalizer_with_drc_tws with common_settings_type_2, its own curve too, b9d2bab",
            ),
            a3949_touch_tone(
                "OpenSCQ30 a3948.rs touch_tone and common/packet/outbound.rs:44, b9d2bab",
            ),
            a3949_buttons("OpenSCQ30 a3948.rs BUTTON_CONFIGURATION_SETTINGS, b9d2bab"),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::P20i,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3949.rs and common/device.rs:73 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3949_08.30.txt",
            ),
            a3949_equalizer(
                "OpenSCQ30 a3949.rs equalizer_with_drc_tws, b9d2bab, whose r50i_set_eq_matches_soundcore_app has the bytes",
            ),
            a3949_gaming_mode(
                "OpenSCQ30 a3949.rs gaming_mode and common/packet/outbound.rs:43, b9d2bab",
            ),
            a3949_touch_tone(
                "OpenSCQ30 a3949.rs touch_tone and common/packet/outbound.rs:44, b9d2bab",
            ),
            a3949_buttons("OpenSCQ30 a3949.rs BUTTON_CONFIGURATION_SETTINGS, b9d2bab"),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::R50iVi,
        sends: Sends::Only(&[
            read_2026_12_31(official(
                0x0101,
                A3969_REGISTRY,
                "x, a0()",
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/CMM2_COMMANDS.md#L9",
                SourceKind::Official {
                    app: "Soundcore 5.0.35",
                    place: "A3969 in the model registry, built with A3948CmdService and A3948AnalysisService",
                },
            )),
            a3949_equalizer(A3969_REGISTRY),
            a3949_gaming_mode(A3969_REGISTRY),
            a3949_touch_tone(A3969_REGISTRY),
            a3949_buttons(A3969_REGISTRY),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::C50i,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 d1101.rs and common/device.rs:73 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/d1101_01.28.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::P31i,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 d1202.rs and common/device.rs:73 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/d1202_01.83.txt",
            ),
            p31i_noise(
                "OpenSCQ30 d1202/structures.rs:31-46 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab",
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::SleepA30,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 d1301.rs and common/device.rs:73 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/d1301_01.88.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::Q11i,
        sends: Sends::Only(&[state_request(
            "OpenSCQ30 a3005.rs and common/device.rs:73 (RequestState), b9d2bab",
            "crates/dc-protocol/src/soundcore/captures/a3005_01.21.txt",
        )]),
    },
    ModelSends {
        model: SoundcoreModelId::SpaceQ45,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3040.rs (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3040_06.34.txt",
            ),
            read_at_line(
                0x0681,
                "OpenSCQ30 a3040/structures.rs:42-51 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab",
                "A3040SoundModeUpdateCommand, 06 81",
                "https://github.com/gmallios/SoundcoreManager/blob/131ac405a1a372c689e6952e3b1b11f89ba4e54d/soundcore-lib/src/devices/a3040/sound_mode_update_command.rs#L15-L51",
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::SpaceOne,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3035.rs (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3035_06.90.txt",
            ),
            read_at_line(
                0x0681,
                "OpenSCQ30 a3035/structures.rs:42-51 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab",
                "modePacket, 06 81, confirmed on an A3035",
                "https://github.com/ikramulkayes/HeadphoneCatalyst/blob/943c2291c459e39fc9df7b66ab69d03ccec33cc0/Sources/SoundcoreDriver.swift#L1-L129",
            ),
            read_at_line(
                0x0387,
                "OpenSCQ30 a3035/packets/outbound.rs:24-88, b9d2bab",
                "eqPacket, 03 87, presets chosen on a real one",
                "https://github.com/ikramulkayes/HeadphoneCatalyst/blob/943c2291c459e39fc9df7b66ab69d03ccec33cc0/Sources/SoundcoreDriver.swift#L141-L152",
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::V20i,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 a3876.rs (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3876_03.15.txt",
            ),
            read_at_line(
                0x0186,
                "OpenSCQ30 a3876.rs:69-71 and common/packet/outbound/set_auto_power_off.rs, b9d2bab",
                "CMD_SET_AUTO_POWER_OFF",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L708-L718",
            ),
            read_at_line(
                0x0187,
                "OpenSCQ30 a3876.rs:73 and common/packet/outbound.rs:43, b9d2bab",
                "CMD_SET_GAMING_MODE",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L151-L152",
            ),
            read_at_line(
                0x0481,
                "OpenSCQ30 a3876.rs:90-190 and common/packet/outbound/set_button_configuration.rs:14-28, b9d2bab",
                "CMD_SET_TAP_CONTROLS_FUNCTION",
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L756-L758",
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::R60iNc,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 d1202.rs with device_model.rs:135 (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/d1202c_04.89.txt",
            ),
            read_at_line(
                0x0681,
                "OpenSCQ30 d1202/structures.rs:31-46 and common/modules/sound_modes_v2/state_modifier.rs:46, b9d2bab",
                "06 81, each field set and read back on a real one",
                "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L470-L478",
            ),
            read_at_line(
                0x0481,
                "OpenSCQ30 d1202.rs:93-151 and common/packet/outbound/set_button_configuration.rs:14-28, b9d2bab",
                "04 81, set and read back on a real one",
                "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L481",
            ),
            read_at_line(
                0x0186,
                "OpenSCQ30 d1202.rs:68-70 and common/packet/outbound/set_auto_power_off.rs, b9d2bab",
                "01 86, set and read back on a real one",
                "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L482",
            ),
            read_at_line(
                0x0183,
                "OpenSCQ30 d1202.rs:71 and common/packet/outbound.rs:44, b9d2bab",
                "01 83, set and read back on a real one",
                "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L483",
            ),
            read_at_line(
                0x1082,
                "OpenSCQ30 d1202.rs:72 and common/packet/outbound.rs:50, b9d2bab",
                "10 82, set and read back on a real one",
                "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L483",
            ),
            read_at_line(
                0x0387,
                "OpenSCQ30 d1202/packets/outbound.rs:19-99, b9d2bab",
                "03 87, 114 bytes, set on a real one and read back",
                "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L423-L444",
            ),
        ]),
    },
    ModelSends {
        model: SoundcoreModelId::LifeP3,
        sends: Sends::Only(&[
            state_request(
                "OpenSCQ30 device_model.rs:116 (the A3939 as the A3933) and a3933.rs (RequestState), b9d2bab",
                "crates/dc-protocol/src/soundcore/captures/a3939_12.14.txt",
            ),
            read_at_line(
                0x0681,
                "OpenSCQ30 a3933.rs:25-40 and common/packet/outbound/set_sound_modes.rs:9, b9d2bab",
                "CommandType.NOISE, 06 81, recorded frames",
                "https://github.com/binoverfl0w/SoundCoreLifeP3/blob/1709b0ba5f1b6990bde59e6ff405953e831c51e1/src/LifeP3Client.py#L14-L19",
            ),
            // OpenSCQ30 sends 02 81 to this model (a3933.rs:41). A real one acknowledges and keeps that, and plays nothing of it, which is what the
            // first source found (README.md:87); it plays 02 83. So OpenSCQ30 is no source for this one.
            read_at_line(
                0x0283,
                "tuneport Sources/Protocol/Equalizer.swift:62-68 and Tests/main.swift:179-187 (a frame that a real one took and played), 4a80140",
                "CommandType.EQUALIZER, 02 83, recorded frames",
                "https://github.com/binoverfl0w/SoundCoreLifeP3/blob/1709b0ba5f1b6990bde59e6ff405953e831c51e1/src/LifeP3Client.py#L22-L65",
            ),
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
        kind: SourceKind::Seen,
    }
}

/// The noise control fields of the models with `Sends::Only` that two sources have. Not here: for the Space A40 the type, the levels, the
/// transparency flavour and wind noise, which are `OpenSCQ30`'s alone (the recording carries them unchanged, and `PairFree`'s PROTOCOL.md
/// section 6 and A3936State.kt say that they follow `OpenSCQ30`); for the Q20i wind noise, which is `PairFree`'s alone (section 12, from the
/// vendor's app; `OpenSCQ30`'s a3004 has no such field). Adding one is a safety decision, as for [`SENT_IDS`].
pub const MODE_FIELDS: &[ModeFields] = &[
    ModeFields {
        model: SoundcoreModelId::LifeTune,
        fields: SCENES_FIELDS,
        carried: A3951_CARRIED,
    },
    ModeFields {
        model: SoundcoreModelId::LifeQ35,
        fields: SCENES_FIELDS,
        carried: A3951_CARRIED,
    },
    ModeFields {
        model: SoundcoreModelId::LifeTunePro,
        fields: SCENES_FIELDS,
        carried: A3951_CARRIED,
    },
    ModeFields {
        model: SoundcoreModelId::LibertyAir2Pro,
        fields: AIR2_FIELDS,
        carried: A3951_CARRIED,
    },
    ModeFields {
        model: SoundcoreModelId::LifeDot2Nc,
        fields: EARBUD_FIELDS,
        carried: A3951_CARRIED,
    },
    ModeFields {
        model: SoundcoreModelId::LifeA2Nc,
        fields: EARBUD_FIELDS,
        carried: A3951_CARRIED,
    },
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
        model: SoundcoreModelId::A30i,
        fields: &[
            a3958_field(ModeField::Ambient),
            a3958_field(ModeField::ManualLevel),
            a3958_field(ModeField::NcMode),
            a3958_field(ModeField::Transport),
            a3958_field(ModeField::WindNoise),
        ],
        carried: A3958_CARRIED,
    },
    // The app's page for it has no scenes and no transparency kinds (PROTOCOL.md L415).
    ModeFields {
        model: SoundcoreModelId::LifeQ20Plus,
        fields: &[FieldSend {
            second: read_today("A3951DeviceManager.m1 noise control", A3951_APP_URL),
            ..a3951_field(ModeField::Ambient)
        }],
        carried: A3951_CARRIED,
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
        fields: &[
            FieldSend {
                field: ModeField::Ambient,
                first: "OpenSCQ30 a3953/structures.rs:39, and a3953.rs:287 (states of one device in each mode), b9d2bab",
                second: A3953_WRITE,
                kind: SourceKind::Official {
                    app: "Soundcore 6.4.0 and 3.3.0",
                    place: "A3953CmdService, the noise control write",
                },
            },
            FieldSend {
                field: ModeField::WindNoise,
                first: "OpenSCQ30 a3953/structures.rs:14-46 (A3953CmdService.G1 of the vendor's app 6.4.0), b9d2bab",
                second: A3953_WRITE,
                kind: SourceKind::Official {
                    app: "Soundcore 6.4.0 and 3.3.0",
                    place: "A3953CmdService, the noise control write",
                },
            },
        ],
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
        fields: &[
            FieldSend {
                field: ModeField::Ambient,
                first: "PairFree docs/soundcore/PROTOCOL.md:709-717, 629c134",
                second: A3954_WRITE,
                kind: SourceKind::Seen,
            },
            FieldSend {
                field: ModeField::WindNoise,
                first: "OpenSCQ30 a3954/ (the bit of the wind byte), b9d2bab",
                second: at_line(
                    0x0681,
                    "wind noise suppression, 06 81, set and read back on an A3954",
                    "https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/a3954-settings/issues/04-live-acceptance.md#L42-L48",
                ),
                kind: SourceKind::Separate,
            },
        ],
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
        fields: &[
            FieldSend {
                field: ModeField::Ambient,
                first: "OpenSCQ30 common/structures/sound_modes.rs:51-65, b9d2bab",
                second: A3028_WRITE,
                kind: SourceKind::Official {
                    app: "Soundcore 2.9.9",
                    place: "its own 06 81 frames, sent over Bluetooth",
                },
            },
            FieldSend {
                field: ModeField::NcMode,
                first: "OpenSCQ30 common/structures/sound_modes.rs:67-74, b9d2bab",
                second: at_line(
                    0x0681,
                    "ANC, 06 81: transport 0, outdoor 1, indoor 2",
                    "https://github.com/DamienStaebler/SoundcoreDesktop/blob/afbcb0c1585dd132e20c5410030c30ef5b3047b1/SoundcoreAPI.py#L106-L125",
                ),
                kind: SourceKind::Separate,
            },
        ],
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
            kind: SourceKind::Seen,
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
    // The values of both: OpenSCQ30 a3957/structures/sound_modes.rs:44-131 and the recorded frames, where the bytes after the level are 0. The sixth
    // byte is 0 in every state and in the vendor's app's writes.
    ModeFields {
        model: SoundcoreModelId::Liberty5,
        fields: &[FieldSend {
            field: ModeField::Ambient,
            first: "OpenSCQ30 a3957/structures/sound_modes.rs:44-57, b9d2bab",
            second: at_line(
                0x0681,
                "06 81, the seven bytes of the state with another mode",
                "https://github.com/ncr/omarchy-headphones/blob/beb14a25716bac4aa62151943801deb31547f534/docs/captures/soundcore-liberty-5.txt#L46-L69",
            ),
            kind: SourceKind::Separate,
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
                known: &[(0, 1)],
            },
            Carried {
                at: 3,
                known: &[(0, 2)],
            },
            Carried {
                at: 4,
                known: &[(0, 3)],
            },
            Carried {
                at: 5,
                known: &[(0, 0)],
            },
            Carried {
                at: 6,
                known: &[(0, 0), (3, 3)],
            },
        ],
    },
    // The level is 1 to 5 with f under it in every state, and the last byte 1 to 5; both send the block back as it was.
    ModeFields {
        model: SoundcoreModelId::Space2,
        fields: &[FieldSend {
            field: ModeField::Ambient,
            first: "OpenSCQ30 d1402/structures.rs:60-69, b9d2bab",
            second: at_line(
                0x0681,
                "SetSoundModes, 06 81, on a real one",
                "https://github.com/ncr/omarchy-headphones/blob/beb14a25716bac4aa62151943801deb31547f534/PROTOCOL.md#L1747-L1761",
            ),
            kind: SourceKind::Separate,
        }],
        carried: &[
            Carried {
                at: 1,
                known: &[
                    (0x1f, 0x1f),
                    (0x2f, 0x2f),
                    (0x3f, 0x3f),
                    (0x4f, 0x4f),
                    (0x5f, 0x5f),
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
                known: &[(1, 5)],
            },
        ],
    },
    // The two agree on the order of the bytes. An owner found other values for the kind and the level of noise cancelling than OpenSCQ30 (issue 121 of
    // maniacx/Bluetooth-Battery-Meter), so those are only shown.
    ModeFields {
        model: SoundcoreModelId::SpaceQ45,
        fields: &[FieldSend {
            field: ModeField::Ambient,
            first: "OpenSCQ30 a3040/structures.rs:42-51, b9d2bab",
            second: at_line(
                0x0681,
                "A3040SoundModeUpdateCommand, 06 81",
                "https://github.com/gmallios/SoundcoreManager/blob/131ac405a1a372c689e6952e3b1b11f89ba4e54d/soundcore-lib/src/devices/a3040/sound_mode_update_command.rs#L15-L51",
            ),
            kind: SourceKind::Separate,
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
                known: &[(0, 1)],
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
    // The third byte is not carried: a write has the mode there (ModesFormat::mode_again). The author confirmed the noise modes on a real one, and not
    // wind noise.
    ModeFields {
        model: SoundcoreModelId::SpaceOne,
        fields: &[
            FieldSend {
                field: ModeField::Ambient,
                first: "OpenSCQ30 a3035/structures.rs:42-51, b9d2bab",
                second: at_line(
                    0x0681,
                    "modePacket and setNoise, 06 81, confirmed on an A3035",
                    "https://github.com/ikramulkayes/HeadphoneCatalyst/blob/943c2291c459e39fc9df7b66ab69d03ccec33cc0/Sources/SoundcoreDriver.swift#L105-L129",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::NcMode,
                first: "OpenSCQ30 a3035/structures.rs:42-51, b9d2bab",
                second: at_line(
                    0x0681,
                    "modePacket and setNoise, 06 81, confirmed on an A3035",
                    "https://github.com/ikramulkayes/HeadphoneCatalyst/blob/943c2291c459e39fc9df7b66ab69d03ccec33cc0/Sources/SoundcoreDriver.swift#L105-L129",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::ManualLevel,
                first: "OpenSCQ30 a3035/structures.rs:42-51, b9d2bab",
                second: at_line(
                    0x0681,
                    "modePacket and setNoise, 06 81, confirmed on an A3035",
                    "https://github.com/ikramulkayes/HeadphoneCatalyst/blob/943c2291c459e39fc9df7b66ab69d03ccec33cc0/Sources/SoundcoreDriver.swift#L105-L129",
                ),
                kind: SourceKind::Separate,
            },
        ],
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
    // Gadgetbridge sends the levels 10, 20 and 30 and the last byte 01, which the recorded state has too.
    ModeFields {
        model: SoundcoreModelId::Liberty3Pro,
        fields: &[
            FieldSend {
                field: ModeField::Ambient,
                first: "OpenSCQ30 a3952/structures.rs:41-53, b9d2bab",
                second: at_line(
                    0x0681,
                    "encodeAdvancedAudioMode",
                    "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L782-L828",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::ManualLevel,
                first: "OpenSCQ30 a3952/structures.rs:41-53, b9d2bab",
                second: at_line(
                    0x0681,
                    "encodeAdvancedAudioMode",
                    "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L782-L828",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::Transparency,
                first: "OpenSCQ30 a3952/structures.rs:41-53, b9d2bab",
                second: at_line(
                    0x0681,
                    "encodeAdvancedAudioMode",
                    "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L782-L828",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::NcMode,
                first: "OpenSCQ30 a3952/structures.rs:41-53, b9d2bab",
                second: at_line(
                    0x0681,
                    "encodeAdvancedAudioMode",
                    "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L782-L828",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::WindNoise,
                first: "OpenSCQ30 a3952/structures.rs:41-53, b9d2bab",
                second: at_line(
                    0x0681,
                    "encodeAdvancedAudioMode",
                    "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java#L782-L828",
                ),
                kind: SourceKind::Separate,
            },
        ],
        carried: &[
            Carried {
                at: 1,
                known: &[(0x10, 0x13), (0x20, 0x23), (0x30, 0x33)],
            },
            Carried {
                at: 2,
                known: &[(0, 1)],
            },
            Carried {
                at: 3,
                known: &[(0, 1)],
            },
            Carried {
                at: 4,
                known: &[(0, 3)],
            },
            Carried {
                at: 5,
                known: &[(1, 1)],
            },
        ],
    },
    // The app writes the block back with the bytes that it does not show as they were read, so each goes back only with a value that it
    // names (PairFree docs/soundcore/PROTOCOL.md:733-739, 67877f4). Byte 2 is the side tone.
    ModeFields {
        model: SoundcoreModelId::P31i,
        fields: &[
            p31i_field(ModeField::Ambient),
            p31i_field(ModeField::ManualLevel),
            p31i_field(ModeField::NcMode),
            p31i_field(ModeField::Transport),
            p31i_field(ModeField::WindNoise),
        ],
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
                known: &[(0, 1)],
            },
            Carried {
                at: 3,
                known: &[(0, 2)],
            },
            Carried {
                at: 4,
                known: &[(0, 3)],
            },
            Carried {
                at: 6,
                known: &[(0, 2)],
            },
        ],
    },
    // The adaptive level under the manual one goes back as it was read: a real one has 5 there (r60i-control docs/protocol.md:273).
    ModeFields {
        model: SoundcoreModelId::R60iNc,
        fields: &[
            FieldSend {
                field: ModeField::Ambient,
                first: "OpenSCQ30 d1202/structures.rs:31-46, b9d2bab",
                second: at_line(
                    0x0681,
                    "06 81, each field set and read back on a real one",
                    "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L470-L478",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::ManualLevel,
                first: "OpenSCQ30 d1202/structures.rs:31-46, b9d2bab",
                second: at_line(
                    0x0681,
                    "06 81, each field set and read back on a real one",
                    "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L470-L478",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::NcMode,
                first: "OpenSCQ30 d1202/structures.rs:31-46, b9d2bab",
                second: at_line(
                    0x0681,
                    "06 81, each field set and read back on a real one",
                    "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L470-L478",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::Transport,
                first: "OpenSCQ30 d1202/structures.rs:31-46, b9d2bab",
                second: at_line(
                    0x0681,
                    "06 81, each field set and read back on a real one",
                    "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L470-L478",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::Transparency,
                first: "OpenSCQ30 d1202/structures.rs:31-46, b9d2bab",
                second: at_line(
                    0x0681,
                    "06 81, each field set and read back on a real one",
                    "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L470-L478",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::WindNoise,
                first: "OpenSCQ30 d1202/structures.rs:31-46, b9d2bab",
                second: at_line(
                    0x0681,
                    "06 81, each field set and read back on a real one",
                    "https://github.com/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/docs/protocol.md#L470-L478",
                ),
                kind: SourceKind::Separate,
            },
        ],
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
                known: &[(0, 1)],
            },
            Carried {
                at: 3,
                known: &[(0, 2)],
            },
            Carried {
                at: 4,
                known: &[(0, 3)],
            },
            Carried {
                at: 5,
                known: &[(0, 0)],
            },
            Carried {
                at: 6,
                known: &[(0, 2)],
            },
            Carried {
                at: 7,
                known: &[(0, 1)],
            },
        ],
    },
    // The recorded frames have 0 in the last byte.
    ModeFields {
        model: SoundcoreModelId::LifeP3,
        fields: &[
            FieldSend {
                field: ModeField::Ambient,
                first: "OpenSCQ30 common/structures/sound_modes.rs:51-98, b9d2bab",
                second: at_line(
                    0x0681,
                    "CommandType.NOISE, 06 81, recorded frames",
                    "https://github.com/binoverfl0w/SoundCoreLifeP3/blob/1709b0ba5f1b6990bde59e6ff405953e831c51e1/src/LifeP3Client.py#L14-L19",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::NcMode,
                first: "OpenSCQ30 common/structures/sound_modes.rs:51-98, b9d2bab",
                second: at_line(
                    0x0681,
                    "CommandType.NOISE, 06 81, recorded frames",
                    "https://github.com/binoverfl0w/SoundCoreLifeP3/blob/1709b0ba5f1b6990bde59e6ff405953e831c51e1/src/LifeP3Client.py#L14-L19",
                ),
                kind: SourceKind::Separate,
            },
            FieldSend {
                field: ModeField::Transparency,
                first: "OpenSCQ30 common/structures/sound_modes.rs:51-98, b9d2bab",
                second: at_line(
                    0x0681,
                    "CommandType.NOISE, 06 81, recorded frames",
                    "https://github.com/binoverfl0w/SoundCoreLifeP3/blob/1709b0ba5f1b6990bde59e6ff405953e831c51e1/src/LifeP3Client.py#L14-L19",
                ),
                kind: SourceKind::Separate,
            },
        ],
        carried: &[
            Carried {
                at: 1,
                known: &[(0, 2)],
            },
            Carried {
                at: 2,
                known: &[(0, 1)],
            },
            Carried {
                at: 3,
                known: &[(0, 0)],
            },
        ],
    },
];

/// Models whose changes the sources have, none of which says that a real one took them.
pub const NOT_TRIED: &[SoundcoreModelId] = &[
    SoundcoreModelId::P40i,
    SoundcoreModelId::A30i,
    SoundcoreModelId::LifeQ20Plus,
    SoundcoreModelId::P31i,
    SoundcoreModelId::A20i,
    SoundcoreModelId::P20i,
    SoundcoreModelId::R50iVi,
    SoundcoreModelId::LifeTune,
    SoundcoreModelId::LifeQ35,
    SoundcoreModelId::LifeTunePro,
    SoundcoreModelId::LibertyAir2Pro,
    SoundcoreModelId::LifeDot2Nc,
    SoundcoreModelId::LifeA2Nc,
    SoundcoreModelId::Liberty3Pro,
    SoundcoreModelId::SportX20,
    SoundcoreModelId::V20i,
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
    recorded_for: &[SoundcoreModelId::Q20i, SoundcoreModelId::Liberty4Pro],
    others: "the last two bands are +4 and +5 dB in BudsLink, OpenSCQ30 and Gadgetbridge, and +3 and \
             +3 dB in the vendor's app 3.3.0 (PairFree, PROTOCOL_RESEARCH_2026_11_13.md). Recordings of the vendor's app with a Q20i and a \
             Liberty 4 Pro have +4 and +5 dB",
    reason: "not confirmed on this model yet, so Device Center does not set it",
}];

/// Models whose own curve is not set.
pub const OFF_OWN_CURVES: &[OffOwnCurve] = &[
    OffOwnCurve {
        model: SoundcoreModelId::SpaceOne,
        others: "HeadphoneCatalyst (943c229) took its bytes from OpenSCQ30 and says that a real one took its presets, not a curve",
        reason: "not confirmed on this model yet, so Device Center does not set it",
    },
    no_own_curve(SoundcoreModelId::P20i),
    no_own_curve(SoundcoreModelId::R50iVi),
];

/// Earbuds that take presets alone.
const fn no_own_curve(model: SoundcoreModelId) -> OffOwnCurve {
    OffOwnCurve {
        model,
        others: "OpenSCQ30 a3949.rs, b9d2bab: the device does not support custom presets",
        reason: "these earbuds have no custom equalizer, so Device Center does not set one",
    }
}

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

/// Kinds of noise cancelling that are not set on a model, of those its format has.
pub const OFF_NC_MODES: &[OffNcMode] = &[
    OffNcMode {
        model: SoundcoreModelId::LifeTune,
        mode: NcMode::Manual,
        others: "PairFree PROTOCOL.md:414-418 (67877f4), Soundcore 2.9.9 and 5.0.35 offer custom only on A3951",
        reason: "not confirmed on this model yet, so Device Center does not set it",
    },
    OffNcMode {
        model: SoundcoreModelId::LifeQ30,
        mode: NcMode::Manual,
        others: "the kind with a level of its own (3, and a level of 0 to 10) is in OpenSCQ30 alone (common/structures/sound_modes.rs:77, b9d2bab); \
             SoundcoreDesktop and Gadgetbridge have the three places",
        reason: "not confirmed on this model yet, so Device Center does not set it",
    },
];

/// Touch actions that are not set for one kind of press.
pub const OFF_ACTIONS: &[OffActions] = &[
    OffActions {
        model: SoundcoreModelId::SpaceA40,
        press: Press::Single,
        actions: &[GestureAction::NoiseControl, GestureAction::VoiceAssistant],
        others: "OpenSCQ30 b9d2bab gives a single tap only volume, track and play (a3936.rs:104, COMMON_ACTIONS_MINIMAL), and PairFree follows it",
        reason: "not confirmed on this model yet, so Device Center does not set it",
    },
    OffActions {
        model: SoundcoreModelId::SportX20,
        press: Press::Single,
        actions: &[GestureAction::NoiseControl, GestureAction::VoiceAssistant],
        others: "OpenSCQ30 b9d2bab gives a single tap only volume, track and play (a3968.rs:94, COMMON_ACTIONS_MINIMAL)",
        reason: "not confirmed on this model yet, so Device Center does not set it",
    },
    OffActions {
        model: SoundcoreModelId::R60iNc,
        press: Press::Single,
        actions: &[GestureAction::NoiseControl, GestureAction::VoiceAssistant],
        others: "OpenSCQ30 b9d2bab gives a single tap only volume, track and play (d1202.rs:93-151, COMMON_ACTIONS_MINIMAL), and r60i-control follows it",
        reason: "not confirmed on this model yet, so Device Center does not set it",
    },
    OffActions {
        model: SoundcoreModelId::V20i,
        press: Press::Single,
        actions: &[GestureAction::NoiseControl, GestureAction::VoiceAssistant],
        others: "OpenSCQ30 b9d2bab gives a single tap only volume, track and play (a3876.rs:114, COMMON_ACTIONS_MINIMAL)",
        reason: "not confirmed on this model yet, so Device Center does not set it",
    },
    OffActions {
        model: SoundcoreModelId::V20i,
        press: Press::Double,
        actions: &[GestureAction::NoiseControl],
        others: "these earbuds have no noise control, and neither source lists it (OpenSCQ30 a3876.rs:150-190, b9d2bab; Gadgetbridge SoundcoreV20iCoordinator.kt:60-69, a96c488)",
        reason: "not confirmed on this model yet, so Device Center does not set it",
    },
    OffActions {
        model: SoundcoreModelId::V20i,
        press: Press::Triple,
        actions: &[GestureAction::NoiseControl],
        others: "these earbuds have no noise control, and neither source lists it (OpenSCQ30 a3876.rs:150-190, b9d2bab; Gadgetbridge SoundcoreV20iCoordinator.kt:60-69, a96c488)",
        reason: "not confirmed on this model yet, so Device Center does not set it",
    },
    OffActions {
        model: SoundcoreModelId::V20i,
        press: Press::Long,
        actions: &[GestureAction::NoiseControl],
        others: "these earbuds have no noise control, and neither source lists it (OpenSCQ30 a3876.rs:150-190, b9d2bab; Gadgetbridge SoundcoreV20iCoordinator.kt:60-69, a96c488)",
        reason: "not confirmed on this model yet, so Device Center does not set it",
    },
    no_noise_control(SoundcoreModelId::A20i, Press::Single),
    no_noise_control(SoundcoreModelId::A20i, Press::Double),
    no_noise_control(SoundcoreModelId::A20i, Press::Long),
    no_noise_control(SoundcoreModelId::P20i, Press::Single),
    no_noise_control(SoundcoreModelId::P20i, Press::Double),
    no_noise_control(SoundcoreModelId::P20i, Press::Long),
    no_noise_control(SoundcoreModelId::R50iVi, Press::Single),
    no_noise_control(SoundcoreModelId::R50iVi, Press::Double),
    no_noise_control(SoundcoreModelId::R50iVi, Press::Long),
];

/// A press of earbuds that have no noise control.
const fn no_noise_control(model: SoundcoreModelId, press: Press) -> OffActions {
    OffActions {
        model,
        press,
        actions: &[GestureAction::NoiseControl],
        others: "OpenSCQ30 a3949.rs, b9d2bab: every press takes the actions without sound modes",
        reason: "these earbuds have no noise control",
    }
}
