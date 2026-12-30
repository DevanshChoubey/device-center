//! Temporary pictures on two wired keyboards. No profile writes, polling, or claims about the current image.
//!
//! Facts read 2026-12-29 from `SteelSeries` GG's device specifications as published by `Ven0m0/steelseriesgg-rs`
//! 15572915, docs/development/gg-keyboard-apis.md. Its `src/devices/hid_reports.rs` L1615-L1742 gives the
//! report sizes and padding. The `GameSense` feature size follows the real 1640 descriptor and hardware tests,
//! not the legacy base's generic size. No command here changes a stored profile.

use super::{Channel, Frame, Model, Proof, Purpose, REPORT, Sent, analog, apex, packet};

macro_rules! gg {
    ($at:literal) => {
        concat!("https://github.com/Ven0m0/steelseriesgg-rs/blob/155729155b6bc5f9aabb0b5bbb3cad74a343d38d/", $at)
    };
}

const fn sent(
    command: u16,
    name: &'static str,
    official: &'static str,
    tried: &'static str,
) -> Sent {
    Sent {
        command,
        name,
        purpose: Purpose::Unread,
        proofs: [
            Proof {
                url: official,
                real: false,
            },
            Proof {
                url: tried,
                real: true,
            },
        ],
    }
}

// The USB reports are unnumbered. The TKL's opcode has a second byte. The other two commands use the
// keyboard's separate list numbers: 69 is also a mouse sleep timer through a receiver.
const TKL_TRIED: &str = gg!(".claude/rules/experimental-protocol.md?plain=1#L59");
const GEN_3_TRIED: &str = gg!(".claude/rules/experimental-protocol.md?plain=1#L61");
pub(super) const TKL_IMAGE: Sent = sent(
    0x1F81,
    "temporary screen picture, Apex Pro TKL (2023)",
    gg!("docs/development/gg-keyboard-apis.md?plain=1#L98-L112"),
    TKL_TRIED,
);
pub(super) const TKL_RELEASE: Sent = sent(
    0x1F82,
    "return the screen to the Apex Pro TKL (2023)",
    gg!("docs/development/gg-keyboard-apis.md?plain=1#L98-L113"),
    TKL_TRIED,
);
pub(super) const GEN_3_IMAGE: Sent = sent(
    analog::listed(0x61),
    "temporary screen picture, Apex Pro Gen 3",
    gg!("docs/development/gg-keyboard-apis.md?plain=1#L161-L200"),
    GEN_3_TRIED,
);
pub(super) const GEN_3_RELEASE: Sent = sent(
    analog::listed(0x69),
    "return the screen to the Apex Pro Gen 3",
    gg!("docs/development/gg-keyboard-apis.md?plain=1#L182-L200"),
    GEN_3_TRIED,
);

// Keep the listed identity and ordinary channel together with the stricter one for pictures.
struct Keyboard {
    normal: &'static Model,
    screen: Model,
}

const fn keyboard(product: u16, feature: usize) -> Option<Keyboard> {
    let mut remaining = super::MODELS;
    while let [normal, rest @ ..] = remaining {
        if normal.product == product {
            return Some(Keyboard {
                normal,
                screen: Model {
                    channel: Channel::Both {
                        feature,
                        output: REPORT,
                    },
                    ..*normal
                },
            });
        }
        remaining = rest;
    }
    None
}

fn channels(model: &Model) -> Option<&'static Keyboard> {
    static TKL: Option<Keyboard> = keyboard(apex::PRODUCT, apex::LENGTH);
    // milescoviello/apex-oled 192b519abf97b0a0e846acd7d380d5d85b025aa3 README.md L21-L57:
    // interface 1, feature count 0x0282 (642), no report number, 5 pages of 128 columns.
    static GEN_3: Option<Keyboard> = keyboard(0x1640, 642);
    match (model.vendor, model.product) {
        (0x1038, apex::PRODUCT) => TKL.as_ref(),
        (0x1038, 0x1640) => GEN_3.as_ref(),
        _ => None,
    }
}

/// The additional descriptor requirements for an operation on the screen alone. Keys keep their own channel.
#[must_use]
pub fn screen_model(model: &Model) -> Option<&'static Model> {
    let pair = channels(model)?;
    (model == pair.normal).then_some(&pair.screen)
}

/// Whether the model has a supported screen. The opened device's firmware is checked separately.
#[must_use]
pub fn has_screen(model: &Model) -> bool {
    screen_model(model).is_some()
}

