// Facts (which models have which levels) from a public reading of the maker's list; no code copied.

//! The level inside a noise control mode: the second byte of setting `0x000B`. How strong noise cancelling is may be changed since the
//! owner's yes of 2026-12-29 ([`super::guard::is_strength`]); the owner also opened the listed transparency types on 2026-12-29.
//!
//! derived-doc, read 2026-12-29: the product list of Xiaomi Earbuds 1.39.0 (`Omega-Destroyer/PairFree` 629c134, `data/xiaomi/products.json`,
//! GPL-3.0; the line is beside each row): functions 1002 and 1003 are the levels of noise cancelling, 1004 and 1005 those of
//! transparency. What the values mean: `docs/xiaomi/PROTOCOL.md` L56 there. The Redmi Buds 6 Lite and 8 Lite have one value and so no
//! level, and the Xiaomi Buds 5 Pro did not speak this protocol on a real pair.

/// How the levels of noise cancelling are counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cancelling {
    /// These of light (1), balanced (0) and deep (2), as the maker's list has them.
    Named(&'static [u8]),
    /// So many steps, from 0, the lightest.
    Steps(u8),
}

impl Cancelling {
    /// The values the maker's list gives, from the lightest.
    #[must_use]
    pub fn values(self) -> Vec<u8> {
        match self {
            Self::Named(values) => values.to_vec(),
            Self::Steps(of) => (0..of).collect(),
        }
    }
}

/// The three names.
const THREE: &[u8] = &[1, 0, 2];
/// Without light.
const TWO: &[u8] = &[0, 2];

/// The levels of one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Levels {
    /// The model's name in the table.
    pub model: &'static str,
    /// Of noise cancelling, if it has any.
    pub cancelling: Option<Cancelling>,
    /// Whether transparency has kinds: regular (0), voices (1), surroundings (2).
    pub transparency: bool,
}

const fn row(model: &'static str, cancelling: Option<Cancelling>, transparency: bool) -> Levels {
    Levels {
        model,
        cancelling,
        transparency,
    }
}

/// The models with levels.
pub static LEVELS: &[Levels] = &[
    // l77g, functions 1002 (L73) and 1004 (L80)
    row("Redmi Buds 4", Some(Cancelling::Named(THREE)), true),
    // l76g, functions 1002 (L11) and 1004 (L18)
    row("Redmi Buds 4 Pro", Some(Cancelling::Named(THREE)), true),
    // n77g, functions 1002 (L342) and 1005 (L389)
    row("Redmi Buds 5", Some(Cancelling::Named(THREE)), true),
    // n76g, functions 1002 (L527) and 1005 (L540)
    row("Redmi Buds 5 Pro", Some(Cancelling::Named(THREE)), true),
    // o77g, functions 1002 (L846) and 1005 (L838)
    row("Redmi Buds 6", Some(Cancelling::Named(THREE)), true),
    // o76gl, functions 1003 (L1169) and 1005 (L1161)
    row("Redmi Buds 6 Pro", Some(Cancelling::Steps(20)), true),
    // p77g, functions 1002 (L1824) and 1005 (L1831)
    row("Redmi Buds 8", Some(Cancelling::Named(THREE)), true),
    // p76gl, functions 1002 (L1328) and 1005 (L1321)
    row("Redmi Buds 8 Pro", Some(Cancelling::Steps(20)), true),
    // k75g, functions 1004 (L125)
    row("Xiaomi Buds 3", None, true),
    // k73ag, functions 1002 (L180) and 1004 (L174)
    row("Xiaomi Buds 3T Pro", Some(Cancelling::Named(THREE)), true),
    // l71g, functions 1003 (L222) and 1005 (L268)
    row("Xiaomi Buds 4 Pro", Some(Cancelling::Steps(6)), true),
    // n75g, functions 1002 (L418)
    row("Xiaomi Buds 5", Some(Cancelling::Named(TWO)), false),
    // p75g, functions 1002 (L1534)
    row("Xiaomi Buds 6", Some(Cancelling::Named(TWO)), false),
];

/// The levels of the model of this name.
#[must_use]
pub fn levels(model: &str) -> Option<&'static Levels> {
    LEVELS.iter().find(|l| l.model == model)
}

#[cfg(test)]
mod tests {
    use super::super::models::XIAOMI_MODELS;
    use super::*;

    // The models and their numbers of steps are typed out from the maker's list (the module's head names it).
    #[test]
    fn the_models_with_levels_are_the_makers() {
        let of = |wanted: fn(&Levels) -> bool| {
            let rows = LEVELS.iter().filter(|l| wanted(l));
            rows.map(|l| l.model).collect::<Vec<_>>()
        };
        assert_eq!(LEVELS.len(), 13);
        assert_eq!(
            of(|l| l.cancelling == Some(Cancelling::Steps(6))),
            ["Xiaomi Buds 4 Pro"]
        );
        assert_eq!(
            of(|l| l.cancelling == Some(Cancelling::Steps(20))),
            ["Redmi Buds 6 Pro", "Redmi Buds 8 Pro"]
        );
        assert_eq!(of(|l| l.cancelling.is_none()), ["Xiaomi Buds 3"]);
        assert_eq!(of(|l| !l.transparency), ["Xiaomi Buds 5", "Xiaomi Buds 6"]);
        for l in LEVELS {
            let model = XIAOMI_MODELS.iter().find(|m| m.name == l.model);
            assert!(model.is_some_and(|m| m.caps.noise_control), "{}", l.model);
        }
        assert_eq!(
            of(|l| l.cancelling == Some(Cancelling::Named(&[0, 2]))),
            ["Xiaomi Buds 5", "Xiaomi Buds 6"]
        );
        assert_eq!(
            of(|l| l.cancelling == Some(Cancelling::Named(&[1, 0, 2]))).len(),
            7
        );
        for without in [
            "Redmi Buds 6 Lite",
            "Redmi Buds 8 Lite",
            "Xiaomi Buds 5 Pro",
        ] {
            assert_eq!(levels(without), None);
        }
    }
}
