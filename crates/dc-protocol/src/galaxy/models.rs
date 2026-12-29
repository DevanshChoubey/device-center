// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsConfig.js, galaxyBudsDetector.js,
// galaxyBudsDevice.js, deviceConfigs/*.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Galaxy Buds model table, capability flags and detection.

use crate::model::{
    DeviceFacts, GALAXY_LEGACY_UUID, GALAXY_MEP_UUID, GALAXY_NEW_SPP_UUID, SPP_UUID, Uuid128,
};

/// A Galaxy Buds model, numbered as upstream (`GalaxyBudsModel`, `galaxyBudsConfig.js:32-47`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GalaxyModelId {
    /// Galaxy Buds (1).
    Buds,
    /// Galaxy Buds+ (2).
    BudsPlus,
    /// Galaxy Buds Live (3).
    BudsLive,
    /// Galaxy Buds Pro (4).
    BudsPro,
    /// Galaxy Buds2 (5).
    Buds2,
    /// Galaxy Buds2 Pro (6).
    Buds2Pro,
    /// Galaxy Buds FE (7).
    BudsFe,
    /// Galaxy Buds3 (8).
    Buds3,
    /// Galaxy Buds3 Pro (9).
    Buds3Pro,
    /// Galaxy Buds3 FE (10).
    Buds3Fe,
    /// Galaxy Buds Core (11).
    BudsCore,
    /// Galaxy Buds4 (12).
    Buds4,
    /// Galaxy Buds4 Pro (13).
    Buds4Pro,
    /// Samsung T1 (SM-R545). Not in `BudsLink`: from Samsung's own app alone, as `PairFree` read it.
    T1,
}

impl GalaxyModelId {
    /// The upstream numeric model id (1 to 13), or 0 for a model `BudsLink` does not have.
    #[must_use]
    pub const fn upstream_id(self) -> u8 {
        match self {
            Self::Buds => 1,
            Self::BudsPlus => 2,
            Self::BudsLive => 3,
            Self::BudsPro => 4,
            Self::Buds2 => 5,
            Self::Buds2Pro => 6,
            Self::BudsFe => 7,
            Self::Buds3 => 8,
            Self::Buds3Pro => 9,
            Self::Buds3Fe => 10,
            Self::BudsCore => 11,
            Self::Buds4 => 12,
            Self::Buds4Pro => 13,
            // `BudsLink` has no number for it.
            Self::T1 => 0,
        }
    }
}

/// Which status-message layout a model uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// The original Galaxy Buds (legacy message header).
    Legacy,
    /// Galaxy Buds+.
    Plus,
    /// Galaxy Buds Live.
    Live,
    /// Galaxy Buds Pro.
    Pro,
    /// Galaxy Buds2.
    Buds2,
    /// Galaxy Buds2 Pro.
    Buds2Pro,
    /// Galaxy Buds FE.
    Fe,
    /// Galaxy Buds Core, Buds3, Buds3 Pro, Buds3 FE, Buds4 and Buds4 Pro. They share the bytes up
    /// to 33 with the Buds FE; the sources disagree on the place of the charging byte after them.
    Later,
}

/// Features a Galaxy model has, per its upstream config `features` block. A control is shown only
/// if its flag is set. Each field names its upstream key.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per upstream capability; this is a capability table"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GalaxyCaps {
    /// Uses the legacy SPP message header (`sppLegacyMessageHeader`).
    pub legacy_header: bool,
    /// Reports a charging state (`chargingState`).
    pub charging_state: bool,
    /// The case reports a battery (`caseBattery`).
    pub case_battery: bool,
    /// Ambient sound mode (`ambientSound`).
    pub ambient_sound: bool,
    /// Ambient sound volume control (`ambientSoundVolume`).
    pub ambient_sound_volume: bool,
    /// Ambient voice focus (`ambientVoiceFocus`).
    pub ambient_voice_focus: bool,
    /// Customised ambient sound (`ambientCustomize`).
    pub ambient_customize: bool,
    /// Ambient sidetone (`ambientSidetone`).
    pub ambient_sidetone: bool,
    /// Active noise cancellation (`noiseCancellation`).
    pub noise_cancellation: bool,
    /// Noise control modes (`noiseControl`).
    pub noise_control: bool,
    /// Noise control mode is set per side (`noiseControlModeDualSide`).
    pub noise_control_dual_side: bool,
    /// Noise control works with one earbud (`noiseControlsWithOneEarbud`).
    pub noise_controls_with_one_earbud: bool,
    /// Noise reduction level adjustments (`noiseReductionAdjustments`).
    pub noise_reduction_adjustments: bool,
    /// Adaptive noise control (`adaptiveNoiseControl`).
    pub adaptive_noise_control: bool,
    /// New-version touch-and-hold noise control (`noiseTouchAndHoldNewVersion`).
    pub noise_touch_and_hold_new_version: bool,
    /// Detect conversations (`detectConversations`).
    pub detect_conversations: bool,
    /// Double tap on the outside raises the volume (`doubleTapVolume`).
    pub double_tap_volume: bool,
    /// Stereo pan (`stereoPan`).
    pub stereo_pan: bool,
    /// Advanced touch lock (`advancedTouchLock`).
    pub advanced_touch_lock: bool,
    /// Advanced touch lock during calls (`advancedTouchLockForCalls`).
    pub advanced_touch_lock_for_calls: bool,
    /// The touch control is a pinch (`advancedTouchIsPinch`).
    pub advanced_touch_is_pinch: bool,
    /// Lighting control (`lightingControl`).
    pub lighting_control: bool,
    /// Quick launch with advanced options (`quickLaunchAdvance`).
    pub quick_launch_advance: bool,
    /// Find-my-earbuds ring while wearing (`fmgRingWhileWearing`).
    pub fmg_ring_while_wearing: bool,
    /// Low latency, Samsung's "Gaming mode" ("Minimize audio delay"). Not a BudsLink key: from
    /// `GalaxyBudsClient` (`AdjustSoundSync`) and `PairFree`'s reading of Samsung's own apps
    /// (`docs/galaxy-id-audit.md`, "0x85"). It says the status reports the switch; whether it may
    /// be written is `messages/send_gate.rs`'s.
    pub low_latency: bool,
    /// Highest ambient volume level (`ambientVolumeMax`); 0 when upstream has none.
    pub ambient_volume_max: u8,
    /// Number of noise reduction levels (`noiseReductionLevels`); 0 when upstream has none.
    pub noise_reduction_levels: u8,
    /// Ambient customize volume levels (`ambientCustomizeVolume`); 0 when upstream has none.
    pub ambient_customize_volume: u8,
}

impl GalaxyCaps {
    /// Whether the model has a noise control mode to read and set, by any of its three wire forms:
    /// the mode byte (`noise_control`), ambient sound on/off (Buds, Buds+) or noise cancelling
    /// on/off (Buds Live).
    #[must_use]
    pub const fn has_noise_modes(&self) -> bool {
        self.noise_control || self.ambient_sound || self.noise_cancellation
    }

