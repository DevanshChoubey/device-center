//! Masking a recorded stream for `dcx record` (rule D7).
//!
//! The answers this app reads are small numbers or the firmware's name, and pass. Every other payload may hold a name, an
//! address or a serial number, so its bytes become `00`; that counts once in [`Scrubbed::masked`]. Bytes outside a frame, and
//! an unfinished frame at the end, become `00` and count once in [`Scrubbed::unmasked`]. In `EarFun`'s own frame the sum is
//! made again and in Motorola's the CRC, so that a masked frame is still one.

use super::frame::{Frame, Piece, beats_crc, take};
use super::{Protocol, guard, jbl, pixel, text};
use crate::pixel::hdlc::crc32;
use crate::sony::scrub::Scrubbed;

fn passes(protocol: Protocol, frame: &Frame) -> bool {
    let firmware = match protocol {
        Protocol::Soundpeats | Protocol::EarfunGaia => 0x0309,
        Protocol::Moondrop => 0x0005,
        // The battery and the settings alone are read; the numbers are small.
        Protocol::BaseusWrapped => {
            let records = super::baseus::records(&frame.payload);
            return !records.is_empty() && records.iter().all(|r| passes(Protocol::Baseus, r));
        }
        Protocol::Motorola | Protocol::Baseus | Protocol::Beats => {
            return guard::name_of(protocol, frame.command).is_some() && frame.payload.len() <= 5;
        }
        Protocol::Earfun => 0x1010,
        // It comes with the batteries, as numbers.
        Protocol::OneMore => 0x004E,
        // The model id: numbers too, whose meaning beyond the first two is not known.
        Protocol::Technics => 0x0000,
        // Three or four numbers, or both earbuds'.
        Protocol::Qcy => 0x0305,
        Protocol::QcyNew => 0xFE30,
        Protocol::QcyItems | Protocol::QcyItemsOld => 0x0007,
        Protocol::Tozo => 0x0001,
        // The device type stands beside the serial numbers, so that whole message is masked.
        Protocol::Pixel2020 | Protocol::PixelA => {
            return guard::name_of(protocol, frame.command).is_some() && pixel::only_numbers(frame);
        }
        Protocol::JblChip
        | Protocol::JblAb155
        | Protocol::JblAb1562
        | Protocol::JblAb158
        | Protocol::TozoAiroha
        | Protocol::SkullcandyRail => {
            let known = |form: &Protocol| guard::name_of(*form, frame.command).is_some();
            return jbl::FORMS.iter().any(known) && jbl::only_numbers(frame);
        }
        // The batteries and switches are a few numbers; the firmware is text, which is a version.
        Protocol::Shokz | Protocol::ShokzMeet2 => {
            let known = guard::name_of(protocol, frame.command).is_some()
                || matches!(frame.command, 0x8003 | 0x8007);
            let version = frame.command == 0x0002
                && text(frame.payload.get(1..).unwrap_or(&[])).is_some_and(|t| is_version(&t));
            return known && (frame.payload.len() <= 5 || version);
        }
        // Only single numbers are read; the others hold its address.
        Protocol::Haylou => {
            return guard::name_of(protocol, frame.command).is_some() && frame.payload.len() <= 1;
        }
    };
    let body = frame.payload.as_slice();
    if frame.command == firmware {
        if protocol == Protocol::Technics {
            return matches!(body, [] | [0, _, 0, ..]) && body.len() <= 7;
        }
        if protocol == Protocol::OneMore {
            return body.is_empty()
                || matches!(body, [0 | 1, rest @ ..] if rest.len() == 9 || rest.len() == 10);
        }
        if matches!(protocol, Protocol::QcyItems | Protocol::QcyItemsOld)
            && text(body).is_some_and(|t| is_version(&t))
        {
            return true;
        }
        if matches!(
            protocol,
            Protocol::Qcy
                | Protocol::QcyNew
                | Protocol::QcyItems
                | Protocol::QcyItemsOld
                | Protocol::Tozo
        ) {
            return body.len() <= 3 || (body.len() == 6 && body.iter().all(|b| *b < 0x80));
        }
        let body = body.strip_prefix(&[0]).unwrap_or(body);
        return body.len() <= 3 || text(body).is_some_and(|t| is_version(&t));
    }
    // Settings and gestures are small numbers; the letters of a name are not, and an address hardly ever is.
    let small = body.len() <= 4 || (body.len() <= 40 && body.iter().all(|b| *b < 0x20));
    guard::name_of(protocol, frame.command).is_some() && small
}

