//! The Ironclaw RGB Wireless on its cable, verified upstream on Windows with iCUE closed.

use super::{GET, LIMIT, PRODUCT, RECEIVER, REPORT, SETTLE, dialog, sent};
use crate::input::guard::{Frame, Proof, Purpose, Refused, Sent};
use crate::input::{ANY_INTERFACE, Channel, Exchange, Family, Kind, Model, Plug};

const CAPTURE: &str = "https://github.com/OpenMouse-Project/mouse-protocol/blob/1fc5be739666a968ad08e1dcdb0b353ed0ee5e75/captures/corsair-ironclaw-rgb-wireless/README.md#checked-on-the-wired-mouse";
// The independent iCUE metadata identifies 0x4F as the stage index for hardware profile 1.
const BRAGI_PROPERTIES: &str = "https://github.com/greatgreatasset/iCUE-Debloated/blob/39ea8dfcf4123d64cd963892079ed1007024471c/docs/PROTOCOL.md#4-useful-properties";
const CKB: &str = "https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/bragi_proto.h";
pub(super) const MODE: u8 = 0x03;
pub(super) const STAGE: u8 = 0x4F;
const SET: u8 = 0x01;
/// The onboard hardware mode.
pub const HARDWARE: u16 = 1;
/// The temporary software mode.
pub const SOFTWARE: u16 = 2;

pub(super) const MODEL: Model = Model {
    vendor: 0x1B1C,
    product: 0x1B4C,
    maker: "Corsair",
    name: "Ironclaw RGB Wireless",
    kind: Kind::Mouse,
    plug: Plug::Cable,
    family: Family::Corsair,
    interface: ANY_INTERFACE,
    usage: (0xFF42, 0x0001),
    channel: Channel::Interrupt {
        reports: &[(0, REPORT)],
        limit: LIMIT,
    },
    variant: 0,
    charging: false,
    wait: SETTLE,
};

pub(super) const READ_MODE: Sent = sent(MODE, "hardware or software mode", CAPTURE, CKB);
pub(super) const READ_STAGE: Sent = sent(STAGE, "Profile 1 DPI stage", CAPTURE, BRAGI_PROPERTIES);

/// Whether the model is the Ironclaw on its cable.
#[must_use]
pub fn is_wired(model: &Model) -> bool {
    model.family == Family::Corsair
        && model.plug == Plug::Cable
        && (model.vendor, model.product) == (MODEL.vendor, MODEL.product)
}

pub(super) fn get(property: u8) -> Vec<u8> {
    let mut bytes = vec![0, RECEIVER, GET, property, 0];
    bytes.resize(REPORT + 1, 0);
    bytes
}

pub(super) fn read_command(bytes: &[u8]) -> Option<u16> {
    let property = *bytes.get(3)?;
    matches!(
        property,
        PRODUCT
            | MODE
            | STAGE
            | dialog::POLLING
            | dialog::BRIGHTNESS
            | dialog::DPI_X
            | dialog::DPI_Y
    )
    .then_some(())?;
    (bytes == get(property)).then_some(u16::from_be_bytes([GET, property]))
}

/// Settings supported by the temporary mode transaction.
#[derive(Debug, Clone, Copy)]
pub enum Setting {
    /// Lighting brightness, in tenths of a percent.
    Brightness,
    /// Active DPI step, from zero.
    Stage,
}

impl Setting {
    const fn property(self) -> u8 {
        match self {
            Self::Brightness => dialog::BRIGHTNESS,
            Self::Stage => STAGE,
        }
    }

    const fn accepts(self, value: u16) -> bool {
        match self {
            Self::Brightness => value <= 1000,
            Self::Stage => value <= 2,
        }
    }
}

/// One command in the temporary mode transaction.
#[derive(Debug, Clone, Copy)]
pub enum Request {
    /// Read the current mode.
    Mode,
    /// Enter temporary software mode.
    Enter,
    /// Return to hardware mode.
    Restore,
    /// Read a setting.
    Read(Setting),
    /// Write a setting while in temporary software mode.
    Write(Setting, u16),
}

impl Request {
    /// Construct a guarded exchange.
    ///
    /// # Errors
    /// The model or value is outside the wired Ironclaw allowlist.
    pub fn exchange(self, model: &Model) -> Result<Exchange, Refused> {
        if !is_wired(model) {
            return Err(Refused);
        }
        let frame = match self {
            Self::Mode => Frame::new(Family::Corsair, get(MODE))?,
            Self::Read(setting) => Frame::new(Family::Corsair, get(setting.property()))?,
            Self::Enter => write(model, MODE, SOFTWARE)?,
            Self::Restore => write(model, MODE, HARDWARE)?,
            Self::Write(setting, value) if setting.accepts(value) => {
                write(model, setting.property(), value)?
            }
            Self::Write(_, _) => return Err(Refused),
        };
        Ok(Exchange {
            frame: Some(frame),
            wait: SETTLE,
            read: true,
        })
    }