    /// No capabilities; entries start here and switch on what upstream lists.
    pub const NONE: Self = Self {
        legacy_header: false,
        charging_state: false,
        case_battery: false,
        ambient_sound: false,
        ambient_sound_volume: false,
        ambient_voice_focus: false,
        ambient_customize: false,
        ambient_sidetone: false,
        noise_cancellation: false,
        noise_control: false,
        noise_control_dual_side: false,
        noise_controls_with_one_earbud: false,
        noise_reduction_adjustments: false,
        adaptive_noise_control: false,
        noise_touch_and_hold_new_version: false,
        detect_conversations: false,
        double_tap_volume: false,
        stereo_pan: false,
        advanced_touch_lock: false,
        advanced_touch_lock_for_calls: false,
        advanced_touch_is_pinch: false,
        lighting_control: false,
        quick_launch_advance: false,
        fmg_ring_while_wearing: false,
        low_latency: false,
        ambient_volume_max: 0,
        noise_reduction_levels: 0,
        ambient_customize_volume: 0,
    };
}

/// What a touch-and-hold or tap option does (upstream `touchOptions` keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TouchAction {
    /// Voice assistant (`voiceAssistant`).
    VoiceAssistant,
    /// Noise control (`noiseControl`).
    NoiseControl,
    /// Volume (`volume`).
    Volume,
    /// Spotify `SpotOn` (`spotifySpotOn`).
    SpotifySpotOn,
    /// App-defined action for the left earbud (`otherL`).
    OtherLeft,
    /// App-defined action for the right earbud (`otherR`).
    OtherRight,
    /// A raw value this table has no name for.
    Unknown(u8),
}

/// Maps the raw touch option numbers a model uses to their meaning (upstream `touchOptions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchTable(pub &'static [(u8, TouchAction)]);

impl TouchTable {
    /// The action for a raw value, or [`TouchAction::Unknown`] if the table does not list it.
    #[must_use]
    pub fn action(&self, raw: u8) -> TouchAction {
        self.0
            .iter()
            .find(|(r, _)| *r == raw)
            .map_or(TouchAction::Unknown(raw), |(_, a)| *a)
    }

    /// The raw value for an action, or `None` if the table does not list it (always `None`
    /// for [`TouchAction::Unknown`]).
    #[must_use]
    pub fn raw(&self, action: TouchAction) -> Option<u8> {
        match action {
            TouchAction::Unknown(_) => None,
            TouchAction::VoiceAssistant
            | TouchAction::NoiseControl
            | TouchAction::Volume
            | TouchAction::SpotifySpotOn
            | TouchAction::OtherLeft
            | TouchAction::OtherRight => self.0.iter().find(|(_, a)| *a == action).map(|(r, _)| *r),
        }
    }
}

/// One supported Galaxy model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GalaxyModel {
    /// Upstream model id.
    pub id: GalaxyModelId,
    /// Model name (`name` in the upstream config).
    pub name: &'static str,
    /// Status-message layout.
    pub layout: Layout,
    /// Capability flags.
    pub caps: GalaxyCaps,
    /// Touch option numbers.
    pub touch: TouchTable,
}

/// Touch options shared by every model that lists the six standard ones (1 to 6).
const STANDARD_TOUCH: TouchTable = TouchTable(&[
    (1, TouchAction::VoiceAssistant),
    (2, TouchAction::NoiseControl),
    (3, TouchAction::Volume),
    (4, TouchAction::SpotifySpotOn),
    (5, TouchAction::OtherLeft),
    (6, TouchAction::OtherRight),
]);

/// The Buds3 models: only the two options every source agrees on. Samsung's own plugin has 3 interpreter, 4 mindfulness and 5
/// Spotify (shu-vro/openbuds 80cc97a, `re/vendors/samsung/PROTOCOL.md`, "Touch & hold action"); `BudsLink`,
/// `GalaxyBudsClient` and Pinna have 3 volume and 4 Spotify. The others read back as [`TouchAction::Unknown`]. The Buds3 and
/// Buds3 FE take the same message as the Buds3 Pro (`messages/more.rs`), so their 3 and up are not named either.
const BUDS3_TOUCH: TouchTable = TouchTable(&[
    (1, TouchAction::VoiceAssistant),
    (2, TouchAction::NoiseControl),
]);

/// The Buds4 family in Samsung's own app: 1 Bixby, 2 noise control, 6 volume (Omega-Destroyer/PairFree 67877f4,
/// `docs/samsung/PROTOCOL.md` L317-L319). 3, the digital assistant, and 5, anything else, are actions of the phone and read
/// back as [`TouchAction::Unknown`]. `BudsLink` and `GalaxyBudsClient` have 3 as the volume.
const BUDS4_TOUCH: TouchTable = TouchTable(&[
    (1, TouchAction::VoiceAssistant),
    (2, TouchAction::NoiseControl),
    (6, TouchAction::Volume),
]);

/// Touch options of models whose numbering has actions we do not name yet. Only the options that
/// map cleanly onto [`TouchAction`] are listed; the others read back as [`TouchAction::Unknown`].
const LEGACY_TOUCH: TouchTable = TouchTable(&[
    // GalaxyBuds.js:22-28: voiceAssistant 0, volume 2, spotifySpotOn 4, otherL 5, otherR 6.
    // quickAmbientSound (1) and ambientSound (3) are not named.
    (0, TouchAction::VoiceAssistant),
    (2, TouchAction::Volume),
    (4, TouchAction::SpotifySpotOn),
    (5, TouchAction::OtherLeft),
    (6, TouchAction::OtherRight),
]);

/// See [`LEGACY_TOUCH`]; GalaxyBudsPlus.js:26-32 (`ambientSound` 2 is not named).
const PLUS_TOUCH: TouchTable = TouchTable(&[
    (1, TouchAction::VoiceAssistant),
    (3, TouchAction::Volume),
    (4, TouchAction::SpotifySpotOn),
    (5, TouchAction::OtherLeft),
    (6, TouchAction::OtherRight),
]);

/// See [`LEGACY_TOUCH`]; GalaxyBudsLive.js:25-31 (`anc` 2 is not named).
const LIVE_TOUCH: TouchTable = TouchTable(&[
    (1, TouchAction::VoiceAssistant),
    (3, TouchAction::Volume),
    (4, TouchAction::SpotifySpotOn),
    (5, TouchAction::OtherLeft),
    (6, TouchAction::OtherRight),
]);

/// Number of Galaxy models in [`GALAXY_MODELS`].
const GALAXY_MODEL_COUNT: usize = 14;

