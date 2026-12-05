// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsProtocol.js
// (the field reader :381-420, the field writers :443-471), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The slice of the protobuf wire format the Maestro RPC uses: varint, length-delimited and
//! fixed32 fields. Unlike upstream, a malformed message is an error, never a partial read.

/// The most bytes a varint may take.
const MAX_VARINT_BYTES: usize = 10;

/// One field value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireValue<'a> {
    /// Wire type 0.
    Varint(u64),
    /// Wire type 2.
    Bytes(&'a [u8]),
    /// Wire type 5, little-endian bytes.
    Fixed32([u8; 4]),
}

/// One field: its number and value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field<'a> {
    /// The field number.
    pub number: u32,
    /// The value.
    pub value: WireValue<'a>,
}

/// Why a message could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProtoError {
    /// The bytes ended inside a field.
    #[error("protobuf message is truncated")]
    Truncated,
    /// A varint took more than ten bytes or overflowed 64 bits.
    #[error("protobuf varint is too long")]
    VarintTooLong,
    /// A wire type this reader does not accept (the group types 3, 4 and the reserved 6, 7).
    #[error("unsupported protobuf wire type {0}")]
    BadWireType(u8),
    /// A field number of zero.
    #[error("protobuf field number is zero")]
    FieldNumberZero,
    /// A field number above 32 bits.
    #[error("protobuf field number is too large")]
    FieldNumberTooLarge,
}

/// Reads one varint; returns the value and the bytes after it.
fn read_varint(bytes: &[u8]) -> Result<(u64, &[u8]), ProtoError> {
    let mut value: u64 = 0;
    for (index, byte) in bytes.iter().enumerate() {
        if index >= MAX_VARINT_BYTES {
            return Err(ProtoError::VarintTooLong);
        }
        let shift = u32::try_from(index).unwrap_or(u32::MAX).saturating_mul(7);
        let part = u64::from(byte & 0x7f);
        // The tenth byte may carry only the top bit of a 64-bit value.
        if shift == 63 && part > 1 {
            return Err(ProtoError::VarintTooLong);
        }
        value |= part << shift;
        if byte & 0x80 == 0 {
            let rest = bytes.get(index.saturating_add(1)..).unwrap_or_default();
            return Ok((value, rest));
        }
    }
    Err(ProtoError::Truncated)
}

/// Reads every field of a message.
///
/// Wire type 1 (fixed64) is read and dropped. Unknown field numbers are returned for the caller
/// to ignore.
///
/// # Errors
/// [`ProtoError`] for the first malformed field; no fields are returned then.
pub fn fields(bytes: &[u8]) -> Result<Vec<Field<'_>>, ProtoError> {
    let mut out = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let (key, after_key) = read_varint(rest)?;
        let number = u32::try_from(key >> 3).map_err(|_| ProtoError::FieldNumberTooLarge)?;
        if number == 0 {
            return Err(ProtoError::FieldNumberZero);
        }
        let wire = u8::try_from(key & 0x07).unwrap_or(7);
        match wire {
            0 => {
                let (value, after) = read_varint(after_key)?;
                out.push(Field {
                    number,
                    value: WireValue::Varint(value),
                });
                rest = after;
            }
            1 => {
                rest = after_key.get(8..).ok_or(ProtoError::Truncated)?;
            }
            2 => {
                let (len, after_len) = read_varint(after_key)?;
                let len = usize::try_from(len).map_err(|_| ProtoError::Truncated)?;
                let value = after_len.get(..len).ok_or(ProtoError::Truncated)?;
                out.push(Field {
                    number,
                    value: WireValue::Bytes(value),
                });
                rest = after_len.get(len..).unwrap_or_default();
            }
            5 => {
                let value: [u8; 4] = after_key
                    .get(..4)
                    .and_then(|b| b.try_into().ok())
                    .ok_or(ProtoError::Truncated)?;
                out.push(Field {
                    number,
                    value: WireValue::Fixed32(value),
                });
                rest = after_key.get(4..).unwrap_or_default();
            }
            other => return Err(ProtoError::BadWireType(other)),
        }
    }
    Ok(out)
}

/// Appends a varint.
pub fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let low = u8::try_from(value & 0x7f).unwrap_or(0);
        value >>= 7;
        if value == 0 {
            out.push(low);
            break;
        }
        out.push(low | 0x80);
    }
}

/// Appends a field key.
fn put_key(out: &mut Vec<u8>, number: u32, wire: u8) {
    write_varint(out, (u64::from(number) << 3) | u64::from(wire));
}

/// Appends a varint field. Like upstream (`value >>> 0`) it carries 32 bits.
pub fn put_varint(out: &mut Vec<u8>, number: u32, value: u32) {
    put_key(out, number, 0);
    write_varint(out, u64::from(value));
}

/// Appends a fixed32 field (little-endian bytes).
pub fn put_fixed32(out: &mut Vec<u8>, number: u32, value: [u8; 4]) {
    put_key(out, number, 5);
    out.extend_from_slice(&value);
}

/// Appends a length-delimited field.
pub fn put_bytes(out: &mut Vec<u8>, number: u32, value: &[u8]) {
    put_key(out, number, 2);
    write_varint(out, u64::try_from(value.len()).unwrap_or(u64::MAX));
    out.extend_from_slice(value);
}