    /// Decode a successful response with the expected report and command.
    #[must_use]
    pub fn answer(self, report: &[u8]) -> Option<u16> {
        let command = match self {
            Self::Mode | Self::Read(_) => GET,
            Self::Enter | Self::Restore | Self::Write(_, _) => SET,
        };
        let &[0, address, echoed, 0, lo, hi] = report.first_chunk::<6>()? else {
            return None;
        };
        (report.len() == REPORT + 1 && matches!(address, 0 | RECEIVER) && echoed == command)
            .then_some(u16::from_le_bytes([lo, hi]))
    }
}

fn write(model: &Model, property: u8, value: u16) -> Result<Frame, Refused> {
    let [lo, hi] = value.to_le_bytes();
    let mut bytes = vec![0, RECEIVER, SET, property, 0, lo, hi];
    bytes.resize(REPORT + 1, 0);
    Frame::ironclaw(model, bytes)
}

const fn change(property: u8, name: &'static str, source: &'static str) -> Sent {
    Sent {
        command: u16::from_be_bytes([SET, property]),
        name,
        purpose: Purpose::Change {
            read_back: u16::from_be_bytes([GET, property]),
        },
        proofs: [
            Proof {
                url: CAPTURE,
                real: true,
            },
            Proof {
                url: source,
                real: false,
            },
        ],
    }
}

// Only the model-bound encoder may use these owner-approved exceptions.
static CHANGES: [Sent; 3] = [
    change(MODE, "temporary hardware or software mode", CKB),
    change(dialog::BRIGHTNESS, "whole-device brightness", CKB),
    change(STAGE, "Profile 1 DPI stage", BRAGI_PROPERTIES),
];

pub(crate) fn write_command(model: &Model, bytes: &[u8]) -> Option<&'static Sent> {
    if !is_wired(model) || bytes.len() != REPORT + 1 {
        return None;
    }
    let &[0, RECEIVER, SET, property, 0, lo, hi] = bytes.first_chunk::<7>()? else {
        return None;
    };
    if bytes.get(7..)?.iter().any(|&byte| byte != 0) {
        return None;
    }
    let value = u16::from_le_bytes([lo, hi]);
    match property {
        MODE if matches!(value, HARDWARE | SOFTWARE) => CHANGES.first(),
        dialog::BRIGHTNESS if Setting::Brightness.accepts(value) => CHANGES.get(1),
        STAGE if Setting::Stage.accepts(value) => CHANGES.get(2),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_wired_encoder_accepts_the_three_owner_approved_properties() {
        for (request, property, value) in [
            (Request::Enter, 0x03, 2),
            (Request::Restore, 0x03, 1),
            (Request::Write(Setting::Brightness, 1000), 0x02, 1000),
            (Request::Write(Setting::Stage, 2), 0x4f, 2),
        ] {
            let [lo, hi] = u16::to_le_bytes(value);
            let frame = request.exchange(&MODEL).unwrap().frame.unwrap();
            assert_eq!(&frame.bytes()[..7], &[0, 0x08, 0x01, property, 0, lo, hi]);
            assert!(frame.bytes()[7..].iter().all(|&byte| byte == 0));
            assert!(Frame::new(Family::Corsair, frame.bytes().to_vec()).is_err());
            assert!(request.exchange(&super::super::MODELS[0]).is_err());
            let mut malformed = frame.bytes().to_vec();
            malformed[0] = 1;
            assert!(Frame::ironclaw(&MODEL, malformed).is_err());
        }
        assert!(Request::Write(Setting::Stage, 3).exchange(&MODEL).is_err());
        assert!(
            Request::Write(Setting::Brightness, 1001)
                .exchange(&MODEL)
                .is_err()
        );
        assert!(write(&MODEL, dialog::POLLING, 4).is_err());
        assert!(write(&MODEL, dialog::DPI_X, 1600).is_err());
        assert!(write(&MODEL, MODE, 3).is_err());
    }

    #[test]
    fn successful_reply_must_match_expected_command_and_target() {
        let mut report = vec![0, 0, 2, 0, 2, 0];
        report.resize(65, 0);
        assert_eq!(Request::Mode.answer(&report), Some(2));
        assert_eq!(Request::Restore.answer(&report), None);
        report[1] = 1;
        assert_eq!(Request::Mode.answer(&report), None);
        report[1] = 0;
        report[3] = 3;
        assert_eq!(Request::Mode.answer(&report), None);
    }
}
