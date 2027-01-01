//! Every message number of every family, filled with names, addresses and serial numbers: none of
//! it is kept for a report, whatever the masker of the family makes of it.

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "test helpers outside #[test] functions"
)]

use std::sync::Arc;

use dc_core::DeviceId;
use dc_protocol::galaxy::frame::Framing;
use dc_protocol::model::OPPO_UUID;
use dc_protocol::sony::scrub::ScrubRules;
use dc_transport::LinkProfile;

use super::journal::{Content, Journal, Masker, Pen, Reader};
use super::wire::{Family, plain};
use crate::frames::{FrameDirection, readers};
use dc_protocol::earbuds::Protocol as Earbuds;

const ADDRESS: [u8; 6] = [0x02, 0x00, 0x00, 0x5A, 0xC3, 0x1D];
/// The device's own name, and that of another device paired with this computer.
const KNOWN: [&str; 2] = ["Mias Nord", "Zoë's Höhrer"];
/// What this computer has never heard of: a phone's name, in several scripts, its address, a serial
/// number, a song.
const UNKNOWN: [&str; 6] = [
    "Mias Telefon",
    "Мой телефон",
    "ミアの電話",
    "7C:11:22:AA:BB:CC",
    "RFCT10ABCDEF",
    "Für Elise",
];

fn secrets() -> Vec<Vec<u8>> {
    let mut reversed = ADDRESS;
    reversed.reverse();
    let mut out = vec![ADDRESS.to_vec(), reversed.to_vec()];
    out.extend(KNOWN.iter().chain(&UNKNOWN).map(|s| s.as_bytes().to_vec()));
    let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect();
    out.push(wide("Mias Telefon"));
    out
}

fn rules() -> ScrubRules {
    ScrubRules {
        address: ADDRESS,
        names: KNOWN.iter().map(|n| n.as_bytes().to_vec()).collect(),
    }
}

fn pen(journal: &Arc<Journal>, n: u8) -> Pen {
    let profile = LinkProfile::Rfcomm { service: OPPO_UUID };
    journal.opening(DeviceId::from_bytes([n; 16]), profile)
}

fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |a, b| a.wrapping_add(*b))
}

fn crc_modbus(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0xFFFF, |crc, b| {
        (0..8).fold(crc ^ u16::from(*b), |c, _| {
            if c & 1 == 0 {
                c >> 1
            } else {
                (c >> 1) ^ 0xA001
            }
        })
    })
}

