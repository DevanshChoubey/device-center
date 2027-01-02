//! Shokz, against frames laid out as the reading has them.
//!
//! derived-doc: `PairFree` 67877f47, `docs/shokz/PROTOCOL.md` and `data/shokz/research/FINDINGS.md` (the Shokz app 6.3.0),
//! read 2027-01-01. The values in the answers are ours.

use dc_core::Part;

use super::frame::{Decoder, Frame};
use super::models::{Model, model_by_name, reach_of};
use super::*;
use crate::model::{SPP_UUID, Uuid128};

fn model(name: &str) -> &'static Model {
    model_by_name(name).unwrap()
}

fn says(name: &str, command: u16, payload: &[u8]) -> Vec<Heard> {
    let frame = Frame {
        command,
        payload: payload.to_vec(),
    };
    heard(model(name), &frame)
}

fn cell(part: Part, level: Option<u8>) -> Heard {
    Heard::Battery(Cell {
        part,
        level,
        charging: None,
    })
}

/// A level of 0 is not known: the app's formula makes it 10 percent, but the same project's session takes 1 and above
/// alone (`ShokzSession.takeValue`), so nobody can say what an earbud means by it.
#[test]
fn a_level_of_nothing_is_not_ten_percent() {
    assert_eq!(
        says("OpenFit Air by Shokz", 0x0003, &[0, 0, 1]),
        [cell(Part::Left, None), cell(Part::Right, Some(20))]
    );
}

/// A level of 0 to 9 is 10 to 100 percent; the case tells a percentage; anything else is not a level.
#[test]
fn the_batteries_read_as_the_app_reads_them() {
    let air = "OpenFit Air by Shokz";
    assert_eq!(
        says(air, 0x0003, &[0, 7, 9]),
        [cell(Part::Left, Some(80)), cell(Part::Right, Some(100))]
    );
    assert_eq!(
        says(air, 0x0003, &[0, 10, 0xFF]),
        [cell(Part::Left, None), cell(Part::Right, None)]
    );
    assert_eq!(says(air, 0x000B, &[0, 55]), [cell(Part::Case, Some(55))]);
    assert_eq!(
        says("OpenRun Pro 2s by Shokz", 0x0003, &[0, 4]),
        [cell(Part::Single, Some(50))]
    );
}

/// The switches of the `OpenMeet` have no status before the value; every other answer has one.
#[test]
fn a_setting_reads_from_the_byte_the_app_takes() {
    assert_eq!(
        says("OpenMeet by Shokz", 0x0014, &[1]),
        [Heard::Setting(What::BusyLight, 1)]
    );
    assert_eq!(
        says("OpenFit Air by Shokz", 0x0027, &[0, 0]),
        [Heard::Setting(What::HoldVolume, 0)]
    );
    assert_eq!(says("OpenFit Air by Shokz", 0x0027, &[1, 0]), []);
}

#[test]
fn a_question_and_an_answer_are_framed_as_the_reading_has_them() {
    let ask = super::frame::assemble(Protocol::Shokz, 0x0003, &[], 0).unwrap();
    assert_eq!(&ask[..4], [0xA5, 0x5A, 44, 0]);
    assert_eq!(ask.len(), 52);
    // Direction 2 (get) and command 3.
    assert_eq!((ask[28], ask[40]), (2, 3));
    let mut answers = Decoder::new(Protocol::Shokz).push(&ask);
    assert_eq!(answers.len(), 1);
    assert_eq!(answers.remove(0).command, 0x0003);
    let mut broken = ask.clone();
    broken[40] = 4;
    assert_eq!(Decoder::new(Protocol::Shokz).push(&broken), []);
}

#[test]
fn each_model_is_reached_over_the_service_its_app_takes() {
    let of = |name| reach_of(model(name));
    assert_eq!(of("OpenFit by Shokz"), models::Reach::Serial(SPP_UUID));
    assert_eq!(
        of("OpenDots 2 by Shokz"),
        models::Reach::Serial(Uuid128::from_short(0xFC4A))
    );
    assert_eq!(
        of("OpenMeet by Shokz"),
        models::Reach::Serial(Uuid128::from_short(0xFEF0))
    );
}
