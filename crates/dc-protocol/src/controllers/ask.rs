//! The question for the battery that some receivers take on their control interface, and the guard for it.
//!
//! [`Question::frame`] is the only way to make a [`Frame`], and it checks the bytes against [`SENT`] and [`NEVER_SENT`].
//! There is one question for each model, and no other command can be made here.

use dc_core::peripheral::Level;
use thiserror::Error;

use super::{Told, Why, percent, word};

/// One question for one kind of receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// `GameSir` Nova 2: "device information".
    GameSirNova2,
    /// Flydigi Vader 5 Pro: "information", in a report without number.
    FlydigiVader5,
    /// Flydigi Apex 5: the same in report 3.
    FlydigiApex5,
    /// Flydigi Apex 6: the same in a report without number.
    FlydigiApex6,
}

/// A report that may be sent. Only [`Question::frame`] makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    bytes: Vec<u8>,
}

impl Frame {
    /// The report, which starts with its number, 0 for one without.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// A command that the guard does not let through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("this command is not one that Device Center sends to a controller")]
pub struct Refused;

/// Every command that is sent, after the number of its report: the whole of it, not only its start.
///
/// - `01 01`: `WWWyyy452/GamesirBatteryTray` bab189d2, `GameSirDevice.cs` (`DeviceInfoCommand`), and
///   `BigTiger12688/BatteryHub` 7d0be89e, `device-library/rules/3537-1098.json`.
/// - `5A A5 01 02 00`: libsdl-org/SDL d5392244, `SDL_hidapi_flydigi.c` (`SDL_HIDAPI_Flydigi_SendInfoRequest`), which sends it
///   every 30 seconds while a game runs, and `BatteryHub`, `37D7-2401.json`, `37D7-2501.json` and `37D7-2502.json`.
pub const SENT: &[&[u8]] = &[&[0x01, 0x01], &[0x5A, 0xA5, 0x01, 0x02, 0x00]];

/// How commands start that are never sent, whatever is asked for, and what they do.
///
/// Flydigi's are from SDL d5392244 (`FLYDIGI_V2_…` in `SDL_hidapi_flydigi.c`): they take the controller from the game,
/// switch who maps its keys, or make it shake. `GameSir`'s are from Joule 0c6d1ffc, `GameSirProvider.cs`: `0F F2` starts a
/// stream of reports, which changes how the controller works, and `0F 04` reads its memory.
pub const NEVER_SENT: &[(&[u8], &str)] = &[
    (&[0x5A, 0xA5, 0x11], "sets who uses the controller"),
    (&[0x5A, 0xA5, 0x12], "makes it shake"),
    (&[0x5A, 0xA5, 0x1C], "takes the controller"),
    (&[0x0F, 0xF2], "starts a stream of reports"),
    (&[0x0F, 0x04], "reads its memory"),
];

fn checked(number: u8, command: &[u8]) -> Result<Frame, Refused> {
    let never = NEVER_SENT
        .iter()
        .any(|(start, _)| command.starts_with(start));
    if never || !SENT.contains(&command) {
        return Err(Refused);
    }
    let mut bytes = vec![number];
    bytes.extend_from_slice(command);
    Ok(Frame { bytes })
}

impl Question {
    /// The usage page of the interface that takes it.
    #[must_use]
    pub const fn page(self) -> u16 {
        match self {
            Self::GameSirNova2 => 0xFF7A,
            Self::FlydigiVader5 | Self::FlydigiApex5 | Self::FlydigiApex6 => 0xFFA0,
        }
    }

