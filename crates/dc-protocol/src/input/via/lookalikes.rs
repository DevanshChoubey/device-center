//! Keyboards that look like one with VIA and speak something else.
//!
//! Their makers took the collection FF60:61, most of them with the same reports of 32 bytes, for commands of their own. Those of ATK even
//! answer the question for the version with 9. What would change a light or keep it on a keyboard with VIA (`07`, `09`) does something else
//! on these, so they are asked nothing at all, not even for the version.
//!
//! derived-upstream, facts only: `OpenMouse-Project/keyboard-protocol` `dc94eed9` (AGPL-3.0), `HeyOkay/HaloBattery` `ee15d11b` (GPL-3.0).

/// One of them: vendor, product (`None`: every keyboard of this vendor), and who says so.
type Lookalike = (u16, Option<u16>, &'static str);

macro_rules! openmouse {
    ($at:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/keyboard-protocol/blob/dc94eed9a0aec7e7164c88b5aec1739f69bbdaf7/",
            $at
        )
    };
}

macro_rules! halo {
    ($at:literal) => {
        concat!(
            "https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md#",
            $at
        )
    };
}

static LOOKALIKES: &[Lookalike] = &[
    // ATK, EDGE, RS, Velota and MADLIONS. Read from a real MADLIONS MAD68 HE (105C): it answers the version with 9.
    (0x373B, None, openmouse!("docs/atk-support.md")),
    // Glorious GMMK Eternal, with reports of 63 bytes and the number 9.
    (0x3794, Some(0xB010), openmouse!("docs/glorious-support.md")),
    (0x3794, Some(0xB011), openmouse!("docs/glorious-support.md")),
    // AULA HERO 68 XS, by cable and by its receiver, with the same number.
    (0x372E, Some(0x103E), openmouse!("docs/aula-support.md")),
    (0x372E, Some(0x106C), openmouse!("docs/aula-support.md")),
    // Receivers with a SONiX chip: AJAZZ AK820 Pro; AJAZZ AK980, ATTACK SHARK X66, EWEADN X87, GANSS GS3075T; WEIKAV NUT75; and AULA F108
    // Pro and GANSS GS3104T-PRO under a number of Apple's. There `07` is the sleep time, `09` writes macros, and `12`, which reads keys on one
    // with VIA, writes those of the Fn layer.
    (0x0C45, Some(0xFDFD), openmouse!("src/ajazz/index.ts#L217")),
    (0x0C45, Some(0xFEFE), openmouse!("src/ajazz/index.ts#L217")),
    (0x0C45, Some(0xFEF9), halo!("weikav-nut75")),
    (0x05AC, Some(0x024F), halo!("ganss-gs3104t-pro")),
];

/// Whether the keyboard with these USB ids is one of them. One whose rows and columns the VIA project lists does speak VIA.
#[must_use]
pub fn only_looks_like_it(ids: (u16, u16)) -> bool {
    let is_it = |l: &Lookalike| l.0 == ids.0 && l.1.is_none_or(|product| product == ids.1);
    LOOKALIKES.iter().any(is_it) && !super::is_listed(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_has_a_source_and_is_there_once() {
        for (at, (vendor, product, source)) in LOOKALIKES.iter().enumerate() {
            let pinned = source.split('/').any(|part| part.len() == 40);
            assert!(source.starts_with("https://github.com/") && pinned);
            let same = |l: &Lookalike| (l.0, l.1) == (*vendor, *product);
            assert_eq!(LOOKALIKES.iter().position(same), Some(at));
            let ids = (*vendor, product.unwrap_or(1));
            assert!(only_looks_like_it(ids), "{vendor:04x}");
        }
    }

    #[test]
    fn a_keyboard_of_the_via_project_is_none_whoever_made_it() {
        for ids in [(0x3434, 0x0230), (0x320F, 0x5044), (0xFEED, 1), (0, 0)] {
            assert!(!only_looks_like_it(ids), "{ids:04x?}");
        }
        // Their neighbours are not known to be any.
        for ids in [(0x3794, 0xB012), (0x0C45, 0xFEFF), (0x05AC, 0x0250)] {
            assert!(!only_looks_like_it(ids), "{ids:04x?}");
        }
    }
}