/// The first varint field with this number (a field of another wire type does not count).
#[must_use]
pub fn find_varint(fields: &[Field<'_>], number: u32) -> Option<u64> {
    fields.iter().find_map(|f| match f.value {
        WireValue::Varint(v) if f.number == number => Some(v),
        WireValue::Varint(_) | WireValue::Bytes(_) | WireValue::Fixed32(_) => None,
    })
}

/// The first length-delimited field with this number.
#[must_use]
pub fn find_bytes<'a>(fields: &[Field<'a>], number: u32) -> Option<&'a [u8]> {
    fields.iter().find_map(|f| match f.value {
        WireValue::Bytes(v) if f.number == number => Some(v),
        WireValue::Varint(_) | WireValue::Bytes(_) | WireValue::Fixed32(_) => None,
    })
}

/// The first fixed32 field with this number.
#[must_use]
pub fn find_fixed32(fields: &[Field<'_>], number: u32) -> Option<[u8; 4]> {
    fields.iter().find_map(|f| match f.value {
        WireValue::Fixed32(v) if f.number == number => Some(v),
        WireValue::Varint(_) | WireValue::Bytes(_) | WireValue::Fixed32(_) => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn varint(value: u64) -> Vec<u8> {
        let mut out = Vec::new();
        write_varint(&mut out, value);
        out
    }

    #[test]
    fn varint_vectors() {
        // derived-doc: https://protobuf.dev/programming-guides/encoding/ (read 2026-11-30);
        // matches googleBudsProtocol.js:462-471.
        assert_eq!(varint(0), [0x00]);
        assert_eq!(varint(127), [0x7f]);
        assert_eq!(varint(128), [0x80, 0x01]);
        assert_eq!(varint(300), [0xac, 0x02]);
        assert_eq!(varint(0xffff_ffff), [0xff, 0xff, 0xff, 0xff, 0x0f]);
    }

    #[test]
    fn ten_byte_varint_limit() {
        // derived-doc: protobuf encoding (a varint is at most 10 bytes).
        let mut bytes = vec![0x08];
        bytes.extend([0x80; 10]);
        bytes.push(0x01);
        assert_eq!(fields(&bytes), Err(ProtoError::VarintTooLong));
        let mut max = vec![0x08];
        max.extend([0xff; 9]);
        max.push(0x01);
        assert_eq!(
            fields(&max).map(|f| f.first().map(|x| x.value)),
            Ok(Some(WireValue::Varint(u64::MAX)))
        );
    }

    #[test]
    fn fixed64_is_skipped() {
        // derived-doc: protobuf encoding, wire type 1 is 8 bytes. Upstream stops at it instead
        // (googleBudsProtocol.js:412-414); we skip it.
        let bytes = [0x09, 1, 2, 3, 4, 5, 6, 7, 8, 0x10, 0x05];
        let got = fields(&bytes).expect("parses");
        assert_eq!(
            got,
            vec![Field {
                number: 2,
                value: WireValue::Varint(5)
            }]
        );
    }

    #[test]
    fn group_wire_type_is_an_error() {
        // derived-doc: protobuf encoding (wire type 3 is the deprecated start-group).
        assert_eq!(fields(&[0x0b, 0x00]), Err(ProtoError::BadWireType(3)));
        assert_eq!(fields(&[0x0c]), Err(ProtoError::BadWireType(4)));
    }

    #[test]
    fn truncated_bytes_field_is_truncated() {
        assert_eq!(
            fields(&[0x0a, 0x05, 0x01, 0x02]),
            Err(ProtoError::Truncated)
        );
        assert_eq!(fields(&[0x0d, 0x01, 0x02]), Err(ProtoError::Truncated));
        assert_eq!(fields(&[0x08]), Err(ProtoError::Truncated));
    }

    #[test]
    fn field_number_zero_is_an_error() {
        assert_eq!(fields(&[0x00, 0x01]), Err(ProtoError::FieldNumberZero));
    }

    #[test]
    fn first_field_wins() {
        let got = fields(&[0x08, 0x01, 0x08, 0x02]).expect("parses");
        assert_eq!(find_varint(&got, 1), Some(1));
        assert_eq!(find_varint(&got, 2), None);
        assert_eq!(find_bytes(&got, 1), None);
    }

    #[test]
    fn writers_match_upstream_layout() {
        // derived-upstream: googleBudsProtocol.js:443-460 (key = number << 3 | wire type).
        let mut out = Vec::new();
        put_varint(&mut out, 1, 5);
        put_fixed32(&mut out, 3, [1, 2, 3, 4]);
        put_bytes(&mut out, 5, &[9, 9]);
        assert_eq!(out, [0x08, 0x05, 0x1d, 1, 2, 3, 4, 0x2a, 0x02, 9, 9]);
    }

    proptest! {
        #[test]
        fn varint_round_trips(value in any::<u64>()) {
            let mut bytes = vec![0x08];
            write_varint(&mut bytes, value);
            let got = fields(&bytes).expect("parses");
            prop_assert_eq!(find_varint(&got, 1), Some(value));
        }

        #[test]
        fn fields_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..256)) {
            let _ = fields(&bytes);
        }
    }
}
