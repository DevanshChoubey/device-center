//! What is changed on a model because the maker's own app lists it for that model (the owner's rule of
//! 2026-12-25, docs/engineering-rules.md H2: one official source is enough), as data: the model, the
//! setting with its values, and where the app says so.
//!
//! derived-doc: the maker's lists, as public projects have them, read 2026-12-25. `HeyMelody`'s model
//! list (the `whitelist`) is the maker's data file itself, in `yoejian233-byte/OppoPods-Next` e778730
//! (GPL-3.0); realme Link's per-model configs are in `Omega-Destroyer/PairFree` 629c134 (GPL-3.0),
//! which names the app, its version and the classes. Every public copy that was found says the same for
//! each row here (`docs/oppo-id-audit.md`, "Opened by the maker's own list"). Numbers only; no code
//! copied. What a list calls `protocolIndex` is the bit of a noise mode (`1 << index`, `0404 01 01`)
//! and the byte of a preset (`0406`): `PairFree` `docs/oneplus/PROTOCOL.md` L113, L115, L248 and L250.
//!
//! Nobody is known to have tried any of these on the model: [`super::untried`]. A change goes out only
//! where the earbuds answer the read, and not where their bitmap leaves the command out
//! ([`super::NOT_LISTED`]).

use super::super::models::{AncLevel, NoiseMode};
use super::Opened;
use crate::wire::{Basis, Source};

/// A setting of a model, and the maker's word for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Official {
    /// The product id of the row.
    pub model: u32,
    /// The setting and its values.
    pub what: Opened,
    /// What it rests on.
    pub basis: Basis,
}

/// The command that makes the change.
const fn command(what: Opened) -> u16 {
    match what {
        Opened::Noise(_) => 0x0404,
        Opened::Equalizer(_) => 0x0406,
        Opened::Switch(_) | Opened::Switches(_) => 0x0403,
        Opened::Gestures(..) => 0x0401,
    }
}

const fn row(
    model: u32,
    what: Opened,
    app: &'static str,
    place: &'static str,
    url: &'static str,
) -> Official {
    let read_in = Source::Command {
        name: "protocolIndex",
        id: command(what),
        url,
        date: "2026-12-25",
    };
    let basis = Basis::Official {
        app,
        place,
        read_in,
    };
    Official { model, what, basis }
}

const fn heymelody(model: u32, what: Opened, url: &'static str) -> Official {
    let place = match what {
        Opened::Noise(_) => "model list (whitelist), function.noiseReductionMode",
        Opened::Equalizer(_) => "model list (whitelist), function.equalizerMode",
        Opened::Switch(_) | Opened::Switches(_) => {
            "model list (whitelist), the flags of function; PollCommandManager, setSwitchFeature"
        }
        Opened::Gestures(..) => "model list (whitelist), function.control; Ha.a and N.e",
    };
    row(model, what, "HeyMelody", place, url)
}

const fn realme_link(model: u32, what: Opened, url: &'static str) -> Official {
    let place = match what {
        Opened::Noise(_) => {
            "assets/headsetRusConfig or HeadsetLocalRusConfigManager; TLHeadsetConnectionImp.O5"
        }
        Opened::Equalizer(_) => {
            "assets/headsetRusConfig or HeadsetLocalRusConfigManager; TLHeadsetConnectionImp.T5"
        }
        Opened::Switch(_) | Opened::Switches(_) | Opened::Gestures(..) => {
            "assets/headsetRusConfig or HeadsetLocalRusConfigManager"
        }
    };
    row(model, what, "realme Link 5.8.811.2814", place, url)
}

const fn cancelling(level: AncLevel) -> NoiseMode {
    NoiseMode::NoiseCancelling { level: Some(level) }
}

const OFF: NoiseMode = NoiseMode::Off;
const HEAR: NoiseMode = NoiseMode::Transparency;
const SMART: NoiseMode = cancelling(AncLevel::Auto);
const LIGHT: NoiseMode = cancelling(AncLevel::Low);
const MODERATE: NoiseMode = cancelling(AncLevel::Mid);
const STRONG: NoiseMode = cancelling(AncLevel::High);

