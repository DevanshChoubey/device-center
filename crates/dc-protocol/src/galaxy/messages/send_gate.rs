// derived-upstream: BudsLink deviceConfigs/*.js `features` and `touchOptions`, galaxyBudsSocket.js
// (set* encoders), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, compared with PairFree
// (`sources/PairFree`, commit 46e760b: `data/samsung/devices.json`, `docs/samsung/PROTOCOL.md`).
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Where the sources disagree about a model, a setting is refused, not guessed.
//!
//! BudsLink's capability table (`models.rs`) is one source. The rows of PairFree's
//! `data/samsung/devices.json` hold GalaxyBudsClient's feature list and highest ambient step for
//! every model, and PairFree's `docs/samsung/PROTOCOL.md` records where Samsung's own apps write
//! a setting differently. Each [`Disputes`] flag below is a place where those do not agree for a
//! model; the request then fails with [`MessageError::NotPorted`] (not `NotOnModel`: one source
//! says the model has the setting) and nothing reaches the earbuds. The disagreements are
//! listed per flag.
//!
//! Since 2026-12-25 two separate sources that agree on the number, the bytes and the model are enough, without one from real
//! earbuds (the owner's rule for earbuds). What no real one of a model was seen to take is in [`not_tried`], and the front
//! ends say so.
//!
//! The Galaxy Buds Pro has no flag. Low latency is not a BudsLink feature, see [`Disputes::low_latency`].
//!
//! [`disputes`] matches every [`GalaxyModelId`] without a wildcard arm, so a new model does not
//! compile until it is looked at here.
//!
//! The adaptive mode, the noise cycle layouts and the noise cycle byte order were read again on
//! 2026-12-21 in BudsLink a7fce99, GalaxyBudsClient 9896f5e and PairFree 0ebba78, and on 2026-12-25 with real earbuds'
//! read-backs: `docs/galaxy-id-audit.md` ("Adaptive and the noise cycle").

use super::MessageError;
use super::values::NoiseControl;
use crate::galaxy::models::{GalaxyModel, GalaxyModelId};
use crate::wire::{Basis, Source};

/// Why the custom ambient sound is only shown where [`Disputes::custom_ambient_longer`] is set.
const CUSTOM_AMBIENT_ONLY_SHOWN: &str = "changing this could change another setting of these earbuds as well, so \
    Device Center only shows it";

/// Which settings the sources disagree on for one model. `false` means "no disagreement found",
/// not "verified": the request still goes through the model's capability gate.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per refused setting; this is a table"
)]
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Disputes {
    /// Ambient level (0x84), see [`Disputes::ambient_level`].
    ambient_level: bool,
    /// Noise cancelling level (0x83), see [`Disputes::anc_level`].
    anc_level: bool,
    /// Voice detection (0x7A, 0x7B).
    voice_detect: bool,
    /// Noise control with one earbud (0x6F).
    one_earbud: bool,
    /// Sidetone (0x8B).
    sidetone: bool,
    /// Double tap for volume (0x95).
    double_tap: bool,
    /// Custom ambient sound (0x82).
    custom_ambient: bool,
    /// Custom ambient sound (0x82) has more bytes than the four we write, or nobody showed that it has only four, see
    /// [`Disputes::custom_ambient`].
    custom_ambient_longer: bool,
    /// Touch and hold options (0x92).
    touch: bool,
    /// The touch-and-hold noise cycle (0x79) is a newer layout than the one we encode.
    cycle_layout: bool,
    /// Every mode of the mode byte (0x78): the maker's app does not offer them on the model.
    noise_modes: bool,
    /// The ambient sound mode of the mode byte (0x78).
    ambient_mode: bool,
    /// The adaptive mode of the mode byte (0x78).
    adaptive_mode: bool,
    /// Low latency (0x85), see [`Disputes::low_latency`].
    low_latency: bool,
}

