// derived-upstream (the BudsLink names): googleBudsConfig.js, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The second sources are derived-doc: PROTOCOL.md of
// tedsluis/opencontrolpixelbudspro2 at 29ca74da, which reads them from captures of Google's app, read
// 2026-12-05 (facts only). The denylist is derived-doc: lines 383 to 391 of the same file, and
// maestro_pw.proto of qzed/pbpctrl, read the same day. See docs/pixel-id-audit.md.
// The settings BudsLink does not have take their name from maestro_pw.proto of qzed/pbpctrl at
// 4a59c343704a2328ff8fd32c99a5c5ede946619e (derived-doc, read 2026-12-21).
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Pixel Buds guard's lists. They are data; [`super`] checks them.

use super::{NeverSent, Second, SentMethod, SentSetting};
use crate::pixel::rpc::{MAESTRO_SERVICE, Method};

const fn second(name: &'static str, url: &'static str) -> Second {
    Second {
        name,
        url,
        date: "2026-12-05",
    }
}

/// A second source read when the settings beyond BudsLink were added.
const fn second_later(name: &'static str, url: &'static str) -> Second {
    Second {
        name,
        url,
        date: "2026-12-21",
    }
}

const fn never(service: u32, method: u32, name: &'static str, what: &'static str) -> NeverSent {
    NeverSent {
        service,
        method,
        name,
        what,
    }
}

/// Every method we call.
pub static METHODS: &[SentMethod] = &[
    SentMethod {
        method: Method::SubscribeRuntimeInfo,
        budslink: "SUBSCRIBE_RUNTIME_INFO",
        second: second(
            "SubscribeRuntimeInfo",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1548",
        ),
    },
    SentMethod {
        method: Method::SubscribeSettingsChanges,
        budslink: "SUBSCRIBE_SETTINGS_CHANGES",
        second: second(
            "SubscribeToSettingsChanges",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L2982",
        ),
    },
    SentMethod {
        method: Method::ReadSetting,
        budslink: "READ_SETTING",
        second: second(
            "ReadSetting",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1043",
        ),
    },
    SentMethod {
        method: Method::WriteSetting,
        budslink: "WRITE_SETTING",
        second: second(
            "WriteSetting",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L358",
        ),
    },
];

/// Every setting we read, and whether we write it.
pub static SETTINGS: &[SentSetting] = &[
    SentSetting {
        id: 12,
        written: true,
        budslink: Some("ANCR_GESTURE_LOOP"),
        pbpctrl: None,
        second: second(
            "4:{12:{1:1 2:1 3:1 4:0}}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1899",
        ),
    },
    SentSetting {
        id: 13,
        written: true,
        budslink: Some("CURRENT_ANCR_STATE"),
        pbpctrl: None,
        second: second(
            "WriteSetting 4:{13:n}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L910",
        ),
    },
    SentSetting {
        id: 15,
        written: true,
        budslink: Some("VOLUME_EQ_ENABLE"),
        pbpctrl: None,
        second: second(
            "4:{15:0}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L2044",
        ),
    },
    SentSetting {
        id: 16,
        written: true,
        budslink: Some("CURRENT_USER_EQ"),
        pbpctrl: None,
        second: second(
            "4:{16:{0.0 × 5}}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L986",
        ),
    },
    SentSetting {
        id: 18,
        written: false,
        budslink: Some("LAST_SAVED_USER_EQ"),
        pbpctrl: None,
        second: second(
            "18 the last saved custom",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1054",
        ),
    },
    SentSetting {
        id: 2,
        written: true,
        budslink: None,
        pbpctrl: Some("ohd_enable"),
        second: second_later(
            "4:{2:1}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1977",
        ),
    },
    SentSetting {
        id: 4,
        written: true,
        budslink: None,
        pbpctrl: Some("gesture_enable"),
        second: second_later(
            "WriteSetting 4:{4:0}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1886",
        ),
    },
    SentSetting {
        id: 7,
        written: true,
        budslink: None,
        pbpctrl: Some("gesture_control"),
        second: second_later(
            "4:{7:{1:{4:{1:6}}}}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/android/data/src/test/kotlin/io/github/tedsluis/opencontrolpixelbuds/data/codec/SettingsFixtures.kt#L140",
        ),
    },
    SentSetting {
        id: 11,
        written: true,
        budslink: None,
        pbpctrl: Some("multipoint_enable"),
        second: second_later(
            "WriteSetting 4:{11:0}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1813",
        ),
    },
    SentSetting {
        id: 17,
        written: true,
        budslink: None,
        pbpctrl: Some("volume_asymmetry"),
        second: second_later(
            "4:{17:7}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L2095",
        ),
    },
    SentSetting {
        id: 19,
        written: true,
        budslink: None,
        pbpctrl: Some("sum_to_mono"),
        second: second_later(
            "4:{19:1}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/ai-sessions/0051_FEATURE_RESULT_2026_09_26.md#L193",
        ),
    },
    SentSetting {
        id: 21,
        written: false,
        budslink: None,
        pbpctrl: Some("volume_exposure_notifications"),
        second: second_later(
            "WriteSetting 4:{21:0}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L2145",
        ),
    },
    SentSetting {
        id: 22,
        written: true,
        budslink: None,
        pbpctrl: Some("speech_detection"),
        second: second_later(
            "WriteSetting 4:{22:0}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1772",
        ),
    },
    SentSetting {
        id: 27,
        written: true,
        budslink: None,
        pbpctrl: Some("case_sounds"),
        second: second_later(
            "WriteSetting 4:{27:0}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L2134",
        ),
    },
    SentSetting {
        id: 28,
        written: true,
        budslink: None,
        pbpctrl: Some("bud_return_sound"),
        second: second_later(
            "4:{28:0}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L2131",
        ),
    },
    SentSetting {
        id: 29,
        written: true,
        budslink: None,
        pbpctrl: Some("head_gestures"),
        second: second_later(
            "WriteSetting 4:{29:1}",
            "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1943",
        ),
    },
];

/// What must never be called.
pub static NEVER_SENT: &[NeverSent] = &[
    never(
        MAESTRO_SERVICE,
        0x28ec_a5e3,
        "GetHardwareInfo",
        "returns the serial numbers of the buds and the case",
    ),
    never(
        MAESTRO_SERVICE,
        0x673b_ed4e,
        "SetWallclock",
        "sets the clock the buds keep",
    ),
    never(
        0x4e4a_bee7,
        0x473f_375f,
        "Multipoint.ForceMultipointSwitch",
        "moves the audio to another device",
    ),
    never(
        0xb7e3_b59f,
        0xf1d7_53f5,
        "EartipFitTest.StartTest",
        "plays the ear tip test sound",
    ),
    never(
        0x7f94_4334,
        0x8d99_df93,
        "JitterBuffer.SetJitterBufferSizePreference",
        "changes how the buds buffer audio",
    ),
    never(
        0x73d5_d805,
        0x73b7_72ce,
        "Dosimeter.FetchDailySummaries",
        "returns how much sound the wearer was exposed to",
    ),
    never(
        0x73d5_d805,
        0x4d93_b6e2,
        "Dosimeter.SubscribeToLiveDb",
        "reports the sound level at the wearer's ears",
    ),
];
