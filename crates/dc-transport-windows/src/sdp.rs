//! A pure parser for one SDP service record, as the WinRT layer hands it over as raw bytes.
//!
//! A record is one data element sequence of `(Uint16 attribute id, value)` pairs. The parser reads
//! the Device ID attributes and the service class UUIDs; it never touches the OS and never panics
//! on outside bytes. Lengths are checked before every slice, and nesting is bounded.
//!
//! Encoding: derived-doc, Bluetooth Core Specification 5.4, Vol 3 Part B §3.2-3.3 (data element
//! type descriptor: 5-bit type, 3-bit size index; size index 5, 6 and 7 mean an 8, 16 or 32-bit
//! length follows) and §2.5.1 (Base UUID), <https://www.bluetooth.com/specifications/specs/core-specification-5-4/>
//! (read 2026-11-30). Device ID attributes: Device ID Profile 1.3,
//! <https://www.bluetooth.com/specifications/specs/device-id-profile-1-3/> (read 2026-11-30).

use std::collections::BTreeMap;

/// The deepest nesting accepted, counting the record's own sequence as level 1 (rule D5).
const MAX_DEPTH: usize = 8;
/// Data element type of sequences.
const TYPE_SEQ: u8 = 6;
/// Type descriptor of a `Uint16`: type 1, size index 1.
const UINT16_HEADER: u8 = 0x09;
/// Attribute holding the service class ID list.
const ATTR_SERVICE_CLASS_ID_LIST: u16 = 0x0001;
/// Device ID attribute `VendorID`.
const ATTR_VENDOR_ID: u16 = 0x0201;
/// Device ID attribute `ProductID`.
const ATTR_PRODUCT_ID: u16 = 0x0202;
/// Device ID attribute `Version`.
const ATTR_VERSION: u16 = 0x0203;
/// Device ID attribute `VendorIDSource`.
const ATTR_VENDOR_ID_SOURCE: u16 = 0x0205;
/// The Device ID service class (Device ID Profile 1.3).
const DEVICE_ID_CLASS: u16 = 0x1200;
/// The Bluetooth Base UUID (Core 5.4 Vol 3 Part B §2.5.1) with the first four bytes zeroed.
const BASE_UUID_TAIL: [u8; 12] = [
    0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5F, 0x9B, 0x34, 0xFB,
];

/// A device's Device ID (`PnP`) record.
///
/// Same shape as `raw::PnpId` from the transport adapter work; after the two branches merge this
/// definition is replaced by `use crate::raw::PnpId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PnpId {
    /// Vendor-ID source (1 Bluetooth SIG, 2 USB-IF).
    pub source: u16,
    /// Vendor ID.
    pub vendor: u16,
    /// Product ID.
    pub product: u16,
    /// Product version.
    pub version: u16,
}

/// One SDP data element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Element {
    /// The nil element.
    Nil,
    /// An unsigned integer of 8, 16, 32 or 64 bits.
    Uint(u64),
    /// A signed integer of 8, 16, 32 or 64 bits.
    Int(i64),
    /// A UUID, always expanded to 128 bits with the Bluetooth Base UUID.
    Uuid([u8; 16]),
    /// A text string (bytes as sent).
    Text(Vec<u8>),
    /// A boolean.
    Bool(bool),
    /// A data element sequence.
    Seq(Vec<Element>),
    /// A data element alternative.
    Alt(Vec<Element>),
    /// A URL (bytes as sent).
    Url(Vec<u8>),
}

/// Why a record could not be parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SdpError {
    /// The bytes ended before the element they announce.
    #[error("SDP record is truncated")]
    Truncated,
    /// A size index or length that the element type does not allow (128-bit integers included).
    #[error("SDP element has an unsupported size")]
    BadSize,
    /// A type descriptor with an unassigned type (the 5-bit value is kept).
    #[error("SDP element has unknown type {0}")]
    BadType(u8),
    /// Sequences nest deeper than eight levels.
    #[error("SDP record nests too deeply")]
    TooDeep,
    /// The top-level element is not a sequence.
    #[error("SDP record is not a sequence")]
    NotARecord,
    /// An attribute id position holds a well-typed element that is not a `Uint16`.
    #[error("SDP attribute id is not a 16-bit unsigned integer")]
    BadAttributeId,
}