/// The disagreements for one model.
pub(super) fn disputes(id: GalaxyModelId) -> Disputes {
    let none = Disputes::default();
    match id {
        // The Buds and Buds+: ambient level 4 (BudsLink GalaxyBuds.js:13, PairFree
        // devices.json:24) and 2 on the Buds+ (GalaxyBudsPlus.js:15, devices.json:65) agree.
        // The Buds Pro: low latency has no flag since 2026-12-25. Gadgetbridge a0948ee writes 0x85 with 1 or 0 for it
        // (`GalaxyBudsProtocol.java` L96, L416-L419; `devicesettings_galaxy_buds_pro.xml` L233), and Samsung's own app
        // (`atticmgr`) has the switch (PairFree 629c134, `docs/samsung/PROTOCOL.md`, "Gaming mode"). GalaxyBudsClient does not
        // list it for the model and says nothing against it.
        GalaxyModelId::Buds | GalaxyModelId::BudsPlus | GalaxyModelId::BudsPro => none,
        // BudsLink has no ambient volume; GalaxyBudsClient lists the feature (highest step 0).
        GalaxyModelId::BudsLive => Disputes {
            ambient_level: true,
            ..none
        },
        GalaxyModelId::Buds2 => Disputes {
            // The ambient level has no flag since 2026-12-21: a real one acknowledges 0, 1 and 2
            // (galaxy/captures/buds2_ambient_level.txt), GalaxyBudsClient's highest step.
            // PairFree PROTOCOL.md:405: Samsung's app lists the one-earbud switch for revisions
            // 3 and 4 only; BudsLink and GalaxyBudsClient have it from 3 on.
            one_earbud: true,
            // MacBuds f0df28a (`docs/PROTOCOL.md`, 4.0) saw no answer to the four bytes on a real one.
            custom_ambient_longer: true,
            ..none
        },
        GalaxyModelId::Buds2Pro | GalaxyModelId::Buds3Pro => Disputes {
            // The Buds2 Pro.
            // The ambient level has no flag since 2026-12-24: 0 to 2, GalaxyBudsClient's highest step, and
            // furkanisikay/BudsSwitch (4e6f679, `docs/PROTOCOL.md` L122) saw a real one take it. The 3 a real state holds
            // (derived-private: PN-SAM-2) is the step of the extra high volume (0x96, a setting of its own): read as out of range, never sent.
            // Six bytes, the last two kept as they were, on a real one: BudsSwitch `docs/PROTOCOL.md` L128, L144-146.
            // The Buds3 Pro.
            // Neither level has a flag since 2026-12-24. Samsung's own plugin has 0 to 4 for both (shu-vro/openbuds 80cc97a,
            // `re/vendors/samsung/PROTOCOL.md` L183-184), as BudsLink, and linziyou0601/galaxy-buds-mac-control (f1ec18f,
            // `README.md` L71) has the five steps of both verified on a real one. GalaxyBudsClient's table has 2 and none.
            // The adaptive mode has no flag since 2026-12-21: BudsLink and
            // jcarmog/galaxybook-settings (277defa, `PLAN.md:81`: acknowledged by a real Buds3 Pro)
            // both write 3, and GalaxyBudsClient, which does not list it, is the source of neither.
            // See `docs/galaxy-id-audit.md`, "Adaptive, mode 3 of 0x78".
            // Six bytes in Samsung's plugin, and the fourth is the conversation boost: shu-vro/openbuds 80cc97a,
            // `re/vendors/samsung/PROTOCOL.md` L185.
            custom_ambient_longer: true,
            // Since 2026-12-26, the Buds3 Pro: Samsung's own plugin sends `on` alone (openbuds, the same file, L186), and
            // ZASAonSK/Pinna (9c74af4, `Sources/Protocol/BudsModel.swift` L64, L118: tried on a real one) `00 00 on`.
            one_earbud: matches!(id, GalaxyModelId::Buds3Pro),
            ..none
        },
        GalaxyModelId::BudsFe => Disputes {
            // BudsLink: no level adjustment; GalaxyBudsClient: feature.
            anc_level: true,
            // BudsLink: no double tap volume; GalaxyBudsClient: feature.
            double_tap: true,
            // Only GalaxyBudsClient and BudsLink, for every model alike; no real one on record.
            custom_ambient_longer: true,
            // Since 2026-12-26, for as long as the model has an entry with its source.
            low_latency: !LOW_LATENCY_BASIS.iter().any(|(model, _)| *model == id),
            ..none
        },
        GalaxyModelId::Buds3 => Disputes {
            // BudsLink lacks ambient volume, sidetone, one-earbud and custom ambient sound, and
            // the ambient mode; GalaxyBudsClient lists all of them.
            ambient_level: true,
            sidetone: true,
            one_earbud: true,
            custom_ambient: true,
            ambient_mode: true,
            // PairFree PROTOCOL.md:188-193: the Buds3 and later use a newer cycle layout; BudsLink
            // encodes the legacy one for this model.
            cycle_layout: true,
            // PairFree PROTOCOL.md:441: Samsung's app sends four bytes; BudsLink two.
            touch: true,
            // BudsLink: no adaptive mode on the Buds3; derived-private: PN-SAM-3 offers
            // it from the Buds3 on, unverified.
            adaptive_mode: true,
            ..none
        },
        GalaxyModelId::Buds3Fe => Disputes {
            // BudsLink: ambient volume up to 4; GalaxyBudsClient: not listed, highest step 2.
            ambient_level: true,
            // BudsLink: levels 0 to 4; PairFree PROTOCOL.md:207: two levels, 1 high and 0 low.
            anc_level: true,
            // BudsLink: voice detection; GalaxyBudsClient: not listed.
            voice_detect: true,
            // BudsLink: custom ambient sound commented out; GalaxyBudsClient: listed.
            custom_ambient: true,
            // PairFree PROTOCOL.md:441: Samsung's app sends four bytes; BudsLink two.
            touch: true,
            // BudsLink lists adaptive (GalaxyBuds3Fe.js:9); GalaxyBudsClient does not
            // (Buds3FeDeviceSpec.cs, 9896f5e), and no recording of this model exists.
            adaptive_mode: true,
            ..none
        },
        GalaxyModelId::BudsCore => Disputes {
            // BudsLink: no level adjustment; GalaxyBudsClient: feature.
            anc_level: true,
            // Six bytes, no answer to them seen: buds-studio a0ef0a2, `docs/PROTOCOLO.md`, table 12.2.
            custom_ambient_longer: true,
            // Low latency has no flag since 2026-12-24: Samsung's app (`pianomgr`) has the switch (PairFree
            // PROTOCOL.md:421-422), and a real one acknowledged it (Mr-L3gne/buds-studio a0ef0a2, `docs/PROTOCOLO.md` L489,
            // `docs/FUNCIONALIDADES.md` L38). GalaxyBudsClient's BudsCoreDeviceSpec.cs does not list it.
            ..none
        },
        GalaxyModelId::Buds4 => Disputes {
            // BudsLink: no ambient volume and no custom ambient sound; GalaxyBudsClient lists both;
            // PairFree PROTOCOL.md:358-360: Samsung's plugin lists neither.
            ambient_level: true,
            custom_ambient: true,
            // BudsLink: double tap volume (GalaxyBuds4.js:18, a7fce99); GalaxyBudsClient: not listed,
            // because the firmware R540XXU0AZK2 has no handler for 0x95 (Buds4DeviceSpec.cs,
            // Buds4Pro/DeviceSpecTests.cs:12-18, 9896f5e). It listed it at 754b6fd, which is what
            // PairFree's devices.json:686 still holds (0ebba78).
            double_tap: true,
            // PairFree PROTOCOL.md:308-311: the Buds4 family has other option codes (volume is 6,
            // not 3) and two more bytes.
            touch: true,
            // The cycle and the adaptive mode have no flag: see `writes_new_cycle`, and
            // GalaxyBudsClient (Buds4DeviceSpec.cs:19) and BudsLink (GalaxyBuds4.js:9) both offer
            // adaptive.
            // GalaxyBudsClient lists `AdjustSoundSync` (Buds4DeviceSpec.cs); PairFree read
            // Samsung's plugin for this family and names no such switch or write.
            low_latency: true,
            ..none
        },
        // Samsung's own app is the only source, and its list of the model decides (`models.rs`). It does not say whether a side has
        // its own cycle, and the two-byte touch and hold is not this family's. It shows no noise control card for this model
        // (PairFree 67877f4, `data/samsung/devices.json` L1047), and nobody gives the number of its noise cancelling levels
        // (L1028 names the setting alone): both are only shown. The highest ambient level is in the model's own entry (L1044).
        GalaxyModelId::T1 => Disputes {
            noise_modes: true,
            anc_level: true,
            cycle_layout: true,
            touch: true,
            ..none
        },
        GalaxyModelId::Buds4Pro => Disputes {
            // The noise cancelling level has no flag since 2026-12-21: BudsLink's 0 to 4 is what a
            // real Buds4 Pro acknowledges (galaxy/captures/buds4_pro_anc_level.txt).
            // BudsLink: double tap volume; GalaxyBudsClient: not listed.
            double_tap: true,
            // PairFree PROTOCOL.md:304-306: six bytes and no tone; BudsLink four with a tone.
            custom_ambient: true,
            touch: true,
            // GalaxyBudsClient lists `AdjustSoundSync` (Buds4ProDeviceSpec.cs); PairFree read
            // Samsung's plugin for this family and names no such switch or write.
            low_latency: true,
            ..none
        },
    }
}

