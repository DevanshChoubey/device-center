// Facts from the projects named at the rows, each at a commit; no code taken. The bytes are compared with them in `v2::opened_tests`
// and `v2::ten_band_tests`.

//! What the settings rest on that only some protocol v2 models take: one row for each model and setting.
//!
//! One official source is enough, and only where there is none two separate ones (`docs/engineering-rules.md`, H2). Sony's app
//! keeps no table of models: it offers what the headphones list, each function with a command of its own. So the official
//! rows are the app's command for a function, on a model the app or `BudsLink` names, and the session offers the setting only when
//! the device's own list names that function.

use crate::wire::{Basis, Source};

/// A setting that only some models take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// Voice notifications, sub-id 01.
    Voice,
    /// Noise control of type `0x16` or `0x19`.
    Noise,
    /// The user's own ten bands.
    Bands,
    /// The presets of the ten-band equalizer.
    Presets,
    /// DSEE, on a model that goes by its list.
    Dsee,
}

/// A setting of a model, and what it rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rests {
    /// The model's name in the table.
    pub model: &'static str,
    /// The setting.
    pub setting: Opened,
    /// The command and its sub-id.
    pub command: u16,
    /// The source.
    pub on: Basis,
}

const fn source(id: u16, name: &'static str, url: &'static str) -> Source {
    Source::Command {
        name,
        id,
        url,
        date: "2026-12-26",
    }
}

const fn separate(
    model: &'static str,
    setting: Opened,
    command: u16,
    one: &'static str,
    other: &'static str,
) -> Rests {
    Rests {
        model,
        setting,
        command,
        on: Basis::Separate([
            source(command, "the command", one),
            source(command, "the command", other),
        ]),
    }
}

/// The app's command for a function the device lists: voice guidance (table 2, `41` and `42`: type 1, 0 is on) or noise
/// control with noise adaptation (table 1, `6D`: type `19`).
const fn official(model: &'static str, setting: Opened) -> Rests {
    let (command, place, url) = match setting {
        Opened::Voice => (
            0x4801,
            "table set 2, table 2, functions 41 and 42; VoiceGuidanceInquiredType",
            "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/docs/sony/PROTOCOL.md#L200",
        ),
        Opened::Noise | Opened::Bands | Opened::Presets | Opened::Dsee => (
            0x6819,
            "table set 2, table 1, function 6D, MODE_NC_ASM_NOISE_CANCELLING_DUAL_AMBIENT_SOUND_MODE_LEVEL_ADJUSTMENT_NOISE_ADAPTATION",
            "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/docs/sony/PROTOCOL.md#L115",
        ),
    };
    Rests {
        model,
        setting,
        command,
        on: Basis::Official {
            app: "Sony | Sound Connect 13.3.0 (com.sony.songpal.mdr)",
            place,
            read_in: source(command, "the app's command", url),
        },
    }
}

/// The app's message class for the change, on a model whose own list names the function.
const fn class(model: &'static str, setting: Opened) -> Rests {
    let (command, place, url) = match setting {
        Opened::Voice => (
            0x4801,
            "table set 2, table 2, VoiceGuidanceSetParamSettingOnOff",
            "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T2.hpp#L4650",
        ),
        Opened::Noise => (
            0x6816,
            "table set 2, table 1, function 6A, NcAsmSetParamModeNcDualSingleModeSwitchAsmSeamless",
            "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L6066",
        ),
        Opened::Bands | Opened::Presets => (
            0x5800,
            "table set 2, table 1, function 50, EqEbbSetParamEq",
            "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L10691",
        ),
        Opened::Dsee => (
            0xE801,
            "table set 2, table 1, AudioSetParamUpscaling",
            "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/libmdr/include/mdr/Generated/ProtocolV2T1.hpp#L3276",
        ),
    };
    Rests {
        model,
        setting,
        command,
        on: Basis::Official {
            app: "Sony | Sound Connect for iOS (binary d615ff29..., tooling/ida/generated/inventory.json)",
            place,
            read_in: source(command, "the app's message class", url),
        },
    }
}