/// A read cursor that answers [`SdpError::Truncated`] on short input.
struct Cursor<'a> {
    rest: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], SdpError> {
        let (head, tail) = self.rest.split_at_checked(n).ok_or(SdpError::Truncated)?;
        self.rest = tail;
        Ok(head)
    }

    fn byte(&mut self) -> Result<u8, SdpError> {
        self.take(1)?.first().copied().ok_or(SdpError::Truncated)
    }

    fn peek(&self) -> Option<u8> {
        self.rest.first().copied()
    }

    fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }
}

/// Big-endian unsigned value of up to eight bytes.
fn be_uint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b))
}

/// Big-endian two's-complement value of 1, 2, 4 or 8 bytes.
fn be_int(bytes: &[u8]) -> Result<i64, SdpError> {
    let wrong = |_| SdpError::BadSize;
    match bytes.len() {
        1 => Ok(i64::from(i8::from_be_bytes(
            bytes.try_into().map_err(wrong)?,
        ))),
        2 => Ok(i64::from(i16::from_be_bytes(
            bytes.try_into().map_err(wrong)?,
        ))),
        4 => Ok(i64::from(i32::from_be_bytes(
            bytes.try_into().map_err(wrong)?,
        ))),
        8 => Ok(i64::from_be_bytes(bytes.try_into().map_err(wrong)?)),
        _ => Err(SdpError::BadSize),
    }
}

/// A 16- or 32-bit UUID widened with the Base UUID, or a 128-bit UUID as is.
fn uuid_from(bytes: &[u8]) -> Result<[u8; 16], SdpError> {
    let mut out = [0u8; 16];
    let head = match bytes.len() {
        2 => out.get_mut(2..4),
        4 => out.get_mut(0..4),
        16 => {
            out.copy_from_slice(bytes);
            return Ok(out);
        }
        _ => return Err(SdpError::BadSize),
    };
    head.ok_or(SdpError::BadSize)?.copy_from_slice(bytes);
    out.get_mut(4..)
        .ok_or(SdpError::BadSize)?
        .copy_from_slice(&BASE_UUID_TAIL);
    Ok(out)
}

/// Payload size for the fixed size indexes 0..=4 (1, 2, 4, 8, 16 bytes).
fn fixed_size(index: u8) -> Option<usize> {
    match index {
        0 => Some(1),
        1 => Some(2),
        2 => Some(4),
        3 => Some(8),
        4 => Some(16),
        _ => None,
    }
}

/// Payload size for the variable types: size index 5, 6, 7 read an 8, 16, 32-bit length.
fn variable_size(index: u8, cur: &mut Cursor<'_>) -> Result<usize, SdpError> {
    let width = match index {
        5 => 1,
        6 => 2,
        7 => 4,
        _ => return Err(SdpError::BadSize),
    };
    usize::try_from(be_uint(cur.take(width)?)).map_err(|_| SdpError::BadSize)
}

/// Decodes one element. `depth` is the level the element sits at (the record's sequence is 1).
fn parse_element(cur: &mut Cursor<'_>, depth: usize) -> Result<Element, SdpError> {
    let header = cur.byte()?;
    let (ty, index) = (header >> 3, header & 0x07);
    match ty {
        0 => {
            if index == 0 {
                Ok(Element::Nil)
            } else {
                Err(SdpError::BadSize)
            }
        }
        1 => {
            let n = fixed_size(index).ok_or(SdpError::BadSize)?;
            if n > 8 {
                return Err(SdpError::BadSize);
            }
            Ok(Element::Uint(be_uint(cur.take(n)?)))
        }
        2 => {
            let n = fixed_size(index).ok_or(SdpError::BadSize)?;
            Ok(Element::Int(be_int(cur.take(n)?)?))
        }
        3 => {
            let n = fixed_size(index).ok_or(SdpError::BadSize)?;
            Ok(Element::Uuid(uuid_from(cur.take(n)?)?))
        }
        4 => {
            let n = variable_size(index, cur)?;
            Ok(Element::Text(cur.take(n)?.to_vec()))
        }
        5 => {
            if index != 0 {
                return Err(SdpError::BadSize);
            }
            Ok(Element::Bool(cur.byte()? != 0))
        }
        6 | 7 => {
            if depth > MAX_DEPTH {
                return Err(SdpError::TooDeep);
            }
            let n = variable_size(index, cur)?;
            let mut inner = Cursor { rest: cur.take(n)? };
            let mut items = Vec::new();
            while !inner.is_empty() {
                items.push(parse_element(&mut inner, depth.saturating_add(1))?);
            }
            Ok(if ty == 6 {
                Element::Seq(items)
            } else {
                Element::Alt(items)
            })
        }
        8 => {
            let n = variable_size(index, cur)?;
            Ok(Element::Url(cur.take(n)?.to_vec()))
        }
        other => Err(SdpError::BadType(other)),
    }
}

