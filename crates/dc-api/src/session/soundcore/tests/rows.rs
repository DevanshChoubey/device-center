//! What the model table decides in the session: a row that says less shows less, never a guess.

use dc_core::Freshness;
use dc_protocol::soundcore::messages::{Message, State, decode};
use dc_protocol::soundcore::models::{Flag, StateLayout};

use super::*;
use crate::session::soundcore::values::apply_state;
use crate::soundcore::parts;

/// The fictional state of `STATE`, read with `model`.
fn decoded(model: &SoundcoreModel) -> State {
    let frame = Frame {
        command: 0x0101,
        body: state_body(),
    };
    let Ok(Message::State(state)) = decode(&frame, model) else {
        panic!("not a state");
    };
    *state
}

fn applied(model: &SoundcoreModel) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(liberty().name),
        Some(dc_core::DeviceClass::Earbuds),
    );
    soundcore_unreadable(&mut s, model, &ReadError::NotReadYet);
    apply_state(
        &mut s,
        model,
        &decoded(model),
        Freshness::Snapshot { read_at: ms(1) },
    );
    s
}

fn low_battery(s: &DeviceSnapshot) -> &Reading<WriteState<bool>> {
    let flags = &s.soundcore.as_ref().unwrap().flags;
    &flags
        .iter()
        .find(|f| f.flag == Flag::LowBatteryPrompt)
        .unwrap()
        .reading
}

// our rule A1: the byte says "on" (the body of `STATE`), but a row with no firmware data does not
// know whether this firmware has the setting, so it is not shown as on. An empty list is a
// firmware that has it nowhere.
#[test]
fn missing_firmware_data_never_shows_the_low_battery_prompt() {
    assert_eq!(
        low_battery(&applied(liberty())),
        &confirmed(true, snapshot_at(1))
    );
    let unknown = SoundcoreModel {
        low_battery_firmware: None,
        ..*liberty()
    };
    assert_eq!(
        low_battery(&applied(&unknown)),
        &Reading::Unsupported {
            reason: "it is not known which firmware of this model has this setting".to_owned()
        }
    );
    let nowhere = SoundcoreModel {
        low_battery_firmware: Some(&[]),
        ..*liberty()
    };
    assert!(matches!(
        low_battery(&applied(&nowhere)),
        Reading::Unsupported { .. }
    ));
}

// our rule A1: a model without a case battery has no case part, and a value its layout lacks is
// "not available", not a zero.
#[test]
fn a_value_the_layout_lacks_is_not_available() {
    let model = SoundcoreModel {
        layout: StateLayout {
            case_battery: None,
            limit_volume: None,
            auto_power_off: None,
            ambient_cycle: None,
            flags: &[],
            ..liberty().layout
        },
        ..*liberty()
    };
    assert_eq!(parts(&model), [Part::Left, Part::Right]);
    let s = applied(&model);
    assert_eq!(part_battery(&s, Part::Case), None);
    let r = s.soundcore.as_ref().unwrap();
    let reason = || "not available on Liberty 4 NC".to_owned();
    assert_eq!(r.volume_limit, Reading::Unsupported { reason: reason() });
    assert_eq!(r.auto_power_off, Reading::Unsupported { reason: reason() });
    assert_eq!(r.cycle, Reading::Unsupported { reason: reason() });
    assert_eq!(r.flags, Vec::new());
}