/// The frame of `family` with the number `n` around `payload`, built by hand from the layouts named
/// in each family's `frame.rs`. `None` for a number the family has no room for.
fn frame(family: Family, to_device: bool, n: u16, payload: &[u8]) -> Option<Vec<u8>> {
    let [high, low] = n.to_be_bytes();
    let len = u8::try_from(payload.len()).unwrap();
    let small = n <= 0xFF;
    let with = |head: &[u8]| [head, payload].concat();
    Some(match family {
        Family::Sony => {
            // the high byte says which table, the low one the number; the sub-number leads
            let kind = *[0x0C, 0x0E].get(usize::from(high))?;
            let mut body = vec![kind, 0, 0, 0, 0, len + 1, low];
            body.extend_from_slice(payload);
            body.push(sum(&body));
            let mut out = vec![0x3E];
            for b in body {
                match b {
                    0x3C..=0x3E => out.extend([0x3D, b & 0xEF]),
                    _ => out.push(b),
                }
            }
            out.push(0x3C);
            out
        }
        Family::Galaxy(framing) => {
            let frame = dc_protocol::galaxy::frame::Frame {
                id: u8::try_from(n).ok()?,
                payload: payload.to_vec(),
            };
            dc_protocol::galaxy::frame::encode(framing, &frame).ok()?
        }
        Family::Nothing => {
            let mut out = with(&[0x55, 0x60, 0x01, low, high, len, 0, 1]);
            out.extend(crc_modbus(&out).to_le_bytes());
            out
        }
        Family::Soundcore => {
            let start: [u8; 5] = if to_device {
                [0x08, 0xEE, 0, 0, 0]
            } else {
                [0x09, 0xFF, 0, 0, 1]
            };
            let mut out = with(&[&start[..], &[high, low, len + 10, 0]].concat());
            out.push(sum(&out));
            out
        }
        Family::Bose => with(&[high, low, 3, len]),
        Family::Gfps => with(&[high, low, 0, len]),
        Family::Oppo => with(&[0xAA, len + 7, 0, 0, low, high, 1, len, 0]),
        Family::Cambridge => with(&[0xFF, 3, 0, len, 0x0B, 0x9E, high, low]),
        Family::Sennheiser => with(&[0xFF, 3, 0, len, 0x04, 0x95, high, low]),
        Family::Vivo => with(&[0xFF, 3, 0, len, 0x00, 0x1B, high, low]),
        Family::Earbuds(protocol) => earbuds_frame(protocol, to_device, n, payload)?,
        Family::Xiaomi => {
            let kind = *[0x04, 0x07, 0xC0, 0xC4, 0xC7].get(usize::from(high))?;
            let status: &[u8] = if kind & 0x80 == 0 { &[0] } else { &[] };
            let counted = len + 1 + status.len() as u8;
            let head = [0xFE, 0xDC, 0xBA, kind, low, 0, counted];
            let mut out = with(&[&head[..], status, &[1]].concat());
            out.push(0xEF);
            out
        }
        Family::Airpods => with(&[4, 0, 4, 0, u8::try_from(n).ok()?, 0]),
        Family::Edifier => {
            let start = if to_device { 0xAA } else { 0xBB };
            let mut out = vec![start, 0xEC, u8::try_from(n).ok()?, 0, len];
            out.extend(plain(payload));
            out.push(sum(&out));
            out
        }
        Family::Jbl if small => with(&[0xAA, low, len]),
        Family::Huawei => {
            let mut out = with(&[0x5A, 0, len + 3, 0, high, low]);
            out.extend(dc_protocol::huawei::frame::crc(&out).to_be_bytes());
            out
        }
        Family::Jabra => {
            let kind = *[0x00, 0x40, 0x80, 0xC0].get(usize::from(high))?;
            let ends: [u8; 2] = if to_device { [4, 9] } else { [9, 4] };
            let size = len.checked_add(5).filter(|s| *s < 0x40)?;
            with(&[&ends[..], &[1, kind | size, low]].concat())
        }
        Family::Pixel | Family::Jbl | Family::Unknown => return None,
    })
}

/// [`frame`] of the brands that share one module.
/// As `earbuds::frame` lays it out: an answer has bit 15 in its number and direction 2.
fn shokz_frame(to_device: bool, n: u16, payload: &[u8]) -> Vec<u8> {
    let len = u8::try_from(payload.len()).unwrap();
    let size = u32::from(len);
    let number = u32::from(n) | if to_device { 0 } else { 0x8000 };
    let mut body = Vec::new();
    for field in [1, size + 32, 2, 4, 2, 3, 4, number, 4, size] {
        body.extend(field.to_le_bytes());
    }
    body.extend(payload);
    let mut crc: u16 = 0;
    for byte in &body {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 0 { 0 } else { 0xA001 };
        }
    }
    let mut out = vec![0xA5, 0x5A, len + 44, 0, 1, 0, 0, 0, len + 40, 0];
    out.extend((!crc).to_le_bytes());
    out.extend(body);
    out
}

