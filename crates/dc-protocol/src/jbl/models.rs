// The characteristics are facts from Limplom/jblcli `src/jblcli/frames.py` (0376a54), duskyme/
// jbl-tune-flex-ctrl (b8bb0ed), edsuuu/OpenHeadphones `src/protocol/jbl.rs:12-14` (dfb48e8) and
// mauricioprado00/jbl-ctl `jbl.py:17-18` (0927c9f); the product ids from device information frames
// of the devices themselves; read 2026-12-20. `docs/jbl-id-audit.md` has the evidence of every
// entry. The code is ours.

//! The JBL models whose control protocol is proven, and where their control link is.
//!
//! A model is recognised by its whole Bluetooth name, which is only a hint: the session goes on
//! only once the device has reported the model's product id and the paired device's own address.
//! JBL sells models with several other protocols, so a name that is not in the table says nothing
//! about a control link, and such a device is never sent anything of this protocol.

use dc_core::{DeviceClass, Part};

use super::messages::{NoiseMode, TouchPage};
use crate::model::{DeviceFacts, Uuid128};
use crate::wire::{Basis, Source};

/// The characteristic the device notifies frames on.
pub const NOTIFY: Uuid128 = Uuid128(*b"excelpoint.com\x00\x01");

/// The characteristic frames are written to, with response.
pub const WRITE: Uuid128 = Uuid128(*b"excelpoint.com\x00\x02");

/// What the control link's LE address adds to the classic device's name in its own name.
pub const PEER_NAME_SUFFIX: &str = "-LE";

/// A JBL model.
#[derive(Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a capability table: one independent flag per setting (rule A10)"
)]
pub struct JblModel {
    /// The Bluetooth name, which is also the name shown.
    pub name: &'static str,
    /// The product id the device reports.
    pub product_id: u16,
    /// The ids of its versions for other countries.
    pub other_ids: &'static [u16],
    /// Its other Bluetooth names: the same model, sold under another name.
    pub other_names: &'static [&'static str],
    /// How it is spoken to.
    pub dialect: Dialect,
    /// The kind of device.
    pub class: DeviceClass,
    /// The battery parts.
    pub parts: &'static [Part],
    /// Whether it has noise control at all.
    pub noise_control: bool,
    /// The noise control modes that may be set.
    pub noise_modes: &'static [NoiseMode],
    /// Whether noise control is switched off by the request that sets a mode, with none of them on.
    /// The other models have a request of its own for off.
    pub off_in_pairs: bool,
    /// Whether the noise cancelling level (1 to 7) is read and set.
    pub anc_level: bool,
    /// Whether the equalizer presets are read and set.
    pub equalizer: bool,
    /// Whether spatial sound is read and set.
    pub spatial: bool,
    /// Whether the low-volume equalizer is read and set.
    pub low_volume_eq: bool,
    /// Whether spoken prompts are read and switched.
    pub voice_prompts: bool,
    /// Whether `VoiceAware` is read and set.
    pub voice_aware: bool,
    /// Whether the balance is read and set.
    pub balance: bool,
    /// Whether the automatic power off is read and set.
    pub power_off: bool,
    /// Whether adaptive noise cancelling is read and switched.
    pub adaptive: bool,
    /// Whether the automatic compensation of noise cancelling is read and switched.
    pub compensation: bool,
    /// Whether playing and pausing by wearing is read and switched.
    pub auto_play: bool,
    /// What the touch controls of each earbud do is read and chosen, on a page that begins with this.
    pub touch: Option<TouchPage>,
    /// The changes offered that nobody is known to have tried on the model, for a sentence.
    pub untried: Option<&'static str>,
}

/// How a model is spoken to. The maker's app has a class for each (`docs/jbl-id-audit.md`, "Dialects").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// Its classes `u3.bes`: a command for each setting.
    Direct,
    /// Its classes `u3.protocol3`: the same, but some settings are features with a number (`06`).
    Feature,
    /// Its classes `u3.protocol4`: other frames ([`super::four`]).
    Four,
}

