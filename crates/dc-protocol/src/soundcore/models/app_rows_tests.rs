//! Models that no real one was recorded of: the Soundcore app builds each with the classes of another model, so each is read as
//! that model and sent nothing but the state request.
//!
//! derived-doc: PairFree 67877f47 `docs/soundcore/PROTOCOL.md` section 14 (L640-L645) and `data/soundcore/devices.json`
//! (`A3958`, `A3943`, `A3045`), which read Soundcore 5.0.35.

use super::*;
use crate::soundcore::guard::read_only;
use crate::soundcore::messages::{Message, Request, decode};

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
fn they_are_found_by_name_and_only_asked_for_their_state() {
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
        assert!(read_only(model).is_some(), "{name}");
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
        assert_eq!(model.layout, like.layout, "{name}");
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
