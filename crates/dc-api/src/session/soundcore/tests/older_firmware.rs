//! States of older firmware than the one a row was first read from.

use dc_protocol::soundcore::messages::AmbientMode;

use super::rows::{applied_body, capture_body, row, unsupported};
use super::*;
use crate::session::soundcore::values::{CASE_SCALE_UNKNOWN, NO_AUTO_POWER_OFF};

const A40_OLDER: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_04.19.txt");
const Q30_OLDER: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3028_03.50.txt");

/// The Space A40 state with this firmware on both earbuds and this case level.
fn a40_case(firmware: &str, level: u8) -> Reading<Battery> {
    let mut body = capture_body(A40_OLDER);
    body[6..11].copy_from_slice(firmware.as_bytes());
    body[11..16].copy_from_slice(firmware.as_bytes());
    body[124] = level;
    let s = applied_body(row([0x39, 0x36]), body);
    part_battery(&s, Part::Case).unwrap().clone()
}

// provenance: observed, second hand: captures/a3936_04.19.txt (8), and the 9 that OpenSCQ30 issue 152 shows as 180 % of 5,
// on earbuds whose vendor's app shows ten steps. Firmware 05.33 and 06.43 send a percentage (a3936_05.33.txt, a3936_06.43.txt).
#[test]
fn the_case_of_an_older_space_a40_counts_to_ten() {
    let shown = |percent| Reading::Value {
        value: battery(percent, None),
        freshness: snapshot_at(1),
    };
    assert_eq!(a40_case("04.19", 8), shown(80));
    assert_eq!(a40_case("04.19", 9), shown(90));
    assert_eq!(a40_case("06.43", 8), shown(8));
    assert_eq!(a40_case("06.43", 15), shown(15));
    // our rule A1: no source says how the firmware between them counts, and more than ten is no step of ten
    assert_eq!(unsupported(&a40_case("05.00", 8)), Some(CASE_SCALE_UNKNOWN));
    assert_eq!(a40_case("05.00", 55), shown(55));
    assert_eq!(
        a40_case("04.19", 0xff),
        Reading::Error(ReadError::NotReported)
    );
}

// provenance: not observed: captures/a3028_03.50.txt, rebuilt from a summary of a user's log: the level 4 of 5, not charging, the version, noise control off (02).
// The three bytes after the mode are ff, which is no kind of place, transparency or level.
#[test]
fn a_life_q30_with_older_firmware_is_read() {
    let s = applied_body(row([0x30, 0x28]), capture_body(Q30_OLDER));
    assert_eq!(
        part_battery(&s, Part::Single),
        Some(&Reading::Value {
            value: battery(80, Some(false)),
            freshness: snapshot_at(1)
        })
    );
    assert_eq!(s.firmware.value().map(String::as_str), Some("03.50"));
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(r.ambient, confirmed(AmbientMode::Normal, snapshot_at(1)));
    assert_eq!(r.manual_level.value(), None);
    assert_eq!(unsupported(&r.auto_power_off), Some(NO_AUTO_POWER_OFF));
}