const BUDS: &[Part] = &[Part::Left, Part::Right, Part::Case];
const ALL_MODES: &[NoiseMode] = &[
    NoiseMode::NoiseCancelling,
    NoiseMode::AmbientAware,
    NoiseMode::TalkThru,
    NoiseMode::Off,
];

/// The modes of a model without noise cancelling.
const WITHOUT_CANCELLING: &[NoiseMode] =
    &[NoiseMode::AmbientAware, NoiseMode::TalkThru, NoiseMode::Off];
/// The modes of a model the maker's app offers nothing but noise cancelling on.
const CANCELLING_ONLY: &[NoiseMode] = &[NoiseMode::NoiseCancelling, NoiseMode::Off];

/// The page of the older models (PairFree 67877f47 `docs/jbl/PROTOCOL.md` L291-L298). Where a model lets sound in and does not cancel noise, or
/// the other way round, no source says which modes a tap goes through at first.
const TOUCH: Option<TouchPage> = Some(page(0x0A, Some(0x0B)));
const TOUCH_AMBIENT: Option<TouchPage> = Some(page(0x0A, Some(0x0D)));
const TOUCH_NO_CYCLE: Option<TouchPage> = Some(page(0x0A, None));

/// The page of the newer ones, from the file of each model (`gestureConfig`).
const fn page(play: u8, cycle: Option<u8>) -> TouchPage {
    TouchPage { play, cycle }
}

/// The middle of the balance in the newest frames.
pub(super) const BALANCE_MIDDLE: u8 = 50;

/// Earbuds with none of the settings.
const EARBUDS: JblModel = JblModel {
    name: "",
    product_id: 0,
    other_ids: &[],
    other_names: &[],
    dialect: Dialect::Direct,
    class: DeviceClass::Earbuds,
    parts: BUDS,
    noise_control: false,
    noise_modes: &[],
    off_in_pairs: false,
    anc_level: false,
    equalizer: false,
    spatial: false,
    low_volume_eq: false,
    voice_prompts: false,
    voice_aware: false,
    balance: false,
    power_off: false,
    adaptive: false,
    compensation: false,
    auto_play: false,
    touch: None,
    untried: Some("a change"),
};

/// Headphones with none of the settings.
const HEADPHONES: JblModel = JblModel {
    class: DeviceClass::Headphones,
    parts: &[Part::Single],
    ..EARBUDS
};