const NO_LEVELS: &[NoiseMode] = &[OFF, HEAR, NoiseMode::NoiseCancelling { level: None }];
const LEVELS: &[NoiseMode] = &[OFF, HEAR, SMART, LIGHT, MODERATE, STRONG];
const NO_MODERATE: &[NoiseMode] = &[OFF, HEAR, SMART, LIGHT, STRONG];
const NO_SMART: &[NoiseMode] = &[OFF, HEAR, LIGHT, MODERATE, STRONG];
const LIGHT_STRONG: &[NoiseMode] = &[OFF, HEAR, LIGHT, STRONG];
const SMART_LIGHT: &[NoiseMode] = &[SMART, LIGHT];
const WITH_ADAPTIVE: &[NoiseMode] = &[
    OFF,
    HEAR,
    SMART,
    LIGHT,
    MODERATE,
    STRONG,
    NoiseMode::Adaptive,
];

/// The lines of a list, at the commit that was read.
macro_rules! at {
    (WHITELIST, $lines:literal) => {
        concat!("https://github.com/yoejian233-byte/OppoPods-Next/blob/e7787307ea36839dede67608bf7f1d8edf3062eb/melody-core/src/main/assets/heymelody_app_whitelist.json#L", $lines)
    };
    (PAIRFREE, $lines:literal) => {
        concat!("https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/oneplus/devices.json#L", $lines)
    };
    (REALME, $lines:literal) => {
        concat!("https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/oneplus/realme.json#L", $lines)
    };
}

mod gestures;
mod switches;

/// Every row. None repeats what [`super::TWO_SOURCES`] or another list opens.
pub fn official() -> impl Iterator<Item = &'static Official> {
    let more = switches::SWITCHES.iter().chain(gestures::GESTURES);
    OFFICIAL.iter().chain(more)
}

