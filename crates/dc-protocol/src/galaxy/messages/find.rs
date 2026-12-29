//! Find my earbuds: which models may be asked to beep.
//!
//! derived-doc, read 2026-12-21, facts only. The start is `FIND_MY_EARBUDS_START` (0xA0), the stop
//! `FIND_MY_EARBUDS_STOP` (0xA1), neither with a payload:
//! - `BudsLink` a7fce99, `galaxyBudsSocket.js:889-899`: 0xA0 for a model without
//!   `fmgRingWhileWearing`, 0xA6 for one with it; 0xA1 for every model.
//! - `GalaxyBudsClient` 9896f5e, `FindMyBudsPageViewModel.cs:39-53`: the same choice, with the
//!   feature from revision 9 on the Buds2 (`Buds2DeviceSpec.cs:31`) and 4 on the Buds2 Pro
//!   (`Buds2ProDeviceSpec.cs:37`), so 0xA0 below them.
//! - Gadgetbridge a0948ee, `GalaxyBudsProtocol.java:68-69`, `:321-324`: 0xA0 and 0xA1 for the Buds,
//!   Buds Live, Buds Pro, Buds2 and Buds2 Pro (its `DeviceType.java:505-509`), never 0xA6.
//! - Budsy (vedatkilic/galaxy-buds-mac) c2b4ebb, `BluetoothManager.swift:849-860`: 0xA0 for every
//!   model while no earbud is worn, 0xA6 while one is.
//!
//! 0xA6 beeps in the ear of someone who wears the earbuds. It is on
//! [`NEVER_SENT_IDS`](crate::galaxy::guard::NEVER_SENT_IDS) for good and has no request.

use super::{MessageError, id};
use crate::galaxy::models::GalaxyModelId;

/// Why a start is refused on the models for which only Budsy shows 0xA0.
pub const FIND_ONLY_WHILE_WORN: &str = "the start command two sources agree on for this model also \
     rings earbuds that are in your ears, so ringing these earbuds is not supported";

/// Why a start is refused on the Buds+: `GalaxyBudsClient`, `BudsLink` and Budsy send 0xA0 to it, but
/// none of them is shown to be independent of the others, and Gadgetbridge does not list the model
/// (rule H2).
pub const FIND_NOT_INDEPENDENT: &str = "the sources for this model's start command may all come \
     from one another, so ringing these earbuds is not supported until a second independent source \
     or a real Buds+ confirms it";

/// The id that starts or stops the beeping on `model`.
///
/// Every model is named, so a new one does not compile until it is looked at here.
pub(super) fn id(model: GalaxyModelId, start: bool) -> Result<u8, MessageError> {
    if !start {
        return Ok(id::FIND_STOP);
    }
    match model {
        GalaxyModelId::Buds
        | GalaxyModelId::BudsLive
        | GalaxyModelId::BudsPro
        | GalaxyModelId::Buds2
        | GalaxyModelId::Buds2Pro => Ok(id::FIND_START),
        GalaxyModelId::BudsPlus => Err(MessageError::Unproven {
            what: "find my earbuds",
            reason: FIND_NOT_INDEPENDENT,
        }),
        GalaxyModelId::BudsFe
        | GalaxyModelId::BudsCore
        | GalaxyModelId::Buds3
        | GalaxyModelId::Buds3Pro
        | GalaxyModelId::Buds3Fe
        | GalaxyModelId::Buds4
        | GalaxyModelId::Buds4Pro
        | GalaxyModelId::T1 => Err(MessageError::Unproven {
            what: "find my earbuds",
            reason: FIND_ONLY_WHILE_WORN,
        }),
    }
}
