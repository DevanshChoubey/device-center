// Facts (which models have the bass, and in which form) from public readings of the makers' lists; no code copied.

//! Which models have a bass of one level or three, a row per model with the maker's list that says so.
//!
//! derived-doc, read 2026-12-29: `HeyMelody` 117.6.6 marks the models with `bassEngineSupport` (`Omega-Destroyer/PairFree` 629c134,
//! `data/oneplus/devices.json`, GPL-3.0; the 18 of `OnePlus` also in OP22007/Sony-Sound-Studio c089ec8,
//! `docs/research/bass-controls.md` L11-L28, MIT, which has the command, its bytes and its answer from the same app). realme Link 5.8.811
//! has a screen with one level (`ITEM_DYNAMIC_LOW_SOUND`) or with three (`ITEM_DYNAMIC_SOUND_EFFECT`) per model
//! (`data/oneplus/realme.json`; the bytes: `docs/oneplus/PROTOCOL.md` L255).

use super::OppoModel;
use crate::wire::{Basis, Source};

/// The form of a model's bass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bass {
    /// One level.
    Level,
    /// Three: low, middle and high tones.
    Tones,
}

/// A model with a bass, and what it rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BassRow {
    /// The product id.
    pub model: u32,
    /// One level or three.
    pub bass: Bass,
    /// The maker's list.
    pub basis: Basis,
}

macro_rules! list {
    ($file:literal, $line:literal) => {
        concat!(
            "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/oneplus/",
            $file,
            "#L",
            $line
        )
    };
}

const fn row(
    model: u32,
    bass: Bass,
    app: &'static str,
    place: &'static str,
    url: &'static str,
) -> BassRow {
    let read_in = Source::Command {
        name: "bass",
        id: 0x041B,
        url,
        date: "2026-12-29",
    };
    BassRow {
        model,
        bass,
        basis: Basis::Official {
            app,
            place,
            read_in,
        },
    }
}

const fn heymelody(model: u32, url: &'static str) -> BassRow {
    let place = "model list (whitelist), function.bassEngineSupport";
    row(model, Bass::Level, "HeyMelody 117.6.6", place, url)
}

const fn realme_link(model: u32, bass: Bass, url: &'static str) -> BassRow {
    let place = match bass {
        Bass::Level => "assets/headsetRusConfig, ITEM_DYNAMIC_LOW_SOUND",
        Bass::Tones => "assets/headsetRusConfig, ITEM_DYNAMIC_SOUND_EFFECT",
    };
    row(model, bass, "realme Link 5.8.811.2814", place, url)
}

