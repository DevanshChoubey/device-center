//! Fictional A3027-family states, based on `OpenSCQ30`'s A3027 packet fields and
//! PairFree's transcription of the Soundcore 2.9.9 A3951-family parser.

use dc_protocol::soundcore::frame::Frame;
use dc_protocol::soundcore::messages::{AmbientMode, Message, NcMode, decode};
use dc_protocol::soundcore::models::{SOUNDCORE_MODELS, SoundcoreModelId};

#[test]
fn q35_and_tune_pro_read_both_known_state_lengths() {
    for (id, code) in [
        (SoundcoreModelId::LifeQ35, b"3027"),
        (SoundcoreModelId::LifeTunePro, b"3030"),
    ] {
        let model = SOUNDCORE_MODELS.iter().find(|m| m.id == id).expect("model");
        for len in [61, 62] {
            let mut body = vec![0; len];
            body[0] = 4;
            body[1] = 1;
            body[35..39].copy_from_slice(&[0, 2, 0, 0]);
            body[39..44].copy_from_slice(b"01.23");
            body[44..48].copy_from_slice(code);
            let frame = Frame {
                command: 0x0101,
                body,
            };
            let Message::State(state) = decode(&frame, model).expect("decode") else {
                panic!("expected state");
            };
            assert_eq!(
                (state.left, state.right, state.left_charging),
                (4, None, Some(1))
            );
            assert_eq!(state.firmware_left.as_deref(), Ok("01.23"));
            let noise = state.sound_modes.expect("noise");
            assert_eq!(noise.ambient, AmbientMode::NoiseCancelling);
            assert_eq!(noise.nc_mode, Some(NcMode::Indoor));
            assert_eq!(noise.manual_level, None);
            assert_eq!(noise.transparency, None);
            assert!(state.equalizer.is_some());
            assert!(state.auto_power_off.is_none());
        }
    }
}

#[test]
fn a_foreign_serial_or_unknown_length_is_not_read() {
    let model = SOUNDCORE_MODELS
        .iter()
        .find(|m| m.id == SoundcoreModelId::LifeQ35)
        .expect("model");
    let mut body = vec![0; 61];
    body[44..48].copy_from_slice(b"3030");
    assert!(matches!(
        decode(
            &Frame {
                command: 0x0101,
                body: body.clone()
            },
            model
        ),
        Ok(Message::StateOfAnotherModel)
    ));
    body.push(0);
    body.push(0);
    assert!(matches!(
        decode(
            &Frame {
                command: 0x0101,
                body
            },
            model
        ),
        Ok(Message::StateLayoutNotPorted { len: 63 })
    ));
}
