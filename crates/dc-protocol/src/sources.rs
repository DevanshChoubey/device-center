//! What kind of source a link beside a command is.
//!
//! One official source is enough for a command and its values (the owner, 2026-12-25). Official is the maker's own app, its
//! data files, its documents, its published source code or its firmware, and a published reading of those that can be
//! followed: it names the app and the place in it. Every other project is an ordinary source, and then two are needed that did
//! not take it from each other. What was seen on a real device beats both: a command known to do harm, or not to work, is not sent.
//!
//! Only what is listed here counts as official. A project that says no more than "from the app" is not.

use crate::wire::{Basis, Source};

/// A published text that is official, and what it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Official {
    /// Every link that starts with this is into that text. It has the commit in it.
    pub starts: &'static str,
    /// What of the maker's it is, or is a reading of.
    pub app: &'static str,
    /// The place in it.
    pub place: &'static str,
}

const GG_KEYBOARD: &str = "https://github.com/Ven0m0/steelseriesgg-rs/blob/155729155b6bc5f9aabb0b5bbb3cad74a343d38d/docs/development/gg-keyboard-apis.md";

/// The official ones that are used.
#[rustfmt::skip]
pub static OFFICIAL: &[Official] = &[
    Official {
        starts: GG_KEYBOARD,
        app: "SteelSeries GG, SteelSeriesEngine.exe build 70d240b7",
        place: "apex_pro_tkl_2022 oled_direct_write and oled_reset_direct_write, base_apex_legacy gamesense_oled_display and disable_gamesense_oled",
    },
    Official {
        starts: "https://github.com/shDavlatbek/aulaar/blob/564ad4e8ac18fd79427c65a040eae4e947f39c29/docs/PROTOCOL.md",
        app: "AULA HUB (hub.aulacn.com)",
        place: "the module vision of its Evision SDK: its devices and commands",
    },
    Official {
        starts: "https://github.com/DenzoNL/lamzuctl/blob/d16e85ae5c76af596c123ba99b288505a99a5950/crates/lamzu-core/src/device_db.rs",
        app: "Lamzu's web app, Aurora 1.0.40",
        place: "env-models.json: the ids and limits of its 27 models",
    },
    Official {
        starts: "https://github.com/DenzoNL/lamzuctl/blob/d16e85ae5c76af596c123ba99b288505a99a5950/PROTOCOL.md",
        app: "Lamzu's web app, Aurora 1.0.40",
        place: "the class sm of index.js, with the name of the function beside each command, and index-CG8bcIP7.js",
    },
    Official {
        starts: "https://github.com/Creationsss/wl-mouse/blob/946cc06f43859a39ad2c3a40cf3b065638c9c52c/data/env-models.json",
        app: "WLmouse's web app, WL MOUSE HUB 1.0.47",
        place: "env-models.json, as it is",
    },
    Official {
        starts: "https://github.com/hschraep/open-ahub/blob/5b87d0975706feaccf63984abdac507d9b177ded/device-models.json",
        app: "Rapoo's web driver (hub.rapoo.com), AHUB_WEB, index-Cb1PF5vF.js",
        place: "its manifests with type \"mouse\": name, ids, sensor and driver class of each",
    },
    Official {
        starts: "https://github.com/nico2525nn/rapoo-control/blob/cc5972290042f0457ec0ddeaa588a6bf9368acb4/uno/RapooControl/Device/Catalog.g.cs",
        app: "RapooDevice.dll of Rapoo A HUB 1.0.19",
        place: "the device registry, and the class that DeviceFactory picks for each name",
    },
    Official {
        starts: "https://github.com/matheus-wallace/rapoo-vt7max-linux/blob/ab911c2423addb912f9880f14b36a495147e02e1/docs/PROTOCOL.md",
        app: "libRapooDevice.dylib of Rapoo A HUB 1.0.19 for macOS, and Rapoo's web driver",
        place: "MouseForNordic54 and MessageManager::getMessageList, and the ADDRESS table of VT_nrf54L",
    },
    Official {
        starts: "https://github.com/dvalfrid/rigstats/blob/0cc3106d5a1cd444bad81a3bc97079f1e0797a4f/docs/control-architecture.md",
        app: "ASUS Gear Link (gearlink.asus.com)",
        place: "its page /view/6804 for the ROG Harpe Ace Aim Lab Edition: setDPI, switchDPI, setPollingRate, setProfile, setPowerConfig and setCalibration",
    },
    Official {
        starts: "https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/docs/en/devices/huntsman-v3-analog/protocol.md",
        app: "Razer Synapse 4 and the firmware 1.03.00 of the Huntsman V3 Pro",
        place: "the module 678 (1532:02A6) of Synapse, and the handlers of class 02 in the firmware",
    },
    Official {
        starts: "https://github.com/janeblower/easyrazer/blob/695830eb6d4f6a343d3e804c9d66ab4607fc1e09/docs/en/devices/huntsman-v2-analog/protocol.md",
        app: "Razer Synapse 4 and the firmware 1.06.00 of the Huntsman V2 Analog",
        place: "the image of the maker's updater, 0x08007000 to 0x0801D043, whose profiles have the depths at +0x8E4, and the handler of a key press",
    },
    Official {
        starts: "https://github.com/Keychron/MKF/blob/09cef81f882186c3ec70c8220d3236bdf14664ca/apps/keychron/analog_matrix/",
        app: "Keychron's published MKF firmware for the Q1 HE 8K",
        place: "analog_matrix.c command handlers, analog_matrix_type.h profile layout and profile.c profile_set_traval",
    },
    Official {
        starts: "https://github.com/Keychron/qmk_firmware/blob/57e682caa0a821e6de1b589e6f983f266151ab02/keyboards/keychron/common/analog_matrix/",
        app: "the firmware that Keychron published for its keyboards with magnetic keys",
        place: "analog_matrix_rx, and the function it calls for each command",
    },
    Official {
        starts: "https://github.com/Keychron/qmk_firmware/blob/57e682caa0a821e6de1b589e6f983f266151ab02/keyboards/keychron/common/keychron_raw_hid.c",
        app: "the firmware that Keychron published for its keyboards",
        place: "kc_raw_hid_rx, the group KC_MISC_CMD_GROUP",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/keyboard-protocol/blob/518e27c777f96b905e8960cfd5da4227adeb420c/src/keychron/",
        app: "Keychron Launcher (launcher.keychron.com), main.d60cabdb24f8f1c7.js",
        place: "the command classes by getCommandVersion, and static/device/*/json/v3.json",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/keyboard-protocol/blob/518e27c777f96b905e8960cfd5da4227adeb420c/docs/mchose-support.md",
        app: "MCHOSE M HUB (www.mchose.com.cn/cizhou), main.7d734adfcc65efb81c4d.js",
        place: "the command set that it calls glw, and its pages for the travel of the keys and for the trigger",
    },
    Official {
        starts: "https://github.com/milescoviello/steelmc/blob/c3555bcfa24f039136770b75db4152e506a8bef7/apex-analog/",
        app: "the firmware 4.16.8 of the Apex Pro Gen 3 and the Apex Pro",
        place: "the handler of each command",
    },
    Official {
        starts: "https://github.com/MrMati/rival_re/blob/4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/",
        app: "the firmware of the Rival 3 Gen 2",
        place: "its command table, and the function of each command",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/rival-3-v2.ts",
        app: "SteelSeries GG 121.0.0",
        place: "apps/engine/install/deviceSpecifications/rival-3-v2.lisp",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/src/steelseries/rival-5.ts",
        app: "SteelSeries GG 121.0.0",
        place: "rival-5.lisp",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/mouse-protocol/blob/a83006e23eaefc21c0abdbcbaaff031ecf49bd90/src/steelseries/aerox-3-wireless-gen2.ts",
        app: "SteelSeries GG 121.0.0",
        place: "apps/engine/install/deviceSpecifications/aerox_3_wireless_gen2_mouse.lisp, _dongle.lisp and _shared.lisp",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/prime-mini.ts",
        app: "SteelSeries GG 121.0.0",
        place: "apps/engine/install/deviceSpecifications/prime_mini.lisp",
    },
    Official {
        starts: "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/aerox/",
        app: "the firmware 1.2.4 of the Aerox 9 Wireless and of its receiver",
        place: "the handler of each command",
    },
    Official {
        starts: "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/arctis/",
        app: "the firmware 1.1 of the transmitter of the Arctis 9",
        place: "the handler of each command",
    },
    Official {
        starts: "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/base_arctis_nova_pro_wireless.yaml",
        app: "SteelSeries' own description of the device (docs/v3-backlog.md L303 there)",
        place: "base_arctis_nova_pro_wireless.device",
    },
    Official {
        starts: "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/base_arctis_nova_elite.yaml",
        app: "SteelSeries' own description of the device (nova_pro_omni.yaml L3-L5 and docs/v3-backlog.md L404 there)",
        place: "base_arctis_nova_elite_tx.device",
    },
    // It names no file: "Raw spec" is that of the 2244 and the 2270, which it compared, and the Omni's own has no such microphone.
    Official {
        starts: "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/nova_elite.yaml",
        app: "SteelSeries' own description of the device (L3-L9 and docs/v3-backlog.md L352 there)",
        place: "the sidetone of the on-ear microphone in the description of the Nova Elite",
    },
    Official {
        starts: "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/nova_pro_omni.yaml",
        app: "SteelSeries' own description of the device (L3-L5 there)",
        place: "arctis_nova_pro_omni_tx.device",
    },
    Official {
        starts: "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/base_arctis_gamebuds_dongle.yaml",
        app: "SteelSeries' own description of the device (L1-L3 there)",
        place: "base_arctis_gamebuds_dongle.device",
    },
    Official {
        starts: "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/base_arctis_nova_4.yaml",
        app: "SteelSeries' own description of the device (docs/v3-backlog.md L421 there)",
        place: "base_arctis_nova_4_tx.device",
    },
    Official {
        starts: "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/base_arctis_pro_wireless.yaml",
        app: "SteelSeries' own description of the device (L10-L12 there)",
        place: "arctis-pro-wireless.device",
    },
    Official {
        starts: "https://github.com/mevdschee/logirgb/blob/210216ec4097dd56aa88ed3858d6c562789af846/research/drive-download.zip#",
        app: "Logitech's own papers on the features of HID++ 2.0",
        place: "the file named in the link",
    },
    Official {
        starts: "https://github.com/trulyliu/NeoBuds-Connect/blob/302ec8157adb94bc216b4658b6dc14e78fe4adae/MECHANICS.md",
        app: "Edifier's app 8.5.6",
        place: "the class and the address in classes4.dex that it names for each command",
    },
    Official {
        starts: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/android/protocol/src/main/kotlin/io/github/omegadestroyer/pairfree/protocol/edifier/EdifierModeTables.kt",
        app: "Edifier Connect 8.5.8",
        place: "ProtocolConfigurations.getANC, one case for each groupIndex",
    },
    Official {
        starts: "https://github.com/michalzembron/MCHOSE-Tray/blob/3391b566ac0699c4bb032e49ef56c2110b5a2d11/docs/PROTOCOL.md",
        app: "MCHOSE M HUB (mchose.com.cn), main-*.js",
        place: "readMap$1, setMap$1, mouseAllReadParser and mouseDiffConfig$1",
    },
    Official {
        starts: "https://github.com/Bagareal/myL7PRO/blob/3e825fd85e3e933c938569eb5e17d2cb54d16af5/PROTOCOL.md",
        app: "MCHOSE M HUB (mchose.com.cn), main-B_prkphY.js, and what it sent to an L7 Pro",
        place: "mouseDiffConfig$1, readCommand and setCommand",
    },
    Official {
        starts: "https://github.com/alexfrih/mchose-linux/blob/9d6ee2034274c0233801974e2395352674749746/PROTOCOL.md",
        app: "MCHOSE M HUB (mchose.com.cn) and its page for the G3 (/gmouse)",
        place: "purify.es-Dc-oxOSy.js: X3, Rat and the parsers; page.pretty.js: the protocol class",
    },
    Official {
        starts: "https://github.com/alexfrih/mchose-linux/blob/9d6ee2034274c0233801974e2395352674749746/src/g3.rs",
        app: "MCHOSE M HUB's page for the G3 (mchose.com.cn/gmouse)",
        place: "page.pretty.js: the protocol class; the configuration of the G3 V2",
    },
    Official {
        starts: "https://github.com/alexfrih/mchose-linux/blob/9d6ee2034274c0233801974e2395352674749746/src/v3.rs",
        app: "MCHOSE M HUB (mchose.com.cn), app-chunk.js",
        place: "the table dR",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/mchose-protocol.md",
        app: "MCHOSE M HUB (mchose.com.cn), purify.es-DfJclCKp.js, build 0cac79355",
        place: "its table of commands and its tables of models",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/mchose-a5-gen1.md",
        app: "MCHOSE's Windows program for the first A5",
        place: "xvi_models.xlsx, its table of models",
    },
    Official {
        starts: "https://github.com/Wangpinglan/mchose-linux/blob/5f5ad5fad8f74d001578ce5d9caf304d9622a266/PROTOCOL.md",
        app: "MCHOSE's Windows program A5_AX5_Pro_ProMax_Drive_Ver2066.exe",
        place: "the classes m4E88s4JvMgGlnhjWi, DevicePageViewModelV2 and HomePageViewModel, and Config/xvi_models.xlsx",
    },
    Official {
        starts: "https://github.com/brayanspagnol/OpenMHub/blob/537db3da4e83f07447b684e4cf657f83d4d18a17/app/renderer/drivers/realtek.js",
        app: "MCHOSE M HUB (mchose.com.cn)",
        place: "mouseDiffConfig, the entry of the A5 V3",
    },
    Official {
        starts: "https://github.com/qmk/qmk_firmware/blob/6edd6171afbf32db7149817868f47aadf6259ebe/quantum/via.c",
        app: "the published firmware QMK",
        place: "the handlers of id_custom_set_value and id_custom_save of each light",
    },
];

