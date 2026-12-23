//! A backup of keys goes to a file and back, and a broken file is refused. Synthetic maps.

use dc_core::Timestamp;
use dc_core::input_keys::{KeyChange, KeyPosition};
use dc_protocol::input::find;
use dc_protocol::input::keys::{KeyBackup, NotChanged, change};
use serde_json::{Value, from_value, json, to_value};

const PLACES: [u8; 13] = [1, 2, 3, 4, 5, 15, 52, 53, 96, 9, 10, 106, 14];

fn file() -> Value {
    let key = |layer: u8| {
        PLACES.map(|position| {
            json!({ "layer": layer, "position": position, "block": [1, 1, 1, 0, 0, 0, 0] })
        })
    };
    let keys = [key(0), key(1)].concat();
    json!({
        "layout": "BasiliskV3Pro",
        "profile": 1,
        "keys": keys,
        "written": [],
    })
}

#[test]
fn every_byte_and_every_write_is_kept() {
    let mut backup: KeyBackup = from_value(file()).unwrap();
    assert_eq!(to_value(&backup).unwrap(), file());
    let mouse = find(0x1532, 0x00AB).unwrap();
    let off = |backup: &mut KeyBackup, ms| {
        let now = Timestamp::from_millis(ms);
        change(mouse, backup, KeyPosition(4), KeyChange::Off, now).map(|_| ())
    };
    assert_eq!(off(&mut backup, 5000), Ok(()));
    let mut again: KeyBackup = from_value(to_value(&backup).unwrap()).unwrap();
    assert_eq!(again, backup);
    assert_eq!(off(&mut again, 5500), Err(NotChanged::TooOften));
}

#[test]
fn a_file_that_is_not_a_whole_map_is_refused() {
    let mut missing = file();
    missing["keys"].as_array_mut().unwrap().pop();
    let mut profile = file();
    profile["profile"] = json!(9);
    let mut clickless = file();
    for key in clickless["keys"].as_array_mut().unwrap() {
        key["block"] = json!([0, 0, 0, 0, 0, 0, 0]);
    }
    for bad in [missing, profile, clickless, json!({}), json!(null)] {
        assert!(from_value::<KeyBackup>(bad).is_err());
    }
}