/// A wrapped Baseus message with `n` as its number. A payload too long for one byte of length is not sent.
fn baseus_wrapped(n: u16, payload: &[u8]) -> Option<Vec<u8>> {
    let n = u8::try_from(n).ok()?;
    let len = u8::try_from(payload.len()).ok()?;
    let head = [
        0x78,
        0x9C,
        0,
        len.checked_add(10)?,
        2,
        1,
        len.checked_add(1)?,
        n,
    ];
    let mut out = [&head[..], payload].concat();
    let mut crc: u16 = 0xFFFF;
    for byte in &out {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xA001
            };
        }
    }
    out.extend(crc.to_be_bytes());
    Some(out)
}

#[expect(clippy::too_many_lines, reason = "one arm for each maker: a table")]
fn earbuds_frame(protocol: Earbuds, to_device: bool, n: u16, payload: &[u8]) -> Option<Vec<u8>> {
    let [high, low] = n.to_be_bytes();
    let len = u8::try_from(payload.len()).unwrap();
    let with = |head: &[u8]| [head, payload].concat();
    Some(match protocol {
        Earbuds::Soundpeats | Earbuds::EarfunGaia => {
            with(&[0xFF, 4, 0, len, 0x00, 0x0A, high, low])
        }
        Earbuds::Moondrop => with(&[0xFF, 4, 0, len, 0x00, 0x1D, high, low]),
        Earbuds::Baseus => with(&[if to_device { 0xBA } else { 0xAA }, u8::try_from(n).ok()?]),
        Earbuds::BaseusWrapped => return baseus_wrapped(n, payload),
        Earbuds::Motorola => {
            let kind = if to_device { 0x80 } else { 0x20 };
            let body = [high, low, kind, 0, len, 0, 0, 0];
            let mut out = with(&[b"HEAD", &[len + 8, 0][..], &body].concat());
            out.extend(dc_protocol::pixel::hdlc::crc32(&out).to_le_bytes());
            out.extend(b"TAIL");
            out
        }
        Earbuds::TozoAiroha
        | Earbuds::SkullcandyRail
        | Earbuds::Technics
        | Earbuds::JblChip
        | Earbuds::JblAb155
        | Earbuds::JblAb1562
        | Earbuds::JblAb158 => with(&[
            5,
            if to_device { 0x5A } else { 0x5B },
            len + 2,
            0,
            low,
            high,
        ]),
        Earbuds::OneMore => {
            let head = [0x01, 0x00, high, low, 0, len, 0, 3];
            let xor = head.iter().fold(0, |x, b| x ^ b);
            with(&[&head[..], &[xor]].concat())
        }
        Earbuds::Shokz | Earbuds::ShokzMeet2 => shokz_frame(to_device, n, payload),
        Earbuds::Haylou => {
            let kind = if to_device { 0xC0 } else { 0x00 };
            let status: &[u8] = if to_device { &[] } else { &[0] };
            let counted = len + 3 + status.len() as u8;
            let head = [0xAA, 0xBB, 0xCC, kind, high, 0, counted];
            let mut out = with(&[&head[..], status, &[7, len + 1, low]].concat());
            out.extend([0xDD, 0xEE, 0xFF]);
            out
        }
        Earbuds::Qcy | Earbuds::QcyNew => {
            let (kind, operation, item) = match high {
                0xFE => (0x00, 0xFF, true),
                0xFF => (0xC0, 0xFF, true),
                0xC1 | 0x03 => (0x00, high, false),
                _ => return None,
            };
            let status: &[u8] = if kind == 0 { &[0] } else { &[] };
            let counted = len + 3 + status.len() as u8;
            let value = if item { [low, len] } else { [len + 1, low] };
            let head = [0xFE, 0xDC, 0xBA, kind, operation, 0, counted];
            let mut out = with(&[&head[..], status, &[7], &value].concat());
            out.push(0xEF);
            out
        }
        Earbuds::QcyItems | Earbuds::QcyItemsOld => match (high, low) {
            (0xFE | 0xFF, _) => with(&[0xFF, len + 2, low, len]),
            // the characteristics of their own
            (0, 0x07 | 0x08 | 0x0D) => with(&[low, len]),
            _ => return None,
        },
        Earbuds::Tozo => {
            let mut out = with(&[high, low, len]);
            out.push(sum(payload));
            out
        }
        Earbuds::Pixel2020 | Earbuds::PixelA if high == 0 => with(&[135, low, 0, len]),
        Earbuds::Pixel2020 | Earbuds::PixelA => return None,
        Earbuds::Beats => beats_frame(to_device, n, payload),
        Earbuds::Earfun => {
            let mut out = with(&[0xEF, high, low, len]);
            out.extend([sum(&out[3..]), 0xFE]);
            out
        }
    })
}

