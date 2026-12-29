// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBuds/redmiBudsConfig.js (model
// list order :36-69), redmiBuds/redmiBudsDevice.js (the service UUID) and redmiBuds/deviceConfigs/*.js
// (ids, parts and features), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Xiaomi and Redmi model table, and how a device is recognised as one.
//!
//! The service UUID says "Xiaomi or Redmi earbuds"; the model comes from the vendor and product id
//! the earbuds report in their target info, never from the system's name for them.
//!
//! What each model reads is `BudsLink`'s list, completed with the vendor's own product list. What it
//! may change is narrower: [`Changes`], each with two independent sources for that model
//! (`docs/xiaomi-id-audit.md`).

use dc_core::Part;

use super::evidence::{Change, opened};
use super::messages::GestureKind;
use crate::model::{DeviceFacts, Uuid128};

/// The service the control channel is on: `0000fd2d-0000-1000-8000-00805f9b34fb`
/// (`redmiBudsDevice.js`; also thetriu/OpenXia and creeperkafasi/redmi-buds-linux).
pub const XIAOMI_UUID: Uuid128 = Uuid128([
    0x00, 0x00, 0xfd, 0x2d, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5f, 0x9b, 0x34, 0xfb,
]);

/// The actions each gesture slot may be given; empty: the slot is not changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotActions {
    /// Single tap.
    pub single: &'static [u8],
    /// Double tap.
    pub double: &'static [u8],
    /// Triple tap.
    pub triple: &'static [u8],
    /// Touch and hold.
    pub hold: &'static [u8],
}

impl SlotActions {
    /// No slot is changed.
    pub const NONE: SlotActions = SlotActions {
        single: &[],
        double: &[],
        triple: &[],
        hold: &[],
    };

    /// The actions of one slot.
    #[must_use]
    pub fn of(&self, kind: GestureKind) -> &'static [u8] {
        match kind {
            GestureKind::Single => self.single,
            GestureKind::Double => self.double,
            GestureKind::Triple => self.triple,
            GestureKind::Hold => self.hold,
        }
    }
}

/// What this app may change on a model. Each rests on the vendor's own list for that model, or on two
/// independent sources
/// (`docs/xiaomi-id-audit.md`, "Changes per model", and `evidence::OPENED`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Changes {
    /// The noise control modes that may be selected; empty: the mode is not changed.
    pub noise_modes: &'static [u8],
    /// The equalizer presets that may be selected; empty: the preset is not changed.
    pub eq_presets: &'static [u8],
    /// Low latency.
    pub low_latency: bool,
    /// The gestures.
    pub gestures: SlotActions,
}

impl Changes {
    /// Nothing is changed.
    pub const NONE: Changes = Changes {
        noise_modes: &[],
        eq_presets: &[],
        low_latency: false,
        gestures: SlotActions::NONE,
    };
}

/// What this app reads from a model and what it may change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per setting read, as in BudsLink's model files"
)]
pub struct Caps {
    /// The noise control mode (config `0x0B`) is read.
    pub noise_control: bool,
    /// The equalizer presets the model offers; empty: no equalizer is read.
    pub eq_presets: &'static [u8],
    /// Low latency (config `0x2F`) is read.
    pub low_latency: bool,
    /// The touch gestures (config `0x02`) are read.
    pub gestures: bool,
    /// Everything that is read may also be changed, on every gesture slot. A model where only some
    /// of it may be changed has `false` here: [`Caps::changes`] says what.
    pub writes: bool,
    /// What may be changed.
    pub changes: Changes,
}

impl Caps {
    /// Battery and firmware only.
    pub const BATTERY_ONLY: Caps = Caps {
        noise_control: false,
        eq_presets: &[],
        low_latency: false,
        gestures: false,
        writes: false,
        changes: Changes::NONE,
    };

    /// Whether any setting is read.
    #[must_use]
    pub fn reads_settings(&self) -> bool {
        self.noise_control || !self.eq_presets.is_empty() || self.low_latency || self.gestures
    }
}

/// One model.
#[derive(Debug, PartialEq, Eq)]
pub struct XiaomiModel {
    /// The model's name.
    pub name: &'static str,
    /// The vendor ids it reports.
    pub vid: &'static [u16],
    /// The product ids it reports.
    pub pids: &'static [u16],
    /// The parts whose battery it reports, in the order of the battery bytes.
    pub parts: &'static [Part],
    /// Why its battery is not read; `None` when it is.
    pub battery_unread: Option<&'static str>,
    /// What is read and changed.
    pub caps: Caps,
}

const LRC: &[Part] = &[Part::Left, Part::Right, Part::Case];
const L_ONLY: &[Part] = &[Part::Left];

const MI: &[u16] = &[0x2717];
/// The vendor id of the earbuds ZMI makes for Xiaomi.
const ZMI: &[u16] = &[0x5A4D];

/// Why the battery of Xiaomi's one-piece headphones is not shown: no source shows what they put in the
/// three battery bytes.
const NO_BATTERY_LAYOUT: &str = "these headphones are recognised, but their battery is not confirmed yet, so Device Center does not show it";

const fn plain(name: &'static str, vid: &'static [u16], pids: &'static [u16]) -> XiaomiModel {
    with(name, vid, pids, Caps::BATTERY_ONLY)
}

const fn with(
    name: &'static str,
    vid: &'static [u16],
    pids: &'static [u16],
    caps: Caps,
) -> XiaomiModel {
    XiaomiModel {
        name,
        vid,
        pids,
        parts: LRC,
        battery_unread: None,
        caps,
    }
}

/// One-piece headphones: named, and nothing but the firmware read.
const fn headphones(name: &'static str, pids: &'static [u16]) -> XiaomiModel {
    XiaomiModel {
        name,
        vid: MI,
        pids,
        parts: &[Part::Single],
        battery_unread: Some(NO_BATTERY_LAYOUT),
        caps: Caps::BATTERY_ONLY,
    }
}