    /// The number of the report it is sent in.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::FlydigiApex5 => 0x03,
            Self::GameSirNova2 | Self::FlydigiVader5 | Self::FlydigiApex6 => 0,
        }
    }

    /// The report to send.
    ///
    /// # Errors
    /// [`Refused`], when the lists do not have it.
    pub fn frame(self) -> Result<Frame, Refused> {
        let command: &[u8] = match self {
            Self::GameSirNova2 => &[0x01, 0x01],
            Self::FlydigiVader5 | Self::FlydigiApex5 | Self::FlydigiApex6 => {
                &[0x5A, 0xA5, 0x01, 0x02, 0x00]
            }
        };
        checked(self.number(), command)
    }

    /// What `report` answers. `None` when it is no answer to this question from this model.
    #[must_use]
    pub fn told(self, report: &[u8]) -> Option<Told> {
        match self {
            Self::GameSirNova2 => gamesir(report),
            Self::FlydigiVader5 => flydigi(report, &[130], 20),
            Self::FlydigiApex5 => flydigi(report, &[128, 129, 133, 134], 20),
            Self::FlydigiApex6 => flydigi(report, &[149, 150, 152], 10),
        }
    }

    /// Whether the receiver may answer for a controller that is off, with what it had when it was last on. No source says
    /// that Flydigi's does not. `GameSir`'s answers without the address of a controller then.
    #[must_use]
    pub const fn may_be_old(self) -> bool {
        match self {
            Self::GameSirNova2 => false,
            Self::FlydigiVader5 | Self::FlydigiApex5 | Self::FlydigiApex6 => true,
        }
    }
}

/// `01`, five bytes that tell the controller, twelve more, and the percentage. FF is "charging, level not known".
fn gamesir(report: &[u8]) -> Option<Told> {
    let body = report.strip_prefix(&[0]).unwrap_or(report);
    let known = body.get(1..6)?.iter().any(|b| *b != 0);
    if body.first() != Some(&0x01) || !known {
        return None;
    }
    match *body.get(18)? {
        0 => None,
        raw => Some(percent(raw, None)),
    }
}