/// Whether the model takes the touch-and-hold noise cycle (0x79) in the newer layout, two bytes,
/// each a side's [`super::values::CycleSet::new_bits`].
///
/// The Buds4 and Buds4 Pro: GalaxyBudsClient writes it so for both
/// (`TouchAndHoldNoiseControlsEncoder.cs:16-22`, 9896f5e) and PairFree read the same two bytes in
/// Samsung's own plugin for the Buds4 family (`PROTOCOL.md:302-303`, 0ebba78), which is
/// independent of GalaxyBudsClient. BudsLink agrees for the Buds4 Pro (`setNcCycle`, a7fce99); its
/// Buds4 config lacks the flag for it and would send the legacy form.
///
/// The Buds3 Pro since 2026-12-25: GalaxyBudsClient, whose encoder left the ambient bit out for it until then, writes the
/// same two bytes now (`TouchAndHoldNoiseControlsEncoder.cs` L18-L24, b5906c4), and Samsung's own app for that model has the
/// same bits (shu-vro/openbuds 80cc97a, `re/vendors/samsung/PROTOCOL.md` L187, L244). Two recorded states hold them too.
///
/// Not the Buds3 and Buds3 FE: only GalaxyBudsClient writes it for them. The Buds3 has two modes, so there is nothing to
/// choose on it.
pub(super) fn writes_new_cycle(id: GalaxyModelId) -> bool {
    match id {
        GalaxyModelId::Buds3Pro | GalaxyModelId::Buds4 | GalaxyModelId::Buds4Pro => true,
        GalaxyModelId::Buds
        | GalaxyModelId::BudsPlus
        | GalaxyModelId::BudsLive
        | GalaxyModelId::BudsPro
        | GalaxyModelId::Buds2
        | GalaxyModelId::Buds2Pro
        | GalaxyModelId::BudsFe
        | GalaxyModelId::Buds3
        | GalaxyModelId::Buds3Fe
        | GalaxyModelId::BudsCore
        | GalaxyModelId::T1 => false,
    }
}