/// Blanks what the messages inside a wrapped Baseus one carry and keeps their numbers and lengths, so that it is still one.
/// Where the lengths do not add up, all is blanked.
fn blank_records(body: &mut [u8]) {
    let Some((head, rest)) = body.split_at_mut_checked(2) else {
        body.fill(0);
        return;
    };
    if matches!(head, [_, 0x1B | 0x4D]) {
        rest.fill(0);
        return;
    }
    let mut rest = rest;
    while let Some((length, tail)) = rest.split_first_mut() {
        let length = usize::from(*length);
        if length > tail.len() {
            tail.fill(0);
            return;
        }
        let (message, next) = tail.split_at_mut(length);
        if let Some(payload) = message.get_mut(1..) {
            payload.fill(0);
        }
        rest = next;
    }
}

/// `1.2.3`, `v1.2`, or `S5_20250605_V0.4.9`.
fn is_version(text: &str) -> bool {
    let numbers = |v: &str| {
        let v = v.strip_prefix(['v', 'V']).unwrap_or(v);
        v.contains('.') && v.chars().all(|c| c.is_ascii_digit() || c == '.')
    };
    match text
        .split_once('_')
        .and_then(|(_, rest)| rest.rsplit_once('_'))
    {
        Some((date, version)) => {
            date.len() == 8 && date.chars().all(|c| c.is_ascii_digit()) && numbers(version)
        }
        None => numbers(text),
    }
}

/// Masks one direction of one link.
#[derive(Debug, Clone)]
pub struct EarbudsScrubber {
    protocol: Protocol,
    pending: Vec<u8>,
}

impl EarbudsScrubber {
    /// A scrubber for one direction of a link.
    #[must_use]
    pub const fn new(protocol: Protocol) -> Self {
        Self {
            protocol,
            pending: Vec::new(),
        }
    }