/// All supported Galaxy models, the Buds Pro first, then in upstream id order.
pub static GALAXY_MODELS: [GalaxyModel; GALAXY_MODEL_COUNT] = [
    // derived-upstream: deviceConfigs/GalaxyBudsPro.js:4-43, c7d169b
    GalaxyModel {
        id: GalaxyModelId::BudsPro,
        name: "Galaxy Buds Pro",
        layout: Layout::Pro,
        caps: GalaxyCaps {
            case_battery: true,
            ambient_sound: true,
            ambient_sound_volume: true,
            ambient_customize: true,
            ambient_sidetone: true,
            noise_cancellation: true,
            noise_control: true,
            noise_control_dual_side: true,
            noise_controls_with_one_earbud: true,
            noise_reduction_adjustments: true,
            detect_conversations: true,
            double_tap_volume: true,
            stereo_pan: true,
            ambient_volume_max: 3,
            noise_reduction_levels: 1,
            ambient_customize_volume: 4,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: STANDARD_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBuds.js, c7d169b
    GalaxyModel {
        id: GalaxyModelId::Buds,
        name: "Galaxy Buds",
        layout: Layout::Legacy,
        caps: GalaxyCaps {
            legacy_header: true,
            ambient_sound: true,
            ambient_sound_volume: true,
            ambient_voice_focus: true,
            ambient_volume_max: 4,
            ..GalaxyCaps::NONE
        },
        touch: LEGACY_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBudsPlus.js (ambientVolumeMax 2; 3 with ambientExtraLoud, not modelled), c7d169b
    GalaxyModel {
        id: GalaxyModelId::BudsPlus,
        name: "Galaxy Buds+",
        layout: Layout::Plus,
        caps: GalaxyCaps {
            case_battery: true,
            ambient_sound: true,
            ambient_sound_volume: true,
            ambient_sidetone: true,
            double_tap_volume: true,
            ambient_volume_max: 2,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: PLUS_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBudsLive.js, c7d169b
    GalaxyModel {
        id: GalaxyModelId::BudsLive,
        name: "Galaxy Buds Live",
        layout: Layout::Live,
        caps: GalaxyCaps {
            case_battery: true,
            noise_cancellation: true,
            stereo_pan: true,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: LIVE_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBuds2.js, c7d169b
    GalaxyModel {
        id: GalaxyModelId::Buds2,
        name: "Galaxy Buds2",
        layout: Layout::Buds2,
        caps: GalaxyCaps {
            charging_state: true,
            case_battery: true,
            ambient_sound: true,
            // Not in the upstream file. observed: captures/buds2_ambient_level.txt.
            ambient_sound_volume: true,
            ambient_customize: true,
            ambient_sidetone: true,
            noise_cancellation: true,
            noise_control: true,
            noise_control_dual_side: true,
            noise_controls_with_one_earbud: true,
            double_tap_volume: true,
            stereo_pan: true,
            advanced_touch_lock: true,
            advanced_touch_lock_for_calls: true,
            fmg_ring_while_wearing: true,
            ambient_volume_max: 2,
            ambient_customize_volume: 2,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: STANDARD_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBuds2Pro.js, c7d169b
    GalaxyModel {
        id: GalaxyModelId::Buds2Pro,
        name: "Galaxy Buds2 Pro",
        layout: Layout::Buds2Pro,
        caps: GalaxyCaps {
            charging_state: true,
            case_battery: true,
            ambient_sound: true,
            // Not in the upstream file. derived-doc: furkanisikay/BudsSwitch `docs/PROTOCOL.md` L122, commit 4e6f679.
            ambient_sound_volume: true,
            ambient_customize: true,
            ambient_sidetone: true,
            noise_cancellation: true,
            noise_control: true,
            noise_control_dual_side: true,
            noise_controls_with_one_earbud: true,
            detect_conversations: true,
            double_tap_volume: true,
            stereo_pan: true,
            advanced_touch_lock: true,
            advanced_touch_lock_for_calls: true,
            fmg_ring_while_wearing: true,
            ambient_volume_max: 2,
            ambient_customize_volume: 2,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: STANDARD_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBudsFe.js, c7d169b
    GalaxyModel {
        id: GalaxyModelId::BudsFe,
        name: "Galaxy Buds FE",
        layout: Layout::Fe,
        caps: GalaxyCaps {
            charging_state: true,
            case_battery: true,
            ambient_sound: true,
            ambient_customize: true,
            ambient_sidetone: true,
            noise_cancellation: true,
            noise_control: true,
            noise_control_dual_side: true,
            noise_controls_with_one_earbud: true,
            noise_touch_and_hold_new_version: true,
            stereo_pan: true,
            advanced_touch_lock: true,
            advanced_touch_lock_for_calls: true,
            fmg_ring_while_wearing: true,
            ambient_volume_max: 2,
            ambient_customize_volume: 2,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: STANDARD_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBuds3.js, c7d169b
    GalaxyModel {
        id: GalaxyModelId::Buds3,
        name: "Galaxy Buds3",
        layout: Layout::Later,
        caps: GalaxyCaps {
            charging_state: true,
            case_battery: true,
            noise_cancellation: true,
            noise_control: true,
            noise_control_dual_side: true,
            double_tap_volume: true,
            stereo_pan: true,
            advanced_touch_lock_for_calls: true,
            advanced_touch_is_pinch: true,
            fmg_ring_while_wearing: true,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: BUDS3_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBuds3Pro.js, c7d169b
    GalaxyModel {
        id: GalaxyModelId::Buds3Pro,
        name: "Galaxy Buds3 Pro",
        layout: Layout::Later,
        caps: GalaxyCaps {
            charging_state: true,
            case_battery: true,
            ambient_sound: true,
            ambient_sound_volume: true,
            ambient_customize: true,
            ambient_sidetone: true,
            noise_cancellation: true,
            noise_control: true,
            noise_control_dual_side: true,
            noise_controls_with_one_earbud: true,
            noise_reduction_adjustments: true,
            adaptive_noise_control: true,
            noise_touch_and_hold_new_version: true,
            detect_conversations: true,
            double_tap_volume: true,
            stereo_pan: true,
            advanced_touch_lock_for_calls: true,
            advanced_touch_is_pinch: true,
            lighting_control: true,
            quick_launch_advance: true,
            fmg_ring_while_wearing: true,
            ambient_volume_max: 4,
            noise_reduction_levels: 4,
            ambient_customize_volume: 4,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: BUDS3_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBuds3Fe.js (ambientCustomize is commented out upstream), c7d169b
    GalaxyModel {
        id: GalaxyModelId::Buds3Fe,
        name: "Galaxy Buds3 FE",
        layout: Layout::Later,
        caps: GalaxyCaps {
            charging_state: true,
            case_battery: true,
            ambient_sound: true,
            ambient_sound_volume: true,
            ambient_sidetone: true,
            noise_cancellation: true,
            noise_control: true,
            noise_control_dual_side: true,
            noise_controls_with_one_earbud: true,
            noise_reduction_adjustments: true,
            adaptive_noise_control: true,
            noise_touch_and_hold_new_version: true,
            detect_conversations: true,
            double_tap_volume: true,
            stereo_pan: true,
            advanced_touch_lock_for_calls: true,
            advanced_touch_is_pinch: true,
            quick_launch_advance: true,
            fmg_ring_while_wearing: true,
            ambient_volume_max: 4,
            noise_reduction_levels: 4,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: BUDS3_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBudsCore.js, c7d169b
    GalaxyModel {
        id: GalaxyModelId::BudsCore,
        name: "Galaxy Buds Core",
        layout: Layout::Later,
        caps: GalaxyCaps {
            charging_state: true,
            case_battery: true,
            ambient_sound: true,
            ambient_customize: true,
            ambient_sidetone: true,
            noise_cancellation: true,
            noise_control: true,
            noise_control_dual_side: true,
            noise_controls_with_one_earbud: true,
            double_tap_volume: true,
            stereo_pan: true,
            advanced_touch_lock: true,
            advanced_touch_lock_for_calls: true,
            fmg_ring_while_wearing: true,
            ambient_volume_max: 2,
            ambient_customize_volume: 2,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: STANDARD_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBuds4.js, c7d169b
    GalaxyModel {
        id: GalaxyModelId::Buds4,
        name: "Galaxy Buds4",
        layout: Layout::Later,
        caps: GalaxyCaps {
            charging_state: true,
            case_battery: true,
            ambient_sound: true,
            ambient_sidetone: true,
            noise_cancellation: true,
            noise_control: true,
            noise_control_dual_side: true,
            noise_controls_with_one_earbud: true,
            adaptive_noise_control: true,
            double_tap_volume: true,
            stereo_pan: true,
            advanced_touch_lock_for_calls: true,
            advanced_touch_is_pinch: true,
            fmg_ring_while_wearing: true,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: BUDS4_TOUCH,
    },
    // derived-upstream: deviceConfigs/GalaxyBuds4Pro.js, c7d169b
    GalaxyModel {
        id: GalaxyModelId::Buds4Pro,
        name: "Galaxy Buds4 Pro",
        layout: Layout::Later,
        caps: GalaxyCaps {
            charging_state: true,
            case_battery: true,
            ambient_sound: true,
            ambient_sound_volume: true,
            ambient_customize: true,
            ambient_sidetone: true,
            noise_cancellation: true,
            noise_control: true,
            noise_control_dual_side: true,
            noise_controls_with_one_earbud: true,
            noise_reduction_adjustments: true,
            adaptive_noise_control: true,
            noise_touch_and_hold_new_version: true,
            detect_conversations: true,
            double_tap_volume: true,
            stereo_pan: true,
            advanced_touch_lock_for_calls: true,
            advanced_touch_is_pinch: true,
            quick_launch_advance: true,
            fmg_ring_while_wearing: true,
            ambient_volume_max: 4,
            noise_reduction_levels: 4,
            ambient_customize_volume: 4,
            low_latency: true,
            ..GalaxyCaps::NONE
        },
        touch: BUDS4_TOUCH,
    },
    // derived-doc: Omega-Destroyer/PairFree 67877f47ebce79ce2893799384f36ee48eb0e36e, `data/samsung/devices.json` L1001-L1048 (the
    // feature list of Samsung's app, `budsunitemgr` 9.0.10, for the T1) and `docs/samsung/PROTOCOL.md` L271-L308 (the state of the
    // Buds4 family, which it has too). The highest ambient level is in the
    // model's own entry (L1044). The app shows no noise control card for it (L1047), and the number of noise cancelling levels is given
    // nowhere: 4 is only the highest value read as a level here, and neither is changed (`send_gate.rs`).
    GalaxyModel {
        id: GalaxyModelId::T1,
        name: "Samsung T1",
        layout: Layout::Later,
        caps: GalaxyCaps {
            charging_state: true,
            case_battery: true,
            ambient_sound: true,
            ambient_sound_volume: true,
            ambient_sidetone: true,
            noise_cancellation: true,
            noise_control: true,
            noise_reduction_adjustments: true,
            noise_touch_and_hold_new_version: true,
            stereo_pan: true,
            advanced_touch_lock: true,
            advanced_touch_lock_for_calls: true,
            fmg_ring_while_wearing: true,
            ambient_volume_max: 4,
            noise_reduction_levels: 4,
            ..GalaxyCaps::NONE
        },
        touch: BUDS4_TOUCH,
    },
];

/// A matched Galaxy device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GalaxyMatch {
    /// The table entry.
    pub model: &'static GalaxyModel,
    /// The advertised UUID of the profile to connect to.
    pub profile: Uuid128,
}

/// First 14 bytes of the colour-id UUID (`DeviceIdPrefixUUID`, `galaxyBudsConfig.js:80`,
/// `d908aab5-7a90-4cbe-8641-86a553db`); the last two bytes are the id.
const ID_PREFIX: [u8; 14] = [
    0xd9, 0x08, 0xaa, 0xb5, 0x7a, 0x90, 0x4c, 0xbe, 0x86, 0x41, 0x86, 0xa5, 0x53, 0xdb,
];

fn model_entry(id: GalaxyModelId) -> Option<&'static GalaxyModel> {
    GALAXY_MODELS.iter().find(|m| m.id == id)
}

/// The id in the first advertised colour-id UUID.
pub(super) fn color_id(uuids: &[Uuid128]) -> Option<u16> {
    uuids.iter().find_map(|u| {
        let [prefix @ .., hi, lo] = u.0;
        (prefix == ID_PREFIX).then(|| u16::from_be_bytes([hi, lo]))
    })
}

/// The model for a colour id (`galaxyBudsDetector.js:20-78`).
pub(super) fn model_for_color_id(id: u16) -> Option<GalaxyModelId> {
    match id {
        0x0101 => Some(GalaxyModelId::Buds),
        0x0102..=0x010A => Some(GalaxyModelId::BudsPlus),
        0x0116..=0x011C => Some(GalaxyModelId::BudsLive),
        0x012A..=0x012D => Some(GalaxyModelId::BudsPro),
        0x0139..=0x0141 | 0x3801 => Some(GalaxyModelId::Buds2),
        0x0142..=0x0143 => Some(GalaxyModelId::BudsCore),
        0x0145..=0x0148 => Some(GalaxyModelId::Buds2Pro),
        0x014A..=0x014B => Some(GalaxyModelId::BudsFe),
        0x014D..=0x014E => Some(GalaxyModelId::Buds3),
        0x0154..=0x0155 => Some(GalaxyModelId::Buds3Pro),
        0x015B..=0x015C => Some(GalaxyModelId::Buds3Fe),
        0x0163..=0x0164 => Some(GalaxyModelId::Buds4),
        0x0167..=0x0169 => Some(GalaxyModelId::Buds4Pro),
        _ => None,
    }
}

/// The model for a name, by the detector's rules in its order (`galaxyBudsDetector.js:82-112`).
pub(crate) fn model_for_name(name: &str) -> Option<GalaxyModelId> {
    let lower = name.to_lowercase();
    let has = |part: &str| lower.contains(part);
    // The two names Samsung's app matches (PairFree 67877f4, `docs/samsung/PROTOCOL.md` L282-L284). "T1" alone is other brands' too.
    if has("galaxy t1") || has("samsung t1") {
        Some(GalaxyModelId::T1)
    } else if has("buds4 pro") {
        Some(GalaxyModelId::Buds4Pro)
    } else if has("buds3 pro") {
        Some(GalaxyModelId::Buds3Pro)
    } else if has("buds2 pro") {
        Some(GalaxyModelId::Buds2Pro)
    } else if has("buds pro") {
        Some(GalaxyModelId::BudsPro)
    } else if has("buds3 fe") {
        Some(GalaxyModelId::Buds3Fe)
    } else if has("buds fe") {
        Some(GalaxyModelId::BudsFe)
    } else if has("buds4") {
        Some(GalaxyModelId::Buds4)
    } else if has("buds3") {
        Some(GalaxyModelId::Buds3)
    } else if has("buds2") {
        Some(GalaxyModelId::Buds2)
    } else if has("buds live") {
        Some(GalaxyModelId::BudsLive)
    } else if has("buds+") || has("buds plus") {
        Some(GalaxyModelId::BudsPlus)
    } else if has("buds core") {
        Some(GalaxyModelId::BudsCore)
    } else {
        None
    }
}

/// Matches a device against the Galaxy table.
///
/// As upstream `isGalaxyLegacy` / `isGalaxyBuds` and `checkForSamsungBuds`: the MEP UUID is
/// required. With the legacy UUID the device is the original Galaxy Buds on the legacy profile.
/// Otherwise a serial service is required too: SPP, which upstream opens on every later model, or,
/// only when the device does not list SPP, the service `GalaxyBudsClient` opens on the Buds2 and
/// later ([`GALAXY_NEW_SPP_UUID`]). The sources disagree on which of the two those models use, so
/// what the device lists decides; neither is tried unlisted. The model comes from the first advertised colour-id
/// UUID if its id is in a known range, else from the name rules. A missing name never matches
/// (upstream skips the rules for a missing or empty name as well).
#[must_use]
pub fn match_galaxy(facts: &DeviceFacts<'_>) -> Option<GalaxyMatch> {
    if !facts.uuids.contains(&GALAXY_MEP_UUID) {
        return None;
    }
    if facts.uuids.contains(&GALAXY_LEGACY_UUID) {
        return Some(GalaxyMatch {
            model: model_entry(GalaxyModelId::Buds)?,
            profile: GALAXY_LEGACY_UUID,
        });
    }
    let profile = [SPP_UUID, GALAXY_NEW_SPP_UUID]
        .into_iter()
        .find(|u| facts.uuids.contains(u))?;
    let color_id = color_id(facts.uuids);
    // The Galaxy Buds On has no entry here, and its name can say anything (`super::buds_on`).
    if color_id.is_some_and(super::buds_on::is_color_id) {
        return None;
    }
    let by_id = color_id.and_then(model_for_color_id);
    let id = by_id.or_else(|| {
        facts
            .name
            .filter(|n| !n.is_empty())
            .and_then(model_for_name)
    })?;
    Some(GalaxyMatch {
        model: model_entry(id)?,
        profile,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        DeviceFacts, GALAXY_LEGACY_UUID, GALAXY_MEP_UUID, GALAXY_NEW_SPP_UUID, SPP_UUID, Uuid128,
    };

    // derived-doc: PairFree docs/samsung/PROTOCOL.md section 1, 46e760b (from GalaxyBudsClient).
    // SPP wins when both are listed (BudsLink galaxyBudsDevice.js, c7d169b).
    #[test]
    fn the_newer_serial_service_is_used_only_without_spp() {
        let name = Some("Galaxy Buds2");
        let m = detect(&[GALAXY_MEP_UUID, GALAXY_NEW_SPP_UUID], name).unwrap();
        assert_eq!(m.model.id, GalaxyModelId::Buds2);
        assert_eq!(m.profile, GALAXY_NEW_SPP_UUID);
        let both = detect(&[GALAXY_MEP_UUID, GALAXY_NEW_SPP_UUID, SPP_UUID], name).unwrap();
        assert_eq!(both.profile, SPP_UUID);
        assert!(detect(&[GALAXY_NEW_SPP_UUID], name).is_none());
    }

    // derived-doc: PairFree 67877f4, docs/samsung/PROTOCOL.md L282-L285: the two names, and the service of the Buds2 and later.
    #[test]
    fn the_t1_is_found_by_its_name() {
        let uuids = [GALAXY_MEP_UUID, GALAXY_NEW_SPP_UUID];
        for name in ["Samsung T1", "Galaxy T1 (A1B2)"] {
            let m = detect(&uuids, Some(name)).unwrap();
            assert_eq!(m.model.id, GalaxyModelId::T1, "{name}");
        }
        assert!(detect(&uuids, Some("Tour T1")).is_none());
    }

    const PREFIX: &str = "d908aab5-7a90-4cbe-8641-86a553db";

    fn id_uuid(id: u16) -> Uuid128 {
        Uuid128::parse(&format!("{PREFIX}{id:04x}")).unwrap()
    }

    fn detect(uuids: &[Uuid128], name: Option<&str>) -> Option<GalaxyMatch> {
        match_galaxy(&DeviceFacts {
            name,
            modalias: None,
            uuids,
        })
    }

    fn by_id(id: u16) -> Option<GalaxyModelId> {
        detect(&[GALAXY_MEP_UUID, SPP_UUID, id_uuid(id)], None).map(|m| m.model.id)
    }

    fn by_name(name: &str) -> Option<GalaxyModelId> {
        detect(&[GALAXY_MEP_UUID, SPP_UUID], Some(name)).map(|m| m.model.id)
    }

    fn model(id: GalaxyModelId) -> &'static GalaxyModel {
        GALAXY_MODELS.iter().find(|m| m.id == id).unwrap()
    }

    /// Upstream feature names of every flag that is set, in a fixed order.
    fn set_flags(c: &GalaxyCaps) -> Vec<&'static str> {
        let all = [
            (c.legacy_header, "sppLegacyMessageHeader"),
            (c.charging_state, "chargingState"),
            (c.case_battery, "caseBattery"),
            (c.ambient_sound, "ambientSound"),
            (c.ambient_sound_volume, "ambientSoundVolume"),
            (c.ambient_voice_focus, "ambientVoiceFocus"),
            (c.ambient_customize, "ambientCustomize"),
            (c.ambient_sidetone, "ambientSidetone"),
            (c.noise_cancellation, "noiseCancellation"),
            (c.noise_control, "noiseControl"),
            (c.noise_control_dual_side, "noiseControlModeDualSide"),
            (
                c.noise_controls_with_one_earbud,
                "noiseControlsWithOneEarbud",
            ),
            (c.noise_reduction_adjustments, "noiseReductionAdjustments"),
            (c.adaptive_noise_control, "adaptiveNoiseControl"),
            (
                c.noise_touch_and_hold_new_version,
                "noiseTouchAndHoldNewVersion",
            ),
            (c.detect_conversations, "detectConversations"),
            (c.double_tap_volume, "doubleTapVolume"),
            (c.stereo_pan, "stereoPan"),
            (c.advanced_touch_lock, "advancedTouchLock"),
            (c.advanced_touch_lock_for_calls, "advancedTouchLockForCalls"),
            (c.advanced_touch_is_pinch, "advancedTouchIsPinch"),
            (c.lighting_control, "lightingControl"),
            (c.quick_launch_advance, "quickLaunchAdvance"),
            (c.fmg_ring_while_wearing, "fmgRingWhileWearing"),
        ];
        all.iter().filter(|(on, _)| *on).map(|(_, n)| *n).collect()
    }

    // derived-upstream: deviceConfigs/GalaxyBudsPro.js:8-43, c7d169b
    #[test]
    fn buds_pro_entry_is_translated() {
        let m = &GALAXY_MODELS[0];
        assert_eq!(m.id, GalaxyModelId::BudsPro);
        assert_eq!(m.name, "Galaxy Buds Pro");
        assert_eq!(m.layout, Layout::Pro);
        let c = &m.caps;
        assert_eq!(
            set_flags(c),
            [
                "caseBattery",
                "ambientSound",
                "ambientSoundVolume",
                "ambientCustomize",
                "ambientSidetone",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "noiseControlsWithOneEarbud",
                "noiseReductionAdjustments",
                "detectConversations",
                "doubleTapVolume",
                "stereoPan",
            ]
        );
        assert!(!c.charging_state && !c.advanced_touch_lock && !c.adaptive_noise_control);
        assert_eq!(c.ambient_volume_max, 3);
        assert_eq!(c.noise_reduction_levels, 1);
        assert_eq!(c.ambient_customize_volume, 4);
        let t = &m.touch;
        for (raw, action) in [
            (1, TouchAction::VoiceAssistant),
            (2, TouchAction::NoiseControl),
            (3, TouchAction::Volume),
            (4, TouchAction::SpotifySpotOn),
            (5, TouchAction::OtherLeft),
            (6, TouchAction::OtherRight),
        ] {
            assert_eq!(t.action(raw), action);
            assert_eq!(t.raw(action), Some(raw));
        }
        assert_eq!(t.action(0), TouchAction::Unknown(0));
        assert_eq!(t.action(7), TouchAction::Unknown(7));
        assert_eq!(t.raw(TouchAction::Unknown(7)), None);
    }

    /// (model, upstream file, set flags, ambientVolumeMax, noiseReductionLevels, ambientCustomizeVolume)
    type CapsRow = (
        GalaxyModelId,
        &'static str,
        &'static [&'static str],
        u8,
        u8,
        u8,
    );

    // derived-upstream: one deviceConfigs/<file>.js per row (features block), c7d169b
    const ROWS: [CapsRow; 13] = [
        (
            GalaxyModelId::Buds,
            "GalaxyBuds.js:8-20",
            &[
                "sppLegacyMessageHeader",
                "ambientSound",
                "ambientSoundVolume",
                "ambientVoiceFocus",
            ],
            4,
            0,
            0,
        ),
        (
            GalaxyModelId::BudsPlus,
            "GalaxyBudsPlus.js:8-24",
            &[
                "caseBattery",
                "ambientSound",
                "ambientSoundVolume",
                "ambientSidetone",
                "doubleTapVolume",
            ],
            2,
            0,
            0,
        ),
        (
            GalaxyModelId::BudsLive,
            "GalaxyBudsLive.js:8-23",
            &["caseBattery", "noiseCancellation", "stereoPan"],
            0,
            0,
            0,
        ),
        (
            GalaxyModelId::BudsPro,
            "GalaxyBudsPro.js:8-35",
            &[
                "caseBattery",
                "ambientSound",
                "ambientSoundVolume",
                "ambientCustomize",
                "ambientSidetone",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "noiseControlsWithOneEarbud",
                "noiseReductionAdjustments",
                "detectConversations",
                "doubleTapVolume",
                "stereoPan",
            ],
            3,
            1,
            4,
        ),
        (
            GalaxyModelId::Buds2,
            "GalaxyBuds2.js:8-38",
            &[
                "chargingState",
                "caseBattery",
                "ambientSound",
                // not upstream's: observed, captures/buds2_ambient_level.txt
                "ambientSoundVolume",
                "ambientCustomize",
                "ambientSidetone",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "noiseControlsWithOneEarbud",
                "doubleTapVolume",
                "stereoPan",
                "advancedTouchLock",
                "advancedTouchLockForCalls",
                "fmgRingWhileWearing",
            ],
            2,
            0,
            2,
        ),
        (
            GalaxyModelId::BudsCore,
            "GalaxyBudsCore.js:8-32",
            &[
                "chargingState",
                "caseBattery",
                "ambientSound",
                "ambientCustomize",
                "ambientSidetone",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "noiseControlsWithOneEarbud",
                "doubleTapVolume",
                "stereoPan",
                "advancedTouchLock",
                "advancedTouchLockForCalls",
                "fmgRingWhileWearing",
            ],
            2,
            0,
            2,
        ),
        (
            GalaxyModelId::Buds2Pro,
            "GalaxyBuds2Pro.js:8-38",
            &[
                "chargingState",
                "caseBattery",
                "ambientSound",
                // not upstream's: derived-doc, BudsSwitch docs/PROTOCOL.md L122 (4e6f679)
                "ambientSoundVolume",
                "ambientCustomize",
                "ambientSidetone",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "noiseControlsWithOneEarbud",
                "detectConversations",
                "doubleTapVolume",
                "stereoPan",
                "advancedTouchLock",
                "advancedTouchLockForCalls",
                "fmgRingWhileWearing",
            ],
            2,
            0,
            2,
        ),
        (
            GalaxyModelId::BudsFe,
            "GalaxyBudsFe.js:8-32",
            &[
                "chargingState",
                "caseBattery",
                "ambientSound",
                "ambientCustomize",
                "ambientSidetone",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "noiseControlsWithOneEarbud",
                "noiseTouchAndHoldNewVersion",
                "stereoPan",
                "advancedTouchLock",
                "advancedTouchLockForCalls",
                "fmgRingWhileWearing",
            ],
            2,
            0,
            2,
        ),
        (
            GalaxyModelId::Buds3,
            "GalaxyBuds3.js:8-29",
            &[
                "chargingState",
                "caseBattery",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "doubleTapVolume",
                "stereoPan",
                "advancedTouchLockForCalls",
                "advancedTouchIsPinch",
                "fmgRingWhileWearing",
            ],
            0,
            0,
            0,
        ),
        (
            GalaxyModelId::Buds3Pro,
            "GalaxyBuds3Pro.js:8-45",
            &[
                "chargingState",
                "caseBattery",
                "ambientSound",
                "ambientSoundVolume",
                "ambientCustomize",
                "ambientSidetone",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "noiseControlsWithOneEarbud",
                "noiseReductionAdjustments",
                "adaptiveNoiseControl",
                "noiseTouchAndHoldNewVersion",
                "detectConversations",
                "doubleTapVolume",
                "stereoPan",
                "advancedTouchLockForCalls",
                "advancedTouchIsPinch",
                "lightingControl",
                "quickLaunchAdvance",
                "fmgRingWhileWearing",
            ],
            4,
            4,
            4,
        ),
        (
            GalaxyModelId::Buds3Fe,
            "GalaxyBuds3Fe.js:8-43 (ambientCustomize is commented out)",
            &[
                "chargingState",
                "caseBattery",
                "ambientSound",
                "ambientSoundVolume",
                "ambientSidetone",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "noiseControlsWithOneEarbud",
                "noiseReductionAdjustments",
                "adaptiveNoiseControl",
                "noiseTouchAndHoldNewVersion",
                "detectConversations",
                "doubleTapVolume",
                "stereoPan",
                "advancedTouchLockForCalls",
                "advancedTouchIsPinch",
                "quickLaunchAdvance",
                "fmgRingWhileWearing",
            ],
            4,
            4,
            0,
        ),
        (
            GalaxyModelId::Buds4,
            "GalaxyBuds4.js:8-33",
            &[
                "chargingState",
                "caseBattery",
                "ambientSound",
                "ambientSidetone",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "noiseControlsWithOneEarbud",
                "adaptiveNoiseControl",
                "doubleTapVolume",
                "stereoPan",
                "advancedTouchLockForCalls",
                "advancedTouchIsPinch",
                "fmgRingWhileWearing",
            ],
            0,
            0,
            0,
        ),
        (
            GalaxyModelId::Buds4Pro,
            "GalaxyBuds4Pro.js:8-45",
            &[
                "chargingState",
                "caseBattery",
                "ambientSound",
                "ambientSoundVolume",
                "ambientCustomize",
                "ambientSidetone",
                "noiseCancellation",
                "noiseControl",
                "noiseControlModeDualSide",
                "noiseControlsWithOneEarbud",
                "noiseReductionAdjustments",
                "adaptiveNoiseControl",
                "noiseTouchAndHoldNewVersion",
                "detectConversations",
                "doubleTapVolume",
                "stereoPan",
                "advancedTouchLockForCalls",
                "advancedTouchIsPinch",
                "quickLaunchAdvance",
                "fmgRingWhileWearing",
            ],
            4,
            4,
            4,
        ),
    ];

    // derived-upstream: ROWS above, one deviceConfigs/<file>.js per row, c7d169b
    #[test]
    fn every_model_matches_upstream_caps() {
        // `BudsLink` does not have the T1.
        let theirs = GALAXY_MODELS.iter().filter(|m| m.id.upstream_id() != 0);
        assert_eq!(theirs.count(), ROWS.len());
        for (id, file, flags, vmax, levels, cust) in ROWS {
            let c = &model(id).caps;
            assert_eq!(set_flags(c), flags, "{file}");
            assert_eq!(c.ambient_volume_max, vmax, "{file} ambientVolumeMax");
            assert_eq!(
                c.noise_reduction_levels, levels,
                "{file} noiseReductionLevels"
            );
            assert_eq!(
                c.ambient_customize_volume, cust,
                "{file} ambientCustomizeVolume"
            );
        }
    }

    // derived-upstream: galaxyBudsConfig.js:32-47 (model ids), c7d169b
    #[test]
    fn model_ids_are_the_upstream_numbers() {
        use GalaxyModelId as M;
        for (id, n) in [
            (M::Buds, 1u8),
            (M::BudsPlus, 2),
            (M::BudsLive, 3),
            (M::BudsPro, 4),
            (M::Buds2, 5),
            (M::Buds2Pro, 6),
            (M::BudsFe, 7),
            (M::Buds3, 8),
            (M::Buds3Pro, 9),
            (M::Buds3Fe, 10),
            (M::BudsCore, 11),
            (M::Buds4, 12),
            (M::Buds4Pro, 13),
        ] {
            assert_eq!(id.upstream_id(), n);
        }
    }

    // derived-upstream: galaxyBudsDetector.js:20-78 (every case range), c7d169b
    #[test]
    fn color_id_ranges_pick_the_model() {
        use GalaxyModelId as M;
        // (model, first, last); the ids just outside each range must not select it.
        let ranges: [(M, u16, u16); 12] = [
            (M::BudsPlus, 0x0102, 0x010A),
            (M::BudsLive, 0x0116, 0x011C),
            (M::BudsPro, 0x012A, 0x012D),
            (M::Buds2, 0x0139, 0x0141),
            (M::BudsCore, 0x0142, 0x0143),
            (M::Buds2Pro, 0x0145, 0x0148),
            (M::BudsFe, 0x014A, 0x014B),
            (M::Buds3, 0x014D, 0x014E),
            (M::Buds3Pro, 0x0154, 0x0155),
            (M::Buds3Fe, 0x015B, 0x015C),
            (M::Buds4, 0x0163, 0x0164),
            (M::Buds4Pro, 0x0167, 0x0169),
        ];
        for (id, first, last) in ranges {
            assert_eq!(by_id(first), Some(id), "{id:?} first");
            assert_eq!(by_id(last), Some(id), "{id:?} last");
            assert_ne!(by_id(first - 1), Some(id), "{id:?} below");
            assert_ne!(by_id(last + 1), Some(id), "{id:?} above");
        }
        assert_eq!(by_id(0x0101), Some(M::Buds));
        assert_eq!(by_id(0x0100), None);
        assert_eq!(by_id(0x3801), Some(M::Buds2));
        assert_eq!(by_id(0x3800), None);
        assert_eq!(by_id(0x3802), None);
        // Gaps inside the table select nothing.
        for gap in [
            0x0144, 0x0149, 0x014C, 0x014F, 0x0156, 0x015A, 0x0165, 0x0166, 0x016A,
        ] {
            assert_eq!(by_id(gap), None, "{gap:04x}");
        }
        // The profile for an id match is SPP.
        let m = detect(&[GALAXY_MEP_UUID, SPP_UUID, id_uuid(0x012A)], None).unwrap();
        assert_eq!(m.profile, SPP_UUID);
    }

    // derived-upstream: galaxyBudsDetector.js:82-112 (name rules, in order), c7d169b
    #[test]
    fn name_fallback_order() {
        use GalaxyModelId as M;
        assert_eq!(by_name("Galaxy Buds2 Pro"), Some(M::Buds2Pro));
        assert_eq!(by_name("Pocket Buds Pro"), Some(M::BudsPro));
        assert_eq!(by_name("Galaxy Buds4 Pro"), Some(M::Buds4Pro));
        assert_eq!(by_name("Galaxy Buds3 Pro"), Some(M::Buds3Pro));
        assert_eq!(by_name("Galaxy Buds3 FE"), Some(M::Buds3Fe));
        assert_eq!(by_name("Galaxy Buds FE"), Some(M::BudsFe));
        assert_eq!(by_name("Galaxy Buds4"), Some(M::Buds4));
        assert_eq!(by_name("Galaxy Buds3"), Some(M::Buds3));
        assert_eq!(by_name("Galaxy Buds2"), Some(M::Buds2));
        assert_eq!(by_name("Galaxy Buds Live"), Some(M::BudsLive));
        assert_eq!(by_name("buds plus"), Some(M::BudsPlus));
        assert_eq!(by_name("Buds+"), Some(M::BudsPlus));
        assert_eq!(by_name("Galaxy Buds Core"), Some(M::BudsCore));
        assert_eq!(by_name("Some Headset"), None);
        // The id wins over the name when it is in range.
        let m = detect(
            &[GALAXY_MEP_UUID, SPP_UUID, id_uuid(0x012A)],
            Some("Galaxy Buds2"),
        )
        .unwrap();
        assert_eq!(m.model.id, M::BudsPro);
        // An id UUID outside every range falls back to the name.
        let m = detect(
            &[GALAXY_MEP_UUID, SPP_UUID, id_uuid(0x0144)],
            Some("Galaxy Buds2"),
        )
        .unwrap();
        assert_eq!(m.model.id, M::Buds2);
    }

    // derived-upstream: galaxyBudsDevice.js:24-32 isGalaxyLegacy; galaxyBudsDetector.js:6-7, c7d169b
    #[test]
    fn legacy_uuid_is_original_buds_on_legacy_profile() {
        let m = detect(&[GALAXY_MEP_UUID, GALAXY_LEGACY_UUID], Some("anything")).unwrap();
        assert_eq!(m.model.id, GalaxyModelId::Buds);
        assert_eq!(m.profile, GALAXY_LEGACY_UUID);
        assert_eq!(m.model.layout, Layout::Legacy);
        assert!(m.model.caps.legacy_header);
        // Legacy wins even if SPP is also advertised.
        let m = detect(&[GALAXY_MEP_UUID, SPP_UUID, GALAXY_LEGACY_UUID], None).unwrap();
        assert_eq!(m.profile, GALAXY_LEGACY_UUID);
    }

    // derived-upstream: galaxyBudsDevice.js:34-45 isGalaxyBuds (needs MEP and SPP), c7d169b
    #[test]
    fn spp_without_mep_is_not_galaxy() {
        assert!(detect(&[SPP_UUID, id_uuid(0x012A)], Some("Galaxy Buds Pro")).is_none());
        assert!(detect(&[GALAXY_LEGACY_UUID], None).is_none());
    }

    // derived-upstream: galaxyBudsDevice.js:24-45, c7d169b
    #[test]
    fn mep_without_spp_or_legacy_is_not_galaxy() {
        assert!(detect(&[GALAXY_MEP_UUID, id_uuid(0x012A)], Some("Galaxy Buds Pro")).is_none());
        assert!(detect(&[GALAXY_MEP_UUID], Some("Galaxy Buds Pro")).is_none());
    }

    // derived-upstream: galaxyBudsDetector.js:82 (`if (!model && name)`), c7d169b
    #[test]
    fn no_name_and_no_id_is_none() {
        assert!(detect(&[GALAXY_MEP_UUID, SPP_UUID], None).is_none());
        assert!(detect(&[GALAXY_MEP_UUID, SPP_UUID], Some("")).is_none());
    }

    // derived-upstream: deviceUtils.js:7, galaxyBudsConfig.js:78-80, c7d169b
    #[test]
    fn uuid_constants_match_upstream_text() {
        assert_eq!(
            Uuid128::parse("00001101-0000-1000-8000-00805f9b34fb"),
            Some(SPP_UUID)
        );
        assert_eq!(
            Uuid128::parse("f8620674-a1ed-41ab-a8b9-de9ad655729d"),
            Some(GALAXY_MEP_UUID)
        );
        assert_eq!(
            Uuid128::parse("00001102-0000-1000-8000-00805f9b34fd"),
            Some(GALAXY_LEGACY_UUID)
        );
    }

    // derived-upstream: deviceConfigs/GalaxyBuds.js:21-29, GalaxyBudsPlus.js:25-32, GalaxyBudsLive.js:24-31, c7d169b
    #[test]
    fn legacy_touch_tables_match_upstream() {
        use GalaxyModelId as M;
        use TouchAction as T;
        // (model, [(raw, action)] that must resolve, [raw] that must read as Unknown)
        type Case<'a> = (M, &'a [(u8, T)], &'a [u8]);
        let cases: [Case<'_>; 3] = [
            // quickAmbientSound 1 and ambientSound 3 are not named.
            (
                M::Buds,
                &[
                    (0, T::VoiceAssistant),
                    (2, T::Volume),
                    (4, T::SpotifySpotOn),
                    (5, T::OtherLeft),
                    (6, T::OtherRight),
                ],
                &[1, 3],
            ),
            // ambientSound 2 is not named.
            (
                M::BudsPlus,
                &[
                    (1, T::VoiceAssistant),
                    (3, T::Volume),
                    (4, T::SpotifySpotOn),
                    (5, T::OtherLeft),
                    (6, T::OtherRight),
                ],
                &[2],
            ),
            // anc 2 is not named.
            (
                M::BudsLive,
                &[
                    (1, T::VoiceAssistant),
                    (3, T::Volume),
                    (4, T::SpotifySpotOn),
                    (5, T::OtherLeft),
                    (6, T::OtherRight),
                ],
                &[2],
            ),
        ];
        for (id, named, unnamed) in cases {
            let touch = model(id).touch;
            for &(raw, action) in named {
                assert_eq!(touch.action(raw), action, "{id:?} raw {raw}");
                assert_eq!(touch.raw(action), Some(raw), "{id:?} {action:?}");
            }
            for &raw in unnamed {
                assert_eq!(touch.action(raw), T::Unknown(raw), "{id:?} raw {raw}");
            }
        }
    }
}