/// What the equalizer preset rests on for the four models where nobody is known to have tried it: the number 0x86, one
/// byte, 0 off, 1 bass boost, 2 soft, 3 dynamic, 4 clear, 5 treble boost. Each line opened again on 2026-12-25.
///
/// No public reading of Samsung's app gives this command with its values for one of the first three, so each has two
/// projects. That the projects of the Buds Live and Buds+ worked without each other is **not proven**
/// (`docs/galaxy-id-audit.md`, "0x86"). None of them is `BudsLink`, whose number for it, 0x56, is Samsung's RF test command.
pub(super) const EQUALIZER_BASIS: [(GalaxyModelId, Basis); 4] = [
    // Written for this model alone (`requests.py` L23-L24; the six values `device.py` L11-L17, the acknowledgement it
    // waits for L122-L131), and Gadgetbridge's one byte (L436-L437) with the list of this model's page
    // (`devicesettings_galaxy_buds_pro.xml` L120-L123, `arrays.xml` L3267-L3274).
    (
        GalaxyModelId::BudsPro,
        Basis::Separate([
            equalizer_at(
                "set_equalizer_type",
                "https://github.com/tommie/pygalaxybuds/blob/2ba710a4d1619b0fb60add9d72b2322e14f32a41/src/galaxybuds/galaxybudspro/requests.py#L23",
            ),
            equalizer_at("set_equalizer", GADGETBRIDGE_EQUALIZER),
        ]),
    ),
    // The same byte (this model has the same framing, L544), the list on its own page
    // (`devicesettings_galaxy_buds_live.xml` L14-L15); and the crate below, whose program is named after the Buds
    // Live and lists it first (JojiiOfficial/LiveBudsCli 37f27b5, `README.md` L8, L26).
    (
        GalaxyModelId::BudsLive,
        Basis::Separate([
            equalizer_at("set_equalizer", GADGETBRIDGE_EQUALIZER),
            equalizer_at("EQUALIZER", GALAXY_BUDS_RS_EQUALIZER),
        ]),
    ),
    // The crate reads the preset of this model at byte 11 (`extended_status_updated.rs` L103) and writes 0 to 5
    // (`simple.rs` L47-L49, `bud_property.rs` L158-L168); GalaxyBudsClient writes the same byte
    // (`SetEqualizerEncoder.cs` L22, L33, where it names the model).
    (
        GalaxyModelId::BudsPlus,
        Basis::Separate([
            equalizer_at("EQUALIZER", GALAXY_BUDS_RS_EQUALIZER),
            equalizer_at(
                "EQUALIZER = 134",
                "https://github.com/timschneeb/GalaxyBudsClient/blob/b5906c4f0346f74a0c8ba65056c89c5225ae1d62/GalaxyBudsClient/Message/SppMessageEnums.cs#L164",
            ),
        ]),
    ),
    // The T1: Samsung's own app, which covers it with the Buds4 family (PairFree L271-L285).
    (
        GalaxyModelId::T1,
        Basis::Official {
            app: "Samsung's Galaxy Buds app (`budsunitemgr` 9.0.10)",
            place: "the equalizer of the Buds4 family and the T1: Balanced 0, then the five presets",
            read_in: equalizer_at(
                "134, the equalizer",
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/samsung/PROTOCOL.md#L330",
            ),
        },
    ),
];