fn beats_frame(to_device: bool, n: u16, payload: &[u8]) -> Vec<u8> {
    let [high, low] = n.to_be_bytes();
    // An answer is odd.
    let low = if to_device { low & !1 } else { low | 1 };
    let len = u8::try_from(payload.len()).unwrap() + 11;
    let mut out = [&[0xFF, 0xB2, len, 0, 1, low, high], payload].concat();
    out.extend(beats_check(&out).to_le_bytes());
    out
}

/// The check of a Beats frame: a CRC-32 with the high bit first.
fn beats_check(bytes: &[u8]) -> u32 {
    let bits = bytes
        .iter()
        .flat_map(|b| (0..8).rev().map(move |i| b >> i & 1));
    !bits.fold(0_u32, |crc, bit| {
        let over = (crc >> 31) ^ u32::from(bit);
        (crc << 1) ^ if over == 1 { 0x04C1_1DB7 } else { 0 }
    })
}

/// The numbers worth trying: all of a family with one byte, and of the others those with a high
/// byte somebody uses.
fn numbers() -> impl Iterator<Item = u16> {
    let high = (0x00..=0x1F).chain(0x40..=0x46).chain(0x70..=0x71);
    let high = high
        .chain(0x80..=0x8F)
        .chain(0xC0..=0xC1)
        .chain(0xE0..=0xE1);
    high.chain(0xF0..=0xF1)
        .chain([0xFF])
        .flat_map(|h: u16| (0..=0xFF).map(move |l| h << 8 | l))
}

/// What is kept of `chunk`, read as a device's.
fn kept<S: Masker>(
    journal: &Arc<Journal>,
    n: u8,
    reader: &mut Reader<S>,
    direction: FrameDirection,
    chunk: &[u8],
) -> Vec<Content> {
    reader.read(direction, chunk);
    let log = journal.take_lines(DeviceId::from_bytes([n; 16]));
    log.into_iter().map(|line| line.content).collect()
}

fn assert_clean(family: Family, what: &str, content: &[Content], secrets: &[Vec<u8>]) {
    for content in content {
        let Content::Shown { bytes, .. } = content else {
            continue;
        };
        let turned = plain(bytes);
        for secret in secrets {
            let hit = [bytes, &turned]
                .iter()
                .any(|b| b.windows(secret.len()).any(|w| w == secret));
            assert!(
                !hit,
                "{family:?}, {what}: {:?} in {bytes:02x?}",
                String::from_utf8_lossy(secret)
            );
        }
    }
}

/// The payloads for one secret: alone, and behind what the head of a list looks like.
fn payloads(secret: &[u8]) -> Vec<Vec<u8>> {
    let len = secret.len() as u8;
    [
        &[][..],
        &[0x00, 0x01],
        &[0x06, 0x01, 0x00, len],
        &[0x01, 0x01, len],
    ]
    .iter()
    .map(|head| [*head, secret, &[0]].concat())
    .collect()
}

