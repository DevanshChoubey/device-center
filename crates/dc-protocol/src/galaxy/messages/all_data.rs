// derived-doc: timschneeb/GalaxyBudsClient, `GalaxyBudsClient/Message/Decoder/DebugGetAllDataDecoder.cs`
// (`VersionDataToString` and the tables `_swYear`, `_swMonth`, `_swRelVer`) and
// `GalaxyBudsClient/Model/Constants.cs` (`Models`, `BuildPrefix`), commit
// 591e7243a676065677c948d85ba343ebeaeeb2a6, read 2026-12-09. GPL-3.0.

//! The firmware version in the reply to `DEBUG_GET_ALL_DATA` (0x26).
//!
//! Only the branch for the Buds+ to the Buds Core is ported: byte 0 is the message version, byte 1
//! the hardware revision, and bytes 2 to 4 the software version. Byte 2 bit 0 picks the variant
//! (`E` or `U`), byte 3 holds the year (high nibble) and month (low nibble) as table indexes, and
//! byte 4 the release. The rest of the string (`XX`, `0A` and the model's build prefix) is written
//! by `GalaxyBudsClient`, not sent by the earbuds. The first Buds use another layout and the Buds3
//! and later an ASCII string; neither is ported. Not checked against a capture yet.
//!
//! The payload goes on with the touch firmware, both earbuds' Bluetooth addresses and sensor
//! readings; only the three version bytes are read, and nothing else is kept.

use super::super::models::GalaxyModelId;
use super::MessageError;

const YEARS: &[u8; 12] = b"OPQRSTUVWXYZ";
const MONTHS: &[u8; 12] = b"ABCDEFGHIJKL";
const RELEASES: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// The id of the message, in both directions.
pub(super) const ALL_DATA: u8 = 0x26;

/// The build prefix of a model whose reply is decoded (`BuildPrefix`), `None` for the others.
pub(super) fn build_prefix(model: GalaxyModelId) -> Option<&'static str> {
    match model {
        GalaxyModelId::BudsPlus => Some("R175"),
        GalaxyModelId::BudsLive => Some("R180"),
        GalaxyModelId::BudsPro => Some("R190"),
        GalaxyModelId::Buds2 => Some("R177"),
        GalaxyModelId::Buds2Pro => Some("R510"),
        GalaxyModelId::BudsFe => Some("R400N"),
        GalaxyModelId::BudsCore => Some("R410"),
        GalaxyModelId::Buds
        | GalaxyModelId::Buds3
        | GalaxyModelId::Buds3Pro
        | GalaxyModelId::Buds3Fe
        | GalaxyModelId::Buds4
        | GalaxyModelId::Buds4Pro
        | GalaxyModelId::T1 => None,
    }
}

/// The payload of the request: empty, for a model whose reply is decoded.
///
/// # Errors
/// [`MessageError::NotPorted`] for a model whose reply is not decoded: it is not asked.
pub(super) fn request(model: GalaxyModelId) -> Result<Vec<u8>, MessageError> {
    match build_prefix(model) {
        Some(_) => Ok(Vec::new()),
        None => Err(MessageError::NotPorted {
            what: "firmware version reply of this model",
        }),
    }
}

fn pick(table: &[u8], what: &'static str, raw: u8) -> Result<char, MessageError> {
    table
        .get(usize::from(raw))
        .map(|&b| char::from(b))
        .ok_or(MessageError::OutOfRange { what, raw })
}

/// The firmware version written as `GalaxyBudsClient` writes it, from a reply of a model with a
/// build `prefix`.
///
/// # Errors
/// [`MessageError::TooShort`] when the payload ends before byte 4; [`MessageError::OutOfRange`]
/// for a year, month or release past its table.
pub(super) fn version(prefix: &str, payload: &[u8]) -> Result<String, MessageError> {
    let Some(&[variant, date, release]) =
        payload.get(2..5).and_then(|b| <&[u8; 3]>::try_from(b).ok())
    else {
        return Err(MessageError::TooShort {
            id: ALL_DATA,
            len: payload.len(),
        });
    };
    let variant = if variant & 1 == 0 { 'E' } else { 'U' };
    let year = pick(YEARS, "firmware year", date >> 4)?;
    let month = pick(MONTHS, "firmware month", date & 0x0F)?;
    let release = pick(RELEASES, "firmware release", release)?;
    Ok(format!("{prefix}XX{variant}0A{year}{month}{release}"))
}