/// What low latency rests on for the models it was opened on since 2026-12-25, Samsung's own app: message 133 with 1 or 0, kept by the
/// earbuds and reported in their state. `GalaxyBudsClient` does not list it for the model and says nothing against it.
pub(super) const LOW_LATENCY_BASIS: [(GalaxyModelId, Basis); 2] = [
    (
        GalaxyModelId::BudsFe,
        gaming_mode(
            "Samsung's Buds FE app (`pearlmgr`)",
            "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/docs/samsung/PROTOCOL.md#L412",
        ),
    ),
    // Gadgetbridge writes it for this one too (a0948ee, `GalaxyBudsProtocol.java` L96, L416-L419).
    (
        GalaxyModelId::BudsPro,
        gaming_mode(
            "Samsung's Buds Pro app (`atticmgr`)",
            "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/docs/samsung/PROTOCOL.md#L421",
        ),
    ),
];

const fn gaming_mode(app: &'static str, url: &'static str) -> Basis {
    Basis::Official {
        app,
        place: "the Gaming mode switch of its Labs screen; `GameModeManager`",
        read_in: Source::Command {
            name: "message 133 with 1 or 0",
            id: 0x85,
            url,
            date: "2026-12-26",
        },
    }
}

/// What the noise cycle opened on 2026-12-25 rests on: `79`, each side as anc, ambient and off, or the newer two bytes on the
/// Buds3 Pro. Real earbuds took it on the Buds2, Buds2 Pro and Buds Core; the last row's second source reads Samsung's app.
pub const CYCLE_BASIS: [(GalaxyModelId, Basis); 5] = [
    (
        GalaxyModelId::BudsPro,
        cycle(
            "https://github.com/Freeyourgadget/Gadgetbridge/blob/a0948ee1cbc2a870f91d313f8e37df5f524465f7/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/galaxy_buds/GalaxyBudsProtocol.java#L526",
        ),
    ),
    (
        GalaxyModelId::Buds2,
        cycle(
            "https://github.com/memoliertorerr/MacBuds/blob/f0df28ad8eee02c4594a80fe1f6bc12c1fec6a29/docs/PROTOCOL.md#L461",
        ),
    ),
    (
        GalaxyModelId::Buds2Pro,
        cycle(
            "https://github.com/furkanisikay/BudsSwitch/blob/4e6f679ef82f657dde0de072bab57f4639e6a72d/docs/PROTOCOL.md#L146",
        ),
    ),
    (
        GalaxyModelId::BudsCore,
        cycle(
            "https://github.com/Mr-L3gne/buds-studio/blob/a0ef0a265663c2ecdeba3f529a808fc1dc22f0b5/docs/PROTOCOLO.md#L252",
        ),
    ),
    (
        GalaxyModelId::Buds3Pro,
        cycle(
            "https://github.com/shu-vro/openbuds/blob/80cc97af8febb0d73048a14ad3e4fbb48b4e708e/re/vendors/samsung/PROTOCOL.md#L187",
        ),
    ),
];