    /// Takes the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        self.pending.extend_from_slice(bytes);
        let mut out = Scrubbed::default();
        while let Some(piece) = take(self.protocol, &mut self.pending) {
            match piece {
                Piece::Other(other) => {
                    out.bytes
                        .resize(out.bytes.len().saturating_add(other.len()), 0);
                    out.unmasked = out.unmasked.saturating_add(1);
                }
                Piece::Frame {
                    frame,
                    mut raw,
                    payload_at,
                } => {
                    if !passes(self.protocol, &frame) && frame.payload.iter().any(|b| *b != 0) {
                        self.blank(&mut raw, payload_at, frame.payload.len());
                        out.masked = out.masked.saturating_add(1);
                    }
                    out.bytes.extend(raw);
                }
            }
        }
        out
    }

    fn blank(&self, raw: &mut Vec<u8>, at: usize, len: usize) {
        if let Some(short) = pixel::only_the_model(self.protocol, raw) {
            *raw = short;
            return;
        }
        if let Some(payload) = raw.get_mut(at..at.saturating_add(len)) {
            if self.protocol == Protocol::BaseusWrapped {
                blank_records(payload);
            } else {
                payload.fill(0);
            }
        }
        match self.protocol {
            Protocol::Soundpeats
            | Protocol::EarfunGaia
            | Protocol::OneMore
            | Protocol::Moondrop
            | Protocol::Baseus
            | Protocol::Technics
            | Protocol::Haylou
            | Protocol::Qcy
            | Protocol::QcyNew
            | Protocol::QcyItems
            | Protocol::QcyItemsOld => {}
            // The payload that we read is not the one in the frame.
            Protocol::Pixel2020
            | Protocol::PixelA
            | Protocol::JblChip
            | Protocol::JblAb155
            | Protocol::JblAb1562
            | Protocol::JblAb158
            | Protocol::TozoAiroha
            | Protocol::SkullcandyRail => {
                if let Some(rest) = raw.get_mut(at..) {
                    rest.fill(0);
                }
            }
            Protocol::Beats => {
                let crc = beats_crc(raw.get(..at.saturating_add(len)).unwrap_or(&[]));
                if let Some(old) =
                    raw.get_mut(at.saturating_add(len)..at.saturating_add(len).saturating_add(4))
                {
                    old.copy_from_slice(&crc.to_le_bytes());
                }
            }
            Protocol::Shokz | Protocol::ShokzMeet2 => {
                let end = at.saturating_add(len);
                let crc = crate::earbuds::frame::shokz_crc(raw.get(12..end).unwrap_or(&[]));
                if let Some(old) = raw.get_mut(10..12) {
                    old.copy_from_slice(&crc.to_le_bytes());
                }
            }
            Protocol::Tozo => {
                if let Some(sum) = raw.get_mut(at.saturating_add(len)) {
                    *sum = 0;
                }
            }
            Protocol::BaseusWrapped => {
                let end = at.saturating_add(len);
                let crc = crate::earbuds::frame::modbus_crc(raw.get(..end).unwrap_or(&[]));
                if let Some(old) = raw.get_mut(end..end.saturating_add(2)) {
                    old.copy_from_slice(&crc.to_be_bytes());
                }
            }
            Protocol::Motorola => {
                let end = at.saturating_add(len);
                let crc = crc32(raw.get(..end).unwrap_or(&[])).to_le_bytes();
                if let Some(old) = raw.get_mut(end..end.saturating_add(4)) {
                    old.copy_from_slice(&crc);
                }
            }
            Protocol::Earfun => {
                let length = raw.get(3).copied().unwrap_or(0);
                if let Some(sum) = raw.get_mut(at.saturating_add(len)) {
                    *sum = length;
                }
            }
        }
    }

    /// Ends the stream.
    pub fn finish(&mut self) -> Scrubbed {
        let left = std::mem::take(&mut self.pending);
        Scrubbed {
            unmasked: u32::from(!left.is_empty()),
            bytes: vec![0; left.len()],
            ..Scrubbed::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // rule D7; the frames are made up from the layout
    #[test]
    fn known_numbers_pass_and_everything_else_is_zeroed() {
        for (protocol, known) in [
            (
                Protocol::Soundpeats,
                &[0xFF, 4, 0, 2, 0, 0x0A, 0x83, 6, 0, 0x64][..],
            ),
            (Protocol::Earfun, &[0xEF, 0x10, 0x14, 2, 80, 90, 172, 0xFE]),
        ] {
            let out = EarbudsScrubber::new(protocol).push(known);
            assert_eq!(
                (out.bytes.as_slice(), out.masked, out.unmasked),
                (known, 0, 0)
            );
        }
        // the known phones, and a serial number in place of the firmware
        let phones = [&[0xFF, 4, 0, 5, 0, 0x0A, 0x83, 0x52][..], b"Alice"].concat();
        let out = EarbudsScrubber::new(Protocol::Soundpeats).push(&phones);
        assert_eq!(out.bytes, [&phones[..8], &[0; 5]].concat());
        assert_eq!((out.masked, out.unmasked), (1, 0));
        let serial = [&[0xFF, 4, 0, 5, 0, 0x0A, 0x83, 9][..], b"\0A1B2"].concat();
        assert_eq!(
            EarbudsScrubber::new(Protocol::EarfunGaia)
                .push(&serial)
                .masked,
            1
        );
        let list = [0xEF, 0x21, 0x50, 2, 65, 66, 133, 0xFE];
        let out = EarbudsScrubber::new(Protocol::Earfun).push(&list);
        assert_eq!(out.bytes, [0xEF, 0x21, 0x50, 2, 0, 0, 2, 0xFE]);
        assert_eq!(out.masked, 1);
    }

    #[test]
    fn bytes_outside_a_frame_are_zeroed_and_counted() {
        for protocol in [Protocol::Soundpeats, Protocol::Earfun] {
            let mut s = EarbudsScrubber::new(protocol);
            let out = s.push(b"name");
            assert_eq!((out.bytes, out.unmasked), (vec![0; 4], 1));
        }
        let mut s = EarbudsScrubber::new(Protocol::Soundpeats);
        assert_eq!(s.push(&[0xFF, 4, 0]).bytes, Vec::<u8>::new());
        assert_eq!(s.finish().unmasked, 1);
    }
}
