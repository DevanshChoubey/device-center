// Facts (the layout of the custom equalizer list) from a private source, cited by key as
// `derived-private: PN-OPPO-368`; no code copied. The same layout is in
// utkarshhxd/realme-buds-control `buds/protocol.py:254-282` (`parse_eq_list`, MIT, e095201) and
// Omega-Destroyer/PairFree `docs/oneplus/PROTOCOL.md:141-142` (GPL-3.0, 46e760b), read 2026-12-17,
// and in BudsLink (https://github.com/maniacx/BudsLink) opoBuds/opoBudsSocket.js
// `_parseCustomEqInfoResponse` :642-654 and `_parseCustomEqInfo` :656-703, commit c7d169b, which
// also trims trailing NUL bytes from a name; this app keeps them as the earbuds sent them.

//! OPPO-family custom equalizer curves: the presets the earbuds keep, as their list (`0x8122`)
//! reports them.
//!
//! The list is a zero status, a count, then per preset `<selected> <min> <max> <id> <name length>
//! <name> <band count>` and per band `<frequency, u16 little-endian> <gain>`; min, max and gain are
//! signed (PN-OPPO-368). The gains are in the earbuds' own steps between the preset's min and max:
//! the sources call them dB, and one warns that a step may not be one dB (`docs/oppo-id-audit.md`),
//! so this app shows the steps and the range the earbuds report, nothing converted.
//!
//! A curve is device state: what the list read on the link says, never a default. The only change is
//! one of a curve already saved ([`change_payload`], `guard::encode_custom_eq`); no curve is added or
//! deleted (`docs/oppo-id-audit.md`, "Custom equalizer").

use std::fmt;

use super::messages::MessageError;

/// One band of a custom curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct CustomBand {
    /// The band's frequency, in Hz.
    pub hz: u16,
    /// The band's gain, in the earbuds' steps.
    pub gain: i8,
}

/// One custom preset the earbuds keep. Its name is the user's own words, so `Debug` prints none.
#[derive(Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct CustomPreset {
    /// The preset's id: the equalizer id the earbuds report while it is selected.
    pub id: u8,
    /// The preset's name, as the earbuds hold it (bytes that are not UTF-8 show as `�`).
    pub name: String,
    /// The earbuds say this preset is the one selected.
    pub selected: bool,
    /// The lowest gain a band may have.
    pub min: i8,
    /// The highest gain a band may have.
    pub max: i8,
    /// The bands, in the earbuds' order.
    pub bands: Vec<CustomBand>,
}

/// No name: it is personal data, as a host's name is (rule D7).
impl fmt::Debug for CustomPreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CustomPreset")
            .field("id", &self.id)
            .field("name", &"<redacted>")
            .field("selected", &self.selected)
            .field("min", &self.min)
            .field("max", &self.max)
            .field("bands", &self.bands)
            .finish()
    }
}

/// The `0x0418` payload that gives `preset` the gains `gains`, everything else as the earbuds
/// reported it. `None` for another count of gains than it has bands, or a name this app cannot send
/// back byte for byte (it was not UTF-8).
#[must_use]
pub fn change_payload(preset: &CustomPreset, gains: &[i8]) -> Option<Vec<u8>> {
    if gains.len() != preset.bands.len() || preset.name.contains(char::REPLACEMENT_CHARACTER) {
        return None;
    }
    let byte = |signed: i8| signed.to_ne_bytes()[0];
    let mut out = vec![
        super::guard::CURVE_CHANGE,
        byte(preset.min),
        byte(preset.max),
        preset.id,
        u8::try_from(preset.name.len()).ok()?,
    ];
    out.extend_from_slice(preset.name.as_bytes());
    out.push(u8::try_from(preset.bands.len()).ok()?);
    for (band, gain) in preset.bands.iter().zip(gains) {
        out.extend_from_slice(&band.hz.to_le_bytes());
        out.push(byte(*gain));
    }
    Some(out)
}