/// The models, `HeyMelody`'s first.
pub static BASS: &[BassRow] = &[
    // OPPO Enco M33
    heymelody(0x05_0C10, list!("devices.json", "113")),
    // OnePlus BulletsWireless Z2 ANC
    heymelody(0x05_0C14, list!("devices.json", "230")),
    // OnePlus Bullets Wireless Z3
    heymelody(0x05_1014, list!("devices.json", "349")),
    // OnePlus Buds Pro 2
    heymelody(0x06_2014, list!("devices.json", "1952")),
    // OnePlus Nord Buds 2
    heymelody(0x06_2414, list!("devices.json", "2264")),
    // OnePlus Buds Ace
    heymelody(0x06_2814, list!("devices.json", "2561")),
    // OnePlus Buds Pro 2（轻享版）
    heymelody(0x06_3014, list!("devices.json", "3069")),
    // OnePlus Buds Pro 2R
    heymelody(0x06_3414, list!("devices.json", "3387")),
    // OnePlus Buds 3
    heymelody(0x06_3C14, list!("devices.json", "4010")),
    // OnePlus Buds Pro 3
    heymelody(0x06_4014, list!("devices.json", "4444")),
    // OnePlus Nord Buds 3 Pro
    heymelody(0x06_4414, list!("devices.json", "4820")),
    // OnePlus Buds Ace 2
    heymelody(0x06_4C14, list!("devices.json", "5466")),
    // OnePlus Nord Buds 3
    heymelody(0x06_5014, list!("devices.json", "5825")),
    // OnePlus Buds 4
    heymelody(0x06_5414, list!("devices.json", "6097")),
    // OnePlus Buds Ace 3
    heymelody(0x06_6414, list!("devices.json", "7284")),
    // OPPO Enco X3i
    heymelody(0x06_6810, list!("devices.json", "7518")),
    // OnePlus Nord Buds 4 Pro
    heymelody(0x06_6814, list!("devices.json", "7780")),
    // OnePlus Nord Buds 4
    heymelody(0x06_7014, list!("devices.json", "8316")),
    // OnePlus Flow Buds
    heymelody(0x06_7414, list!("devices.json", "8856")),
    // OnePlus Buds Pro 4
    heymelody(0x06_7814, list!("devices.json", "9321")),
    // OPPO Enco Air5 Pro
    heymelody(0x06_C410, list!("devices.json", "13091")),
    // OPPO Enco Air5s
    heymelody(0x06_C810, list!("devices.json", "13352")),
    // OPPO Enco Air5s（星光版）
    heymelody(0x06_E810, list!("devices.json", "14235")),
    // OPPO Enco X4
    heymelody(0x06_EC10, list!("devices.json", "14559")),
    // realme Buds Air 5
    realme_link(0x06_2012, Bass::Level, list!("realme.json", "1573")),
    // realme Buds Air 5 Pro
    realme_link(0x06_1C12, Bass::Level, list!("realme.json", "1861")),
    // realme Buds Air6
    realme_link(0x06_3412, Bass::Level, list!("realme.json", "2434")),
    // realme Buds Air6 Pro
    realme_link(0x06_3012, Bass::Level, list!("realme.json", "2724")),
    // realme Buds Wireless 3 Neo
    realme_link(0x05_0C12, Bass::Level, list!("realme.json", "7594")),
    // realme Buds Wireless 3
    realme_link(0x05_0812, Bass::Level, list!("realme.json", "7804")),
    // realme Buds N1 Pro
    realme_link(0x06_3812, Bass::Level, list!("realme.json", "8599")),
    // realme TechLife Wireless Z3 (Buds Wireless 6)
    realme_link(0x05_1C52, Bass::Tones, list!("realme.json", "56")),
    // realme TechLife Wireless Z3ANC (Buds Wireless 6 ANC)
    realme_link(0x05_2052, Bass::Tones, list!("realme.json", "287")),
    // realme Buds T500
    realme_link(0x06_7052, Bass::Tones, list!("realme.json", "975")),
    // realme TechLife Buds T500 Pro
    realme_link(0x06_7852, Bass::Tones, list!("realme.json", "1267")),
    // realme Buds Air 7
    realme_link(0x06_4812, Bass::Tones, list!("realme.json", "3006")),
    // realme Buds Air 7 Pro
    realme_link(0x06_4C12, Bass::Tones, list!("realme.json", "3288")),
    // realme Buds Air 8
    realme_link(0x06_6812, Bass::Tones, list!("realme.json", "3598")),
    // realme Buds Air8 Pro
    realme_link(0x06_6C12, Bass::Tones, list!("realme.json", "3944")),
    // realme Buds Clip
    realme_link(0x06_5C12, Bass::Tones, list!("realme.json", "4214")),
    // realme Buds T200
    realme_link(0x06_5452, Bass::Tones, list!("realme.json", "4745")),
    // realme Buds T500 Pro
    realme_link(0x06_6452, Bass::Tones, list!("realme.json", "5319")),
    // realme Buds T500 Pro Harry Potter Edition
    realme_link(0x06_7452, Bass::Tones, list!("realme.json", "5628")),
    // realme Buds T310
    realme_link(0x06_3C12, Bass::Tones, list!("realme.json", "7356")),
    // realme Buds Wireless 5 ANC
    realme_link(0x05_1412, Bass::Tones, list!("realme.json", "7901")),
    // realme Buds Wireless 6 Neo
    realme_link(0x05_1812, Bass::Tones, list!("realme.json", "8095")),
    // realme Buds N1
    realme_link(0x06_4012, Bass::Tones, list!("realme.json", "8322")),
];

/// The realme Buds Wireless 3 with the id `200005`, which is not in the maker's list: `BudsLink` reads its one level
/// (deviceConfigs/RealmeBudsWireless3.js:37, c7d169b). Nothing of it is changed.
const READ_ONLY: u32 = 0x20_0005;

/// The models on a real pair of which somebody changed the bass, by their own word:
/// - the `OnePlus` Buds 4: xapqrt/oneplusbuds4 375db83, `README.md` L12;
/// - the `OnePlus` Buds Pro 2, Buds Pro 4 and Nord Buds 3 Pro: GazzasaurusRex/oneplus-buds-omarchy b85229d,
///   `docs/devices/oneplus-buds-pro-4.md` L561-L592, `docs/devices/oneplus-nord-buds-3-pro.md` L186-L189 and
///   `src/oneplus_buds/profiles.py` L300 (read back each time);
/// - the realme Buds Air 5: the maker's app, recorded (rorcoder999/budtune 3c1c12f, `docs/protocol.md` L83);
/// - the realme Buds T310: krolyxon/budctl 0f2d3e5, `docs/protocol/realme_t310.md` L466 (the low tones, by ear);
/// - the realme Buds Air 7 Pro: hakimifr/realme-buds b8122f9, `README.md` L45;
/// - the realme Buds T500 Pro: TheMridul/LeyMelody 4f88c54, `reference/docs/OPPO-PROTOCOL.md` L952.
const TRIED: [u32; 8] = [
    0x06_5414, 0x06_2014, 0x06_7814, 0x06_4414, 0x06_2012, 0x06_3C12, 0x06_4C12, 0x06_6452,
];

impl OppoModel {
    /// The form of the model's bass; `None` where no list says that it has one.
    #[must_use]
    pub fn bass(&self) -> Option<Bass> {
        if self.product_id == READ_ONLY {
            return Some(Bass::Level);
        }
        BASS.iter()
            .find(|row| row.model == self.product_id)
            .map(|row| row.bass)
    }

    /// Whether, as far as we know, nobody has changed the bass of this model.
    #[must_use]
    pub(in crate::oppo) fn bass_untried(&self) -> bool {
        self.bass().is_some() && !TRIED.contains(&self.product_id)
    }
}

#[cfg(test)]
mod tests;