/// Where a real one of the model took the change and said so: mos9527's pages of tests (`LinkBuds` Clip, firmware 2.0.3;
/// `LinkBuds` Open, 1.4.1), and for the `WH-XB910N` sonyctl, which set each mode and read it back.
#[rustfmt::skip]
const TRIED: &[(&str, Opened, &str)] = &[
    ("WH-XB910N", Opened::Noise, "https://github.com/DaanHessen/sonyctl/blob/2c24bf362a3539465c112f18ef5e7e2698af4dde/docs/protocol.md#L72"),
    ("LinkBuds Clip", Opened::Bands, "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/docs/device-support/WF-LC900.md#L78"),
    ("LinkBuds Clip", Opened::Presets, "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/docs/device-support/WF-LC900.md#L72"),
    ("LinkBuds Open", Opened::Voice, "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/docs/device-support/WF-L910.md#L33"),
    ("LinkBuds Open", Opened::Dsee, "https://github.com/mos9527/SonyHeadphonesClient/blob/04fedecb36ba26f57b0523962da947a1fa80ceb4/docs/device-support/WF-L910.md#L21"),
];

/// The rows.
#[rustfmt::skip]
pub const RESTS_ON: &[Rests] = &[
    official("LinkBuds", Opened::Voice),
    official("LinkBuds Fit", Opened::Noise),
    separate("LinkBuds S", Opened::Voice, 0x4801, "https://github.com/Freeyourgadget/Gadgetbridge/blob/a0948ee1cbc2a870f91d313f8e37df5f524465f7/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/sony/headphones/protocol/impl/v2/SonyProtocolImplV2.java#L470", "https://github.com/Fanxingkeming/sony-headphones-control/blob/5ab5e60107d9718ab9936af0fcea6aabf87d09f6/docs/linkbuds-capabilities.md#L174"),
    official("Sony ULT", Opened::Voice),
    separate("WF-1000XM5", Opened::Voice, 0x4801, "https://github.com/mos9527/SonyHeadphonesClient/blob/5e02de265e1256f0ae4fe5788495de4c1460a9e2/libmdr/src/HeadphonesV2.cpp#L914", "https://github.com/enxy0/omarchy-sony-xm5/blob/34ef5c396acc845f126b57ed3fee10b9bf6fde47/docs/protocol.md#L1347"),
    separate("WF-1000XM6", Opened::Voice, 0x4801, "https://github.com/FireWall-code/Resonance-for-Sound-Connect/blob/929853801784cd41aefbda7d0a15b6a13665a3fe/docs/PROTOCOL.md#L85", "https://github.com/mos9527/SonyHeadphonesClient/blob/5e02de265e1256f0ae4fe5788495de4c1460a9e2/docs/device-support/WF-1000XM6.md#L16"),
    separate("WF-1000XM6", Opened::Noise, 0x6819, "https://github.com/FireWall-code/Resonance-for-Sound-Connect/blob/929853801784cd41aefbda7d0a15b6a13665a3fe/docs/PROTOCOL.md#L68", "https://github.com/maniacx/BudsLink/blob/663e7d1428be3d7daaa96fd602c6c38a269cc2eb/src/lib/devices/sony/sonySocketV2.js#L413"),
    separate("WF-1000XM6", Opened::Bands, 0x5804, "https://github.com/FireWall-code/Resonance-for-Sound-Connect/blob/929853801784cd41aefbda7d0a15b6a13665a3fe/docs/PROTOCOL.md#L69", "https://github.com/maniacx/BudsLink/blob/663e7d1428be3d7daaa96fd602c6c38a269cc2eb/src/lib/devices/sony/sonySocketV2.js#L585"),
    separate("WF-1000XM6", Opened::Presets, 0x5804, "https://github.com/FireWall-code/Resonance-for-Sound-Connect/blob/929853801784cd41aefbda7d0a15b6a13665a3fe/docs/PROTOCOL.md#L171", "https://github.com/tthayer/sony-wf-control-app/blob/6c4d825b905a2145efedc6a5ee95f125d5d2f4ab/tool/src/main/kotlin/com/thelightphone/sonywf/protocol/SonySettings.kt#L117"),
    official("WF-C500", Opened::Voice),
    official("WF-C510", Opened::Voice),
    separate("WF-C700N", Opened::Voice, 0x4801, "https://github.com/mos9527/SonyHeadphonesClient/blob/5e02de265e1256f0ae4fe5788495de4c1460a9e2/docs/device-support/WF-C700N.md#L94", "https://github.com/andreabedini/overheard/blob/91b42ca704ab4ef070e442156f0f81210e5156cd/docs/protocol/05-system-controls-voice-safelistening.md#L262"),
    separate("WH-1000XM4C", Opened::Noise, 0x6816, "https://github.com/PawDD/SonyBridge/blob/a8a3ed216629cbec7259fed882f4566ca8f4df83/docs/WH-1000XM4C.md#L13", "https://github.com/duckysilicon/BudsLink/blob/61fb99558ae7c9951df0a871ae04fc490b358ae1/src/lib/devices/sony/deviceConfigs/WH-1000XM4C.js#L1"),
    separate("WH-1000XM4C", Opened::Bands, 0x5804, "https://github.com/PawDD/SonyBridge/blob/a8a3ed216629cbec7259fed882f4566ca8f4df83/docs/WH-1000XM4C.md#L14", "https://github.com/duckysilicon/BudsLink/blob/61fb99558ae7c9951df0a871ae04fc490b358ae1/src/lib/devices/sony/deviceConfigs/WH-1000XM4C.js#L1"),
    separate("WH-1000XM4C", Opened::Dsee, 0xE801, "https://github.com/PawDD/SonyBridge/blob/a8a3ed216629cbec7259fed882f4566ca8f4df83/docs/WH-1000XM4C.md#L18", "https://github.com/duckysilicon/BudsLink/blob/61fb99558ae7c9951df0a871ae04fc490b358ae1/src/lib/devices/sony/deviceConfigs/WH-1000XM4C.js#L1"),
    separate("WH-1000XM5", Opened::Voice, 0x4801, "https://github.com/Freeyourgadget/Gadgetbridge/blob/a0948ee1cbc2a870f91d313f8e37df5f524465f7/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/sony/headphones/protocol/impl/v2/SonyProtocolImplV2.java#L470", "https://github.com/enxy0/omarchy-sony-xm5/blob/34ef5c396acc845f126b57ed3fee10b9bf6fde47/docs/protocol.md#L1347"),
    separate("WH-1000XM6", Opened::Noise, 0x6819, "https://github.com/OP22007/Sony-Sound-Studio/blob/c089ec8fa7766f6f0b5f0931c96be37a60739fcd/docs/research/v2-ncasm-19-schema.md#L1", "https://github.com/maniacx/BudsLink/blob/663e7d1428be3d7daaa96fd602c6c38a269cc2eb/src/lib/devices/sony/sonySocketV2.js#L413"),
    separate("WH-1000XM6", Opened::Bands, 0x5804, "https://github.com/OP22007/Sony-Sound-Studio/blob/c089ec8fa7766f6f0b5f0931c96be37a60739fcd/docs/compatibility/evidence.md#L15", "https://github.com/maniacx/BudsLink/blob/663e7d1428be3d7daaa96fd602c6c38a269cc2eb/src/lib/devices/sony/sonySocketV2.js#L585"),
    separate("WH-1000XM6", Opened::Presets, 0x5804, "https://github.com/ThomasBonnefoy/XmRip/blob/0d1d30509a5918bfa3d07b7e2146ec4d1f47b17e/README.md#L95", "https://github.com/ruimartins23/xm6-control/blob/3c5afa7ebc32d0c808b846bb2fc779c5de030eff/README.md#L135"),
    separate("WH-CH520", Opened::Dsee, 0xE801, "https://github.com/ridhomujizat/halo-sony-mac/blob/620d3bf7efadef85f5abcbff3029ff1f4f124164/docs/PROTOCOL.md#L47", "https://github.com/water-chika/sony-wh-ch520-controller/blob/168116b54141ed2e8a5a4a43173f16a6967785a9/README.md#L35"),
    official("WH-CH720N", Opened::Voice),
    class("WH-XB910N", Opened::Noise),
    official("WI-C100", Opened::Voice),
    official("LinkBuds Clip", Opened::Voice),
    class("LinkBuds Clip", Opened::Bands),
    class("LinkBuds Clip", Opened::Presets),
    class("LinkBuds Open", Opened::Voice),
    class("LinkBuds Open", Opened::Dsee),
];