const fn cycle(other: &'static str) -> Basis {
    const fn source(name: &'static str, url: &'static str) -> Source {
        Source::Command {
            name,
            id: 0x79,
            url,
            date: "2026-12-25",
        }
    }
    Basis::Separate([
        source(
            "TouchAndHoldNoiseControlsEncoder",
            "https://github.com/timschneeb/GalaxyBudsClient/blob/b5906c4f0346f74a0c8ba65056c89c5225ae1d62/GalaxyBudsClient/Message/Encoder/TouchAndHoldNoiseControlsEncoder.cs#L18",
        ),
        source("the noise cycle", other),
    ])
}

const GADGETBRIDGE_EQUALIZER: &str = "https://github.com/Freeyourgadget/Gadgetbridge/blob/a0948ee1cbc2a870f91d313f8e37df5f524465f7/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/galaxy_buds/GalaxyBudsProtocol.java#L80";

const GALAXY_BUDS_RS_EQUALIZER: &str = "https://github.com/JojiiOfficial/GalaxyBuds-rs/blob/e9e6492ee08dadf6e4f2afeda4b16d80ce3a5c71/src/message/ids.rs#L7";

/// A project that sends the equalizer as 0x86.
const fn equalizer_at(name: &'static str, url: &'static str) -> Source {
    Source::Command {
        name,
        id: 0x86,
        url,
        date: "2026-12-25",
    }
}

