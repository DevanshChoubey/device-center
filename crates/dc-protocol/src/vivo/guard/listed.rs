// The command numbers and values are facts from public readings of the maker's app and its model list,
// named on each entry. Read 2026-12-30.

//! The changes of the models of the maker's list that no project here was built for
//! ([`super::super::models::Generation::Listed`]). The maker's table (`tws_config`) says which settings
//! a model has; the command numbers are the app's. Nobody that we know of has tried these changes on the
//! model, except the noise control of the TWS 3 Pro and the iQOO TWS Air3 Pro.

use super::{AUDIO_EFFECTS, LOW_LATENCY, MAKERS_APP, NOISE_SET, WEAR_MONITOR, WriteEvidence};
use crate::wire::{Basis, Source};

/// An entry that rests on the maker's app and list.
const fn official(
    model: &'static str,
    command: u16,
    what: (&'static str, &'static str),
    place: &'static str,
    read_in: Source,
) -> WriteEvidence {
    let (payload, untried) = what;
    WriteEvidence {
        model,
        command,
        payload,
        basis: Basis::Official {
            app: MAKERS_APP,
            place,
            read_in,
        },
        untried: Some(untried),
    }
}

const fn noise(model: &'static str, place: &'static str) -> WriteEvidence {
    let what = (
        "mode 0 to 2, then the level and the kind the earbuds reported",
        "noise control",
    );
    official(model, 0x0130, what, place, NOISE_SET)
}

const fn preset(model: &'static str, place: &'static str) -> WriteEvidence {
    let what = ("the presets of the model's number in the list", "EQ preset");
    official(model, 0x0118, what, place, AUDIO_EFFECTS)
}

const fn game(model: &'static str, place: &'static str) -> WriteEvidence {
    official(model, 0x0151, ("00 or 01", "game mode"), place, LOW_LATENCY)
}

const fn wear(model: &'static str, place: &'static str) -> WriteEvidence {
    official(
        model,
        0x0103,
        ("00 or 01", "in-ear detection"),
        place,
        WEAR_MONITOR,
    )
}

/// The noise control of a model that a public project says it changed on a real pair.
const fn seen(model: &'static str, source: Source) -> WriteEvidence {
    WriteEvidence {
        model,
        command: 0x0130,
        payload: "mode 0 to 2, then the level and the kind the earbuds reported",
        basis: Basis::Seen(source),
        untried: None,
    }
}

const TWS_3_PRO: Source = Source::Command {
    name: "Universal vivo / iQOO TWS: 0x0130 payloads, verified on TWS 3 Pro",
    id: 0x0130,
    url: "https://github.com/champlus/vivo-tws-mac/blob/1069d8427affb2dd10076905cc9159f73b0f7076/README.md#L20",
    date: "2026-12-30",
};

const IQOO_AIR3_PRO: Source = Source::Command {
    name: "an app for the iQOO TWS Air3 Pro: command 304 with mode, level and a third byte",
    id: 0x0130,
    url: "https://github.com/asny374/TWS-Air3Pro-Compose/blob/094025268dc407cc34b1da4555dca4ef4cab1115/app/src/main/java/com/asny374/twsair3pro/bluetooth/GaiaClient.kt#L2023",
    date: "2026-12-30",
};