/// The baseline review of sources for mice, keyboards and gaming headsets.
const READ: &str = "2026-12-25";

/// What the maker's own thing is that `url` leads to; `None` for an ordinary source.
#[must_use]
pub fn official(url: &str) -> Option<&'static Official> {
    OFFICIAL.iter().find(|o| url.starts_with(o.starts))
}

/// What the command `id`, called `name`, rests on, by its two links: the official one when there is one.
#[must_use]
pub fn basis(id: u16, name: &'static str, urls: [&'static str; 2]) -> Basis {
    let source = |url| Source::Command {
        name,
        id,
        url,
        date: if url.starts_with(GG_KEYBOARD) {
            "2026-12-29"
        } else {
            READ
        },
    };
    let found = urls.into_iter().find_map(|u| Some((u, official(u)?)));
    match found {
        Some((url, o)) => Basis::Official {
            app: o.app,
            place: o.place,
            read_in: source(url),
        },
        None => Basis::Separate(urls.map(source)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_official_source_names_the_place_and_is_pinned() {
        for o in OFFICIAL {
            assert_eq!(official(o.starts), Some(o));
            // The rest of a link: a file, or a line in the one that is named.
            let ordinary = "https://github.com/a/b/blob/0123456/c.md";
            let basis = basis(1, "a command", [ordinary, o.starts]);
            assert!(matches!(basis, Basis::Official { .. }), "{}", o.starts);
        }
        // It says "read from the product's own app" and names no place: an ordinary source.
        let rztray = "https://github.com/Couiz/rztray/blob/6518c4db9ba1f962c842188df966b8b1fae3b4a8/docs/protocol.md";
        assert_eq!(official(rztray), None);
        let alone = basis(1, "a command", [rztray, rztray]);
        assert_eq!(
            alone.lacks(1),
            Some("two sources that are not the same project")
        );
    }
}