/// Whether the equalizer preset (0x86, one byte: 0 off, else the preset number plus one) may be sent
/// to a model.
///
/// It is sent only where a source other than GalaxyBudsClient's encoder has it for the model, with the same number, one
/// byte and the same values. BudsLink cannot be that source (its id, 0x56, is the RF test command). `docs/galaxy-id-audit.md`, "0x86", has every source, how
/// independent it is, and the capture that would settle each refused model.
///
/// # Errors
/// [`MessageError::Disabled`] on a model with no such source.
// derived-doc: GalaxyBudsClient `Encoder/SetEqualizerEncoder.cs:17-36` and `SppMessageEnums.cs:164`,
// commit 9896f5eac3bee0a45e4e29f1fceb265dce0935f7, for every model here; the second source is named
// per model. All read 2026-12-21.
pub(super) fn equalizer(id: GalaxyModelId) -> Result<(), MessageError> {
    match id {
        // Buds2, Buds4 Pro. observed: galaxy/captures/buds2_equalizer.txt, buds4_pro_equalizer.txt:
        // all six values, each acknowledged with its number.
        //
        // Buds2 Pro. derived-doc: Gadgetbridge commit 84e452bd6b8dc8b313b51fcfe1f5111db4863a48
        // (0x86, one byte, 0 to 5), whose author lists the equalizer as working on his Buds2 Pro and
        // keeps a separate list of what he did not test.
        //
        // Buds3 Pro. derived-doc: two owners' reports of a real one acknowledging the write:
        // akafrmn/omarchy-galaxy-buds-pro pull request 6 (code
        // 16c86a0f3d667bd66cc242a5f57c75d2b1d1505a, `bin/galaxy-buds:48`, `:92`) and
        // jcarmog/galaxybook-settings `PLAN.md` (277defa475e134eb60904e8b74f4d7c108158b3d).
        //
        // Buds4. derived-doc: PairFree docs/samsung/PROTOCOL.md:321-323 (commit 0ebba78), read from
        // Samsung's own Buds4 plugin and not from GalaxyBudsClient. No capture of a Buds4 itself.
        //
        // Read 2026-12-24. Buds Core: Mr-L3gne/buds-studio a0ef0a2, `docs/PROTOCOLO.md` L455: `86 01` sent to a real one, answered
        // `42 [86 01]`, and 1 in the next 0x61; `docs/FUNCIONALIDADES.md` L23: all six. Buds3: Sliv3er/Silverbud fd579bb,
        // `docs/PROTOCOL.md` L117: a real one answers `[134, 02]`. Buds FE: agentsc07/buds-sidekick 0c9cc51,
        // `docs/research/buds-hardware-findings.md` L16, and Oak-Master/PerfectSound bed3636, `README.md` L20, two owners.
        GalaxyModelId::Buds2
        | GalaxyModelId::Buds2Pro
        | GalaxyModelId::Buds3Pro
        | GalaxyModelId::Buds4
        | GalaxyModelId::Buds4Pro
        | GalaxyModelId::BudsCore
        | GalaxyModelId::Buds3
        | GalaxyModelId::BudsFe => Ok(()),
        // Nobody is known to have tried these. Sent for as long as the model has an entry with its sources.
        GalaxyModelId::BudsPro
        | GalaxyModelId::BudsLive
        | GalaxyModelId::BudsPlus
        | GalaxyModelId::T1 => {
            if EQUALIZER_BASIS.iter().any(|(model, _)| *model == id) {
                Ok(())
            } else {
                Err(MessageError::Disabled { what: "equalizer" })
            }
        }
        // The first Buds take two bytes, and whether the two projects that have them are separate is not known; for the Buds3 FE
        // GalaxyBudsClient is the only source.
        GalaxyModelId::Buds | GalaxyModelId::Buds3Fe => {
            Err(MessageError::Disabled { what: "equalizer" })
        }
    }
}

/// The settings that can be changed on a model though no real one of it was seen to take the change: the sources are other
/// programs and Samsung's app. Words for a sentence, in the order of the app's pages.
#[must_use]
pub fn not_tried(id: GalaxyModelId) -> &'static [&'static str] {
    match id {
        GalaxyModelId::BudsPro => &["equalizer", "low latency", "noise control cycle"],
        GalaxyModelId::BudsLive | GalaxyModelId::BudsPlus => &["equalizer"],
        GalaxyModelId::Buds3Pro => &["noise control cycle"],
        GalaxyModelId::Buds
        | GalaxyModelId::Buds2
        | GalaxyModelId::Buds2Pro
        | GalaxyModelId::BudsCore
        | GalaxyModelId::Buds3
        | GalaxyModelId::Buds3Fe
        | GalaxyModelId::Buds4
        | GalaxyModelId::Buds4Pro => &[],
        GalaxyModelId::T1 => &["ambient level", "equalizer", "stereo balance", "sidetone"],
        GalaxyModelId::BudsFe => &["low latency"],
    }
}

fn refuse(disputed: bool, what: &'static str) -> Result<(), MessageError> {
    if disputed {
        Err(MessageError::NotPorted { what })
    } else {
        Ok(())
    }
}

impl Disputes {
    /// Ambient level (0x84): the sources give a model different maximums, or only one of them
    /// has the setting.
    pub(super) fn ambient_level(self) -> Result<(), MessageError> {
        refuse(
            self.ambient_level,
            "ambient level of this model: the sources disagree",
        )
    }

    /// Noise cancelling level (0x83): the sources give a model different numbers of levels, or
    /// only one of them has the setting.
    pub(super) fn anc_level(self) -> Result<(), MessageError> {
        refuse(
            self.anc_level,
            "noise cancelling level of this model: the sources disagree",
        )
    }

    /// Voice detection (0x7A, 0x7B).
    pub(super) fn voice_detect(self) -> Result<(), MessageError> {
        refuse(
            self.voice_detect,
            "voice detection of this model: the sources disagree",
        )
    }