/// Settings that are read and not changed. Low latency is only read where a constant below says so.
const fn reads(noise_control: bool, eq_presets: &'static [u8], gestures: bool) -> Caps {
    Caps {
        noise_control,
        eq_presets,
        gestures,
        ..Caps::BATTERY_ONLY
    }
}

/// Every tap action the sources agree on: play/pause, previous, next, volume up, volume down, none.
const TAPS: &[u8] = &[1, 2, 3, 4, 5, 8];
/// The same without "none".
const TAPS_NO_NONE: &[u8] = &[1, 2, 3, 4, 5];

/// The presets of the Redmi Buds 6 Play (`RedmiBuds6Play.js` `eqPreset`).
pub const SIX_PLAY_PRESETS: &[u8] = &[0x00, 0x06, 0x05, 0x01, 0x07];
/// Standard, treble, bass, voice and the earbuds' own curve (`RedmiBuds5Pro.js` `eqPreset`).
const FIVE_WITH_CUSTOM: &[u8] = &[0x00, 0x06, 0x05, 0x01, 0x0A];
/// The same without the earbuds' own curve.
const FOUR_PRESETS: &[u8] = &[0x00, 0x06, 0x05, 0x01];

/// Off, noise cancelling and transparency.
const ALL_MODES: &[u8] = &[0, 1, 2];
/// The same without transparency, which the vendor's list does not give the Xiaomi Buds 5 and 6.
const NO_TRANSPARENCY: &[u8] = &[0, 1];

/// Touch and hold: the voice assistant or noise control.
const ASSISTANT_OR_NOISE: &[u8] = &[0, 6];
/// Touch and hold: nothing, the voice assistant or noise control.
const NOTHING_TOO: &[u8] = &[8, 0, 6];
/// Touch and hold: nothing or the voice assistant.
const NOTHING_OR_ASSISTANT: &[u8] = &[8, 0];

/// Every action on every tap.
const ALL_TAPS: SlotActions = SlotActions {
    single: TAPS,
    double: TAPS,
    triple: TAPS,
    hold: &[],
};
/// The double and triple press of the Xiaomi Buds 3, 3T Pro and 4 Pro (functions 4004 and 4005).
const PRESSES: SlotActions = SlotActions {
    single: &[],
    double: &[3, 4],
    triple: &[2, 5],
    hold: ASSISTANT_OR_NOISE,
};
/// The taps of the Redmi Buds 4 and 4 Pro (functions 4001 and 4002).
const FOUR_TAPS: SlotActions = SlotActions {
    single: &[],
    double: &[1, 2, 3],
    triple: &[2, 3, 4, 5],
    hold: ASSISTANT_OR_NOISE,
};

/// What is read and changed alike: these modes, presets and gestures.
const fn changes(
    noise_modes: &'static [u8],
    eq_presets: &'static [u8],
    gestures: SlotActions,
) -> Caps {
    Caps {
        changes: Changes {
            noise_modes,
            eq_presets,
            low_latency: false,
            gestures,
        },
        ..reads(!noise_modes.is_empty(), eq_presets, true)
    }
}

/// `gestures` with these actions on touch and hold.
const fn holding(gestures: SlotActions, hold: &'static [u8]) -> SlotActions {
    SlotActions { hold, ..gestures }
}