/// Every model, with its evidence.
pub static JBL_MODELS: &[JblModel] = &[
    // A capture of the maker's app and two owners' programs (jblcli, jbl-ctl). The Chinese one (`20CF`) has the same class and the same cards
    // in the maker's app.
    JblModel {
        name: "JBL Live 770NC",
        product_id: 0x20CE,
        other_ids: &[0x20CF],
        noise_control: true,
        noise_modes: ALL_MODES,
        equalizer: true,
        spatial: true,
        low_volume_eq: true,
        voice_prompts: true,
        voice_aware: true,
        balance: true,
        power_off: true,
        auto_play: true,
        untried: Some("the automatic play and pause"),
        ..HEADPHONES
    },
    // Two owners' programs (jbl-tune-flex-ctrl, OpenHeadphones) with frames of their earbuds.
    JblModel {
        name: "JBL Tune Flex 2",
        product_id: 0x210E,
        dialect: Dialect::Feature,
        noise_control: true,
        noise_modes: ALL_MODES,
        anc_level: true,
        equalizer: true,
        spatial: true,
        voice_prompts: true,
        balance: true,
        power_off: true,
        adaptive: true,
        compensation: true,
        touch: TOUCH,
        untried: Some(
            "the voice prompts, the balance, spatial sound, the automatic power off, the touch controls, adaptive noise cancelling and automatic compensation",
        ),
        ..EARBUDS
    },
    // One owner's program with frames of the earbuds (AhmadRun/jbl-control), another owner's
    // capture (ncr/omarchy-headphones) and PairFree's reading of the maker's app. Both owners switch
    // noise control off with no mode on; the app's `13` was never shown on these earbuds.
    JblModel {
        name: "JBL Wave Buds 2",
        product_id: 0x2100,
        dialect: Dialect::Feature,
        noise_control: true,
        noise_modes: ALL_MODES,
        off_in_pairs: true,
        voice_prompts: true,
        balance: true,
        power_off: true,
        touch: Some(page(0x0A, Some(0x0B))),
        untried: Some("the balance, the automatic power off and the touch controls"),
        ..EARBUDS
    },
    // One device report (PairFree `data/jbl/reports`) for what is read; the changes are the maker's app's ([`BASES`]).
    JblModel {
        name: "JBL TUNE BUDS",
        product_id: 0x20B9,
        other_ids: &[0x20BA],
        noise_control: true,
        noise_modes: ALL_MODES,
        voice_prompts: true,
        balance: true,
        touch: TOUCH,
        ..EARBUDS
    },
    // The maker's app ([`BASES`]). An owner changed the modes, the equalizer and the balance (gijogadds/JBL-Headphones
    // `docs/model-compatibility.md:118`, 797cb5a), and Gadgetbridge has the model (a96c488).
    JblModel {
        name: "JBL Tune Buds 2",
        product_id: 0x210C,
        dialect: Dialect::Feature,
        noise_control: true,
        noise_modes: ALL_MODES,
        anc_level: true,
        equalizer: true,
        spatial: true,
        voice_prompts: true,
        voice_aware: true,
        balance: true,
        power_off: true,
        adaptive: true,
        compensation: true,
        touch: TOUCH,
        untried: Some(
            "the noise cancelling level, the voice prompts, VoiceAware, spatial sound, the automatic power off, the touch controls, adaptive noise cancelling and \
             automatic compensation",
        ),
        ..EARBUDS
    },
    // The rest are the maker's app's alone ([`BASES`], and [`super::bases::MORE`]), but the Tune 780NC: its owner made every change of it from a
    // computer and read it back (NeoHBz/JBLProtocol4 `notes/stage5-findings.md` L71-L109, e7a5a50).
    JblModel {
        name: "JBL TUNE130NC TWS",
        product_id: 0x2049,
        other_ids: &[0x204A],
        other_names: &["JBL TUNE ANC"],
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL TUNE230NC TWS",
        product_id: 0x204B,
        other_ids: &[0x204C],
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL TUNE235NC TWS",
        product_id: 0x20E5,
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL RFL FLOW PRO",
        product_id: 0x202D,
        other_ids: &[0x202E],
        other_names: &["JBL REFLECT FLOW PRO"],
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        auto_play: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL ENDURANCE RACE TWS",
        product_id: 0x204D,
        other_ids: &[0x204E],
        dialect: Dialect::Direct,
        noise_modes: WITHOUT_CANCELLING,
        noise_control: true,
        balance: true,
        touch: TOUCH_NO_CYCLE,
        ..EARBUDS
    },
    JblModel {
        name: "JBL LIVE PRO 2 TWS",
        product_id: 0x2058,
        other_ids: &[0x2059],
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        auto_play: true,
        balance: true,
        voice_prompts: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Endurance Peak 3",
        product_id: 0x2083,
        other_ids: &[0x2084, 0x212A, 0x212B],
        other_names: &["JBL Endurance Peak 3 TWS"],
        dialect: Dialect::Direct,
        noise_modes: WITHOUT_CANCELLING,
        noise_control: true,
        balance: true,
        voice_prompts: true,
        touch: TOUCH_AMBIENT,
        ..EARBUDS
    },
    JblModel {
        name: "JBL TUNE FLEX",
        product_id: 0x207F,
        other_ids: &[0x2080],
        other_names: &["JBL TUNE330NC TWS"],
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        balance: true,
        voice_prompts: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL WAVE FLEX",
        product_id: 0x2092,
        other_names: &["JBL VIBE FLEX"],
        dialect: Dialect::Direct,
        noise_modes: WITHOUT_CANCELLING,
        noise_control: true,
        touch: TOUCH_NO_CYCLE,
        ..EARBUDS
    },
    JblModel {
        name: "JBL WAVE BUDS",
        product_id: 0x2090,
        other_names: &["JBL VIBE BUDS"],
        dialect: Dialect::Direct,
        noise_modes: WITHOUT_CANCELLING,
        noise_control: true,
        touch: TOUCH_NO_CYCLE,
        ..EARBUDS
    },
    JblModel {
        name: "JBL WAVE BEAM",
        product_id: 0x2091,
        other_names: &["JBL VIBE BEAM"],
        dialect: Dialect::Direct,
        noise_modes: WITHOUT_CANCELLING,
        noise_control: true,
        touch: TOUCH_NO_CYCLE,
        ..EARBUDS
    },
    JblModel {
        name: "JBL LIVE FLEX",
        product_id: 0x2099,
        other_ids: &[0x209A],
        dialect: Dialect::Direct,
        noise_modes: CANCELLING_ONLY,
        noise_control: true,
        spatial: true,
        auto_play: true,
        balance: true,
        voice_prompts: true,
        touch: TOUCH_NO_CYCLE,
        ..EARBUDS
    },
    JblModel {
        name: "JBL TOUR PRO 2",
        product_id: 0x2093,
        other_ids: &[0x2094, 0x20E8],
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        auto_play: true,
        balance: true,
        voice_prompts: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Tune 245NC TWS",
        product_id: 0x211E,
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        balance: true,
        voice_prompts: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL TUNE BEAM",
        product_id: 0x20BB,
        other_ids: &[0x20BC],
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        balance: true,
        voice_prompts: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Soundgear Sense",
        product_id: 0x20C4,
        dialect: Dialect::Direct,
        equalizer: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        touch: TOUCH_NO_CYCLE,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Live Beam 3",
        product_id: 0x20EF,
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        adaptive: true,
        compensation: true,
        equalizer: true,
        balance: true,
        voice_prompts: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Live Flex 3",
        product_id: 0x20F0,
        dialect: Dialect::Direct,
        noise_modes: CANCELLING_ONLY,
        noise_control: true,
        adaptive: true,
        compensation: true,
        equalizer: true,
        balance: true,
        voice_prompts: true,
        touch: TOUCH_NO_CYCLE,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Wave Flex 2",
        product_id: 0x20FF,
        dialect: Dialect::Feature,
        noise_modes: WITHOUT_CANCELLING,
        noise_control: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        touch: Some(page(0x08, Some(0x0D))),
        ..EARBUDS
    },
    JblModel {
        name: "JBL Vibe Flex 2",
        product_id: 0x2103,
        dialect: Dialect::Feature,
        noise_modes: WITHOUT_CANCELLING,
        noise_control: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        touch: Some(page(0x08, Some(0x0D))),
        ..EARBUDS
    },
    JblModel {
        name: "JBL Vibe Buds 2",
        product_id: 0x2104,
        dialect: Dialect::Feature,
        noise_modes: ALL_MODES,
        noise_control: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        touch: Some(page(0x0A, Some(0x0B))),
        ..EARBUDS
    },
    JblModel {
        name: "JBL Tune Beam 2",
        product_id: 0x210D,
        dialect: Dialect::Feature,
        noise_modes: ALL_MODES,
        noise_control: true,
        anc_level: true,
        adaptive: true,
        compensation: true,
        equalizer: true,
        spatial: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        touch: TOUCH,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Tune 255NC",
        product_id: 0x2164,
        dialect: Dialect::Feature,
        noise_modes: ALL_MODES,
        noise_control: true,
        anc_level: true,
        adaptive: true,
        compensation: true,
        equalizer: true,
        spatial: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        touch: Some(page(0x08, Some(0x0B))),
        ..EARBUDS
    },
    JblModel {
        name: "JBL TOUR ONE M2",
        product_id: 0x2085,
        other_ids: &[0x2086],
        other_names: &["JBL TOUR ONE 2", "JBL TOUR ONE MKII"],
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        spatial: true,
        low_volume_eq: true,
        auto_play: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 520BT",
        product_id: 0x20B3,
        other_ids: &[0x20F7],
        dialect: Dialect::Direct,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 525BT",
        product_id: 0x20E7,
        dialect: Dialect::Direct,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 527BT",
        product_id: 0x2122,
        dialect: Dialect::Direct,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 720BT",
        product_id: 0x20B4,
        dialect: Dialect::Direct,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Live 670NC",
        product_id: 0x20CC,
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        equalizer: true,
        spatial: true,
        low_volume_eq: true,
        auto_play: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Live 675NC",
        product_id: 0x20CD,
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        equalizer: true,
        spatial: true,
        low_volume_eq: true,
        auto_play: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Live 775NC",
        product_id: 0x2124,
        dialect: Dialect::Direct,
        noise_modes: ALL_MODES,
        noise_control: true,
        equalizer: true,
        spatial: true,
        low_volume_eq: true,
        auto_play: true,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 780NC",
        product_id: 0x215F,
        dialect: Dialect::Four,
        noise_modes: ALL_MODES,
        noise_control: true,
        spatial: true,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        untried: None,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 680NC",
        product_id: 0x215E,
        dialect: Dialect::Four,
        noise_modes: ALL_MODES,
        noise_control: true,
        spatial: true,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 785NC",
        product_id: 0x21A4,
        dialect: Dialect::Four,
        noise_modes: ALL_MODES,
        noise_control: true,
        spatial: true,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tour One M3",
        product_id: 0x2101,
        dialect: Dialect::Four,
        noise_modes: ALL_MODES,
        noise_control: true,
        adaptive: true,
        compensation: true,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Live 680NC",
        product_id: 0x2160,
        dialect: Dialect::Four,
        noise_control: true,
        adaptive: true,
        compensation: true,
        spatial: true,
        voice_aware: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Live 780NC",
        product_id: 0x2161,
        dialect: Dialect::Four,
        noise_control: true,
        adaptive: true,
        compensation: true,
        spatial: true,
        voice_aware: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 530BT",
        product_id: 0x2162,
        other_ids: &[0x2189],
        dialect: Dialect::Four,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 730BT",
        product_id: 0x2163,
        dialect: Dialect::Four,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 535BT",
        product_id: 0x2194,
        dialect: Dialect::Four,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 735BT",
        product_id: 0x2195,
        dialect: Dialect::Four,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 520BT2",
        product_id: 0x2188,
        dialect: Dialect::Four,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 135BT",
        product_id: 0x2135,
        dialect: Dialect::Four,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Tune 235BT",
        product_id: 0x2136,
        dialect: Dialect::Four,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Endurance Run 3 Wireless",
        product_id: 0x214F,
        dialect: Dialect::Four,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Endurance Pace",
        product_id: 0x2150,
        dialect: Dialect::Four,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..HEADPHONES
    },
    JblModel {
        name: "JBL Endurance Peak 4",
        product_id: 0x2151,
        dialect: Dialect::Four,
        spatial: true,
        voice_aware: true,
        balance: true,
        voice_prompts: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Endurance Zone",
        product_id: 0x2134,
        dialect: Dialect::Four,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Sense Lite",
        product_id: 0x2133,
        dialect: Dialect::Four,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Sense Pro",
        product_id: 0x2153,
        dialect: Dialect::Four,
        spatial: true,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Soundgear Clips",
        product_id: 0x2152,
        dialect: Dialect::Four,
        balance: true,
        voice_prompts: true,
        power_off: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Tune Flex 3",
        product_id: 0x21B6,
        dialect: Dialect::Four,
        noise_control: true,
        spatial: true,
        voice_aware: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Tune Buds 3",
        product_id: 0x21B7,
        dialect: Dialect::Four,
        noise_control: true,
        spatial: true,
        voice_aware: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Tune Beam 3",
        product_id: 0x21B8,
        other_ids: &[0x21B9],
        dialect: Dialect::Four,
        noise_control: true,
        spatial: true,
        voice_aware: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Wave Flex 3",
        product_id: 0x21AD,
        dialect: Dialect::Four,
        noise_control: true,
        voice_aware: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Wave Buds 3",
        product_id: 0x21AB,
        dialect: Dialect::Four,
        noise_control: true,
        voice_aware: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Wave Beam 3",
        product_id: 0x21AC,
        dialect: Dialect::Four,
        noise_control: true,
        voice_aware: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Vibe Flex 3",
        product_id: 0x21B2,
        dialect: Dialect::Four,
        noise_control: true,
        voice_aware: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Vibe Buds 3",
        product_id: 0x21B3,
        dialect: Dialect::Four,
        noise_control: true,
        voice_aware: true,
        ..EARBUDS
    },
    JblModel {
        name: "JBL Vibe Beam 3",
        product_id: 0x21B4,
        dialect: Dialect::Four,
        noise_control: true,
        voice_aware: true,
        ..EARBUDS
    },
];