const fn signed(byte: u8) -> i8 {
    i8::from_ne_bytes([byte])
}

/// The presets of a `0x8122` payload after its zero status. The list is exact, as the dual
/// connection list is: a byte after the last preset the count names is an error, never skipped, so
/// the scrubber knows where every name lies (rule D7).
///
/// # Errors
/// [`MessageError::TooShort`] when the list is cut short; [`MessageError::Invalid`] for a selected
/// flag other than 0 or 1, a range whose min is above its max, a gain outside its preset's range,
/// or bytes after the last preset (`raw`: how many).
pub(crate) fn presets(command: u16, bytes: &[u8]) -> Result<Vec<CustomPreset>, MessageError> {
    let short = MessageError::TooShort { command };
    let [count, after_count @ ..] = bytes else {
        return Err(short);
    };
    let mut rest: &[u8] = after_count;
    let mut list = Vec::with_capacity(usize::from(*count));
    for _ in 0..*count {
        let &[selected, min, max, id, name_len, ref after @ ..] = rest else {
            return Err(short);
        };
        let (name, after) = after.split_at_checked(usize::from(name_len)).ok_or(short)?;
        let [band_count, after @ ..] = after else {
            return Err(short);
        };
        let (bands, after) = after
            .split_at_checked(usize::from(*band_count).saturating_mul(3))
            .ok_or(short)?;
        rest = after;
        let (min, max) = (signed(min), signed(max));
        let invalid = |what, raw: u32| MessageError::Invalid { command, what, raw };
        let selected = match selected {
            0x00 => false,
            0x01 => true,
            raw => return Err(invalid("custom equalizer selected flag", u32::from(raw))),
        };
        if min > max {
            return Err(invalid(
                "custom equalizer range",
                u32::from(u16::from_be_bytes([
                    min.to_ne_bytes()[0],
                    max.to_ne_bytes()[0],
                ])),
            ));
        }
        let bands: Vec<CustomBand> = bands
            .as_chunks::<3>()
            .0
            .iter()
            .map(|[lo, hi, gain]| CustomBand {
                hz: u16::from_le_bytes([*lo, *hi]),
                gain: signed(*gain),
            })
            .collect();
        if let Some(band) = bands.iter().find(|b| b.gain < min || b.gain > max) {
            return Err(invalid(
                "custom equalizer gain",
                u32::from(band.gain.to_ne_bytes()[0]),
            ));
        }
        list.push(CustomPreset {
            id,
            name: String::from_utf8_lossy(name).into_owned(),
            selected,
            min,
            max,
            bands,
        });
    }
    if !rest.is_empty() {
        return Err(MessageError::Invalid {
            command,
            what: "custom equalizer list length",
            raw: u32::try_from(rest.len()).unwrap_or(u32::MAX),
        });
    }
    Ok(list)
}

/// Where each preset's name lies in a whole `0x8122` payload (its status included), for the
/// scrubber: `None` unless the status is zero, [`presets`] takes the rest and the last preset ends
/// the payload, so a span is never a guess and no byte lies past them.
pub(crate) fn name_spans(command: u16, payload: &[u8]) -> Option<Vec<std::ops::Range<usize>>> {
    let [0x00, rest @ ..] = payload else {
        return None;
    };
    let count = presets(command, rest).ok()?.len();
    let mut spans = Vec::with_capacity(count);
    // Status and count; then per preset five bytes, the name, the band count and three per band.
    let mut at = 2usize;
    for _ in 0..count {
        let name_len = usize::from(*payload.get(at.checked_add(4)?)?);
        let start = at.checked_add(5)?;
        let end = start.checked_add(name_len)?;
        let bands = usize::from(*payload.get(end)?);
        spans.push(start..end);
        at = end.checked_add(1)?.checked_add(bands.checked_mul(3)?)?;
    }
    (at == payload.len()).then_some(spans)
}

#[cfg(test)]
mod tests;
