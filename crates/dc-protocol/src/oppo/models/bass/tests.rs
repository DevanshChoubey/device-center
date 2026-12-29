//! Which models have a bass. Every id and form is typed out from the makers' lists (`super`), never from our own output.

use super::super::{all_models, model_by_product_id};
use super::*;

/// `HeyMelody`'s `bassEngineSupport`, 24 models.
const HEYMELODY: [u32; 24] = [
    0x05_0C10, 0x05_0C14, 0x05_1014, 0x06_2014, 0x06_2414, 0x06_2814, 0x06_3014, 0x06_3414,
    0x06_3C14, 0x06_4014, 0x06_4414, 0x06_4C14, 0x06_5014, 0x06_5414, 0x06_6414, 0x06_6810,
    0x06_6814, 0x06_7014, 0x06_7414, 0x06_7814, 0x06_C410, 0x06_C810, 0x06_E810, 0x06_EC10,
];
/// realme Link's screen with one level, 7 models.
const ONE: [u32; 7] = [
    0x06_2012, 0x06_1C12, 0x06_3412, 0x06_3012, 0x05_0C12, 0x05_0812, 0x06_3812,
];
/// realme Link's screen with three levels, 16 models.
const THREE: [u32; 16] = [
    0x05_1C52, 0x05_2052, 0x06_7052, 0x06_7852, 0x06_4812, 0x06_4C12, 0x06_6812, 0x06_6C12,
    0x06_5C12, 0x06_5452, 0x06_6452, 0x06_7452, 0x06_3C12, 0x05_1412, 0x05_1812, 0x06_4012,
];

#[test]
fn the_models_with_a_bass_are_the_makers() {
    for m in all_models() {
        let id = m.product_id;
        let want = if HEYMELODY.contains(&id) || ONE.contains(&id) || id == 0x20_0005 {
            Some(Bass::Level)
        } else if THREE.contains(&id) {
            Some(Bass::Tones)
        } else {
            None
        };
        assert_eq!(m.bass(), want, "{} {id:06X}", m.name);
    }
    for id in HEYMELODY.iter().chain(&ONE).chain(&THREE) {
        assert!(model_by_product_id(*id).is_some_and(|m| m.product_id == *id));
    }
    assert_eq!(BASS.len(), 47);
}

// H2: each row names the maker's app, the place in it and a pinned public reading.
#[test]
fn each_row_names_the_makers_list() {
    for row in BASS {
        assert_eq!(row.basis.lacks(0x041B), None, "{:06X}", row.model);
        let Basis::Official { app, read_in, .. } = row.basis else {
            panic!("{:06X} rests on something else", row.model);
        };
        let Source::Command { url, .. } = read_in else {
            panic!("{:06X} has no public reading", row.model);
        };
        let realme = model_by_product_id(row.model).unwrap().brand == dc_core::Brand::Realme;
        assert_eq!(app.starts_with("realme Link"), realme);
        assert_eq!(url.contains("realme.json#L"), realme);
    }
}

// Where nobody is known to have changed it, the app says so. The eight are other people's records.
#[test]
fn what_nobody_is_known_to_have_tried_is_marked() {
    let tried: Vec<&str> = all_models()
        .filter(|m| m.bass().is_some() && !m.bass_untried())
        .map(|m| m.name)
        .collect();
    assert_eq!(tried.len(), 8, "{tried:?}");
    assert!(model_by_product_id(0x06_4014).unwrap().bass_untried());
}
