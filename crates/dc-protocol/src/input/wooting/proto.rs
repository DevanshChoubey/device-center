//! The little of protocol buffers that these keyboards need: fields in a row, each kept as it was, too.

/// A field: its number, and what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Field {
    pub(super) number: u32,
    pub(super) value: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Value {
    Number(u64),
    Bytes(Vec<u8>),
}

impl Field {
    pub(super) fn number(number: u32, value: impl Into<u64>) -> Self {
        Self {
            number,
            value: Value::Number(value.into()),
        }
    }

    pub(super) fn bytes(number: u32, value: Vec<u8>) -> Self {
        Self {
            number,
            value: Value::Bytes(value),
        }
    }

    /// The number of field `number`, when this is it.
    pub(super) fn is(&self, number: u32) -> Option<u64> {
        match self.value {
            Value::Number(value) if self.number == number => Some(value),
            Value::Number(_) | Value::Bytes(_) => None,
        }
    }
}

/// The first number in `bytes`, and what follows it. At most ten bytes, as the format allows.
fn varint(bytes: &[u8]) -> Option<(u64, &[u8])> {
    let mut value = 0_u64;
    for (at, byte) in bytes.iter().enumerate().take(10) {
        let shift = u32::try_from(at).ok()?.checked_mul(7)?;
        let part = u64::from(byte & 0x7F);
        value |= part.checked_shl(shift).filter(|v| v >> shift == part)?;
        if byte & 0x80 == 0 {
            return Some((value, bytes.get(at.checked_add(1)?..)?));
        }
    }
    None
}

fn put(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let low = u8::try_from(value & 0x7F).unwrap_or(0);
        value >>= 7;
        if value == 0 {
            return out.push(low);
        }
        out.push(low | 0x80);
    }
}

/// The fields of a message; `None` for bytes that are none, or have fields of a kind these keyboards do not use.
pub(super) fn fields(mut bytes: &[u8]) -> Option<Vec<Field>> {
    let mut all = Vec::new();
    while !bytes.is_empty() {
        let (key, rest) = varint(bytes)?;
        let number = u32::try_from(key >> 3).ok().filter(|n| *n > 0)?;
        let (first, rest) = varint(rest)?;
        let value = match key & 7 {
            0 => {
                bytes = rest;
                Value::Number(first)
            }
            2 => {
                let (content, rest) = rest.split_at_checked(usize::try_from(first).ok()?)?;
                bytes = rest;
                Value::Bytes(content.to_vec())
            }
            _ => return None,
        };
        all.push(Field { number, value });
    }
    Some(all)
}

pub(super) fn message(fields: &[Field]) -> Vec<u8> {
    let mut out = Vec::new();
    for field in fields {
        let key = u64::from(field.number) << 3;
        match &field.value {
            Value::Number(value) => {
                put(&mut out, key);
                put(&mut out, *value);
            }
            Value::Bytes(bytes) => {
                put(&mut out, key | 2);
                put(&mut out, u64::try_from(bytes.len()).unwrap_or(0));
                out.extend(bytes);
            }
        }
    }
    out
}

/// The numbers of every field `number`, whether they stand one by one or packed.
pub(super) fn numbers(fields: &[Field], number: u32) -> Option<Vec<u64>> {
    let mut all = Vec::new();
    for field in fields.iter().filter(|f| f.number == number) {
        match &field.value {
            Value::Number(value) => all.push(*value),
            Value::Bytes(bytes) => {
                let mut rest = bytes.as_slice();
                while !rest.is_empty() {
                    let (value, next) = varint(rest)?;
                    all.push(value);
                    rest = next;
                }
            }
        }
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn a_captured_message_is_read_and_written_the_same() {
        // observed: a Wooting 60HE+ with firmware 2.14.1, eng1n88r/wooting 7d4c6ad0, docs/captures/README.md, "actuation 1.6".
        let base = [
            0x08, 0x99, 0xB3, 0x01, 0x10, 0x01, 0x18, 0x00, 0x20, 0xE6, 0x8C, 0x01, 0x28, 0x00,
            0x30, 0x02, 0x38, 0x01, 0x48, 0x00,
        ];
        let all = fields(&base).unwrap();
        assert_eq!(all[0].is(1), Some(0x5999));
        assert_eq!(all[3].is(4), Some(0x4666));
        assert_eq!(message(&all), base);
    }

    #[test]
    fn what_is_no_message_is_refused() {
        for wrong in [
            &[0x08][..],
            &[0x0A, 0x05, 1],
            // A number of eleven bytes, field 0, and a kind that is not used.
            &[0x08, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 1],
            &[0x00, 0x01],
            &[0x0D, 1, 2, 3, 4],
        ] {
            assert_eq!(fields(wrong), None, "{wrong:02X?}");
        }
    }

    proptest! {
        #[test]
        fn any_bytes_are_read_or_refused(bytes in prop::collection::vec(any::<u8>(), 0..200)) {
            if let Some(all) = fields(&bytes) {
                prop_assert_eq!(fields(&message(&all)), Some(all));
            }
        }

        #[test]
        fn numbers_come_back(value in any::<u64>()) {
            let all = [Field::number(7, value)];
            prop_assert_eq!(fields(&message(&all)).unwrap(), all);
        }
    }
}