/// Parses one SDP record: a sequence of `(Uint16 attribute id, value)` pairs.
///
/// Bytes after the record's sequence are ignored. When an attribute id repeats, the first value
/// is kept.
///
/// # Errors
///
/// A typed [`SdpError`] for short input, bad types or sizes, nesting deeper than eight levels, a
/// top-level element that is not a sequence, or an attribute id that is not a `Uint16`.
pub fn parse_record(bytes: &[u8]) -> Result<BTreeMap<u16, Element>, SdpError> {
    let mut cur = Cursor { rest: bytes };
    // The element is decoded first so that a bad type or size is reported as such.
    let Some(header) = cur.peek() else {
        return Err(SdpError::Truncated);
    };
    if header >> 3 != TYPE_SEQ {
        parse_element(&mut cur, 1)?;
        return Err(SdpError::NotARecord);
    }
    cur.byte()?;
    let len = variable_size(header & 0x07, &mut cur)?;
    let mut body = Cursor {
        rest: cur.take(len)?,
    };
    let mut record = BTreeMap::new();
    while !body.is_empty() {
        // The id's type descriptor is decoded before its role is checked.
        let id_header = body.peek();
        let id = parse_element(&mut body, 2)?;
        let id = match (id, id_header) {
            (Element::Uint(raw), Some(UINT16_HEADER)) => {
                u16::try_from(raw).map_err(|_| SdpError::BadAttributeId)?
            }
            _ => return Err(SdpError::BadAttributeId),
        };
        let value = parse_element(&mut body, 2)?;
        record.entry(id).or_insert(value);
    }
    Ok(record)
}

/// The service class UUIDs (attribute 0x0001), each as 128 bits; empty when absent or not a
/// sequence.
#[must_use]
pub fn service_class_uuids(record: &BTreeMap<u16, Element>) -> Vec<[u8; 16]> {
    match record.get(&ATTR_SERVICE_CLASS_ID_LIST) {
        Some(Element::Seq(items)) => items
            .iter()
            .filter_map(|e| match e {
                Element::Uuid(u) => Some(*u),
                Element::Nil
                | Element::Uint(_)
                | Element::Int(_)
                | Element::Text(_)
                | Element::Bool(_)
                | Element::Seq(_)
                | Element::Alt(_)
                | Element::Url(_) => None,
            })
            .collect(),
        Some(_) | None => Vec::new(),
    }
}

/// A `Uint` attribute that fits 16 bits.
fn uint16(record: &BTreeMap<u16, Element>, id: u16) -> Option<u16> {
    match record.get(&id)? {
        Element::Uint(v) => u16::try_from(*v).ok(),
        Element::Nil
        | Element::Int(_)
        | Element::Uuid(_)
        | Element::Text(_)
        | Element::Bool(_)
        | Element::Seq(_)
        | Element::Alt(_)
        | Element::Url(_) => None,
    }
}

