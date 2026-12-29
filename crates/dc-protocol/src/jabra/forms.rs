// Facts from Omega-Destroyer/PairFree `docs/jabra/SETTINGS.md` (67877f4, GPL-3.0-or-later), which reads the settings forms in
// `res/raw/device_info.zip` of the vendor's app, Jabra Sound+ 5.22.0.0: one per product and firmware. Read 2026-12-29. No row or
// file was copied; the bytes are those of the settings this app knows. The code is ours.

//! Which of the settings this app knows the vendor's app has for each product.
//!
//! The noise mode, the equalizer and the modes of the button are not rows of a form but capabilities it reports
//! (`ambiencemodes`, `music_equalizer`, `loopmodessupport`). A test holds every setting that `super::models` offers against this
//! list.

use crate::wire::{Basis, Source};

/// The form of one product.
#[derive(Debug, Clone, Copy)]
pub struct Form {
    /// The product id.
    pub product: u16,
    /// The firmware the form is for.
    pub firmware: &'static str,
    url: &'static str,
    /// The setting bytes after `13` that it has.
    settings: &'static [u8],
}

impl Form {
    /// What the setting with this byte rests on for this product; `None` when its form does not have it.
    #[must_use]
    pub fn basis(&self, setting: u8) -> Option<Basis> {
        self.settings.contains(&setting).then_some(Basis::Official {
            app: "Jabra Sound+ 5.22.0.0",
            place: "res/raw/device_info.zip, the settings form of the product",
            read_in: Source::Command {
                name: "the settings form",
                id: u16::from_be_bytes([0x13, setting]),
                url: self.url,
                date: "2026-12-29",
            },
        })
    }
}

macro_rules! form {
    ($product:literal, $firmware:literal, $line:literal, [$($setting:literal),+]) => {
        Form {
            product: $product,
            firmware: $firmware,
            url: concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/jabra/SETTINGS.md#L",
                $line
            ),
            settings: &[$($setting),+],
        }
    };
}