#[test]
fn no_message_of_any_family_brings_a_name_an_address_or_a_serial_number() {
    let journal = Arc::<Journal>::default();
    let mut n = 0u8;
    let readers = readers(&rules(), || {
        n += 1;
        pen(&journal, n)
    });
    let secrets = secrets();
    // Each family on a thread of its own: there are some hundred thousand messages.
    std::thread::scope(|scope| {
        for (i, (family, mut reader)) in readers.into_iter().enumerate() {
            let (journal, secrets) = (&journal, &secrets);
            scope.spawn(move || {
                let id = u8::try_from(i + 1).unwrap();
                let mut whole = 0u32;
                for number in numbers() {
                    // One secret and one head for each number, in turn; the numbers a family
                    // reads itself meet them all in the next test.
                    let secret = &secrets[usize::from(number) % secrets.len()];
                    let payloads = payloads(secret);
                    let payload = &payloads[usize::from(number / 7) % payloads.len()];
                    // What the app sends is its own; a part of it is enough.
                    let both = [FrameDirection::FromDevice, FrameDirection::ToDevice];
                    let directions = if number % 8 == 0 { 2 } else { 1 };
                    for direction in both.into_iter().take(directions) {
                        let to_device = direction == FrameDirection::ToDevice;
                        let Some(frame) = frame(family, to_device, number, payload) else {
                            continue;
                        };
                        let content = kept(journal, id, &mut reader, direction, &frame);
                        whole += u32::from(!matches!(content[..], [Content::Unread(_)]));
                        assert_clean(family, &format!("{number:04X}"), &content, secrets);
                    }
                }
                // The frames above are frames to the family's own decoder, or this shows nothing.
                let unread = matches!(family, Family::Pixel | Family::Unknown);
                // Baseus' messages do not say how long they are, so only the eight numbers we read are messages.
                let least = if family == Family::Earbuds(Earbuds::Baseus) {
                    4
                } else {
                    200
                };
                assert!(
                    unread || whole > least,
                    "{family:?}: {whole} whole messages"
                );
            });
        }
    });
}

/// The numbers whose payload some masker lets through, or takes apart as a list.
fn read_numbers(family: Family) -> Vec<u16> {
    match family {
        Family::Sony | Family::Earbuds(Earbuds::Shokz | Earbuds::ShokzMeet2) => {
            (0..=0x01FF).collect()
        }
        Family::Galaxy(_)
        | Family::Airpods
        | Family::Edifier
        | Family::Jbl
        | Family::Earbuds(
            Earbuds::OneMore
            | Earbuds::Baseus
            | Earbuds::BaseusWrapped
            | Earbuds::Pixel2020
            | Earbuds::PixelA,
        ) => (0..=0xFF).collect(),
        Family::Nothing => numbers().filter(|n| n >> 12 >= 4).collect(),
        Family::Soundcore => (0x0000..=0x12FF).collect(),
        Family::Bose => (0..=0x07FF).chain(0x1F00..=0x1FFF).collect(),
        Family::Gfps => (0..=0x08FF).collect(),
        Family::Oppo => (0x8100..=0x8135)
            .chain(0x8200..=0x8205)
            .chain(0x0200..=0x0205)
            .collect(),
        Family::Xiaomi | Family::Earbuds(Earbuds::Motorola) => (0..=0x04FF).collect(),
        Family::Huawei => (0x0100..=0x01FF)
            .chain(0x2B00..=0x2BFF)
            .chain([0x0C01])
            .collect(),
        Family::Jabra => (0..=0x03FF).collect(),
        Family::Cambridge | Family::Sennheiser => numbers().filter(|n| *n < 0x2000).collect(),
        Family::Vivo => numbers().filter(|n| *n >= 0x8000).collect(),
        Family::Earbuds(Earbuds::Soundpeats | Earbuds::EarfunGaia) => (0x8300..=0x83FF).collect(),
        Family::Earbuds(Earbuds::Moondrop) => (0..=0x20FF).collect(),
        Family::Earbuds(Earbuds::Beats) => (0x0100..=0x01FF).chain(0x0400..=0x05FF).collect(),
        Family::Earbuds(Earbuds::Technics | Earbuds::TozoAiroha | Earbuds::SkullcandyRail) => (0
            ..=0xFF)
            .chain(0x0900..=0x0901)
            .chain(0x0CD0..=0x0CDF)
            .collect(),
        Family::Earbuds(
            Earbuds::JblChip | Earbuds::JblAb155 | Earbuds::JblAb1562 | Earbuds::JblAb158,
        ) => (0..=0xFF)
            .chain(0x0900..=0x0901)
            .chain(0x0A00..=0x0A0F)
            .chain(0x0CD0..=0x0CDF)
            .chain(0x0E00..=0x0E1F)
            .chain(0x1C00..=0x1C0F)
            .chain(0x2C80..=0x2C8F)
            .collect(),
        Family::Earbuds(Earbuds::Haylou) => (0x0200..=0x02FF).chain(0x0900..=0x09FF).collect(),
        Family::Earbuds(Earbuds::Qcy | Earbuds::QcyNew) => (0x0300..=0x03FF)
            .chain(0xC100..=0xC1FF)
            .chain(0xFE00..=0xFEFF)
            .collect(),
        Family::Earbuds(Earbuds::QcyItems | Earbuds::QcyItemsOld) => {
            (0..=0xFF).chain(0xFE00..=0xFEFF).collect()
        }
        Family::Earbuds(Earbuds::Tozo) => (0..=0xFF)
            .chain(0x1000..=0x10FF)
            .chain(0x2000..=0x20FF)
            .collect(),
        Family::Earbuds(Earbuds::Earfun) => (0x1000..=0x10FF).chain(0x2000..=0x24FF).collect(),
        Family::Pixel | Family::Unknown => Vec::new(),
    }
}

