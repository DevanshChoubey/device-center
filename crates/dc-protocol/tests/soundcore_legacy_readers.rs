//! Fictional state bodies following the A3933 and A3951-family layouts in
//! PairFree devices.json and `OpenSCQ30` (not captures of real devices).
use dc_protocol::soundcore::frame::Frame;
use dc_protocol::soundcore::messages::{Message, decode};
use dc_protocol::soundcore::models::{SOUNDCORE_MODELS, SoundcoreModelId};

#[allow(
    clippy::expect_used,
    clippy::panic,
    reason = "A malformed synthetic fixture must fail this test helper"
)]
fn state(id: SoundcoreModelId, body: Vec<u8>) -> Box<dc_protocol::soundcore::messages::State> {
    let model = SOUNDCORE_MODELS.iter().find(|m| m.id == id).expect("model");
    let Message::State(state) = decode(
        &Frame {
            command: 0x0101,
            body,
        },
        model,
    )
    .expect("decode") else {
        panic!("expected state");
    };
    state
}

#[test]
fn note_3_short_state_omits_optional_values() {
    for len in [122, 132] {
        let mut body = vec![0; len];
        body[2..6].copy_from_slice(&[4, 3, 1, 0]);
        body[16..20].copy_from_slice(b"3933");
        if len == 132 {
            body[122..126].copy_from_slice(&[1, 0, 1, 4]);
        }
        let s = state(SoundcoreModelId::LifeNote3, body);
        assert_eq!((s.left, s.right), (4, Some(3)));
        assert_eq!(s.case, (len == 132).then_some(4));
        assert_eq!(s.flags.len(), if len == 132 { 3 } else { 0 });
        assert!(s.sound_modes.is_some());
        assert!(s.equalizer.is_some());
    }
}

#[test]
fn other_legacy_states_use_their_own_offsets() {
    for (id, len, serial_at, code) in [
        (SoundcoreModelId::LifeNote3s, 72, Some(16), b"3945"),
        (SoundcoreModelId::LifeDot2s, 59, None, b"3926"),
        (SoundcoreModelId::Liberty2ProPlus, 82, None, b"3930"),
    ] {
        let mut body = vec![0; len];
        body[2..6].copy_from_slice(&[4, 3, 1, 0]);
        if let Some(at) = serial_at {
            body[at..at + 4].copy_from_slice(code);
        }
        let s = state(id, body);
        assert_eq!((s.left, s.right, s.left_charging), (4, Some(3), Some(1)));
        assert!(s.equalizer.is_some());
    }
    let mut body = vec![0; 34];
    body[0..2].copy_from_slice(&[4, 1]);
    body[12..17].copy_from_slice(b"01.23");
    body[17..21].copy_from_slice(b"3033");
    body[33] = 1;
    let s = state(SoundcoreModelId::Life2Neo, body);
    assert_eq!((s.left, s.right, s.left_charging), (4, None, Some(1)));
    assert_eq!(s.firmware_left.as_deref(), Ok("01.23"));
    assert!(s.equalizer.is_some());
    assert_eq!(s.flags.len(), 1);
}