/// The rows of noise control and the equalizer.
static OFFICIAL: &[Official] = &[
    // OnePlus Buds Ace
    heymelody(
        0x06_2814,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "9264-L9277"),
    ),
    // OnePlus Buds Clip
    heymelody(
        0x06_E410,
        Opened::Equalizer(&[3, 4]),
        at!(WHITELIST, "7568-L7593"),
    ),
    // OnePlus Buds Pro 2R
    heymelody(
        0x06_3414,
        Opened::Noise(LEVELS),
        at!(WHITELIST, "7994-L8037"),
    ),
    // realme Buds Air8 Pro
    realme_link(
        0x06_6C12,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(REALME, "3895-L3925"),
    ),
    // realme Buds T500
    realme_link(0x06_7052, Opened::Noise(NO_LEVELS), at!(REALME, "917-L933")),
    // OnePlus Buds Pro
    heymelody(
        0x06_0C14,
        Opened::Noise(SMART_LIGHT),
        at!(WHITELIST, "8282-L8303"),
    ),
    // OnePlus Nord Buds
    heymelody(
        0x06_1414,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(WHITELIST, "10403-L10420"),
    ),
    // OnePlus Buds N
    heymelody(
        0x06_1814,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(PAIRFREE, "1257-L1287"),
    ),
    // OnePlus Nord Buds CE
    heymelody(
        0x06_1C14,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(WHITELIST, "10659-L10676"),
    ),
    // OnePlus Buds Pro 2（轻享版）
    heymelody(
        0x06_3014,
        Opened::Noise(LEVELS),
        at!(WHITELIST, "8151-L8194"),
    ),
    heymelody(
        0x06_3014,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(WHITELIST, "8195-L8216"),
    ),
    // OnePlus Buds V
    heymelody(
        0x06_4814,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "10296-L10309"),
    ),
    // OnePlus Buds Ace 2
    heymelody(
        0x06_4C14,
        Opened::Noise(NO_LEVELS),
        at!(WHITELIST, "8979-L8992"),
    ),
    heymelody(
        0x06_4C14,
        Opened::Equalizer(&[3, 4, 5]),
        at!(WHITELIST, "8993-L9006"),
    ),
    // OnePlus Open Buds
    heymelody(
        0x06_5C14,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "7712-L7728"),
    ),
    // OnePlus Buds 3V
    heymelody(
        0x06_6054,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "10209-L10222"),
    ),
    // OnePlus Buds Ace 3
    heymelody(
        0x06_6414,
        Opened::Noise(LEVELS),
        at!(WHITELIST, "8816-L8859"),
    ),
    heymelody(
        0x06_6414,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "8860-L8873"),
    ),
    // OnePlus Flow Buds
    heymelody(
        0x06_7414,
        Opened::Noise(NO_MODERATE),
        at!(WHITELIST, "6853-L6894"),
    ),
    heymelody(
        0x06_7414,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "6895-L6908"),
    ),
    // OPPO Enco M33
    heymelody(
        0x05_0C10,
        Opened::Noise(NO_LEVELS),
        at!(WHITELIST, "6647-L6660"),
    ),
    heymelody(
        0x05_0C10,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(WHITELIST, "6661-L6678"),
    ),
    // OPPO Enco R
    heymelody(
        0x06_3010,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(WHITELIST, "5816-L5833"),
    ),
    // OPPO Enco Air2
    heymelody(
        0x06_3410,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "4776-L4789"),
    ),
    // OPPO Enco Free2i
    heymelody(
        0x06_4010,
        Opened::Noise(NO_LEVELS),
        at!(WHITELIST, "2723-L2741"),
    ),
    heymelody(
        0x06_4010,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(WHITELIST, "2742-L2759"),
    ),
    // OPPO Enco Air2i
    heymelody(
        0x06_4410,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "5029-L5042"),
    ),
    // OPPO Enco Air3
    heymelody(
        0x06_4C10,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "4361-L4374"),
    ),
    // OPPO Enco R Pro
    heymelody(
        0x06_5010,
        Opened::Noise(NO_LEVELS),
        at!(WHITELIST, "5651-L5669"),
    ),
    heymelody(
        0x06_5010,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "5670-L5683"),
    ),
    // OPPO Enco R2
    heymelody(
        0x06_5810,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "5747-L5760"),
    ),
    // OPPO Enco X3i
    heymelody(
        0x06_6810,
        Opened::Noise(LEVELS),
        at!(WHITELIST, "1978-L2021"),
    ),
    heymelody(
        0x06_6810,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "2022-L2035"),
    ),
    // OPPO Enco Air2（新声版）
    heymelody(
        0x06_6C10,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "4682-L4695"),
    ),
    // OPPO Enco Air3s
    heymelody(
        0x06_7810,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "4513-L4526"),
    ),
    // OPPO Enco Air4 Pro
    heymelody(
        0x06_7C10,
        Opened::Noise(LEVELS),
        at!(WHITELIST, "3790-L3833"),
    ),
    heymelody(
        0x06_7C10,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "3834-L3847"),
    ),
    // OPPO Enco R3
    heymelody(
        0x06_8410,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "5575-L5588"),
    ),
    // OPPO Enco Air 3i
    heymelody(
        0x06_8810,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "4961-L4974"),
    ),
    // OPPO Enco Air4
    heymelody(
        0x06_9010,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "4149-L4162"),
    ),
    // OPPO Enco Air4i
    heymelody(
        0x06_9850,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "4893-L4906"),
    ),
    // OPPO Enco R3 Pro
    heymelody(
        0x06_9C10,
        Opened::Noise(LEVELS),
        at!(WHITELIST, "5457-L5500"),
    ),
    heymelody(
        0x06_9C10,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "5501-L5514"),
    ),
    // OPPO Enco Buds3 Pro+
    heymelody(
        0x06_A010,
        Opened::Noise(NO_LEVELS),
        at!(WHITELIST, "6137-L6150"),
    ),
    heymelody(
        0x06_A010,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "6151-L6164"),
    ),
    // OPPO Enco Buds3
    heymelody(
        0x06_A450,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "6449-L6462"),
    ),
    // OPPO Enco R4
    heymelody(
        0x06_AC50,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "5351-L5364"),
    ),
    // OPPO Enco Air4（新声版）
    heymelody(
        0x06_B050,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "4036-L4049"),
    ),
    // OPPO Enco R5
    heymelody(
        0x06_B450,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "5234-L5247"),
    ),
    // OPPO Enco Clip
    heymelody(
        0x06_B810,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "1663-L1679"),
    ),
    // OPPO Enco X3s
    heymelody(
        0x06_BC10,
        Opened::Noise(WITH_ADAPTIVE),
        at!(WHITELIST, "1810-L1857"),
    ),
    heymelody(
        0x06_BC10,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(WHITELIST, "1858-L1876"),
    ),
    // OPPO Enco Free4 Dynaudio
    heymelody(
        0x06_C010,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(WHITELIST, "2380-L2402"),
    ),
    // OPPO Enco Air5s（星光版）
    heymelody(
        0x06_E810,
        Opened::Noise(NO_MODERATE),
        at!(WHITELIST, "3404-L3445"),
    ),
    heymelody(
        0x06_E810,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "3446-L3459"),
    ),
    // OPPO Enco Air4s
    heymelody(
        0x06_F010,
        Opened::Noise(NO_LEVELS),
        at!(WHITELIST, "3930-L3943"),
    ),
    heymelody(
        0x06_F010,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "3944-L3957"),
    ),
    // OPPO Enco Buds3s
    heymelody(
        0x06_F450,
        Opened::Equalizer(&[0, 1, 2]),
        at!(WHITELIST, "6039-L6052"),
    ),
    // realme Buds Wireless 3 Neo
    realme_link(
        0x05_0C12,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(REALME, "7555-L7585"),
    ),
    // realme Buds Wireless 6 Neo
    realme_link(
        0x05_1812,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(REALME, "8054-L8084"),
    ),
    // realme Buds Wireless 6
    realme_link(
        0x05_1C52,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(REALME, "15-L45"),
    ),
    // realme Buds Wireless 6 ANC
    realme_link(0x05_2052, Opened::Noise(LEVELS), at!(REALME, "209-L242")),
    realme_link(
        0x05_2052,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(REALME, "244-L274"),
    ),
    // realme Buds Air 3
    realme_link(
        0x06_0812,
        Opened::Noise(LIGHT_STRONG),
        at!(REALME, "10834-L10859"),
    ),
    // realme Buds N1 Pro
    realme_link(0x06_3812, Opened::Noise(LEVELS), at!(REALME, "8520-L8553")),
    realme_link(
        0x06_3812,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(REALME, "8555-L8585"),
    ),
    // realme Buds N1
    realme_link(
        0x06_4012,
        Opened::Noise(NO_SMART),
        at!(REALME, "8248-L8277"),
    ),
    realme_link(
        0x06_4012,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(REALME, "8279-L8309"),
    ),
    // realme TechLife Buds
    realme_link(
        0x06_6012,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(REALME, "440-L470"),
    ),
    // realme Buds T500 Pro Harry Potter Edition
    realme_link(0x06_7452, Opened::Noise(LEVELS), at!(REALME, "5547-L5580")),
    realme_link(
        0x06_7452,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(REALME, "5582-L5612"),
    ),
    // realme TechLife Buds T500 Pro
    realme_link(0x06_7852, Opened::Noise(LEVELS), at!(REALME, "1186-L1219")),
    realme_link(
        0x06_7852,
        Opened::Equalizer(&[0, 1, 2, 3]),
        at!(REALME, "1221-L1251"),
    ),
];

#[cfg(test)]
pub(in crate::oppo) mod tests;