    /// Noise control with one earbud (0x6F).
    pub(super) fn one_earbud(self) -> Result<(), MessageError> {
        refuse(
            self.one_earbud,
            "noise control with one earbud on this model: the sources disagree",
        )
    }

    /// Sidetone (0x8B).
    pub(super) fn sidetone(self) -> Result<(), MessageError> {
        refuse(
            self.sidetone,
            "sidetone of this model: the sources disagree",
        )
    }

    /// Double tap for volume (0x95).
    pub(super) fn double_tap(self) -> Result<(), MessageError> {
        refuse(
            self.double_tap,
            "double tap for volume of this model: the sources disagree",
        )
    }

    /// Custom ambient sound (0x82).
    pub(super) fn custom_ambient(self) -> Result<(), MessageError> {
        if self.custom_ambient_longer {
            return Err(MessageError::Unproven {
                what: "custom ambient sound",
                reason: CUSTOM_AMBIENT_ONLY_SHOWN,
            });
        }
        refuse(
            self.custom_ambient,
            "custom ambient sound of this model: the sources disagree",
        )
    }

    /// Low latency (0x85): written only where a client that writes it for the model (GalaxyBudsClient's `AdjustSoundSync`,
    /// Gadgetbridge's game mode) and Samsung's own app for it (PairFree) both have the switch, or Samsung's app alone
    /// ([`LOW_LATENCY_BASIS`]; `docs/galaxy-id-audit.md`, "0x85"). Here only another client has it.
    pub(super) fn low_latency(self) -> Result<(), MessageError> {
        refuse(
            self.low_latency,
            "low latency of this model: only one source has it",
        )
    }

    /// Touch and hold options (0x92).
    pub(super) fn touch(self) -> Result<(), MessageError> {
        refuse(
            self.touch,
            "touch and hold options of this model: the sources disagree",
        )
    }

    /// The touch-and-hold noise cycle (0x79) of a model whose layout is not the one we encode.
    pub(super) fn cycle_layout(self) -> Result<(), MessageError> {
        refuse(
            self.cycle_layout,
            "noise cycle of this model: the sources give another layout",
        )
    }

    /// A mode of the mode byte (0x78) the sources disagree on for this model.
    pub(super) fn noise_mode(self, mode: NoiseControl) -> Result<(), MessageError> {
        refuse(
            self.noise_modes,
            "noise control of this model: Samsung's own app does not offer it",
        )?;
        match mode {
            NoiseControl::Ambient => refuse(
                self.ambient_mode,
                "ambient sound mode of this model: the sources disagree",
            ),
            NoiseControl::Adaptive => refuse(
                self.adaptive_mode,
                "adaptive noise control of this model: the sources disagree",
            ),
            NoiseControl::Off | NoiseControl::NoiseReduction | NoiseControl::Unknown(_) => Ok(()),
        }
    }
}

/// A touch-and-hold option code both BudsLink (`deviceConfigs/*.js` `touchOptions`) and PairFree
/// (`devices.json` `touch_hold`) list for the model: 0 to 6 on the original Buds, 1 to 6 on every
/// other model.
///
/// # Errors
/// [`MessageError::OutOfRange`] for a code outside that range.
pub(super) fn touch_option(model: &GalaxyModel, raw: u8) -> Result<u8, MessageError> {
    let lowest: u8 = match model.id {
        GalaxyModelId::Buds => 0,
        GalaxyModelId::BudsPlus
        | GalaxyModelId::BudsLive
        | GalaxyModelId::BudsPro
        | GalaxyModelId::Buds2
        | GalaxyModelId::Buds2Pro
        | GalaxyModelId::BudsFe
        | GalaxyModelId::Buds3
        | GalaxyModelId::Buds3Pro
        | GalaxyModelId::Buds3Fe
        | GalaxyModelId::BudsCore
        | GalaxyModelId::Buds4
        | GalaxyModelId::Buds4Pro
        | GalaxyModelId::T1 => 1,
    };
    if (lowest..=6).contains(&raw) {
        Ok(raw)
    } else {
        Err(MessageError::OutOfRange {
            what: "touch and hold option",
            raw,
        })
    }
}
