use super::*;
use crate::input::{find, guard, unread};
use crate::sources;

/// A link to one version of a file, with the lines.
fn is_pinned(url: &str) -> bool {
    let after = url.split_once("/blob/").map(|(_, rest)| rest);
    let commit = after.and_then(|rest| rest.split('/').next());
    let whole = commit.is_some_and(|c| c.len() >= 40 && c.bytes().all(|b| b.is_ascii_hexdigit()));
    whole && url.contains("#L")
}

/// Whose project a link leads to.
fn project(url: &str) -> Vec<&str> {
    url.split('/').skip(3).take(2).collect()
}

#[test]
fn every_entry_says_why_it_is_known_that_nothing_is_stored() {
    for entry in UNSTORED {
        let known = match entry.why {
            Why::Official(url) => is_pinned(url) && sources::official(url).is_some(),
            Why::Seen(url) => is_pinned(url),
            Why::Separate([one, other]) => {
                is_pinned(one) && is_pinned(other) && project(one) != project(other)
            }
        };
        assert!(known, "{:?} {:04X?}", entry.family, entry.products);
        assert_ne!(entry.parts, []);
    }
}

#[test]
fn every_product_is_a_model_and_is_named_once_for_each_part() {
    let mut seen = Vec::new();
    for entry in UNSTORED {
        for product in entry.products {
            let known =
                crate::input::models().any(|m| m.product == *product && m.family == entry.family);
            assert!(known, "{product:04X}");
            for part in entry.parts {
                let this = (entry.family, *product, *part);
                assert!(!seen.contains(&this), "{this:?}");
                seen.push(this);
            }
        }
    }
}

#[test]
fn nothing_that_says_it_saves_is_in_a_form_that_is_not_stored() {
    let families = [
        Family::Razer,
        Family::RongYuan,
        Family::Logitech,
        Family::SteelSeries,
        Family::Corsair,
        Family::CorsairNxp,
        Family::Via,
        Family::Atk,
        Family::Mchose,
        Family::Asus,
        Family::Lamzu,
        Family::Rapoo,
        Family::Ninjutso,
        Family::Glorious,
        Family::Aula,
    ];
    let mut changes = 0;
    for family in families {
        for sent in guard::sent(family).iter().chain(unread::sent(family)) {
            let name = sent.name.to_lowercase();
            if name.contains("save") || name.contains("keep") || name.contains("store") {
                changes += 1;
                let bytes = [0; 91];
                assert!(!is_not_stored(family, sent.command, &bytes), "{name}");
            }
        }
    }
    assert!(changes > 0);
}

#[test]
fn a_family_of_which_nothing_is_known_has_no_such_change() {
    for product in [0x1870_u16, 0x1858, 0x1622] {
        assert!(find(0x1038, product).is_some(), "{product:04X}");
    }
    let open = |family| UNSTORED.iter().any(|e| e.family == family);
    for family in [
        Family::RongYuan,
        Family::Corsair,
        Family::Atk,
        Family::Mchose,
        Family::Asus,
        Family::Lamzu,
        Family::Rapoo,
        Family::Ninjutso,
        Family::Glorious,
        Family::Aula,
    ] {
        assert!(!open(family));
    }
}