/// Redmi Buds 3 Pro (`RedmiBuds3Pro.js`): noise control and gestures.
const CAPS_3_PRO: Caps = Caps {
    changes: Changes {
        noise_modes: ALL_MODES,
        ..Changes::NONE
    },
    ..reads(true, &[], true)
};
/// Redmi Buds 4 (`evidence::OPENED`, as the rows below without another source).
const CAPS_4: Caps = changes(ALL_MODES, &[], FOUR_TAPS);
/// Redmi Buds 4 Pro.
const CAPS_4_PRO: Caps = changes(ALL_MODES, FOUR_PRESETS, FOUR_TAPS);
/// Redmi Buds 4 Active: low latency only.
const CAPS_4_ACTIVE: Caps = Caps {
    low_latency: true,
    changes: Changes {
        low_latency: true,
        ..Changes::NONE
    },
    ..Caps::BATTERY_ONLY
};
/// Redmi Buds 5.
const CAPS_5: Caps = changes(
    ALL_MODES,
    FOUR_PRESETS,
    SlotActions {
        single: TAPS,
        ..FOUR_TAPS
    },
);
/// Redmi Buds 5 Pro (`RedmiBuds5Pro.js`). The vendor's list has no "none" on its double and triple tap,
/// and no low latency.
const CAPS_5_PRO: Caps = Caps {
    low_latency: true,
    ..changes(
        ALL_MODES,
        FIVE_WITH_CUSTOM,
        SlotActions {
            single: TAPS,
            double: TAPS_NO_NONE,
            triple: TAPS_NO_NONE,
            hold: ASSISTANT_OR_NOISE,
        },
    )
};
/// Redmi Buds 6. It has the earbuds' own curve from firmware 1.1.5.1 only, so that is read and not
/// offered: earbuds may store a preset they do not have.
const CAPS_REDMI_6: Caps = Caps {
    changes: Changes {
        eq_presets: FOUR_PRESETS,
        ..CAPS_6.changes
    },
    ..CAPS_6
};
/// Redmi Buds 6 Lite (its noise control and presets also Komimi and redmi-buds-linux, each with
/// a real pair).
const CAPS_6: Caps = changes(
    ALL_MODES,
    FIVE_WITH_CUSTOM,
    holding(ALL_TAPS, ASSISTANT_OR_NOISE),
);
/// Redmi Buds 6 Pro (`RedmiBuds6Pro.js`). Low latency is not in the vendor's list.
const CAPS_6_PRO: Caps = Caps {
    low_latency: true,
    ..CAPS_6
};
/// Redmi Buds 6 Active: no noise control. Its touch and hold has one action beside a photo.
const CAPS_6_ACTIVE: Caps = changes(&[], SIX_PLAY_PRESETS, ALL_TAPS);
/// Redmi Buds 6 Play (`RedmiBuds6Play.js`): no noise control. Touch and hold took `01` to `05` too on
/// a real pair.
const CAPS_6_PLAY: Caps = Caps {
    low_latency: true,
    writes: true,
    changes: Changes {
        noise_modes: &[],
        eq_presets: SIX_PLAY_PRESETS,
        low_latency: true,
        gestures: holding(ALL_TAPS, &[1, 2, 3, 4, 5, 8, 0]),
    },
    ..reads(false, SIX_PLAY_PRESETS, true)
};
/// Redmi Buds 8. The preset is not changed on this one, the 8 Active and the 8 Lite: `00` or `15` is
/// the standard one, and the vendor's list and a real pair disagree.
const CAPS_8: Caps = Caps {
    changes: Changes {
        noise_modes: ALL_MODES,
        gestures: holding(ALL_TAPS, NOTHING_TOO),
        ..Changes::NONE
    },
    ..reads(true, EIGHT_PRESETS, true)
};
/// Redmi Buds 8 Active: no noise control, though it answers a change of it.
const CAPS_8_ACTIVE: Caps = Caps {
    changes: Changes {
        gestures: holding(ALL_TAPS, NOTHING_OR_ASSISTANT),
        ..Changes::NONE
    },
    ..reads(false, EIGHT_PRESETS, true)
};
/// Redmi Buds 8 Lite (`RedmiBuds8Lite.js`).
const CAPS_8_LITE: Caps = Caps {
    changes: CAPS_8.changes,
    ..reads(true, &[0x00, 0x06, 0x05, 0x01, 0x07, 0x0A], true)
};
/// Redmi Buds 8 Pro (`RedmiBuds8Pro.js`).
const CAPS_8_PRO: Caps = changes(ALL_MODES, FIVE_WITH_CUSTOM, holding(ALL_TAPS, NOTHING_TOO));
/// Xiaomi Buds 3 and 3T Pro.
const CAPS_BUDS_3: Caps = changes(ALL_MODES, &[], PRESSES);
/// Xiaomi Buds 4 Pro. Its single press has one action.
/// The vendor's list gives it presets from firmware 2.5.6.4 only, so the preset is not changed.
const CAPS_BUDS_4_PRO: Caps = Caps {
    eq_presets: &[0x00, 0x06, 0x05, 0x01, 0x0B, 0x0C],
    ..changes(ALL_MODES, &[], PRESSES)
};
/// Xiaomi Buds 5. Its standard preset is `00` before firmware 3.0.7.6 and `0E` from it on, so the
/// preset is not changed.
const CAPS_BUDS_5: Caps = Caps {
    eq_presets: &[0x00, 0x0E, 0x01, 0x06, 0x0D, 0x0B, 0x0A],
    ..changes(NO_TRANSPARENCY, &[], holding(ALL_TAPS, ASSISTANT_OR_NOISE))
};
/// Xiaomi Buds 6.
const CAPS_BUDS_6: Caps = changes(
    NO_TRANSPARENCY,
    &[0x15, 0x0E, 0x0F, 0x0D, 0x01, 0x06, 0x0A],
    holding(ALL_TAPS, NOTHING_TOO),
);
/// Xiaomi `OpenWear`.
const CAPS_OPENWEAR: Caps = changes(
    &[],
    &[0x00, 0x06, 0x01],
    holding(ALL_TAPS, ASSISTANT_OR_NOISE),
);
/// Xiaomi `OpenWear` Pro: balanced, the two Harman curves, voice and treble.
const CAPS_OPENWEAR_PRO: Caps = changes(
    &[],
    &[0x15, 0x0E, 0x0F, 0x01, 0x06],
    holding(ALL_TAPS, NOTHING_OR_ASSISTANT),
);
/// The presets of the Redmi Buds 8 and 8 Active (the vendor's list).
const EIGHT_PRESETS: &[u8] = &[0x15, 0x05, 0x01, 0x06, 0x07, 0x0A];

