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
        change(mouse, 0, backup, KeyPosition(4), KeyChange::Off, now).map(|_| ())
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

#[test]
fn a_file_from_before_positions_had_16_bits_still_loads() {
    // As a5ef97c7 wrote it, when a position was one byte: the second button of a Basilisk V3 Pro does nothing.
    // Synthetic.
    let keys: Vec<String> = [0, 1]
        .iter()
        .flat_map(|layer| {
            PLACES.map(|position| {
                let does = if position == 2 {
                    "[0,0,0,0,0,0,0]"
                } else {
                    "[1,1,1,0,0,0,0]"
                };
                format!(r#"{{"layer":{layer},"position":{position},"block":{does}}}"#)
            })
        })
        .collect();
    let text = format!(
        r#"{{"layout":"BasiliskV3Pro","profile":1,"keys":[{}],"written":[1797900030000]}}"#,
        keys.join(",")
    );
    let backup: KeyBackup = serde_json::from_str(&text).unwrap();
    assert_eq!(backup.profile(), 1);
    assert_eq!(
        (backup.keys()[1].position, backup.keys()[1].block),
        (2, [0; 7])
    );
    // And it is written the same way again.
    assert_eq!(serde_json::to_string(&backup).unwrap(), text);
}

/// A DOIO KB03-01 with two layers of one row and five columns.
fn via_file() -> Value {
    let key = |i: u8| json!({ "layer": i / 5, "position": i % 5, "block": [0, i, 0, 0, 0, 0, 0] });
    let layout = json!({
        "vendor": 0xD010, "product": 0x0301, "version": 12, "layers": 2, "rows": 1, "cols": 5,
    });
    json!({
        "layout": { "Via": layout },
        "profile": 0,
        "keys": (0..10).map(key).collect::<Vec<_>>(),
        "written": [],
    })
}

#[test]
fn the_map_of_a_via_keyboard_is_kept_whole_or_refused() {
    let backup: KeyBackup = from_value(via_file()).unwrap();
    assert_eq!(to_value(&backup).unwrap(), via_file());
    let changed = |change: fn(&mut Value)| {
        let mut file = via_file();
        change(&mut file);
        file
    };
    for bad in [
        changed(|f| f["layout"]["Via"]["cols"] = json!(4)),
        changed(|f| f["layout"]["Via"]["rows"] = json!(0)),
        changed(|f| f["layout"]["Via"]["layers"] = json!(3)),
        changed(|f| f["profile"] = json!(1)),
        changed(|f| f["keys"][3]["position"] = json!(4)),
        changed(|f| f["keys"][3]["block"][2] = json!(1)),
        changed(|f| {
            f["keys"].as_array_mut().unwrap().pop();
        }),
    ] {
        assert!(from_value::<KeyBackup>(bad).is_err());
    }
}
