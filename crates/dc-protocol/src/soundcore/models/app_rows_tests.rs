//! Models that no real one was recorded of: the Soundcore app builds each with the classes of another model, so each is read as
//! that model. The Life Note C is sent the state request alone; the other two also the noise control write the app has for them.
//!
//! derived-doc: PairFree 67877f47 `docs/soundcore/PROTOCOL.md` section 14 (L640-L645) and `data/soundcore/devices.json`
//! (`A3958`, `A3943`, `A3045`), which read Soundcore 5.0.35.

use super::*;
use crate::soundcore::guard::{carried_off, not_tried, read_only};
use crate::soundcore::messages::{AmbientMode, Message, NcMode, Request, SoundModes, decode};

const ADDED: [(&str, &str, [u8; 2], &str); 3] = [
    ("soundcore A30i", "A30i", [0x39, 0x58], "P30i / R50i NC"),
    (
        "soundcore Life Note C",
        "Life Note C",
        [0x39, 0x43],
        "Life P2 Mini",
    ),
    (
        "Soundcore Life Q20+",
        "Life Q20+",
        [0x30, 0x45],
        "Life Q30 / Q30",
    ),
];

fn row(name: &str) -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.iter().find(|m| m.name == name).unwrap()
}

#[test]
fn they_are_found_by_name_and_asked_for_their_state() {
    for (bluetooth, name, code, _) in ADDED {
        let facts = DeviceFacts {
            name: Some(bluetooth),
            modalias: None,
            uuids: &[SPP_UUID],
        };
        let found = maybe_soundcore(&facts).map(|m| m.model.name);
        assert_eq!(found, Some(name), "{bluetooth}");
        let model = row(name);
        assert_eq!(model.code, code, "{name}");
        assert!(Request::GetState.frame(model).is_ok(), "{name}");
    }
    assert!(
        maybe_soundcore(&DeviceFacts {
            name: Some("soundcore Life Q20+ SE"),
            modalias: None,
            uuids: &[SPP_UUID],
        })
        .is_some_and(|m| m.model.name == "Life Q20+")
    );
}

#[test]
fn each_reads_the_state_of_the_model_whose_classes_the_app_uses() {
    for (_, name, _, like) in ADDED {
        let (model, like) = (row(name), row(like));
        // The lengths a real one of the other model was seen to send are not this one's: a test of its own.
        let layout = StateLayout {
            other_lens: like.layout.other_lens,
            ..model.layout
        };
        assert_eq!(layout, like.layout, "{name}");
        assert_eq!(model.battery_max, like.battery_max, "{name}");
        assert_eq!(model.button_order, like.button_order, "{name}");
    }
    // The state of a real P30i with the A30i's code in its serial number reads as the P30i's does.
    let p30i = crate::soundcore::captures::state_frame_of_p30i();
    let mut a30i = p30i.clone();
    a30i.body[16..20].copy_from_slice(b"3958");
    let read = |frame, name| {
        let Message::State(state) = decode(frame, row(name)).unwrap() else {
            panic!("{name}: not a state");
        };
        state
    };
    let (new, old) = (read(&a30i, "A30i"), read(&p30i, "P30i / R50i NC"));
    assert_eq!((new.left, new.right), (old.left, old.right));
}

// derived-doc: PairFree 67877f47 `docs/soundcore/PROTOCOL.md` L721-L722 (the P30i family's `06 81` block, read from
// `A3958AnalysisService.y3` and `A3958CmdService.M0`) and L403-L415 (the A3951 manager's `06 81`, which the Life Q20+ is
// built with, without scenes or transparency kinds).
#[test]
fn the_noise_control_their_app_writes_can_be_changed() {
    let changes = |name: &str, change: fn(&mut SoundModes)| {
        let model = row(name);
        let (_, format) = model.layout.sound_modes.unwrap();
        // The second byte is the level on the A30i, and the scene on the Life Q20+, 0 to 3.
        let second = if name == "A30i" { 0x10 } else { 0 };
        let mut next = SoundModes::decode(&[0, second, 0, 0, 0, 0, 0], format).unwrap();
        change(&mut next);
        Request::SetSoundModes(next).frame(model).is_ok()
    };
    let transparency: fn(&mut SoundModes) = |m| m.ambient = AmbientMode::Transparency;
    let level: fn(&mut SoundModes) = |m| m.manual_level = Some(3);
    let wind: fn(&mut SoundModes) = |m| m.wind_noise = Some(true);
    for name in ["A30i", "Life Q20+"] {
        assert!(read_only(row(name)).is_none(), "{name}");
        assert!(not_tried(row(name)), "{name}");
        assert!(changes(name, transparency), "{name}");
    }
    assert!(changes("A30i", level) && changes("A30i", wind));
    // The Life Q20+ has no scenes and no kinds in the app: its mode alone is changed.
    assert!(!changes("Life Q20+", |m| m.nc_mode = Some(NcMode::Indoor)));
    assert!(read_only(row("Life Note C")).is_some());
}

// derived-doc: PairFree 67877f47 `docs/soundcore/PROTOCOL.md` L721-L722: the app's A3958 classes read the sixth byte as on when
// it is 1 and write 1 or 0, so a reported `ff` goes back as 0, as on the P30i.
#[test]
fn an_unset_sixth_byte_does_not_stop_a_noise_change_of_the_a30i() {
    let model = row("A30i");
    let (_, format) = model.layout.sound_modes.unwrap();
    let mut next = SoundModes::decode(&[0, 0x10, 0, 0, 0, 0xFF, 0], format).unwrap();
    assert_eq!(carried_off(model, &[0, 0x10, 0, 0, 0, 0xFF, 0]), None);
    next.ambient = AmbientMode::Transparency;
    assert_eq!(next.encode().unwrap()[5], 0);
    // Anything else there, and an unset transparency byte, still stop it.
    assert!(carried_off(model, &[0, 0x10, 0, 0, 0, 2, 0]).is_some());
    assert!(carried_off(model, &[0, 0x10, 0xFF, 0, 0, 0, 0]).is_some());
}

// Our rule A1: a vendor service that no row knows may be the model's own, so the name is still tried, and only the state's serial
// number makes it the model.
#[test]
fn a_service_that_no_row_knows_does_not_hide_the_name() {
    for (bluetooth, name, code, _) in ADDED {
        let own = vendor_uuid(code);
        let facts = DeviceFacts {
            name: Some(bluetooth),
            modalias: None,
            uuids: &[SPP_UUID, own],
        };
        let found = maybe_soundcore(&facts);
        assert_eq!(found.map(|m| (m.model.name, m.profile)), Some((name, own)));
        assert!(match_soundcore(&facts).is_none(), "{name}");
        assert!(!asked_before_fast_pair(Some(bluetooth)), "{name}");
    }
}

// The P40i's one change rests on the app's reading alone: nobody is known to have tried it.
#[test]
fn nobody_is_known_to_have_tried_a_change_of_the_p40i() {
    assert!(not_tried(row("P40i")));
}

// derived-doc: the layout the sources give the A3045 has 67 bytes or 60; 70 is a length seen on the Life Q30 alone.
#[test]
fn the_life_q20_plus_takes_no_state_of_70_bytes() {
    assert_eq!(row("Life Q20+").layout.other_lens, [60]);
    assert_eq!(row("Life Q30 / Q30").layout.other_lens, [60, 70]);
}
