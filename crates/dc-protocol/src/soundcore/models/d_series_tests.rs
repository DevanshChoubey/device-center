//! Detection of the P31i, the R60i NC and the Sleep A30.

use super::*;

fn uuid(text: &str) -> Uuid128 {
    Uuid128::parse(text).unwrap()
}

fn facts(uuids: &[Uuid128]) -> DeviceFacts<'_> {
    DeviceFacts {
        name: None,
        modalias: None,
        uuids,
    }
}

const THREE: [(&str, SoundcoreModelId, &str); 3] = [
    // derived-upstream: OpenSCQ30 tools/soundcore-device-faker/devices/d1202.toml:3, b9d2bab
    (
        "0cf12d31-fac3-4553-bd80-d6832e7d1202",
        SoundcoreModelId::P31i,
        "P31i",
    ),
    // derived-upstream: OpenSCQ30 tools/soundcore-device-faker/devices/d1202c.toml:3, b9d2bab (`71202c`: no `d`)
    (
        "0cf12d31-fac3-4553-bd80-d6832e71202c",
        SoundcoreModelId::R60iNc,
        "R60i NC",
    ),
    // derived-upstream: OpenSCQ30 tools/soundcore-device-faker/devices/d1301.toml:3, b9d2bab
    (
        "0cf12d31-fac3-4553-bd80-d6832e7d1301",
        SoundcoreModelId::SleepA30,
        "Sleep A30",
    ),
];

fn row(id: SoundcoreModelId) -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap()
}

// The UUID of each row is the one the simulator file has, and `is_vendor_uuid` lets each through (the last five
// hex digits are open, whatever the first of them is).
#[test]
fn the_three_rows_have_the_uuid_of_the_simulator_files() {
    for (text, id, name) in THREE {
        let m = row(id);
        assert_eq!(m.name, name);
        assert_eq!(m.vendor_uuid(), uuid(text), "{name}");
        assert!(is_vendor_uuid(&uuid(text)), "{name}");
        assert_eq!(model_of_vendor_uuid(&uuid(text)).map(|m| m.id), Some(id));
    }
}

// Each is found by the serial port and its own UUID, and by nothing else.
#[test]
fn each_is_found_by_its_uuid_with_the_serial_port() {
    for (text, id, name) in THREE {
        let vendor = uuid(text);
        let found = match_soundcore(&facts(&[SPP_UUID, vendor])).unwrap();
        assert_eq!((found.model.id, found.profile), (id, vendor), "{name}");
        assert_eq!(match_soundcore(&facts(&[vendor])), None, "{name}");
    }
}

// The R60i NC is the one with no letter before its code: no other row has its UUID, and the rows with a `d` or a
// `b` do not match it, nor does it match them. A device that lists the UUID of the P31i is not the R60i NC.
#[test]
fn the_r60i_nc_is_not_taken_for_another_model() {
    let r60 = uuid("0cf12d31-fac3-4553-bd80-d6832e71202c");
    let found = match_soundcore(&facts(&[SPP_UUID, r60])).unwrap();
    assert_eq!(found.model.id, SoundcoreModelId::R60iNc);
    let others = SOUNDCORE_MODELS
        .iter()
        .filter(|m| m.id != SoundcoreModelId::R60iNc);
    for m in others {
        assert_ne!(m.vendor_uuid(), r60, "{}", m.name);
    }
    let p31 = uuid("0cf12d31-fac3-4553-bd80-d6832e7d1202");
    let found = match_soundcore(&facts(&[SPP_UUID, p31, r60])).unwrap();
    assert!([SoundcoreModelId::P31i, SoundcoreModelId::R60iNc].contains(&found.model.id));
    // the same digits with a letter of the A or D series are no model of ours
    for text in [
        "0cf12d31-fac3-4553-bd80-d6832e7b202c",
        "0cf12d31-fac3-4553-bd80-d6832e7d202c",
        "0cf12d31-fac3-4553-bd80-d6832e7b1202",
    ] {
        assert_eq!(
            match_soundcore(&facts(&[SPP_UUID, uuid(text)])),
            None,
            "{text}"
        );
    }
}

// Rule H2: each has a recorded state and the layout of OpenSCQ30, so each is asked for its state. The Sleep A30 is sent nothing else. The
// P31i also takes its noise control, as the maker's app has it (PairFree docs/soundcore/PROTOCOL.md L733-L739, 67877f4, read 2027-01-01).
#[test]
fn the_three_are_asked_for_their_state() {
    use crate::soundcore::guard::{nothing_sent, read_only};
    for (_, id, name) in THREE {
        let m = row(id);
        assert_ne!(m.layout.body_len, 0, "{name}");
        assert_eq!(m.body, Body::Earbuds, "{name}");
        assert_eq!(nothing_sent(m), None, "{name}");
        assert_eq!(read_only(m).is_none(), id != SoundcoreModelId::SleepA30);
    }
}

// derived-upstream: OpenSCQ30 README.md:55-57 and lib/i18n/en/openscq30-lib.ftl:38-40, b9d2bab (the codes and the names).
#[test]
fn the_codes_and_names_are_those_of_upstream() {
    assert_eq!(row(SoundcoreModelId::P31i).upstream_name, "Soundcore P31i");
    assert_eq!(row(SoundcoreModelId::P31i).code, [0x12, 0x02]);
    assert_eq!(
        row(SoundcoreModelId::SleepA30).upstream_name,
        "Soundcore Sleep A30"
    );
    assert_eq!(row(SoundcoreModelId::SleepA30).code, [0x13, 0x01]);
    assert_eq!(
        row(SoundcoreModelId::R60iNc).upstream_name,
        "Soundcore R60i NC"
    );
    // `1202c` is the last five digits: byte 13 is `71`, then `20 2c`
    let Uuid128(bytes) = row(SoundcoreModelId::R60iNc).vendor_uuid();
    assert_eq!(bytes.get(13..), Some(&[0x71, 0x20, 0x2c][..]));
}

// The count: 38 rows before these three, and the R50i VI after them.
#[test]
fn the_table_has_forty_five_rows_with_no_two_codes_alike() {
    assert_eq!(SOUNDCORE_MODELS.len(), 45);
    for (i, a) in SOUNDCORE_MODELS.iter().enumerate() {
        for b in SOUNDCORE_MODELS.iter().skip(i + 1) {
            assert!(
                (a.series, a.code) != (b.series, b.code) || a.id == b.id,
                "{} {}",
                a.name,
                b.name
            );
        }
    }
}
