//! Temporary hardware mode and three settings on the Virtuoso XT receiver.
//!
//! The generic guard continues to deny Bragi mode writes. This encoder is the
//! narrow exception approved for the XT receiver. It cannot write mic mute,
//! address the receiver itself, or encode other properties.

use super::{Family, Frame, Model, Refusal};

/// The only receiver approved for temporary software mode.
pub const PRODUCT: u16 = 0x0a64;

/// The supported XT properties. `HeadsetControl` 8b4b711, PR #570, verified on an XT receiver.
/// Timer and brightness also use the Bragi property table in `ckb-next`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Property {
    /// Stored sidetone gain. The microphone mute property is excluded.
    Sidetone,
    /// Delay, in milliseconds.
    SleepDelay,
    /// Whether the timer is enabled.
    SleepEnabled,
    /// Brightness, in tenths of a percent.
    Brightness,
    /// Hardware (1) or software (2).
    Mode,
}

impl Property {
    const fn id(self) -> u8 {
        match self {
            Self::Sidetone => 0x47,
            Self::SleepDelay => 0x0e,
            Self::SleepEnabled => 0x0d,
            Self::Brightness => 0x02,
            Self::Mode => 0x03,
        }
    }

    const fn allows_write(self, value: u32) -> bool {
        match self {
            Self::Sidetone => value <= 1000 && value.is_multiple_of(10),
            Self::SleepDelay => {
                value >= 60_000 && value <= 5_400_000 && value.is_multiple_of(60_000)
            }
            Self::SleepEnabled => value <= 1,
            Self::Brightness => matches!(value, 0 | 1000),
            Self::Mode => matches!(value, 1 | 2),
        }
    }
}

/// A read or one allowed write. The reply echoes the operation but omits the property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Read this property.
    Get(Property),
    /// Set this property to an allowed raw value.
    Set(Property, u32),
}

impl Request {
    const fn opcode(self) -> u8 {
        match self {
            Self::Get(_) => 2,
            Self::Set(_, _) => 1,
        }
    }
}

/// Encode only the approved XT receiver commands.
///
/// # Errors
/// If the model or value is outside the approved list.
pub fn encode(model: &Model, product: u16, request: Request) -> Result<Frame, Refusal> {
    if model.family != Family::CorsairNew
        || product != PRODUCT
        || !model.products.contains(&product)
    {
        return Err(Refusal::NotOnModel(
            "these settings require the Virtuoso XT wireless receiver",
        ));
    }
    let mut bytes = vec![2, 9, request.opcode()];
    match request {
        Request::Get(property) => bytes.push(property.id()),
        Request::Set(property, value) => {
            if !property.allows_write(value) {
                return Err(Refusal::Value(u32::from(property.id())));
            }
            bytes.extend([property.id(), 0]);
            bytes.extend(value.to_le_bytes());
        }
    }
    Ok(Frame { bytes })
}

/// The report of a single outstanding transaction. Other reports are skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// Status zero and the value in a GET response.
    Value(u32),
    /// Status zero on a SET response.
    Accepted,
    /// A nonzero status or truncated response.
    Refused,
}

/// Parses the exact-size receiver reply, excluding reports from other sources or operations.
#[must_use]
pub fn reply(request: Request, bytes: &[u8]) -> Option<Reply> {
    let [1, 1, op, status, a, b, c, d, ..] = bytes else {
        return None;
    };
    if *op != request.opcode() {
        return None;
    }
    Some(if bytes.len() != 64 || *status != 0 {
        Reply::Refused
    } else {
        match request {
            Request::Get(_) => Reply::Value(u32::from_le_bytes([*a, *b, *c, *d])),
            Request::Set(_, _) => Reply::Accepted,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headsets::models::MODELS;

    // derived-upstream: Sapd/`HeadsetControl` 8b4b711, corsair_virtuoso_xt.hpp, XT by receiver.
    #[test]
    fn only_xt_can_enter_software_mode_and_only_with_known_values() {
        let xt = MODELS
            .iter()
            .find(|m| m.products.contains(&PRODUCT))
            .unwrap();
        let se = MODELS
            .iter()
            .find(|m| m.products.contains(&0x0a3e))
            .unwrap();
        let enter = Request::Set(Property::Mode, 2);
        assert_eq!(
            encode(xt, PRODUCT, enter).unwrap().bytes(),
            &[2, 9, 1, 3, 0, 2, 0, 0, 0]
        );
        assert!(encode(se, 0x0a3e, enter).is_err());
        assert!(encode(xt, 0x0a62, enter).is_err());
        for request in [
            Request::Set(Property::Mode, 3),
            Request::Set(Property::Sidetone, 991),
            Request::Set(Property::SleepDelay, 0),
            Request::Set(Property::SleepDelay, 5_460_000),
            Request::Set(Property::Brightness, 500),
        ] {
            assert!(encode(xt, PRODUCT, request).is_err(), "{request:?}");
        }
        let timer = Request::Set(Property::SleepDelay, 1_800_000);
        assert_eq!(
            encode(xt, PRODUCT, timer).unwrap().bytes(),
            &[2, 9, 1, 14, 0, 0x40, 0x77, 0x1b, 0]
        );
    }

    // derived-upstream: Sapd/`HeadsetControl` 8b4b711, corsair_virtuoso_xt.hpp.
    #[test]
    fn only_a_complete_headset_reply_with_the_requested_operation_counts() {
        let get = Request::Get(Property::Mode);
        let mut report = [0; 64];
        report[..8].copy_from_slice(&[1, 1, 2, 0, 1, 0, 0, 0]);
        assert_eq!(reply(get, &report), Some(Reply::Value(1)));
        assert_eq!(reply(get, &report[..8]), Some(Reply::Refused));
        assert_eq!(reply(Request::Set(Property::Mode, 1), &report), None);
        report[1] = 0;
        assert_eq!(reply(get, &report), None);
    }
}