/// What a change of a model rests on, where the maker's app is the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingBasis {
    /// The product id.
    pub product_id: u16,
    /// The id of the change on [`super::guard::SENT`].
    pub id: u16,
    /// The app and the place in it.
    pub basis: Basis,
}

/// A card of the maker's app: its file for the model, which says that the model has the setting. The commands of the card are in the classes that
/// `earshot` names (`guard::SENT`).
macro_rules! card {
    ($product:literal, $id:literal, $file:literal, $line:literal, $card:literal) => {
        SettingBasis {
            product_id: $product,
            id: $id,
            basis: Basis::Official {
                app: "JBL Headphones 5.38.2",
                place: concat!($file, ", ", $card),
                read_in: Source::Command {
                    name: $card,
                    id: $id,
                    url: concat!(
                        "https://github.com/gijogadds/JBL-Headphones/blob/797cb5afce7ace7bab9b6454c73e9a825fb71016/data/",
                        $file,
                        "#L",
                        $line
                    ),
                    date: "2026-12-25",
                },
            },
        }
    };
}

/// The changes that rest on the maker's app. The others have two owners' programs or captures (`docs/jbl-id-audit.md`, "Evidence by model").
pub static BASES: &[SettingBasis] = &[
    card!(
        0x210E,
        0x9303,
        "models/jbl_tune_flex_2.json",
        "19",
        "VoicePromptCard"
    ),
    card!(
        0x210E,
        0xA800,
        "models/jbl_tune_flex_2.json",
        "25",
        "LeftRightBalanceCard"
    ),
    card!(
        0x2100,
        0x9303,
        "models/jbl_wave_buds_2.json",
        "14",
        "VoicePromptCard"
    ),
    card!(
        0x2100,
        0xA800,
        "models/jbl_wave_buds_2.json",
        "18",
        "LeftRightBalanceCard"
    ),
    card!(
        0x20B9,
        0x9110,
        "models/jbl_tune_buds.json",
        "6-8",
        "ANC, AA and TT"
    ),
    card!(
        0x20B9,
        0x9113,
        "models/jbl_tune_buds.json",
        "6-8",
        "ANC, AA and TT"
    ),
    card!(
        0x20B9,
        0x9303,
        "models/jbl_tune_buds.json",
        "19",
        "VoicePromptCard"
    ),
    card!(
        0x20B9,
        0xA800,
        "models/jbl_tune_buds.json",
        "17",
        "LeftRightBalanceCard"
    ),
    card!(
        0x210C,
        0x9110,
        "models/jbl_tune_buds_2.json",
        "7-9",
        "ANC, AA and TT"
    ),
    card!(
        0x210C,
        0x9113,
        "models/jbl_tune_buds_2.json",
        "7-9",
        "ANC, AA and TT"
    ),
    card!(
        0x210C,
        0x9120,
        "models/jbl_tune_buds_2.json",
        "15",
        "AscHaveAncLevelCard"
    ),
    card!(0x210C, 0xA203, "product_feature.json", "57-61", "eq_preset"),
    card!(
        0x210C,
        0x9303,
        "models/jbl_tune_buds_2.json",
        "19",
        "VoicePromptCard"
    ),
    card!(
        0x210C,
        0xA800,
        "models/jbl_tune_buds_2.json",
        "25",
        "LeftRightBalanceCard"
    ),
];

