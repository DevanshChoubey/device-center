//! Synthetic Q1 HE 8K ANSI v2, derived-upstream from `Keychron/MKF` 09cef81f,
//! `apps/keychron/analog_matrix/{analog_matrix.c,analog_matrix_type.h,profile.c}`
//! and `apps/keychron/keyboard/keymap/q1_he_8k`. VIA framing as in `docs/research/input/via.md`.
//! Values chosen to expose accidentally copying the default into an inherited field.

use super::{Keyboard, asks, dcx_as, keymap, stores};

const NAME: &str = "Keychron Q1 HE 8K";
const PID: &str = "1016";
const SIZE: usize = 97 * 7 + 20 * 21 + 20 * 3 + 32;
const W: usize = 34;

fn header() -> String {
    let [lo, hi] = u16::try_from(SIZE).unwrap().to_le_bytes();
    asks(&[0xa9, 0x10], &[0, 3, lo, hi, 20, 20, 3])
}

fn board(default: u64, press: u64) -> Keyboard {
    let mut profile = vec![0; SIZE];
    let global = 1 | default << 2 | 500 << 16 | 500 << 30;
    profile[..7].copy_from_slice(&global.to_le_bytes()[..7]);
    let at = 7 * (W + 1);
    profile[at..at + 7].copy_from_slice(&(2 | press << 2).to_le_bytes()[..7]);
    Keyboard { profile }
}

fn read_map(board: &Keyboard) -> String {
    asks(&[1], &[0, 12])
        + &asks(&[0xa9, 1], &[5])
        + &header()
        + &board.how_keys_react()
        + &keymap(16, |index| match index {
            W => 0x1a,
            49 => 4,
            0..96 => 5,
            _ => 1,
        })
}

fn read(board: &Keyboard) -> String {
    read_map(board) + &header()
}

/// First change: command read, backup read, change read, then verify the
/// profile did not change during the keymap read and compare before storing.
fn first(was: &Keyboard, setter: &[u8], then: &Keyboard) -> String {
    read(was).repeat(2)
        + &read_map(was)
        + &was.how_keys_react()
        + &header()
        + &asks(setter, &[])
        + &then.how_keys_react()
        + &header()
        + &stores()
}

#[test]
fn q1_reads_each_field_and_leaves_out_the_knob() {
    let dir = tempfile::tempdir().unwrap();
    let recording = read(&board(2000, 1230));
    let run = |args: &[&str]| dcx_as(dir.path(), PID, NAME, &recording, args);
    let (code, out, err) = run(&["keys", NAME]);
    assert_eq!(code, 0, "{err}");
    let w = out
        .lines()
        .find(|line| line.contains("column 3: W"))
        .unwrap();
    assert!(
        w.contains("at 1.23 mm") && w.contains("follows the profile for down, up"),
        "{w}"
    );
    assert!(!out.contains("last-wins"));
    let (code, json, err) = run(&["keys", NAME, "--json"]);
    assert_eq!(code, 0, "{err}");
    let all: serde_json::Value = serde_json::from_str(&json).unwrap();
    let keys = &all["device"]["keys"];
    assert_eq!(keys["depths_not_tried"], true);
    assert_eq!(keys["rapid_not_tried"], true);
    let depths = keys["depths"].as_array().unwrap();
    assert!(!depths.iter().any(|d| d["position"] == 14));
    let w = depths.iter().find(|d| d["position"] == W).unwrap();
    assert_eq!(w["press"], 123);
    assert_eq!(
        w["inherited"],
        serde_json::json!({"press":false, "rapid":false, "down":true, "up":true})
    );
    let (code, _, err) = run(&["depth", NAME, "w,#14", "1.17"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("magnetic keys"), "{err}");
}

#[test]
fn q1_literal_all_and_named_key_touch_different_records() {
    for global in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let was = board(2000, 0);
        let (name, then, setter) = if global {
            (
                "all",
                board(1170, 0),
                vec![0xa9, 0x14, 0, 1, 0x92, 4, 0xf4, 1, 0xf4, 1, 1],
            )
        } else {
            // Only W in row 2, column 2. Both distances still inherit.
            let mut one = vec![0xa9, 0x14, 0, 2, 0x92, 4];
            one.resize(18, 0);
            one[17] = 4;
            ("w", board(2000, 1170), one)
        };
        let recording = first(&was, &setter, &then);
        let (code, out, err) = dcx_as(
            dir.path(),
            PID,
            NAME,
            &recording,
            &["depth", NAME, name, "1.17"],
        );
        assert_eq!(code, 0, "{name} {err}");
        assert!(out.contains("read back"), "{out}");
        assert_eq!(out.contains("Profile default"), global);
        assert!(err.contains("tried"), "{err}");
    }
}

#[test]
fn q1_all_is_never_a_list_of_overrides_when_the_default_is_inexact() {
    let dir = tempfile::tempdir().unwrap();
    let recording = read(&board(1705, 1230));
    let run = |args: &[&str]| dcx_as(dir.path(), PID, NAME, &recording, args);
    let (code, out, err) = run(&["keys", NAME]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Unavailable. Name individual keys"), "{out}");
    assert!(out.contains("at 1.23 mm"), "{out}");
    for command in [
        ["depth", NAME, "all", "1.17"],
        ["depth", NAME, "all", "original"],
        ["rapid-trigger", NAME, "all", "on"],
    ] {
        let (code, out, err) = run(&command);
        assert_ne!(code, 0);
        assert_eq!(out, "");
        assert!(
            err.contains("profile default is unavailable")
                || err.contains("Only the profile depth"),
            "{err}"
        );
    }
}

#[test]
fn q1_rapid_distances_read_back_exactly_with_inherited_actuation() {
    let dir = tempfile::tempdir().unwrap();
    let was = board(2000, 0);
    let mut then = was.clone();
    let at = 7 * (W + 1);
    let slot = 2_u64 | 230 << 16 | 470 << 30;
    then.profile[at..at + 7].copy_from_slice(&slot.to_le_bytes()[..7]);
    // The two LE words are in thousandths. The actuation word must remain zero.
    let setter = [
        0xa9, 0x14, 0, 2, 0, 0, 230, 0, 214, 1, 0, 0, 0, 0, 0, 0, 0, 4,
    ];
    let recording = first(&was, &setter, &then);
    let args = ["rapid-distances", NAME, "w", "0.23", "0.47", "--json"];
    let (code, out, err) = dcx_as(dir.path(), PID, NAME, &recording, &args);
    assert_eq!(code, 0, "{err}");
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["outcome"], "confirmed");
    let depths = json["device"]["keys"]["depths"].as_array().unwrap();
    let w = depths.iter().find(|d| d["position"] == W).unwrap();
    assert_eq!(w["moves"]["press"]["count"], 230);
    assert_eq!(w["moves"]["release"]["count"], 470);
    assert_eq!(w["override_changed"], true);
    assert_eq!(w["original_inherited"]["down"], true);
    assert_eq!(w["inherited"]["down"], false);
    assert_eq!(w["inherited"]["press"], true);
}
