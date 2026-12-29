// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonyConfig.js, deviceConfigs/*.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Sony model table: one entry per upstream `deviceConfigs/<model>.js`, in upstream order,
//! then the models upstream does not have.
//!
//! Upstream matches with the first entry (in this order) whose modalias prefix is contained in
//! the device modalias or whose name pattern matches the device name. The order is therefore
//! part of the data. Only the capability flags that [`SonyCaps`] names are translated.

use dc_core::{DeviceClass, Part};

use crate::model::{DualConnection, ModelEntry, NameRule, SonyCaps, TouchFunction};

/// Number of Sony models in [`SONY_MODELS`].
pub const SONY_MODEL_COUNT: usize = 27;

/// All supported Sony models, in upstream `SonyConfiguration` order.
pub static SONY_MODELS: [ModelEntry; SONY_MODEL_COUNT] = [
    // derived-upstream: deviceConfigs/LinkBuds.js, c7d169b
    ModelEntry {
        name: "LinkBuds",
        class: DeviceClass::Earbuds,
        modalias_prefix: Some("v054Cp0DDF"),
        name_rule: NameRule::OneOf(&["LinkBuds"]),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            equalizer_six_bands: true,
            speak_to_chat: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            speak_to_chat_config: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: true,
                active_fix: true,
            }),
            touch_functions: &[
                TouchFunction::Volume,
                TouchFunction::Playback,
                TouchFunction::Nothing,
            ],
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/LinkBudsFit.js, c7d169b (advertises v2 upstream)
    ModelEntry {
        name: "LinkBuds Fit",
        class: DeviceClass::Earbuds,
        modalias_prefix: Some("v054Cp0EDB"),
        name_rule: NameRule::Contains("LinkBuds Fit"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            speak_to_chat: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            speak_to_chat_config: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: true,
                active_fix: true,
            }),
            touch_functions: &[
                TouchFunction::NoiseControl,
                TouchFunction::Volume,
                TouchFunction::Playback,
                TouchFunction::Nothing,
            ],
            nc_cycle: true,
            // 6D in its list is type 19: BudsLink and Sony's app (`opened_tests`, 2026-12-26).
            adaptive_ambient_writes: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/LinkBudsS.js, c7d169b (advertises v2 upstream)
    ModelEntry {
        name: "LinkBuds S",
        class: DeviceClass::Earbuds,
        modalias_prefix: Some("v054Cp0DF4"),
        name_rule: NameRule::Contains("LinkBuds S"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            speak_to_chat: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            speak_to_chat_config: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: true,
                active_fix: true,
            }),
            touch_functions: &[
                TouchFunction::NoiseControl,
                TouchFunction::Volume,
                TouchFunction::Playback,
                TouchFunction::Nothing,
            ],
            nc_cycle: true,
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/Sony-ULT.js, c7d169b
    ModelEntry {
        name: "Sony ULT",
        class: DeviceClass::Headphones,
        modalias_prefix: None,
        name_rule: NameRule::OneOf(&["Sony ULT", "ULT WEAR"]),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WF-1000XM3.js, c7d169b (advertises v2 upstream)
    ModelEntry {
        name: "WF-1000XM3",
        class: DeviceClass::Earbuds,
        modalias_prefix: Some("v054Cp0CE0"),
        name_rule: NameRule::Contains("WF-1000XM3"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            ambient_sound_control: true,
            wind_noise_reduction: true,
            equalizer_six_bands: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            touch_functions: &[
                TouchFunction::NoiseControl,
                TouchFunction::Volume,
                TouchFunction::Playback,
                TouchFunction::Nothing,
            ],
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WF-1000XM4.js, c7d169b (advertises v2 upstream)
    ModelEntry {
        name: "WF-1000XM4",
        class: DeviceClass::Earbuds,
        modalias_prefix: Some("v054Cp0DE1"),
        name_rule: NameRule::Contains("WF-1000XM4"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            ambient_sound_control: true,
            wind_noise_reduction: true,
            equalizer_six_bands: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: true,
                active_fix: true,
            }),
            touch_functions: &[
                TouchFunction::NoiseControl,
                TouchFunction::Volume,
                TouchFunction::Playback,
                TouchFunction::Nothing,
            ],
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WF-1000XM5.js, c7d169b (advertises v2 upstream)
    ModelEntry {
        name: "WF-1000XM5",
        class: DeviceClass::Earbuds,
        modalias_prefix: Some("v054Cp0E63"),
        name_rule: NameRule::Contains("WF-1000XM5"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            speak_to_chat: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            speak_to_chat_config: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: true,
                active_fix: true,
            }),
            touch_functions: &[
                TouchFunction::NoiseControlQuickAccess,
                TouchFunction::Playback,
                TouchFunction::Nothing,
            ],
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WF-1000XM6.js, c7d169b (advertises v2 upstream)
    ModelEntry {
        name: "WF-1000XM6",
        class: DeviceClass::Earbuds,
        modalias_prefix: None,
        name_rule: NameRule::Contains("WF-1000XM6"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_ten_bands: true,
            speak_to_chat: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            speak_to_chat_config: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: true,
                active_fix: true,
            }),
            nc_cycle: true,
            voice_guidance: true,
            // ours: two sources each, docs/sony-id-audit.md
            ten_band_writes: true,
            adaptive_ambient_writes: true,
            ten_band_preset_types: &[0x04],
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WF-C500.js, c7d169b
    ModelEntry {
        name: "WF-C500",
        class: DeviceClass::Earbuds,
        modalias_prefix: Some("v054Cp0DD4"),
        name_rule: NameRule::Contains("WF-C500"),
        parts: &[Part::Left, Part::Right],
        caps: SonyCaps {
            equalizer_six_bands: true,
            audio_upsampling: true,
            voice_notifications: true,
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WF-C510.js, c7d169b
    ModelEntry {
        name: "WF-C510",
        class: DeviceClass::Earbuds,
        modalias_prefix: Some("v054Cp0F36"),
        name_rule: NameRule::Contains("WF-C510"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            audio_upsampling: true,
            voice_notifications: true,
            no_noise_cancelling: true,
            touch_functions: &[
                TouchFunction::NoiseControlQuickAccess,
                TouchFunction::Playback,
                TouchFunction::Nothing,
            ],
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WF-C700N.js, c7d169b (advertises v2 upstream)
    // `automaticPowerOffWhenTakenOff` is left out: a real one lists the timer alone and no wearing
    // detection (mos9527 docs/device-support/WF-C700N.md, 6d6296a).
    ModelEntry {
        name: "WF-C700N",
        class: DeviceClass::Earbuds,
        modalias_prefix: Some("v054Cp0EC4"),
        name_rule: NameRule::Contains("WF-C700N"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            audio_upsampling: true,
            auto_power_off_by_time: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: true,
                active_fix: true,
            }),
            touch_functions: &[
                TouchFunction::NoiseControl,
                TouchFunction::Volume,
                TouchFunction::Playback,
                TouchFunction::Nothing,
            ],
            nc_cycle: true,
            voice_notifications: true,
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WF-C710N.js, c7d169b
    ModelEntry {
        name: "WF-C710N",
        class: DeviceClass::Earbuds,
        modalias_prefix: None,
        name_rule: NameRule::Contains("WF-C710N"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            audio_upsampling: true,
            touch_functions: &[
                TouchFunction::NoiseControlQuickAccess,
                TouchFunction::Playback,
                TouchFunction::Nothing,
            ],
            nc_cycle: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WF-SP800N.js, c7d169b
    ModelEntry {
        name: "WF-SP800N",
        class: DeviceClass::Earbuds,
        modalias_prefix: None,
        name_rule: NameRule::Contains("WF-SP800N"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            touch_functions: &[
                TouchFunction::NoiseControl,
                TouchFunction::Volume,
                TouchFunction::Playback,
                TouchFunction::Nothing,
            ],
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WH-1000XM2.js, c7d169b
    ModelEntry {
        name: "WH-1000XM2",
        class: DeviceClass::Headphones,
        modalias_prefix: Some("v054Cp0C67"),
        name_rule: NameRule::Contains("WH-1000XM2"),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            wind_noise_reduction: true,
            equalizer_six_bands: true,
            audio_upsampling: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WH-1000XM3.js, c7d169b (advertises v1 upstream)
    // `automaticPowerOffWhenTakenOff` is left out: the headphones have no wear sensor (their owner in
    // BudsLink issue 12), and `10 00` was never a setting of a model with a timer.
    ModelEntry {
        name: "WH-1000XM3",
        class: DeviceClass::Headphones,
        modalias_prefix: Some("v054Cp0CD3"),
        name_rule: NameRule::Contains("WH-1000XM3"),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            wind_noise_reduction: true,
            equalizer_six_bands: true,
            audio_upsampling: true,
            voice_notifications: true,
            auto_power_off_by_time: true,
            ..SonyCaps::NONE
        },
    },
    // observed: the name, modalias and v2 service of a real device (BudsLink issue 158);
    // derived-upstream: deviceConfigs/WH-1000XM4C.js in that owner's fork, duckysilicon/BudsLink
    // 61fb995. Not in upstream. Before the WH-1000XM4, whose name rule matches it too. A second
    // owner's program, PawDD/SonyBridge a8a3ed2 (docs/WH-1000XM4C.md), has some of its settings
    // (docs/sony-id-audit.md); the rest is only read.
    ModelEntry {
        name: "WH-1000XM4C",
        class: DeviceClass::Headphones,
        modalias_prefix: Some("v054Cp1020"),
        name_rule: NameRule::Contains("WH-1000XM4C"),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            wind_noise_reduction: true,
            equalizer_ten_bands: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: false,
                active_fix: false,
            }),
            // ours: two owners each, docs/sony-id-audit.md
            ten_band_writes: true,
            dual_single_writes: true,
            // One owner has it.
            pause_read_only: true,
            by_list: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WH-1000XM4.js, c7d169b (advertises v1 upstream)
    ModelEntry {
        name: "WH-1000XM4",
        class: DeviceClass::Headphones,
        modalias_prefix: Some("v054Cp0D58"),
        name_rule: NameRule::Contains("WH-1000XM4"),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            wind_noise_reduction: true,
            equalizer_six_bands: true,
            speak_to_chat: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            speak_to_chat_config: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: false,
                active_fix: false,
            }),
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WH-1000XM5.js, c7d169b (advertises v2 upstream)
    ModelEntry {
        name: "WH-1000XM5",
        class: DeviceClass::Headphones,
        modalias_prefix: Some("v054Cp0DF0"),
        name_rule: NameRule::Contains("WH-1000XM5"),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            speak_to_chat: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            speak_to_chat_config: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: true,
                active_fix: true,
            }),
            nc_cycle: true,
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WH-1000XM6.js, c7d169b (advertises v2 upstream)
    ModelEntry {
        name: "WH-1000XM6",
        class: DeviceClass::Headphones,
        modalias_prefix: Some("v054Cp0F8A"),
        name_rule: NameRule::Contains("WH-1000XM6"),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_ten_bands: true,
            speak_to_chat: true,
            audio_upsampling: true,
            auto_power_off_when_taken_off: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            speak_to_chat_config: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: true,
                active_fix: true,
            }),
            nc_cycle: true,
            // ours: two sources, docs/sony-id-audit.md
            ten_band_writes: true,
            adaptive_ambient_writes: true,
            ten_band_preset_types: &[0x00, 0x04],
            ..SonyCaps::NONE
        },
    },
    // Not in upstream. Two owners' programs, both on a real one: ridhomujizat/halo-sony-mac 620d3bf
    // (docs/PROTOCOL.md, firmware 1.0.3) and water-chika/sony-wh-ch520-controller 168116b (firmware
    // 1.0.4). It has no noise control; it acknowledges `68 17` and multipoint writes and does
    // nothing (docs/sony-id-audit.md).
    ModelEntry {
        name: "WH-CH520",
        class: DeviceClass::Headphones,
        modalias_prefix: Some("v054Cp0EAD"),
        name_rule: NameRule::Contains("WH-CH520"),
        parts: &[Part::Single],
        caps: SonyCaps {
            equalizer_six_bands: true,
            audio_upsampling: true,
            by_list: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WH-CH720N.js, c7d169b (advertises v2 upstream)
    // `automaticPowerOffWhenTakenOff` is replaced: mos9527 added this model's automatic power off as
    // the timer (commit f918ec3), and its feature table has no wearing detection.
    ModelEntry {
        name: "WH-CH720N",
        class: DeviceClass::Headphones,
        modalias_prefix: Some("v054Cp0EAF"),
        name_rule: NameRule::Contains("WH-CH720N"),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            audio_upsampling: true,
            auto_power_off_by_time: true,
            voice_notifications: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: false,
                active_fix: false,
            }),
            nc_cycle: true,
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WH-XB900N.js, c7d169b
    // `automaticPowerOffWhenTakenOff` is left out: a real one answers `10 00` with `11 00` and takes a
    // timer (BudsLink issue 20).
    ModelEntry {
        name: "WH-XB900N",
        class: DeviceClass::Headphones,
        modalias_prefix: Some("v054Cp0CDC"),
        name_rule: NameRule::Contains("WH-XB900N"),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            audio_upsampling: true,
            voice_notifications: true,
            auto_power_off_by_time: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WH-XB910N.js, c7d169b. `automaticPowerOffWhenTakenOff` and `pauseWhenTakenOff` are left
    // out: a real one lists only the timer (24), neither 25 nor F1, and does not answer `F6 01` (DaanHessen/sonyctl 2c24bf3).
    ModelEntry {
        name: "WH-XB910N",
        class: DeviceClass::Headphones,
        modalias_prefix: Some("v054Cp0DDC"),
        name_rule: NameRule::Contains("WH-XB910N"),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            voice_notifications: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: false,
                active_fix: false,
            }),
            // ours: a real one (sonyctl) and Sony's app, docs/sony-id-audit.md
            dual_single_writes: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WI-C100.js, c7d169b
    ModelEntry {
        name: "WI-C100",
        class: DeviceClass::Earbuds,
        modalias_prefix: None,
        name_rule: NameRule::Contains("WI-C100"),
        parts: &[Part::Single],
        caps: SonyCaps {
            equalizer_six_bands: true,
            audio_upsampling: true,
            voice_notifications: true,
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-upstream: deviceConfigs/WI-SP600N.js, c7d169b
    ModelEntry {
        name: "WI-SP600N",
        class: DeviceClass::Earbuds,
        modalias_prefix: Some("v054Cp0C7E"),
        name_rule: NameRule::Contains("WI-SP600N"),
        parts: &[Part::Single],
        caps: SonyCaps {
            ambient_sound_control: true,
            equalizer_six_bands: true,
            voice_notifications: true,
            ..SonyCaps::NONE
        },
    },
    // observed: mos9527/SonyHeadphonesClient tests/WF-LC900-2.0.3* (a real device, firmware 2.0.3)
    // and docs/device-support/WF-LC900.md, commit 6d6296ad; not in upstream. It was only read until
    // 2026-12-28: `rests_on` has what each change rests on. The captured support list has no noise
    // control, speak-to-chat, wear pause or automatic power off.
    ModelEntry {
        name: "LinkBuds Clip",
        class: DeviceClass::Earbuds,
        modalias_prefix: None,
        name_rule: NameRule::Contains("LinkBuds Clip"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            equalizer_ten_bands: true,
            audio_upsampling: true,
            voice_notifications: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: false,
                active_fix: false,
            }),
            // observed: the right side reported Playback (`f7 03 02 46 20`); the left one's 0x46
            // is a function this app does not name.
            touch_functions: &[TouchFunction::Playback],
            ten_band_writes: true,
            // observed: Heavy, Clear, Hard and Soft were applied to it (its -equalizer recording).
            ten_band_preset_types: &[0x00],
            voice_guidance: true,
            ..SonyCaps::NONE
        },
    },
    // derived-doc: mos9527/SonyHeadphonesClient docs/device-support/WF-L910.md, 04fedec (a real one, firmware 1.4.1, compared
    // with Sony's app); not in upstream. The page has no recording and does not say how many bands the equalizer has: six, as its
    // sister of the same season (LinkBuds Fit). A reply with another number is not read, and then nothing of it can be changed.
    ModelEntry {
        name: "LinkBuds Open",
        class: DeviceClass::Earbuds,
        modalias_prefix: None,
        name_rule: NameRule::Contains("LinkBuds Open"),
        parts: &[Part::Left, Part::Right, Part::Case],
        caps: SonyCaps {
            equalizer_six_bands: true,
            speak_to_chat: true,
            audio_upsampling: true,
            pause_when_taken_off: true,
            voice_notifications: true,
            speak_to_chat_config: true,
            dual_connection: Some(DualConnection {
                routing_indicator: true,
                routing_control: false,
                active_fix: false,
            }),
            voice_guidance: true,
            by_list: true,
            ..SonyCaps::NONE
        },
    },
];