/// The model a device's name points at. The device can have called itself by its LE address's name
/// ([`PEER_NAME_SUFFIX`]; `docs/jbl-id-audit.md`, "Recognition"), so one such ending is left out.
#[must_use]
pub fn match_jbl(facts: &DeviceFacts<'_>) -> Option<&'static JblModel> {
    let name = facts.name?;
    let name = name.strip_suffix(PEER_NAME_SUFFIX).unwrap_or(name);
    JBL_MODELS
        .iter()
        .find(|m| m.name == name || m.other_names.contains(&name))
}

impl JblModel {
    /// What the control link's address adds to the name. The Tune 780NC advertises the name as it is
    /// (NeoHBz/JBLProtocol4 `notes/stage5-findings.md` L11, e7a5a50).
    #[must_use]
    pub const fn peer_suffix(&self) -> &'static str {
        match self.dialect {
            Dialect::Direct | Dialect::Feature => PEER_NAME_SUFFIX,
            Dialect::Four => "",
        }
    }

    /// Whether a device that reports this product id is of this model.
    #[must_use]
    pub fn has_id(&self, product_id: u16) -> bool {
        self.product_id == product_id || self.other_ids.contains(&product_id)
    }

    /// Whether any setting of this model may be changed.
    #[must_use]
    pub fn has_settings(&self) -> bool {
        !self.noise_modes.is_empty()
            || [
                self.anc_level,
                self.equalizer,
                self.spatial,
                self.low_volume_eq,
                self.voice_prompts,
                self.voice_aware,
                self.balance,
                self.power_off,
                self.adaptive,
                self.compensation,
                self.auto_play,
            ]
            .contains(&true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Option<&'static str> {
        match_jbl(&DeviceFacts {
            name: Some(name),
            modalias: None,
            uuids: &[],
        })
        .map(|m| m.name)
    }

    // provenance: derived-doc, jblcli frames.py:18-19 (0376a54), jbl.py:17-18 (0927c9f):
    // 65786365-6c70-6f69-6e74-2e636f6d0001 and ...0002
    #[test]
    fn the_characteristics_are_those_of_the_sources() {
        let mut want = [
            0x65, 0x78, 0x63, 0x65, 0x6c, 0x70, 0x6f, 0x69, 0x6e, 0x74, 0x2e, 0x63, 0x6f, 0x6d, 0,
            1,
        ];
        assert_eq!(NOTIFY.0, want);
        want[15] = 2;
        assert_eq!(WRITE.0, want);
    }

    // A name that only looks like one of ours is another model, with another protocol
    // (docs/jbl-id-audit.md, "Not supported").
    // provenance: derived-doc, emperorbug46/JblTray `src/Startup.cs:35-49` (5ccf929), read
    // 2026-12-22: a Tune Flex 2 once called itself by its name with "-LE" at the end, so one such
    // ending is the same device. Until then this test wanted "JBL Live 770NC-LE" refused.
    #[test]
    fn only_a_name_of_the_table_is_recognised_with_or_without_one_le_ending() {
        for model in JBL_MODELS {
            assert_eq!(named(model.name), Some(model.name));
            assert_eq!(named(&format!("{}-LE", model.name)), Some(model.name));
            for other in model.other_names {
                assert_eq!(named(other), Some(model.name));
            }
        }
        for other in [
            "JBL Live 770NC-LE-LE",
            "JBL Live 770NC-le",
            "JBL Live 770NC LE",
            "JBL Tune 770NC-LE",
            "-LE",
            "JBL Live 770",
            "JBL Tune Flex",
            "JBL TUNE BUDS 2",
            "JBL Tune 770NC",
            "JBL Live Buds 3",
            "JBL",
            "",
        ] {
            assert_eq!(named(other), None, "{other}");
        }
    }

    #[test]
    fn names_and_product_ids_are_unique() {
        for (i, a) in JBL_MODELS.iter().enumerate() {
            for b in &JBL_MODELS[..i] {
                assert!(a.name != b.name && !b.has_id(a.product_id));
                assert!(!a.other_ids.iter().any(|id| b.has_id(*id)));
                assert!(!a.other_names.contains(&b.name) && !b.other_names.contains(&a.name));
            }
        }
    }
}