#[test]
fn the_messages_a_family_reads_meet_every_secret() {
    let journal = Arc::<Journal>::default();
    let mut n = 0u8;
    let readers = readers(&rules(), || {
        n += 1;
        pen(&journal, n)
    });
    let secrets = secrets();
    std::thread::scope(|scope| {
        for (i, (family, mut reader)) in readers.into_iter().enumerate() {
            let (journal, secrets) = (&journal, &secrets);
            scope.spawn(move || {
                let id = u8::try_from(i + 1).unwrap();
                for number in read_numbers(family) {
                    for payload in secrets.iter().flat_map(|s| payloads(s)) {
                        let Some(frame) = frame(family, false, number, &payload) else {
                            continue;
                        };
                        let from = FrameDirection::FromDevice;
                        let content = kept(journal, id, &mut reader, from, &frame);
                        assert_clean(family, &format!("{number:04X}"), &content, secrets);
                    }
                }
            });
        }
    });
}

#[test]
fn stray_and_cut_bytes_are_only_counted() {
    let journal = Arc::<Journal>::default();
    let mut n = 0u8;
    let readers = readers(&rules(), || {
        n += 1;
        pen(&journal, n)
    });
    for (i, (family, mut reader)) in readers.into_iter().enumerate() {
        let id = u8::try_from(i + 1).unwrap();
        for secret in secrets() {
            // Loose text; a whole message with loose text on both sides; the end of one.
            let number = if family == Family::Oppo {
                0x8106
            } else {
                0x0011
            };
            let whole = frame(family, false, number, &[0, 1, 1, 0x50]).unwrap_or_default();
            let cut = whole.get(whole.len() / 2..).unwrap_or_default();
            for chunk in [
                secret.clone(),
                [&secret[..], &whole, &secret].concat(),
                [cut, &secret[..], cut].concat(),
            ] {
                let content = kept(
                    &journal,
                    id,
                    &mut reader,
                    FrameDirection::FromDevice,
                    &chunk,
                );
                assert_clean(family, "loose bytes", &content, &secrets());
            }
        }
        reader.end(FrameDirection::FromDevice);
        let rest = journal.take_lines(DeviceId::from_bytes([id; 16]));
        assert!(rest.iter().all(|l| matches!(l.content, Content::Unread(_))));
    }
    let _ = Framing::Standard;
}