/// The settings that can be changed on a model though no real one was seen to take the change. Words for a sentence.
#[must_use]
pub fn not_tried(model: &str) -> &'static [&'static str] {
    let official = |r: &&Rests| {
        r.model == model
            && matches!(r.on, Basis::Official { .. })
            && !TRIED.iter().any(|(m, s, _)| (*m, *s) == (model, r.setting))
    };
    match RESTS_ON.iter().find(official).map(|r| r.setting) {
        Some(Opened::Voice) => &["voice notifications"],
        Some(Opened::Noise) => &["noise control"],
        Some(Opened::Bands | Opened::Presets) => &["equalizer"],
        Some(Opened::Dsee) => &["DSEE"],
        None => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sony::models::SONY_MODELS;

    // The owner's rule of 2026-12-25 (H2): an open setting without a source fails, and so does a source that opens nothing.
    #[test]
    fn every_setting_only_some_models_take_has_its_source() {
        let mut open = Vec::new();
        for m in &SONY_MODELS {
            let c = &m.caps;
            for (setting, has) in [
                (Opened::Voice, c.voice_guidance),
                (
                    Opened::Noise,
                    c.adaptive_ambient_writes || c.dual_single_writes,
                ),
                (Opened::Bands, c.ten_band_writes),
                (Opened::Presets, !c.ten_band_preset_types.is_empty()),
                (Opened::Dsee, c.by_list && c.audio_upsampling),
            ] {
                if has {
                    open.push((m.name, setting));
                }
            }
        }
        let rows: Vec<_> = RESTS_ON.iter().map(|r| (r.model, r.setting)).collect();
        assert_eq!(rows, open);
        for r in RESTS_ON {
            assert_eq!(r.on.lacks(r.command), None, "{} {:?}", r.model, r.setting);
        }
    }

    // H2: what one real one took is evidence, but not enough for a change by itself.
    #[test]
    fn no_change_rests_on_one_real_one_alone() {
        for r in RESTS_ON {
            assert!(
                !matches!(r.on, Basis::Seen(_)),
                "{} {:?}",
                r.model,
                r.setting
            );
        }
        for (model, setting, run) in TRIED {
            let row = |r: &&Rests| r.model == *model && r.setting == *setting;
            let row = RESTS_ON.iter().find(row).unwrap();
            let run = Source::Command {
                name: "a real one",
                id: row.command,
                url: run,
                date: "2026-12-29",
            };
            assert_eq!(Basis::Seen(run).lacks(row.command), None, "{model}");
        }
    }

    #[test]
    fn what_rests_on_the_app_alone_is_said_to_be_untried() {
        assert_eq!(not_tried("WF-C510"), ["voice notifications"]);
        assert_eq!(not_tried("LinkBuds Fit"), ["noise control"]);
        assert_eq!(not_tried("LinkBuds Clip"), ["voice notifications"]);
        assert_eq!(not_tried("LinkBuds Open"), [""; 0]);
        assert_eq!(not_tried("WH-XB910N"), [""; 0]);
        assert_eq!(not_tried("WH-1000XM5"), [""; 0]);
    }
}
