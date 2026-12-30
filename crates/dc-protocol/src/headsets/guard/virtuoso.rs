//! Temporary software mode and up to three settings on the Corsair receivers of [`VISITS`].
//!
//! The generic guard continues to deny Bragi mode writes. This encoder is the
//! narrow exception approved by the owner. It cannot write mic mute, switches the
//! receiver only where both projects do, and encodes no other property.

use super::{Family, Frame, Model, Refusal};

/// What a short visit in software mode may change on one receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visit {
    /// USB id of the receiver.
    pub product: u16,
    /// What it offers beside the power-off timer: [`Property::Sidetone`], [`Property::Brightness`].
    pub also: &'static [Property],
    /// Whether the power-off timer can be switched off, property `0D`.
    pub timer_off: bool,
    /// The most minutes of the power-off timer that both projects write.
    pub timer_max: u8,
    /// Whether the receiver is switched to software mode together with the headset.
    pub receiver_too: bool,
    /// The two projects that write these settings to this model, at a commit and line.
    pub sources: [&'static str; 2],
}

const fn visit_of(product: u16, sources: [&'static str; 2]) -> Visit {
    Visit {
        product,
        also: &[],
        timer_off: true,
        timer_max: 60,
        receiver_too: true,
        sources,
    }
}

/// The newer headsets: both projects switch the receiver too and write sidetone and timer.
const fn with_sidetone(product: u16, sources: [&'static str; 2]) -> Visit {
    let mut visit = visit_of(product, sources);
    visit.also = &[Property::Sidetone];
    visit
}

const HC_V2: &str = "https://github.com/Sapd/HeadsetControl/blob/8607b295be4866fd8b7c1dc2993a82a1eef2d780/lib/devices/corsair_void_v2w.hpp#L176-L280";

/// Every receiver that may make a visit, id by id. The Virtuoso XT was allowed first; the other five were allowed by the owner 2026-12-30. Nobody is known
/// to have tried our exact way on any of them.
///
/// Not here, because only one project writes to the id: `0A40`, `2A1A`. Not offered: the sidetone of the Virtuoso SE (`HeadsetControl` saw it only on the
/// XT, `OpenLinkHub` has none) and of the HS80 RGB (no project sends it as a property), and "never" on the Void Wireless v2 (`OpenLinkHub` does not list
/// it).
pub const VISITS: [Visit; 6] = [
    Visit {
        product: PRODUCT,
        also: &[Property::Sidetone, Property::Brightness],
        timer_off: true,
        timer_max: 90,
        receiver_too: false,
        sources: [
            "https://github.com/Sapd/HeadsetControl/blob/8607b295be4866fd8b7c1dc2993a82a1eef2d780/lib/devices/corsair_virtuoso_xt.hpp#L150-L228",
            "https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/virtuosorgbXTW/virtuosorgbXTW.go#L248-L265",
        ],
    },
    // The Virtuoso SE, `0A3E`: the headset alone is switched, the way of `HeadsetControl`.
    Visit {
        product: 0x0A3E,
        also: &[],
        timer_off: true,
        timer_max: 60,
        receiver_too: false,
        sources: [
            "https://github.com/Sapd/HeadsetControl/blob/8607b295be4866fd8b7c1dc2993a82a1eef2d780/lib/devices/corsair_virtuoso_xt.hpp#L196-L228",
            "https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/virtuosoSEW/virtuosoSEW.go#L1009-L1032",
        ],
    },
    // The HS80 RGB Wireless.
    visit_of(
        0x0A6B,
        [
            "https://github.com/ST1CKEL/HS80_Control/blob/7164ead8fee4175f911589d83920daec78eb1254/src/hs80_control/controller.py#L919",
            "https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/hs80rgbW/hs80rgbW.go#L1044-L1067",
        ],
    ),
    // The Virtuoso MAX.
    with_sidetone(
        0x2A02,
        [
            HC_V2,
            "https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/virtuosomaxW/virtuosomaxW.go#L233-L280",
        ],
    ),
    // The HS80 MAX.
    with_sidetone(
        0x0A97,
        [
            HC_V2,
            "https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/hs80maxW/hs80maxW.go#L240-L280",
        ],
    ),
    // The Void Wireless v2: its timer cannot be switched off here.
    Visit {
        timer_off: false,
        ..with_sidetone(
            0x2A08,
            [
                HC_V2,
                "https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/voidV2W/voidV2W.go#L246-L290",
            ],
        )
    },
];

/// The visit of a receiver, if it may make one.
#[must_use]
pub fn visit(product: u16) -> Option<&'static Visit> {
    VISITS.iter().find(|v| v.product == product)
}

/// The Virtuoso XT receiver.
pub const PRODUCT: u16 = 0x0a64;

/// The supported properties. `HeadsetControl` 8b4b711, PR #570, verified on an XT receiver.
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

    fn allows_write(self, visit: &Visit, value: u32) -> bool {
        match self {
            Self::Sidetone => value <= 1000 && value.is_multiple_of(10),
            Self::SleepDelay => {
                value >= 60_000
                    && value <= u32::from(visit.timer_max) * 60_000
                    && value.is_multiple_of(60_000)
            }
            Self::SleepEnabled => value == 1 || value == 0 && visit.timer_off,
            Self::Brightness => matches!(value, 0 | 1000),
            Self::Mode => matches!(value, 1 | 2),
        }
    }

    fn is_on(self, visit: &Visit) -> bool {
        match self {
            Self::Sidetone | Self::Brightness => visit.also.contains(&self),
            Self::SleepDelay | Self::SleepEnabled | Self::Mode => true,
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
    /// Read the mode of the receiver itself.
    ReceiverMode,
    /// Set the mode of the receiver itself.
    SetReceiverMode(u32),
}

impl Request {
    const fn opcode(self) -> u8 {
        match self {
            Self::Get(_) | Self::ReceiverMode => 2,
            Self::Set(_, _) | Self::SetReceiverMode(_) => 1,
        }
    }
}

/// Encode only the commands of a visit of this receiver.
///
/// # Errors
/// If the model, the property or the value is outside what its visit allows.
pub fn encode(model: &Model, product: u16, request: Request) -> Result<Frame, Refusal> {
    let visit = visit(product)
        .filter(|_| model.family == Family::CorsairNew && model.products.contains(&product))
        .ok_or(Refusal::NotOnModel(
            "these settings cannot be changed on this headset",
        ))?;
    let (whom, property, value) = match request {
        Request::Get(property) => (9, property, None),
        Request::Set(property, value) => (9, property, Some(value)),
        Request::ReceiverMode => (8, Property::Mode, None),
        Request::SetReceiverMode(value) => (8, Property::Mode, Some(value)),
    };
    if !property.is_on(visit) || whom == 8 && !visit.receiver_too {
        return Err(Refusal::NotOnModel("this setting is not on this headset"));
    }
    let mut bytes = vec![2, whom, request.opcode(), property.id()];
    if let Some(value) = value {
        if !property.allows_write(visit, value) {
            return Err(Refusal::Value(u32::from(property.id())));
        }
        bytes.push(0);
        bytes.extend(value.to_le_bytes());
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
    let [1, from, op, status, a, b, c, d, ..] = bytes else {
        return None;
    };
    // The receiver answers for itself with 0, the headset behind it with 1.
    let asked = match request {
        Request::Get(_) | Request::Set(..) => 1,
        Request::ReceiverMode | Request::SetReceiverMode(_) => 0,
    };
    if *from != asked || *op != request.opcode() {
        return None;
    }
    Some(if bytes.len() != 64 || *status != 0 {
        Reply::Refused
    } else {
        match request {
            Request::Get(_) | Request::ReceiverMode => {
                Reply::Value(u32::from_le_bytes([*a, *b, *c, *d]))
            }
            Request::Set(..) | Request::SetReceiverMode(_) => Reply::Accepted,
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
        let other = MODELS
            .iter()
            .find(|m| m.products.contains(&0x0a40))
            .unwrap();
        let enter = Request::Set(Property::Mode, 2);
        assert_eq!(
            encode(xt, PRODUCT, enter).unwrap().bytes(),
            &[2, 9, 1, 3, 0, 2, 0, 0, 0]
        );
        assert!(encode(other, 0x0a40, enter).is_err());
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

    // Allowed by the owner 2026-12-30, id by id. A new id in the model list makes no visit until it is named here.
    #[test]
    fn exactly_these_ids_may_make_a_visit() {
        const ALLOWED: [u16; 6] = [0x0A64, 0x0A3E, 0x0A6B, 0x2A02, 0x0A97, 0x2A08];
        assert_eq!(VISITS.map(|v| v.product), ALLOWED);
        for model in MODELS {
            for &product in model.products {
                let allowed = model.vendor == 0x1B1C && ALLOWED.contains(&product);
                for request in [
                    Request::Set(Property::Mode, 2),
                    Request::Get(Property::Mode),
                ] {
                    assert_eq!(
                        encode(model, product, request).is_ok(),
                        allowed,
                        "{product:04x}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_model_takes_only_what_two_projects_write_for_it() {
        // Product, sidetone, brightness, timer off, most minutes, the receiver is switched too.
        for (product, sidetone, brightness, off, max, receiver) in [
            (0x0A64, true, true, true, 90_u8, false),
            (0x0A3E, false, false, true, 60, false),
            (0x0A6B, false, false, true, 60, true),
            (0x2A02, true, false, true, 60, true),
            (0x0A97, true, false, true, 60, true),
            (0x2A08, true, false, false, 60, true),
        ] {
            let model = MODELS
                .iter()
                .find(|m| m.products.contains(&product))
                .unwrap();
            let can = |request| encode(model, product, request).is_ok();
            let id = format!("{product:04x}");
            let minutes = |m: u32| Request::Set(Property::SleepDelay, m * 60_000);
            assert_eq!(can(Request::Set(Property::Sidetone, 500)), sidetone, "{id}");
            assert_eq!(can(Request::Get(Property::Sidetone)), sidetone, "{id}");
            assert_eq!(
                can(Request::Set(Property::Brightness, 0)),
                brightness,
                "{id}"
            );
            assert_eq!(can(Request::Set(Property::SleepEnabled, 0)), off, "{id}");
            assert!(can(Request::Set(Property::SleepEnabled, 1)), "{id}");
            assert!(can(minutes(1)) && can(minutes(u32::from(max))), "{id}");
            assert!(!can(minutes(u32::from(max) + 1)), "{id}");
            assert_eq!(can(Request::SetReceiverMode(2)), receiver, "{id}");
            assert_eq!(can(Request::ReceiverMode), receiver, "{id}");
            assert!(!can(Request::SetReceiverMode(3)), "{id}");
        }
    }

    #[test]
    fn each_visit_names_two_projects_at_a_commit() {
        for visit in VISITS {
            let owners = visit.sources.map(|url| {
                let mut parts = url.strip_prefix("https://github.com/").unwrap().split('/');
                let owner = parts.next().unwrap();
                let commit = parts.nth(2).unwrap();
                assert_eq!(commit.len(), 40, "{url}");
                assert!(url.contains("#L"), "{url}");
                owner
            });
            assert_ne!(owners[0], owners[1], "{:04x}", visit.product);
        }
    }

    #[test]
    fn a_receiver_answers_for_itself() {
        let mut report = [0; 64];
        report[..8].copy_from_slice(&[1, 0, 2, 0, 1, 0, 0, 0]);
        assert_eq!(reply(Request::ReceiverMode, &report), Some(Reply::Value(1)));
        assert_eq!(reply(Request::Get(Property::Mode), &report), None);
        report[1] = 1;
        assert_eq!(reply(Request::ReceiverMode, &report), None);
    }
}