/// Whether this model and USB version take temporary pictures.
///
/// # Errors
/// A reason to show when this device cannot be told.
pub fn can_show(model: &Model, firmware: Option<u16>) -> Result<(), &'static str> {
    if !has_screen(model) {
        return Err("sending pictures to this keyboard is not supported");
    }
    // GEN_3_TRIED covers 4.16.8. USB exposes only 0416, as in analog.rs. The gate is independent
    // of support for key settings or lighting on future firmware.
    if model.product == 0x1640 && firmware != Some(0x0416) {
        return Err(
            "sending pictures to this keyboard requires USB device version 0416 (tested on firmware 4.16.8)",
        );
    }
    Ok(())
}

/// One request to show a 128 by 40 monochrome picture (16 bytes per row, left pixel in bit seven), or
/// to hand the screen back to the keyboard (`None`). No reply is expected. Neither changes a stored picture.
#[must_use]
pub fn screen(model: &Model, firmware: Option<u16>, picture: Option<&[u8; 640]>) -> Option<Frame> {
    can_show(model, firmware).ok()?;
    let bytes = match (model.product, picture) {
        (apex::PRODUCT, Some(rows)) => [&[0x1F, 0x81][..], rows, &[0, 0]].concat(),
        (apex::PRODUCT, None) => packet(&[0x1F, 0x82]),
        (0x1640, Some(rows)) => [&[0x61][..], &columns(rows), &[0]].concat(),
        (0x1640, None) => packet(&[0x69]),
        _ => return None,
    };
    Frame::screen(model, firmware, bytes).ok()
}

fn columns(rows: &[u8; 640]) -> [u8; 640] {
    let mut pages = [0; 640];
    // Each eight-row page becomes 128 bytes, one column per byte with the top row in bit zero.
    for (source, page) in rows
        .as_chunks::<128>()
        .0
        .iter()
        .zip(pages.as_chunks_mut::<128>().0)
    {
        for (row, bit) in source.as_chunks::<16>().0.iter().zip(0..8) {
            let pixels = row
                .iter()
                .flat_map(|byte| (0..8).rev().map(move |shift| (byte >> shift) & 1));
            for (column, pixel) in page.iter_mut().zip(pixels) {
                *column |= pixel << bit;
            }
        }
    }
    pages
}

/// Exact model, header, payload length, padding and type. Return both the list number and the wire opcode.
pub(in crate::input) fn command_of(
    model: &Model,
    firmware: Option<u16>,
    bytes: &[u8],
) -> Option<(u16, u16)> {
    can_show(model, firmware).ok()?;
    screen_model(model)?.channel.kind_of(bytes)?;
    match (model.product, bytes) {
        (apex::PRODUCT, [0x1F, 0x81, data @ .., 0, 0]) if data.len() == 640 => {
            Some((TKL_IMAGE.command, 0x1F))
        }
        (apex::PRODUCT, [0, 0x1F, 0x82, pad @ ..])
            if bytes.len() == REPORT + 1 && pad.iter().all(|b| *b == 0) =>
        {
            Some((TKL_RELEASE.command, 0x1F))
        }
        (0x1640, [0x61, data @ .., 0]) if data.len() == 640 => Some((GEN_3_IMAGE.command, 0x61)),
        (0x1640, [0, 0x69, pad @ ..])
            if bytes.len() == REPORT + 1 && pad.iter().all(|b| *b == 0) =>
        {
            Some((GEN_3_RELEASE.command, 0x69))
        }
        _ => None,
    }
}

/// Whether this link was opened for a temporary picture alone. The screen never requires a read.
#[must_use]
pub fn is_screen_link(link: &Model) -> bool {
    channels(link).is_some_and(|pair| link == &pair.screen)
}

/// A screen link only sends a screen frame for that model and firmware. Other links never send one.
#[must_use]
pub fn fits_screen_link(link: &Model, firmware: Option<u16>, frame: &Frame) -> bool {
    let picture = [TKL_IMAGE, TKL_RELEASE, GEN_3_IMAGE, GEN_3_RELEASE].contains(frame.command());
    let Some(pair) = channels(link) else {
        return !picture;
    };
    if link != &pair.screen {
        // The mouse sleep timer and the Gen 3 release can be byte-for-byte identical.
        let timer = link.product == 0x1640 && frame.bytes().starts_with(&[0, 0x69]);
        return !picture && !timer;
    }
    picture
        && command_of(pair.normal, firmware, frame.bytes())
            .is_some_and(|(id, _)| frame.command().command == id)
}

#[cfg(test)]
mod tests;