/// Every model: `BudsLink`'s 32 in its list order (`redmiBudsConfig.js:36-69`), then the ones only
/// web1n/xiaomi-tws-models and the vendor's list name. The first match wins.
///
/// Where a model reads settings and `BudsLink`'s file has none, they are from the vendor's product
/// list, as kept by Omega-Destroyer/PairFree (`data/xiaomi/products.json`).
pub static XIAOMI_MODELS: [XiaomiModel; 38] = [
    plain("Xiaomi FlipBuds Pro", &[0x0001], &[0x0000, 0x0001]),
    plain("Redmi AirDots 3 Pro", ZMI, &[0xEA03, 0xEA0D]),
    // BudsLink lists 0x5066 here and under the Xiaomi Buds 3; it is a Xiaomi Buds 3 edition.
    plain("Redmi Buds 3", MI, &[0x5027, 0x502A]),
    with("Redmi Buds 3 Pro", ZMI, &[0xEA0A, 0xEA0B], CAPS_3_PRO),
    // 0x5034 is web1n's (README.md:19, dd9c92d); BudsLink has the other two.
    with("Redmi Buds 4", MI, &[0x5034, 0x5037, 0x505D], CAPS_4),
    with("Redmi Buds 4 Active", MI, &[0x5069, 0x505F], CAPS_4_ACTIVE),
    with("Redmi Buds 4 Pro", ZMI, &[0xEA0E, 0xEA0F], CAPS_4_PRO),
    with("Redmi Buds 5", MI, &[0x506A, 0x506B, 0x5075], CAPS_5),
    with(
        "Redmi Buds 5 Pro",
        MI,
        &[0x506C, 0x506D, 0x506F],
        CAPS_5_PRO,
    ),
    with("Redmi Buds 6", MI, &[0x509F, 0x50A0], CAPS_REDMI_6),
    with("Redmi Buds 6 Active", MI, &[0x5088, 0x5089], CAPS_6_ACTIVE),
    with("Redmi Buds 6 Lite", MI, &[0x508A, 0x508B], CAPS_6),
    with("Redmi Buds 6 Play", MI, &[0x509B], CAPS_6_PLAY),
    with(
        "Redmi Buds 6 Pro",
        MI,
        &[0x509D, 0x509E, 0x50AF],
        CAPS_6_PRO,
    ),
    plain("Redmi Buds 6s", MI, &[0x5095]),
    // BudsLink reads one battery for the 7s.
    XiaomiModel {
        name: "Redmi Buds 7s",
        vid: MI,
        pids: &[0x50B9],
        parts: L_ONLY,
        battery_unread: None,
        caps: Caps::BATTERY_ONLY,
    },
    with("Redmi Buds 8", MI, &[0x50F2, 0x50F3], CAPS_8),
    with("Redmi Buds 8 Active", MI, &[0x50E1, 0x50E2], CAPS_8_ACTIVE),
    with("Redmi Buds 8 Lite", MI, &[0x50EE, 0x50EF], CAPS_8_LITE),
    // BudsLink's file names this model "Redmi Buds 6 Pro"; its file name and ids are the 8 Pro.
    with("Redmi Buds 8 Pro", MI, &[0x50E3, 0x50E5], CAPS_8_PRO),
    plain("Redmi Buds SE", MI, &[0x509A]),
    plain("Xiaomi Air SE", MI, &[0x509C]),
    with(
        "Xiaomi Buds 3",
        MI,
        &[0x5026, 0x502B, 0x5066, 0x505E, 0x505A],
        CAPS_BUDS_3,
    ),
    plain("Xiaomi Buds 3 Pro", MI, &[0x5025]),
    with("Xiaomi Buds 3T Pro", MI, &[0x502D], CAPS_BUDS_3),
    plain("Xiaomi Buds 4", MI, &[0x5044]),
    with(
        "Xiaomi Buds 4 Pro",
        MI,
        &[0x5035, 0x2717, 0x503B],
        CAPS_BUDS_4_PRO,
    ),
    with("Xiaomi Buds 5", MI, &[0x5081, 0x5082], CAPS_BUDS_5),
    // Read only: the Buds 5 Pro of ncr/omarchy-headphones closed the link on this protocol's frames
    // (on its serial port service) and took its noise control in another protocol.
    with(
        "Xiaomi Buds 5 Pro",
        MI,
        &[0x50AD, 0x50B4, 0x50AB, 0x50AC],
        reads(true, &[0x0E, 0x0F, 0x0D, 0x06, 0x01, 0x0C, 0x0A], true),
    ),
    with("Xiaomi Buds 6", MI, &[0x50EA, 0x50EB], CAPS_BUDS_6),
    // BudsLink has the ids of these two the other way round, except 0x50D7: that one its owner named
    // (BudsLink pull request 186, `583a2a9`).
    with("Xiaomi OpenWear", MI, &[0x507F, 0x5080], CAPS_OPENWEAR),
    with(
        "Xiaomi OpenWear Pro",
        MI,
        &[0x50B8, 0x50D7],
        CAPS_OPENWEAR_PRO,
    ),
    plain("Redmi Buds 8S", MI, &[0x511C]),
    plain("Xiaomi Air 5", MI, &[0x5113]),
    // Read only: a real Clip answered nothing after the handshake (JackWPP/MiPods).
    with(
        "Xiaomi Clip",
        MI,
        &[0x50DB, 0x50DC],
        reads(false, &[0x15, 0x06, 0x01], true),
    ),
    plain("Redmi Clip Neo", MI, &[0x511E]),
    headphones("Redmi Headphones Neo", &[0x50F0, 0x50FB]),
    headphones("Xiaomi Bone Conduction Headphones 2", &[0x50B5]),
];

impl XiaomiModel {
    /// Whether it has automatic noise cancelling, by the maker's list: read and changed.
    #[must_use]
    pub fn auto_noise(&self) -> bool {
        opened(self.name, Change::AutoNoise).is_some()
    }

    /// Whether it has auto answer, by the maker's list: read and changed.
    #[must_use]
    pub fn auto_answer(&self) -> bool {
        opened(self.name, Change::AutoAnswer).is_some()
    }
}

/// The first model in list order whose vendor and product id lists both hold the pair
/// (`redmiBudsSocket.js` `_parseVidPID` :419-420).
#[must_use]
pub fn model_for(vid: u16, pid: u16) -> Option<&'static XiaomiModel> {
    XIAOMI_MODELS
        .iter()
        .find(|m| m.vid.contains(&vid) && m.pids.contains(&pid))
}

/// Whether the device offers the Xiaomi control service.
#[must_use]
pub fn is_xiaomi(facts: &DeviceFacts<'_>) -> bool {
    facts.uuids.contains(&XIAOMI_UUID)
}

#[cfg(test)]
mod tests {
    use super::super::evidence::OPENED;
    use super::super::levels::levels;
    use super::*;
    use crate::wire::Basis;