/// The evidence of every change of a listed model.
pub(super) static LISTED: &[WriteEvidence] = &[
    wear(
        "vivo TWS 1",
        "tws_config: vivo TWS 1, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L5); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    preset(
        "vivo TWS Neo",
        "tws_config: vivo TWS Neo, audio_effect 1 (CurryPods 0eaa22f DeviceModels.json L93); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    wear(
        "vivo TWS Neo",
        "tws_config: vivo TWS Neo, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L93); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "vivo TWS 2",
        "tws_config: vivo TWS 2, noise_reduction 1 (CurryPods 0eaa22f DeviceModels.json L195); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "vivo TWS 2",
        "tws_config: vivo TWS 2, audio_effect 1 (CurryPods 0eaa22f DeviceModels.json L195); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    wear(
        "vivo TWS 2",
        "tws_config: vivo TWS 2, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L195); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    preset(
        "vivo TWS 2e",
        "tws_config: vivo TWS 2e, audio_effect 1 (CurryPods 0eaa22f DeviceModels.json L297); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    preset(
        "vivo TWS Air",
        "tws_config: vivo TWS Air, audio_effect 1 (CurryPods 0eaa22f DeviceModels.json L399); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    preset(
        "vivo TWS A1",
        "tws_config: vivo TWS A1, audio_effect 3 (CurryPods 0eaa22f DeviceModels.json L447); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    noise(
        "vivo TWS 3",
        "tws_config: vivo TWS 3, noise_reduction 2 (CurryPods 0eaa22f DeviceModels.json L591); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "vivo TWS 3",
        "tws_config: vivo TWS 3, audio_effect 1 (CurryPods 0eaa22f DeviceModels.json L591); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    wear(
        "vivo TWS 3",
        "tws_config: vivo TWS 3, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L591); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    preset(
        "iQOO TWS Air",
        "tws_config: iQOO TWS Air, audio_effect 2 (CurryPods 0eaa22f DeviceModels.json L683); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    seen("vivo TWS 3 Pro", TWS_3_PRO),
    preset(
        "vivo TWS 3 Pro",
        "tws_config: vivo TWS 3 Pro, audio_effect 1 (CurryPods 0eaa22f DeviceModels.json L779); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    wear(
        "vivo TWS 3 Pro",
        "tws_config: vivo TWS 3 Pro, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L779); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "vivo TWS Air Pro",
        "tws_config: vivo TWS Air Pro, noise_reduction 4 (CurryPods 0eaa22f DeviceModels.json L873); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "vivo TWS Air Pro",
        "tws_config: vivo TWS Air Pro, audio_effect 1 (CurryPods 0eaa22f DeviceModels.json L873); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    wear(
        "vivo TWS Air Pro",
        "tws_config: vivo TWS Air Pro, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L873); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "vivo TWS A1 Pro",
        "tws_config: vivo TWS A1 Pro, noise_reduction 4 (CurryPods 0eaa22f DeviceModels.json L969); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "vivo TWS A1 Pro",
        "tws_config: vivo TWS A1 Pro, audio_effect 3 (CurryPods 0eaa22f DeviceModels.json L969); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    wear(
        "vivo TWS A1 Pro",
        "tws_config: vivo TWS A1 Pro, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L969); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "iQOO TWS Air Pro",
        "tws_config: iQOO TWS Air Pro, noise_reduction 4 (CurryPods 0eaa22f DeviceModels.json L1065); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "iQOO TWS Air Pro",
        "tws_config: iQOO TWS Air Pro, audio_effect 2 (CurryPods 0eaa22f DeviceModels.json L1065); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    wear(
        "iQOO TWS Air Pro",
        "tws_config: iQOO TWS Air Pro, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L1065); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "vivo TWS X1",
        "tws_config: vivo TWS X1, noise_reduction 2 (CurryPods 0eaa22f DeviceModels.json L1161); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "vivo TWS X1",
        "tws_config: vivo TWS X1, audio_effect 3 (CurryPods 0eaa22f DeviceModels.json L1161); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    wear(
        "vivo TWS X1",
        "tws_config: vivo TWS X1, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L1161); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "iQOO TWS 1",
        "tws_config: iQOO TWS 1, noise_reduction 2 (CurryPods 0eaa22f DeviceModels.json L1253); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "iQOO TWS 1",
        "tws_config: iQOO TWS 1, audio_effect 2 (CurryPods 0eaa22f DeviceModels.json L1253); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    wear(
        "iQOO TWS 1",
        "tws_config: iQOO TWS 1, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L1253); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    preset(
        "vivo TWS Air2",
        "tws_config: vivo TWS Air2, audio_effect 4 (CurryPods 0eaa22f DeviceModels.json L1384); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    preset(
        "vivo TWS A2",
        "tws_config: vivo TWS A2, audio_effect 6 (CurryPods 0eaa22f DeviceModels.json L1456); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    preset(
        "iQOO TWS Air2",
        "tws_config: iQOO TWS Air2, audio_effect 5 (CurryPods 0eaa22f DeviceModels.json L1492); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    noise(
        "iQOO TWS 1e",
        "tws_config: iQOO TWS 1e, noise_reduction 4 (CurryPods 0eaa22f DeviceModels.json L1632); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "iQOO TWS 1e",
        "tws_config: iQOO TWS 1e, audio_effect 5 (CurryPods 0eaa22f DeviceModels.json L1632); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    wear(
        "iQOO TWS 1e",
        "tws_config: iQOO TWS 1e, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L1632); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "iQOO TWS 2",
        "tws_config: iQOO TWS 2, noise_reduction 5 (CurryPods 0eaa22f DeviceModels.json L1770); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "iQOO TWS 2",
        "tws_config: iQOO TWS 2, audio_effect 5 (CurryPods 0eaa22f DeviceModels.json L1770); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "iQOO TWS 2",
        "tws_config: iQOO TWS 2, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L1770); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    wear(
        "iQOO TWS 2",
        "tws_config: iQOO TWS 2, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L1770); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "vivo TWS 4 Hi-Fi",
        "tws_config: vivo TWS 4 Hi-Fi, noise_reduction 5 (CurryPods 0eaa22f DeviceModels.json L1840); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "vivo TWS 4 Hi-Fi",
        "tws_config: vivo TWS 4 Hi-Fi, audio_effect 4 (CurryPods 0eaa22f DeviceModels.json L1840); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "vivo TWS 4 Hi-Fi",
        "tws_config: vivo TWS 4 Hi-Fi, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L1840); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    wear(
        "vivo TWS 4 Hi-Fi",
        "tws_config: vivo TWS 4 Hi-Fi, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L1840); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    preset(
        "vivo TWS 3i",
        "tws_config: vivo TWS 3i, audio_effect 4 (CurryPods 0eaa22f DeviceModels.json L1910); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    preset(
        "iQOO TWS 1i",
        "tws_config: iQOO TWS 1i, audio_effect 5 (CurryPods 0eaa22f DeviceModels.json L1966); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    preset(
        "vivo TWS A3",
        "tws_config: vivo TWS A3, audio_effect 6 (CurryPods 0eaa22f DeviceModels.json L2022); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    preset(
        "vivo TWS 3i (Long Battery)",
        "tws_config: vivo TWS 3i 长续航, audio_effect 4 (CurryPods 0eaa22f DeviceModels.json L2050); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    preset(
        "vivo TWS Air3",
        "tws_config: vivo TWS Air3, audio_effect 4 (CurryPods 0eaa22f DeviceModels.json L2106); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "vivo TWS Air3",
        "tws_config: vivo TWS Air3, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2106); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    preset(
        "iQOO TWS Air3",
        "tws_config: iQOO TWS Air3, audio_effect 5 (CurryPods 0eaa22f DeviceModels.json L2193); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "iQOO TWS Air3",
        "tws_config: iQOO TWS Air3, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2193); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    preset(
        "vivo TWS A4",
        "tws_config: vivo TWS A4, audio_effect 6 (CurryPods 0eaa22f DeviceModels.json L2251); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "vivo TWS A4",
        "tws_config: vivo TWS A4, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2251); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    seen("iQOO TWS Air3 Pro", IQOO_AIR3_PRO),
    preset(
        "iQOO TWS Air3 Pro",
        "tws_config: iQOO TWS Air3 Pro, audio_effect 5 (CurryPods 0eaa22f DeviceModels.json L2370); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "iQOO TWS Air3 Pro",
        "tws_config: iQOO TWS Air3 Pro, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2370); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    wear(
        "iQOO TWS Air3 Pro",
        "tws_config: iQOO TWS Air3 Pro, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L2370); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "vivo TWS Air3 Pro (Long Battery)",
        "tws_config: vivo TWS Air3 Pro 长续航, noise_reduction 6 (CurryPods 0eaa22f DeviceModels.json L2430); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "vivo TWS Air3 Pro (Long Battery)",
        "tws_config: vivo TWS Air3 Pro 长续航, audio_effect 4 (CurryPods 0eaa22f DeviceModels.json L2430); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "vivo TWS Air3 Pro (Long Battery)",
        "tws_config: vivo TWS Air3 Pro 长续航, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2430); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    wear(
        "vivo TWS Air3 Pro (Long Battery)",
        "tws_config: vivo TWS Air3 Pro 长续航, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L2430); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "iQOO TWS 5",
        "tws_config: iQOO TWS 5, noise_reduction 5 (CurryPods 0eaa22f DeviceModels.json L2715); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "iQOO TWS 5",
        "tws_config: iQOO TWS 5, audio_effect 13 (CurryPods 0eaa22f DeviceModels.json L2715); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "iQOO TWS 5",
        "tws_config: iQOO TWS 5, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2715); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    wear(
        "iQOO TWS 5",
        "tws_config: iQOO TWS 5, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L2715); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    preset(
        "vivo TWS 5i",
        "tws_config: vivo TWS 5i, audio_effect 4 (CurryPods 0eaa22f DeviceModels.json L2793); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "vivo TWS 5i",
        "tws_config: vivo TWS 5i, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2793); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    preset(
        "vivo TWS A5",
        "tws_config: vivo TWS A5, audio_effect 6 (CurryPods 0eaa22f DeviceModels.json L2889); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "vivo TWS A5",
        "tws_config: vivo TWS A5, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2889); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    preset(
        "iQOO TWS 5i",
        "tws_config: iQOO TWS 5i, audio_effect 5 (CurryPods 0eaa22f DeviceModels.json L2922); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "iQOO TWS 5i",
        "tws_config: iQOO TWS 5i, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2922); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    noise(
        "iQOO TWS 5e",
        "tws_config: iQOO TWS 5e, noise_reduction 4 (CurryPods 0eaa22f DeviceModels.json L2986); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "iQOO TWS 5e",
        "tws_config: iQOO TWS 5e, audio_effect 5 (CurryPods 0eaa22f DeviceModels.json L2986); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "iQOO TWS 5e",
        "tws_config: iQOO TWS 5e, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2986); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    wear(
        "iQOO TWS 5e",
        "tws_config: iQOO TWS 5e, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L2986); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "vivo TWS 5e",
        "tws_config: vivo TWS 5e, noise_reduction 2 (CurryPods 0eaa22f DeviceModels.json L3020); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "vivo TWS 5e",
        "tws_config: vivo TWS 5e, audio_effect 12 (CurryPods 0eaa22f DeviceModels.json L3020); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "vivo TWS 5e",
        "tws_config: vivo TWS 5e, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L3020); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    wear(
        "vivo TWS 5e",
        "tws_config: vivo TWS 5e, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L3020); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "vivo TWS 5 Pro",
        "tws_config: vivo TWS 5 Pro, noise_reduction 9 (CurryPods 0eaa22f DeviceModels.json L3125); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "vivo TWS 5 Pro",
        "tws_config: vivo TWS 5 Pro, audio_effect 28 (CurryPods 0eaa22f DeviceModels.json L3125); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "vivo TWS 5 Pro",
        "tws_config: vivo TWS 5 Pro, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L3125); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    wear(
        "vivo TWS 5 Pro",
        "tws_config: vivo TWS 5 Pro, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L3125); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "vivo Headphones",
        "tws_config: vivo Headphones, noise_reduction 5 (CurryPods 0eaa22f DeviceModels.json L3203); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "vivo Headphones",
        "tws_config: vivo Headphones, audio_effect 12 (CurryPods 0eaa22f DeviceModels.json L3203); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "vivo Headphones",
        "tws_config: vivo Headphones, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L3203); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    wear(
        "vivo Headphones",
        "tws_config: vivo Headphones, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L3203); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
    noise(
        "iQOO Headphones",
        "tws_config: iQOO Headphones, noise_reduction 5 (CurryPods 0eaa22f DeviceModels.json L3319); HomePresenter.g: set_noise_mode, 304",
    ),
    preset(
        "iQOO Headphones",
        "tws_config: iQOO Headphones, audio_effect 13 (CurryPods 0eaa22f DeviceModels.json L3319); EarbudSettingsFetcher: set_audio_effect is 280",
    ),
    game(
        "iQOO Headphones",
        "tws_config: iQOO Headphones, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L3319); EarbudSettingsFetcher: set_low_latency_gaming is 337",
    ),
    wear(
        "iQOO Headphones",
        "tws_config: iQOO Headphones, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L3319); EarbudSettingsFetcher: set_wear_monitor is 259",
    ),
];