/// Every product with a form, the newest where there are two.
pub static FORMS: &[Form] = &[
    // Jabra Elite 10
    form!(
        11846,
        "1.2.4",
        "9",
        [
            0x15, 0x1E, 0x3A, 0x76, 0x7C, 0x7D, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0xBE, 0xBF
        ]
    ),
    // Jabra Elite 8 Active
    form!(
        11847,
        "1.2.4",
        "49",
        [
            0x15, 0x1E, 0x3A, 0x76, 0x7C, 0x7D, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0xBE, 0xBF
        ]
    ),
    // Jabra Elite 10 Gen 2
    form!(
        11865,
        "1.1.4",
        "133",
        [
            0x15, 0x1E, 0x3A, 0x76, 0x7C, 0x7D, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0xBE, 0xBF, 0xEF,
            0xF0, 0xF1
        ]
    ),
    // Jabra Elite 8 Active Gen 2
    form!(
        11866,
        "1.0.8",
        "177",
        [
            0x15, 0x1E, 0x3A, 0x76, 0x7C, 0x7D, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0xBE, 0xBF, 0xEF,
            0xF0, 0xF1
        ]
    ),
    // Jabra Elite 65e
    form!(13655, "2.25.0", "221", [0x3A, 0x58, 0x76, 0x7C, 0x7D, 0x87]),
    // Jabra Elite 65t
    form!(
        9342,
        "2.40.1",
        "241",
        [0x15, 0x3A, 0x76, 0x77, 0x7C, 0x7D, 0x81, 0x83]
    ),
    // Jabra Elite 45e
    form!(9347, "1.28.0", "260", [0x15, 0x3A, 0x77, 0x7C, 0x7D]),
    // Jabra Elite Active 65t
    form!(
        9353,
        "2.40.1",
        "275",
        [0x15, 0x3A, 0x76, 0x77, 0x7C, 0x7D, 0x81, 0x83]
    ),
    // Jabra Elite 85h
    form!(
        9355,
        "1.6.3",
        "294",
        [
            0x15, 0x1E, 0x3A, 0x7C, 0x7D, 0x81, 0x87, 0x8E, 0x8F, 0x90, 0x91, 0x92
        ]
    ),
    // Jabra Evolve 65e
    form!(
        9358,
        "2.29.0",
        "317",
        [0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x58, 0x76, 0x7C, 0x7D, 0x81]
    ),
    // Jabra Elite Active 45e
    form!(9362, "2.22.0", "345", [0x15, 0x3A, 0x7C, 0x7D]),
    // Jabra Evolve 65t
    form!(
        9367,
        "2.40.1",
        "359",
        [0x15, 0x3A, 0x76, 0x77, 0x7C, 0x7D, 0x81, 0x83]
    ),
    // Jabra Evolve2 65
    form!(
        9379,
        "2.6.0",
        "382",
        [0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x8E, 0x90]
    ),
    // Jabra Elite 45h
    form!(
        9381,
        "2.3.9",
        "413",
        [0x15, 0x1E, 0x3A, 0x3F, 0x7C, 0x7D, 0x90]
    ),
    // Jabra Elite 75t
    form!(
        9383,
        "2.0.0",
        "431",
        [
            0x15, 0x1E, 0x3A, 0x76, 0x7C, 0x7D, 0x81, 0x83, 0x90, 0xBE, 0xBF
        ]
    ),
    // Jabra Evolve2 65
    form!(
        9395,
        "2.6.0",
        "470",
        [0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x8E, 0x90]
    ),
    // Jabra Evolve2 65
    form!(
        9397,
        "2.6.0",
        "501",
        [0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x8E, 0x90]
    ),
    // Jabra Evolve2 65
    form!(
        9399,
        "2.6.0",
        "532",
        [0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x8E, 0x90]
    ),
    // Jabra Evolve2 85
    form!(
        9401,
        "1.3.8",
        "563",
        [
            0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x81, 0x87, 0x8E, 0x8F, 0x90, 0x92
        ]
    ),
    // Jabra Evolve2 85
    form!(
        9403,
        "1.3.8",
        "597",
        [
            0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x81, 0x87, 0x8E, 0x8F, 0x90, 0x92
        ]
    ),
    // Jabra Elite Active 75t
    form!(
        9420,
        "2.0.0",
        "631",
        [
            0x15, 0x1E, 0x3A, 0x76, 0x7C, 0x7D, 0x81, 0x83, 0x90, 0xBE, 0xBF
        ]
    ),
    // Jabra Elite 85t
    form!(
        9421,
        "2.0.0",
        "670",
        [0x15, 0x1E, 0x3A, 0x7C, 0x7D, 0x83, 0x90, 0xBE, 0xBF]
    ),
    // Jabra Evolve2 75
    form!(
        9433,
        "1.8.5",
        "743",
        [
            0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x87, 0x8E, 0x8F, 0x90, 0x92, 0xBE,
            0xBF
        ]
    ),
    // Jabra Evolve2 75
    form!(
        9435,
        "1.8.5",
        "815",
        [
            0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x87, 0x8E, 0x8F, 0x90, 0x92, 0xBE,
            0xBF
        ]
    ),
    // Jabra Elite 7 Pro
    form!(
        9439,
        "2.2.0",
        "851",
        [
            0x15, 0x1E, 0x3A, 0x76, 0x7C, 0x7D, 0x81, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0xBE, 0xBF
        ]
    ),
    // Jabra Elite 7 Active
    form!(
        9447,
        "2.2.0",
        "894",
        [
            0x15, 0x1E, 0x3A, 0x76, 0x7C, 0x7D, 0x81, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0xBE, 0xBF
        ]
    ),
    // Jabra Evolve2 55
    form!(
        9459,
        "1.1.6",
        "985",
        [0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x90, 0xBE]
    ),
    // Jabra Evolve2 55
    form!(
        9461,
        "1.1.6",
        "1017",
        [0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x90, 0xBE]
    ),
    // Jabra Evolve2 55
    form!(
        9462,
        "1.1.6",
        "1049",
        [0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x90, 0xBE]
    ),
    // Jabra Evolve2 55
    form!(
        9464,
        "1.1.6",
        "1081",
        [0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x90, 0xBE]
    ),
    // Jabra Evolve2 Buds
    form!(
        9483,
        "1.1.0",
        "1113",
        [
            0x15, 0x1E, 0x3A, 0x7C, 0x7D, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0xBE, 0xBF
        ]
    ),
    // Jabra Evolve2 Buds
    form!(
        9484,
        "1.1.0",
        "1158",
        [
            0x15, 0x1E, 0x3A, 0x7C, 0x7D, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0xBE, 0xBF
        ]
    ),
    // Jabra Evolve2 55
    form!(
        9490,
        "1.1.6",
        "1204",
        [0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x90, 0xBE]
    ),
    // Jabra Evolve2 55
    form!(
        9492,
        "1.1.6",
        "1236",
        [0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x90, 0xBE]
    ),
    // Jabra Elite 7 Sport
    form!(
        9494,
        "2.4.0",
        "1311",
        [
            0x15, 0x1E, 0x3A, 0x76, 0x7C, 0x7D, 0x81, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0xBE, 0xBF
        ]
    ),
    // Jabra Evolve2 65 Flex
    form!(
        9495,
        "1.1.0",
        "1354",
        [
            0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x8E, 0x90, 0xBE, 0xBF
        ]
    ),
    // Jabra Evolve2 65 Flex
    form!(
        9497,
        "1.1.0",
        "1391",
        [
            0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x8E, 0x90, 0xBE, 0xBF
        ]
    ),
    // Jabra Evolve2 65 Flex
    form!(
        9507,
        "1.1.0",
        "1428",
        [
            0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x8E, 0x90, 0xBE, 0xBF
        ]
    ),
    // Jabra Evolve2 65 Flex
    form!(
        9509,
        "1.1.0",
        "1465",
        [
            0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x8E, 0x90, 0xBE, 0xBF
        ]
    ),
    // Jabra Elite Flex
    form!(
        9520,
        "1.2.12",
        "1502",
        [
            0x13, 0x15, 0x1E, 0x39, 0x3A, 0x3F, 0x7C, 0x7D, 0x8E, 0x90, 0xBE, 0xBF
        ]
    ),
];

/// The form of a product.
#[must_use]
pub fn form(product: u16) -> Option<&'static Form> {
    FORMS.iter().find(|f| f.product == product)
}