    fn by_name(name: &str) -> Option<&'static XiaomiModel> {
        XIAOMI_MODELS.iter().find(|m| m.name == name)
    }

    // derived-upstream: redmiBudsConfig.js:36-69 and each deviceConfigs/*.js `id`, c7d169b
    #[test]
    fn ids_and_order() {
        assert_eq!(
            model_for(0x2717, 0x509B).map(|m| m.name),
            Some("Redmi Buds 6 Play")
        );
        assert_eq!(
            model_for(0x5A4D, 0xEA0B).map(|m| m.name),
            Some("Redmi Buds 3 Pro")
        );
        assert_eq!(
            model_for(0x2717, 0x50E5).map(|m| m.name),
            Some("Redmi Buds 8 Pro")
        );
        // 0x5066 is in two of BudsLink's lists. provenance: derived-doc: web1n/xiaomi-tws-models
        // README.md:44 (20582, the Disney edition of the Xiaomi Buds 3), dd9c92d, read 2026-12-21
        assert_eq!(
            model_for(0x2717, 0x5066).map(|m| m.name),
            Some("Xiaomi Buds 3")
        );
        assert_eq!(model_for(0x5A4D, 0x509B), None);
        assert_eq!(model_for(0x2717, 0x0001), None);
    }

    // provenance: derived-upstream, BudsLink 583a2a9 (pull request 186): the owner of an OpenWear
    // Stereo Pro reports 0x50D7 and moved it there; read 2026-12-21
    #[test]
    fn the_open_wear_pro_an_owner_named() {
        let name = |pid| model_for(0x2717, pid).map(|m| m.name);
        assert_eq!(name(0x50D7), Some("Xiaomi OpenWear Pro"));
        assert_eq!(name(0x507F), Some("Xiaomi OpenWear"));
    }

    // derived-doc: thetriu/OpenXia README.md:76 and docs/auth-validation-results.md:388 (vid 0x2717,
    // pid 0x509b), creeperkafasi/redmi-buds-linux PROTOCOL.md:166 (`2717 509b`), read 2026-12-05
    #[test]
    fn the_six_play_ids_agree_with_both_second_sources() {
        assert_eq!(
            model_for(0x2717, 0x509b).map(|m| m.name),
            Some("Redmi Buds 6 Play")
        );
    }

    // Only the 6 Play may change everything it reads.
    #[test]
    fn only_the_six_play_writes() {
        let writers: Vec<&str> = XIAOMI_MODELS
            .iter()
            .filter(|m| m.caps.writes)
            .map(|m| m.name)
            .collect();
        assert_eq!(writers, ["Redmi Buds 6 Play"]);
    }

    /// Model, noise control modes, presets, low latency, gestures (single, double, triple, hold).
    type Row = (
        &'static str,
        &'static [u8],
        &'static [u8],
        bool,
        [&'static [u8]; 4],
    );

    // Typed out, so a change to the table cannot move with the test. provenance, per model
    // (docs/xiaomi-id-audit.md, "Changes per model", names the lines): the values the sources give.
    // derived-doc: Omega-Destroyer/PairFree data/xiaomi/products.json (the vendor's list), 0ebba78;
    // muirbil/Komimi docs/PROTOCOL.md, e1ffbd3; redmi-buds-linux PROTOCOL.md, e8a9b48;
    // Sam11112222/xiaomi-buds-watch-control, c4f9e0f; janKonicek/RedmiBuds3Pro_controller, b6497dc;
    // derived-upstream: BudsLink deviceConfigs/*.js, a7fce99. The rows and values added on 2026-12-25
    // are those of the vendor's list, each at the line `evidence::OPENED` names, read again that day.
    #[expect(clippy::too_many_lines, reason = "one row per model")]
    #[test]
    fn what_each_model_may_change() {
        const ALL: &[u8] = &[1, 2, 3, 4, 5, 8];
        const FIVE: &[u8] = &[1, 2, 3, 4, 5];
        const CUSTOM: &[u8] = &[0, 6, 5, 1, 10];
        const MODES: &[u8] = &[0, 1, 2];
        let want: [Row; 22] = [
            ("Redmi Buds 3 Pro", MODES, &[], false, [&[], &[], &[], &[]]),
            (
                "Redmi Buds 4",
                MODES,
                &[],
                false,
                [&[], &[1, 2, 3], &[2, 3, 4, 5], &[0, 6]],
            ),
            ("Redmi Buds 4 Active", &[], &[], true, [&[], &[], &[], &[]]),
            (
                "Redmi Buds 4 Pro",
                MODES,
                &[0, 6, 5, 1],
                false,
                [&[], &[1, 2, 3], &[2, 3, 4, 5], &[0, 6]],
            ),
            (
                "Redmi Buds 5",
                MODES,
                &[0, 6, 5, 1],
                false,
                [ALL, &[1, 2, 3], &[2, 3, 4, 5], &[0, 6]],
            ),
            (
                "Redmi Buds 5 Pro",
                MODES,
                CUSTOM,
                false,
                [ALL, FIVE, FIVE, &[0, 6]],
            ),
            (
                "Redmi Buds 6",
                MODES,
                &[0, 6, 5, 1],
                false,
                [ALL, ALL, ALL, &[0, 6]],
            ),
            (
                "Redmi Buds 6 Active",
                &[],
                &[0, 6, 5, 1, 7],
                false,
                [ALL, ALL, ALL, &[]],
            ),
            (
                "Redmi Buds 6 Lite",
                MODES,
                CUSTOM,
                false,
                [ALL, ALL, ALL, &[0, 6]],
            ),
            (
                "Redmi Buds 6 Play",
                &[],
                &[0, 6, 5, 1, 7],
                true,
                [ALL, ALL, ALL, &[1, 2, 3, 4, 5, 8, 0]],
            ),
            (
                "Redmi Buds 6 Pro",
                MODES,
                CUSTOM,
                false,
                [ALL, ALL, ALL, &[0, 6]],
            ),
            (
                "Redmi Buds 8",
                MODES,
                &[],
                false,
                [ALL, ALL, ALL, &[8, 0, 6]],
            ),
            (
                "Redmi Buds 8 Active",
                &[],
                &[],
                false,
                [ALL, ALL, ALL, &[8, 0]],
            ),
            (
                "Redmi Buds 8 Lite",
                MODES,
                &[],
                false,
                [ALL, ALL, ALL, &[8, 0, 6]],
            ),
            (
                "Redmi Buds 8 Pro",
                MODES,
                CUSTOM,
                false,
                [ALL, ALL, ALL, &[8, 0, 6]],
            ),
            (
                "Xiaomi Buds 3",
                MODES,
                &[],
                false,
                [&[], &[3, 4], &[2, 5], &[0, 6]],
            ),
            (
                "Xiaomi Buds 3T Pro",
                MODES,
                &[],
                false,
                [&[], &[3, 4], &[2, 5], &[0, 6]],
            ),
            (
                "Xiaomi Buds 4 Pro",
                MODES,
                &[],
                false,
                [&[], &[3, 4], &[2, 5], &[0, 6]],
            ),
            (
                "Xiaomi Buds 5",
                &[0, 1],
                &[],
                false,
                [ALL, ALL, ALL, &[0, 6]],
            ),
            (
                "Xiaomi Buds 6",
                &[0, 1],
                &[21, 14, 15, 13, 1, 6, 10],
                false,
                [ALL, ALL, ALL, &[8, 0, 6]],
            ),
            (
                "Xiaomi OpenWear",
                &[],
                &[0, 6, 1],
                false,
                [ALL, ALL, ALL, &[0, 6]],
            ),
            (
                "Xiaomi OpenWear Pro",
                &[],
                &[21, 14, 15, 1, 6],
                false,
                [ALL, ALL, ALL, &[8, 0]],
            ),
        ];
        let got: Vec<Row> = XIAOMI_MODELS
            .iter()
            .filter(|m| m.caps.changes != Changes::NONE)
            .map(|m| {
                let c = m.caps.changes;
                let g = c.gestures;
                (
                    m.name,
                    c.noise_modes,
                    c.eq_presets,
                    c.low_latency,
                    [g.single, g.double, g.triple, g.hold],
                )
            })
            .collect();
        assert_eq!(got, want);
        for m in &XIAOMI_MODELS {
            // Nothing is changed that is not read, and confirmed by reading it back.
            let (caps, c) = (m.caps, m.caps.changes);
            assert!(c.noise_modes.is_empty() || caps.noise_control, "{}", m.name);
            assert!(!c.low_latency || caps.low_latency, "{}", m.name);
            assert!(
                c.gestures == SlotActions::NONE || caps.gestures,
                "{}",
                m.name
            );
            for preset in c.eq_presets {
                assert!(caps.eq_presets.contains(preset), "{}", m.name);
            }
        }
    }

    const ALL_CHANGES: [Change; 8] = [
        Change::NoiseControl,
        Change::EqPreset,
        Change::Taps,
        Change::Hold,
        Change::LowLatency,
        Change::Strength,
        Change::AutoNoise,
        Change::AutoAnswer,
    ];

    fn offers(model: &str, change: Change) -> bool {
        let c = by_name(model).unwrap().caps.changes;
        let g = c.gestures;
        match change {
            Change::NoiseControl => !c.noise_modes.is_empty(),
            Change::EqPreset => !c.eq_presets.is_empty(),
            Change::Taps => !g.double.is_empty() && !g.triple.is_empty(),
            Change::NothingOnDouble => g.double.contains(&8),
            Change::Hold => !g.hold.is_empty(),
            Change::LowLatency => c.low_latency,
            Change::Strength => levels(model).is_some_and(|l| l.cancelling.is_some()),
            Change::AutoNoise => by_name(model).unwrap().auto_noise(),
            Change::AutoAnswer => by_name(model).unwrap().auto_answer(),
        }
    }

    // The owner's rule of 2026-12-25: something official, or two separate sources. An entry with
    // neither fails, and one that says it was tried names the project that did.
    #[test]
    fn what_was_opened_rests_on_something_and_is_what_the_table_offers() {
        for o in OPENED {
            let id = o.change.id();
            assert_eq!(o.basis.lacks(id), None, "{} {:?}", o.model, o.change);
            let tried = o.tried.and_then(|run| Basis::Seen(run).lacks(id));
            assert_eq!(tried, None, "{} {:?}", o.model, o.change);
            assert!(offers(o.model, o.change), "{} {:?}", o.model, o.change);
        }
        // Argued in docs/xiaomi-id-audit.md, "Changes per model", before the table was there.
        let three = &[Change::NoiseControl, Change::EqPreset, Change::Taps][..];
        let before = [
            ("Redmi Buds 3 Pro", &[Change::NoiseControl][..]),
            ("Redmi Buds 5 Pro", three),
            ("Redmi Buds 6 Lite", &three[..2]),
            (
                "Redmi Buds 6 Play",
                &[Change::EqPreset, Change::Taps, Change::LowLatency],
            ),
            ("Redmi Buds 6 Pro", three),
            ("Redmi Buds 8 Lite", &[Change::Taps]),
            ("Redmi Buds 8 Pro", three),
            ("Xiaomi OpenWear Pro", &[Change::Taps]),
        ];
        for m in &XIAOMI_MODELS {
            for change in ALL_CHANGES {
                let argued = before
                    .iter()
                    .any(|(name, changes)| *name == m.name && changes.contains(&change));
                let new = opened(m.name, change).is_some();
                assert!(!(argued && new), "{} {change:?}", m.name);
                let offered = offers(m.name, change);
                assert_eq!(offered, argued || new, "{} {change:?}", m.name);
            }
        }
    }

    // The owner opened noise strength without the Redmi Buds 6 Lite, by name (2026-12-29): a real one stored it and the sound stayed.
    #[test]
    fn the_strength_of_the_6_lite_stays_closed() {
        for name in [
            "Redmi Buds 6 Lite",
            "Redmi Buds 8 Lite",
            "Xiaomi Buds 5 Pro",
        ] {
            assert!(!offers(name, Change::Strength), "{name}");
            assert!(opened(name, Change::Strength).is_none(), "{name}");
        }
    }

    // Typed out from the vendor's list, functions 1001 and 3008 (629c134, read 2026-12-29).
    #[test]
    fn the_models_with_the_two_switches() {
        let of = |has: fn(&XiaomiModel) -> bool| {
            let models = XIAOMI_MODELS.iter().filter(|m| has(m));
            models.map(|m| m.name).collect::<Vec<_>>()
        };
        assert_eq!(
            of(XiaomiModel::auto_noise),
            [
                "Redmi Buds 4",
                "Redmi Buds 4 Pro",
                "Redmi Buds 5",
                "Redmi Buds 5 Pro",
                "Redmi Buds 6",
                "Redmi Buds 6 Pro",
                "Xiaomi Buds 3",
                "Xiaomi Buds 3T Pro",
                "Xiaomi Buds 4 Pro",
                "Xiaomi Buds 5",
                "Xiaomi Buds 6",
            ]
        );
        assert_eq!(
            of(XiaomiModel::auto_answer),
            [
                "Redmi Buds 4",
                "Redmi Buds 4 Pro",
                "Redmi Buds 5",
                "Redmi Buds 5 Pro",
                "Redmi Buds 6",
                "Redmi Buds 6 Pro",
                "Redmi Buds 8",
                "Redmi Buds 8 Pro",
                "Xiaomi Buds 5",
                "Xiaomi Buds 6",
            ]
        );
    }

    // Real earbuds beat the vendor's list: one Buds 5 Pro closed the link on these frames, one Clip
    // answered nothing after the handshake, and the 8 Active has no noise control.
    #[test]
    fn what_a_real_pair_contradicts_stays_closed() {
        for name in ["Xiaomi Buds 5 Pro", "Xiaomi Clip"] {
            assert_eq!(by_name(name).unwrap().caps.changes, Changes::NONE, "{name}");
        }
        for name in ["Redmi Buds 8", "Redmi Buds 8 Active", "Redmi Buds 8 Lite"] {
            assert!(!offers(name, Change::EqPreset), "{name}");
        }
        assert!(!offers("Redmi Buds 8 Active", Change::NoiseControl));
    }

    // provenance: derived-doc: web1n/xiaomi-tws-models README.md:5-47 (the decimal ids; the Chinese
    // names are ours in English), dd9c92d, and Omega-Destroyer/PairFree data/xiaomi/products.json
    // (`vendor`, `product`), 0ebba78, read 2026-12-21
    #[test]
    fn the_ids_of_the_vendors_lists() {
        for (vid, pid, name) in [
            (10007, 20517, "Xiaomi Buds 3 Pro"),
            (10007, 20518, "Xiaomi Buds 3"),
            (10007, 20519, "Redmi Buds 3"),
            (10007, 20523, "Xiaomi Buds 3"),
            (10007, 20525, "Xiaomi Buds 3T Pro"),
            (10007, 20532, "Redmi Buds 4"),
            (10007, 20533, "Xiaomi Buds 4 Pro"),
            (10007, 20535, "Redmi Buds 4"),
            (10007, 20539, "Xiaomi Buds 4 Pro"),
            (10007, 20548, "Xiaomi Buds 4"),
            (10007, 20570, "Xiaomi Buds 3"),
            (10007, 20573, "Redmi Buds 4"),
            (10007, 20574, "Xiaomi Buds 3"),
            (10007, 20575, "Redmi Buds 4 Active"),
            (10007, 20582, "Xiaomi Buds 3"),
            (10007, 20585, "Redmi Buds 4 Active"),
            (10007, 20586, "Redmi Buds 5"),
            (10007, 20587, "Redmi Buds 5"),
            (10007, 20588, "Redmi Buds 5 Pro"),
            (10007, 20589, "Redmi Buds 5 Pro"),
            (10007, 20591, "Redmi Buds 5 Pro"),
            (10007, 20597, "Redmi Buds 5"),
            (10007, 20607, "Xiaomi OpenWear"),
            (10007, 20608, "Xiaomi OpenWear"),
            (10007, 20609, "Xiaomi Buds 5"),
            (10007, 20610, "Xiaomi Buds 5"),
            (10007, 20616, "Redmi Buds 6 Active"),
            (10007, 20617, "Redmi Buds 6 Active"),
            (10007, 20618, "Redmi Buds 6 Lite"),
            (10007, 20619, "Redmi Buds 6 Lite"),
            (10007, 20629, "Redmi Buds 6s"),
            (10007, 20634, "Redmi Buds SE"),
            (10007, 20635, "Redmi Buds 6 Play"),
            (10007, 20636, "Xiaomi Air SE"),
            (10007, 20637, "Redmi Buds 6 Pro"),
            (10007, 20638, "Redmi Buds 6 Pro"),
            (10007, 20639, "Redmi Buds 6"),
            (10007, 20640, "Redmi Buds 6"),
            (10007, 20651, "Xiaomi Buds 5 Pro"),
            (10007, 20652, "Xiaomi Buds 5 Pro"),
            (10007, 20653, "Xiaomi Buds 5 Pro"),
            (10007, 20655, "Redmi Buds 6 Pro"),
            (10007, 20660, "Xiaomi Buds 5 Pro"),
            (10007, 20661, "Xiaomi Bone Conduction Headphones 2"),
            (10007, 20664, "Xiaomi OpenWear Pro"),
            (10007, 20665, "Redmi Buds 7s"),
            (10007, 20695, "Xiaomi OpenWear Pro"),
            (10007, 20699, "Xiaomi Clip"),
            (10007, 20700, "Xiaomi Clip"),
            (10007, 20705, "Redmi Buds 8 Active"),
            (10007, 20706, "Redmi Buds 8 Active"),
            (10007, 20707, "Redmi Buds 8 Pro"),
            (10007, 20709, "Redmi Buds 8 Pro"),
            (10007, 20714, "Xiaomi Buds 6"),
            (10007, 20715, "Xiaomi Buds 6"),
            (10007, 20718, "Redmi Buds 8 Lite"),
            (10007, 20719, "Redmi Buds 8 Lite"),
            (10007, 20720, "Redmi Headphones Neo"),
            (10007, 20722, "Redmi Buds 8"),
            (10007, 20723, "Redmi Buds 8"),
            (10007, 20731, "Redmi Headphones Neo"),
            (10007, 20755, "Xiaomi Air 5"),
            (10007, 20764, "Redmi Buds 8S"),
            (10007, 20766, "Redmi Clip Neo"),
            (23117, 59907, "Redmi AirDots 3 Pro"),
            (23117, 59917, "Redmi AirDots 3 Pro"),
            (23117, 59918, "Redmi Buds 4 Pro"),
            (23117, 59919, "Redmi Buds 4 Pro"),
        ] {
            assert_eq!(model_for(vid, pid).map(|m| m.name), Some(name), "{pid}");
        }
    }

    // One id names one model.
    #[test]
    fn no_id_is_in_two_models() {
        for (i, a) in XIAOMI_MODELS.iter().enumerate() {
            for b in XIAOMI_MODELS.iter().skip(i + 1) {
                assert_ne!(a.name, b.name);
                let shared = a.vid.iter().any(|v| b.vid.contains(v))
                    && a.pids.iter().any(|p| b.pids.contains(p));
                assert!(!shared, "{} and {}", a.name, b.name);
            }
        }
    }

    // No source shows a one-piece headphone's battery bytes, so none is read as an earbud's.
    #[test]
    fn headphones_are_named_and_not_read() {
        let unread: Vec<&str> = XIAOMI_MODELS
            .iter()
            .filter(|m| m.battery_unread.is_some())
            .map(|m| m.name)
            .collect();
        assert_eq!(
            unread,
            [
                "Redmi Headphones Neo",
                "Xiaomi Bone Conduction Headphones 2"
            ]
        );
        for m in XIAOMI_MODELS.iter().filter(|m| m.battery_unread.is_some()) {
            assert_eq!((m.parts, m.caps), (&[Part::Single][..], Caps::BATTERY_ONLY));
        }
    }

    // derived-upstream: RedmiBuds3Pro.js, RedmiBuds5Pro.js, RedmiBuds6Play.js, RedmiBuds6Pro.js,
    // RedmiBuds8Lite.js, RedmiBuds8Pro.js (`noiseControl`, `eqPreset`, `lowLatencyMode`), c7d169b
    #[test]
    fn features_per_model() {
        let caps = |name: &str| by_name(name).map(|m| m.caps);
        assert_eq!(caps("Redmi Buds 3 Pro"), Some(CAPS_3_PRO));
        let reads_of = |name: &str| {
            caps(name).map(|c| (c.noise_control, c.eq_presets, c.low_latency, c.gestures))
        };
        assert_eq!(reads_of("Redmi Buds 6 Pro"), reads_of("Redmi Buds 5 Pro"));
        assert_eq!(
            caps("Redmi Buds 6 Play").map(|c| (c.noise_control, c.eq_presets, c.low_latency)),
            Some((false, &[0x00, 0x06, 0x05, 0x01, 0x07][..], true))
        );
        assert_eq!(
            caps("Redmi Buds 8 Pro").map(|c| (c.low_latency, c.eq_presets)),
            Some((false, &[0x00, 0x06, 0x05, 0x01, 0x0A][..]))
        );
        // provenance: derived-doc: the models without one of the functions 1002, 1003, 1006, 2006,
        // 2016, 3011 or 4001 to 4006 in Omega-Destroyer/PairFree data/xiaomi/products.json (0ebba78),
        // or not in it, and without settings in BudsLink's files (a7fce99); the two headphones too
        let without: Vec<&str> = XIAOMI_MODELS
            .iter()
            .filter(|m| !m.caps.reads_settings())
            .map(|m| m.name)
            .collect();
        assert_eq!(
            without,
            [
                "Xiaomi FlipBuds Pro",
                "Redmi AirDots 3 Pro",
                "Redmi Buds 3",
                "Redmi Buds 6s",
                "Redmi Buds 7s",
                "Redmi Buds SE",
                "Xiaomi Air SE",
                "Xiaomi Buds 3 Pro",
                "Xiaomi Buds 4",
                "Redmi Buds 8S",
                "Xiaomi Air 5",
                "Redmi Clip Neo",
                "Redmi Headphones Neo",
                "Xiaomi Bone Conduction Headphones 2",
            ]
        );
    }

    // derived-doc: thetriu/OpenXia docs/auth-validation-results.md:267-276 and
    // creeperkafasi/redmi-buds-linux PROTOCOL.md:21-27 (the control channel is the `fd2d` service),
    // read 2026-12-05
    #[test]
    fn recognised_by_the_service() {
        let uuid = Uuid128::parse("0000fd2d-0000-1000-8000-00805f9b34fb");
        assert_eq!(uuid, Some(XIAOMI_UUID));
        let facts = |uuids| DeviceFacts {
            name: Some("Anything"),
            modalias: None,
            uuids,
        };
        assert!(is_xiaomi(&facts(&[XIAOMI_UUID])));
        assert!(!is_xiaomi(&facts(&[])));
    }
}