/// `5A A5 01`, and at 5 the model, at 11 the battery: four bits of state and four of level, in steps of `step`.
fn flydigi(report: &[u8], models: &[u8], step: u8) -> Option<Told> {
    let body = match report {
        [0x5A, ..] => report,
        [_, body @ ..] => body,
        [] => return None,
    };
    if body.len() < 31 || !body.starts_with(&[0x5A, 0xA5, 0x01]) || !models.contains(body.get(5)?) {
        return None;
    }
    let raw = *body.get(11)?;
    let level = raw & 0x0F;
    let charging = match raw >> 4 {
        0 => false,
        1 => true,
        2 => return Some(percent(100, Some(false))),
        _ => return Some(Told::NotKnown(Why::NoLevel)),
    };
    Some(if level == 0 {
        // The lowest step, not an empty battery.
        word(Level::Critical, Some(charging))
    } else {
        percent(level.saturating_mul(step), Some(charging))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use dc_core::Percent;
    use dc_core::peripheral::Charge;
    use proptest::prelude::*;

    const ALL: [Question; 4] = [
        Question::GameSirNova2,
        Question::FlydigiVader5,
        Question::FlydigiApex5,
        Question::FlydigiApex6,
    ];

    fn level(value: u8, charging: Option<bool>) -> Option<Told> {
        Percent::new(value).map(|percent| Told::Level {
            charge: Charge::Percent(percent),
            charging,
        })
    }

    // derived-upstream: the files named at `SENT`.
    #[test]
    fn each_question_is_the_one_of_its_sources() {
        let bytes = ALL.map(|q| q.frame().unwrap().bytes().to_vec());
        assert_eq!(bytes[0], [0x00, 0x01, 0x01]);
        assert_eq!(bytes[1], [0x00, 0x5A, 0xA5, 0x01, 0x02, 0x00]);
        assert_eq!(bytes[2], [0x03, 0x5A, 0xA5, 0x01, 0x02, 0x00]);
        assert_eq!(bytes[3], [0x00, 0x5A, 0xA5, 0x01, 0x02, 0x00]);
    }

    #[test]
    fn nothing_else_gets_through_the_guard() {
        for (start, what) in NEVER_SENT {
            assert_eq!(checked(0, start), Err(Refused), "{what}");
            for sent in SENT {
                assert!(!sent.starts_with(start), "{what}");
            }
        }
        for other in [
            &[][..],
            &[0x01],
            &[0x01, 0x01, 0x00],
            &[0x01, 0x02],
            &[0x5A, 0xA5, 0x10, 0x02, 0x00],
            &[0x5A, 0xA5, 0x07, 0x02, 0x00],
            &[0x5A, 0xA5, 0x01, 0x02, 0x01],
        ] {
            assert_eq!(checked(0, other), Err(Refused));
        }
    }

    // derived-upstream: GamesirBatteryTray bab189d2, README: `00 | 01 … | … | 49` is 73%. The five bytes after the 01 are
    // made up here (rule E8).
    #[test]
    fn a_nova_2_answers_with_a_percentage() {
        let mut r = vec![0; 65];
        r[1] = 0x01;
        r[2] = 0x02;
        r[19] = 0x49;
        assert_eq!(Question::GameSirNova2.told(&r), level(73, None));
        assert_eq!(Question::GameSirNova2.told(&r[1..]), level(73, None));
        r[19] = 0xFF;
        assert_eq!(
            Question::GameSirNova2.told(&r),
            Some(Told::NotKnown(Why::NoLevel))
        );
        r[19] = 0;
        assert_eq!(Question::GameSirNova2.told(&r), None);
    }

    // derived-upstream: the same project's `TryRead`: an answer without an address is from no controller.
    #[test]
    fn a_nova_2_that_is_off_is_not_there() {
        let mut r = vec![0; 65];
        r[1] = 0x01;
        r[19] = 0x49;
        assert_eq!(Question::GameSirNova2.told(&r), None);
    }

    /// A made-up answer with the fields of `HIDAPI_DriverFlydigi_HandleInfoResponse`.
    fn answer(number: u8, model: u8, battery: u8) -> Vec<u8> {
        let mut r = vec![0; 32];
        r[0] = number;
        r[1..4].copy_from_slice(&[0x5A, 0xA5, 0x01]);
        r[6] = model;
        r[12] = battery;
        r
    }

    // derived-upstream: SDL d5392244, `HIDAPI_DriverFlydigi_HandleInfoResponse` L537-L574 and `GetControllerType`.
    #[test]
    fn a_flydigi_answers_in_steps() {
        let vader = |b| Question::FlydigiVader5.told(&answer(4, 130, b));
        assert_eq!(vader(0x03), level(60, Some(false)));
        assert_eq!(vader(0x15), level(100, Some(true)));
        assert_eq!(vader(0x24), level(100, Some(false)));
        assert_eq!(vader(0x06), Some(Told::NotKnown(Why::NoLevel)));
        assert_eq!(vader(0x33), Some(Told::NotKnown(Why::NoLevel)));
        assert_eq!(vader(0x00), Some(word(Level::Critical, Some(false))));
        let apex5 = |m| Question::FlydigiApex5.told(&answer(4, m, 0x02));
        assert_eq!(apex5(128), level(40, Some(false)));
        assert_eq!(apex5(134), level(40, Some(false)));
        let apex6 = |b| Question::FlydigiApex6.told(&answer(4, 149, b));
        assert_eq!(apex6(0x07), level(70, Some(false)));
        assert_eq!(apex6(0x0B), Some(Told::NotKnown(Why::NoLevel)));
    }

    // Several models and other makers can stand behind one id: the model in the answer must be the listed one.
    #[test]
    fn an_answer_of_another_model_or_to_another_question_is_none() {
        assert_eq!(Question::FlydigiVader5.told(&answer(4, 128, 0x03)), None);
        assert_eq!(Question::FlydigiApex5.told(&answer(4, 130, 0x03)), None);
        let mut other = answer(4, 130, 0x03);
        other[3] = 0xEF;
        assert_eq!(Question::FlydigiVader5.told(&other), None);
        assert_eq!(
            Question::FlydigiVader5.told(&answer(4, 130, 0x03)[..30]),
            None
        );
    }

    proptest! {
        #[test]
        fn no_answer_panics(bytes in proptest::collection::vec(any::<u8>(), 0..80)) {
            for q in ALL {
                let _ = q.told(&bytes);
            }
        }
    }
}