/// The Device ID, only when the record lists the Device ID class (0x1200) and carries all of
/// `VendorID`, `ProductID`, `Version` and `VendorIDSource` as `Uint` values up to 0xFFFF.
#[must_use]
pub fn device_id(record: &BTreeMap<u16, Element>) -> Option<PnpId> {
    let mut base = [0u8; 16];
    let [hi, lo] = DEVICE_ID_CLASS.to_be_bytes();
    base.get_mut(2..4)?.copy_from_slice(&[hi, lo]);
    base.get_mut(4..)?.copy_from_slice(&BASE_UUID_TAIL);
    if !service_class_uuids(record).contains(&base) {
        return None;
    }
    Some(PnpId {
        source: uint16(record, ATTR_VENDOR_ID_SOURCE)?,
        vendor: uint16(record, ATTR_VENDOR_ID)?,
        product: uint16(record, ATTR_PRODUCT_ID)?,
        version: uint16(record, ATTR_VERSION)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // derived-doc for the encoding: Bluetooth Core Specification 5.4, Vol 3 Part B §3.2–3.3 (data element
    // type descriptor: 5-bit type, 3-bit size index; size index 5/6/7 = 8/16/32-bit length follows) and
    // §2.5.1 (Base UUID 00000000-0000-1000-8000-00805F9B34FB), https://www.bluetooth.com/specifications/specs/core-specification-5-4/
    // (read 2026-11-30). Device ID attributes: Device ID Profile 1.3, https://www.bluetooth.com/specifications/specs/device-id-profile-1-3/
    // (read 2026-11-30): service class 0x1200, VendorID 0x0201, ProductID 0x0202, Version 0x0203,
    // VendorIDSource 0x0205. Byte strings below are written from those tables by hand.
    const PNP_RECORD: &[u8] = &[
        0x35, 0x20, // seq, 32 bytes (8 + 4 x 6)
        0x09, 0x00, 0x01, 0x35, 0x03, 0x19, 0x12, 0x00, // 0x0001: seq { uuid16 0x1200 }
        0x09, 0x02, 0x01, 0x09, 0x05, 0x4C, // 0x0201 VendorID 0x054C
        0x09, 0x02, 0x02, 0x09, 0x0D, 0x58, // 0x0202 ProductID 0x0D58
        0x09, 0x02, 0x03, 0x09, 0x0C, 0x00, // 0x0203 Version 0x0C00 (test input)
        0x09, 0x02, 0x05, 0x09, 0x00, 0x01, // 0x0205 VendorIDSource 1 (Bluetooth SIG)
    ];

    /// The Bluetooth Base UUID with `short` in bytes 2..4 (Core 5.4 Vol 3 Part B §2.5.1).
    fn base_uuid(short: u16) -> [u8; 16] {
        let [hi, lo] = short.to_be_bytes();
        [
            0, 0, hi, lo, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5F, 0x9B, 0x34, 0xFB,
        ]
    }

    /// `PNP_RECORD` without its last attribute (0x0205), length byte fixed to 26.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "test helper on a fixed-length constant"
    )]
    fn without_source(record: &[u8]) -> Vec<u8> {
        let mut v = record[..record.len() - 6].to_vec();
        v[1] = 0x1A;
        v
    }

    /// A record whose attribute 0x0001 holds `levels` sequences one inside the other. The record's own
    /// sequence is level 1, so `nested(7)` reaches level 8 (allowed) and `nested(8)` level 9.
    fn nested(levels: usize) -> Vec<u8> {
        let mut v = vec![0x35, 0x00];
        for _ in 1..levels {
            let mut outer = vec![0x35, u8::try_from(v.len()).unwrap()];
            outer.extend(v);
            v = outer;
        }
        let mut body = vec![0x09, 0x00, 0x01];
        body.extend(v);
        let mut record = vec![0x35, u8::try_from(body.len()).unwrap()];
        record.extend(body);
        record
    }

    const SONY_V1: [u8; 16] = [
        0x96, 0xcc, 0x20, 0x3e, 0x50, 0x68, 0x46, 0xad, 0xb3, 0x2d, 0xe3, 0x16, 0xf5, 0xe0, 0x69,
        0xba,
    ];

    #[test]
    fn device_id_record_parses() {
        let r = parse_record(PNP_RECORD).unwrap();
        assert_eq!(
            device_id(&r),
            Some(PnpId {
                source: 1,
                vendor: 0x054C,
                product: 0x0D58,
                version: 0x0C00
            })
        );
        assert_eq!(service_class_uuids(&r), vec![base_uuid(0x1200)]);
    }

    #[test]
    fn device_id_absent_is_none() {
        // the same record without 0x0205: no source, so no modalias (Review Focus 1)
        let r = parse_record(&without_source(PNP_RECORD)).unwrap();
        assert_eq!(device_id(&r), None);
    }

    #[test]
    fn uuid128_service_class_is_kept() {
        // Sony v1 UUID from BudsLink sonyDevice.js (c7d169b); 0x1C = UUID, 128-bit (type 3, size index 4).
        let mut record = vec![0x35, 0x16, 0x09, 0x00, 0x01, 0x35, 0x11, 0x1C];
        record.extend(SONY_V1);
        let r = parse_record(&record).unwrap();
        assert_eq!(service_class_uuids(&r), vec![SONY_V1]);
        assert_eq!(device_id(&r), None);
    }

    #[test]
    fn malformed_records_are_typed_errors() {
        assert_eq!(parse_record(&[]), Err(SdpError::Truncated));
        assert_eq!(parse_record(&[0x35, 0x05, 0x09]), Err(SdpError::Truncated));
        assert_eq!(parse_record(&[0x09, 0x00, 0x01]), Err(SdpError::NotARecord));
        assert!(parse_record(&nested(7)).is_ok());
        assert_eq!(parse_record(&nested(8)), Err(SdpError::TooDeep));
        assert_eq!(
            parse_record(&[0x35, 0x02, 0xF8, 0x00]),
            Err(SdpError::BadType(0x1F))
        );
    }

    // Own additions (derived-doc, Core 5.4 Vol 3 Part B §3.2-3.3, read 2026-11-30).

    #[test]
    fn element_kinds_decode() {
        // 0x0001 -> seq { nil, bool true, int8 -2, uint32 0x01020304, uuid32 0x0000110B,
        //                 text "ab", url "u", alt { uint8 7 } }
        let body: &[u8] = &[
            0x09, 0x00, 0x01, 0x35, 0x1A, 0x00, 0x28, 0x01, 0x10, 0xFE, 0x0A, 0x01, 0x02, 0x03,
            0x04, 0x1A, 0x00, 0x00, 0x11, 0x0B, 0x25, 0x02, b'a', b'b', 0x45, 0x01, b'u', 0x3D,
            0x02, 0x08, 0x07,
        ];
        let mut record = vec![0x35, u8::try_from(body.len()).unwrap()];
        record.extend(body);
        let r = parse_record(&record).unwrap();
        assert_eq!(
            r.get(&1),
            Some(&Element::Seq(vec![
                Element::Nil,
                Element::Bool(true),
                Element::Int(-2),
                Element::Uint(0x0102_0304),
                Element::Uuid(base_uuid(0x110B)),
                Element::Text(b"ab".to_vec()),
                Element::Url(b"u".to_vec()),
                Element::Alt(vec![Element::Uint(7)]),
            ]))
        );
    }

    #[test]
    fn uuid32_expands_with_base() {
        let record = [
            0x35, 0x0A, 0x09, 0x00, 0x01, 0x35, 0x05, 0x1A, 0x00, 0x00, 0x11, 0x0B,
        ];
        let r = parse_record(&record).unwrap();
        assert_eq!(service_class_uuids(&r), vec![base_uuid(0x110B)]);
    }

    #[test]
    fn size_and_role_errors() {
        // uint128 (type 1, size index 4) is refused
        let mut uint128 = vec![0x35, 0x14, 0x09, 0x00, 0x01, 0x0C];
        uint128.extend([0u8; 16]);
        assert_eq!(parse_record(&uint128), Err(SdpError::BadSize));
        // text with a fixed size index
        assert_eq!(
            parse_record(&[0x35, 0x05, 0x09, 0x00, 0x01, 0x20, 0x00]),
            Err(SdpError::BadSize)
        );
        // a uint8 attribute id is well typed but not a Uint16
        assert_eq!(
            parse_record(&[0x35, 0x04, 0x08, 0x01, 0x08, 0x02]),
            Err(SdpError::BadAttributeId)
        );
        // a bad type in the id position is BadType, not BadAttributeId
        assert_eq!(
            parse_record(&[0x35, 0x02, 0xF8, 0x00]),
            Err(SdpError::BadType(0x1F))
        );
        // an id with no value
        assert_eq!(
            parse_record(&[0x35, 0x03, 0x09, 0x00, 0x01]),
            Err(SdpError::Truncated)
        );
        // a child longer than its parent
        assert_eq!(
            parse_record(&[0x35, 0x06, 0x09, 0x00, 0x01, 0x35, 0x09, 0x00]),
            Err(SdpError::Truncated)
        );
    }

    #[test]
    fn device_id_needs_uint_values_in_range() {
        // VendorID 0x10000 as uint32 is out of range
        let mut r = parse_record(PNP_RECORD).unwrap();
        r.insert(0x0201, Element::Uint(0x1_0000));
        assert_eq!(device_id(&r), None);
        // and without the 0x1200 class there is no Device ID
        let mut r = parse_record(PNP_RECORD).unwrap();
        r.insert(1, Element::Seq(vec![Element::Uuid(base_uuid(0x110B))]));
        assert_eq!(device_id(&r), None);
    }

    proptest! {
        #[test]
        fn never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let _ = parse_record(&bytes);
        }
    }
}
