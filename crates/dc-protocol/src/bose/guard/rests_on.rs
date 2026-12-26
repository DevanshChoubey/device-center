// Facts from the projects named at the rows, each at a commit; no code taken.

//! What the changes opened since 2026-12-25 rest on: one row for each model and function. The changes open before have their
//! sources at [`super::lists`] and in `docs/bose-id-audit.md`.
//!
//! No published reading of Bose's app says which model has which of these settings with its values, so each row has two
//! separate sources (`docs/engineering-rules.md`, H2).

use crate::bose::models::BoseModelId;
use crate::wire::{Basis, Source};

/// A change a model takes, and what that rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rests {
    /// The model.
    pub model: BoseModelId,
    /// The function that changes it.
    pub function: u16,
    /// The sources.
    pub on: Basis,
}

const fn separate(
    model: BoseModelId,
    function: u16,
    one: &'static str,
    other: &'static str,
) -> Rests {
    const fn source(id: u16, url: &'static str) -> Source {
        Source::Command {
            name: "the change",
            id,
            url,
            date: "2026-12-25",
        }
    }
    Rests {
        model,
        function,
        on: Basis::Separate([source(function, one), source(function, other)]),
    }
}

/// The rows.
#[rustfmt::skip]
pub const RESTS_ON: &[Rests] = &[
    separate(BoseModelId::Qc45, 0x0107, "https://github.com/xinutec/volume/blob/f4b8631bcb8dee485a16ae9ca563b7e526bfa00f/docs/bose-settings.md#L25", "https://github.com/airvzxf/audiovek/blob/e8ec809a8e4c853e94e5791f50b5bc72c8d00100/docs/protocol.md#L564"),
    separate(BoseModelId::Qc45, 0x010A, "https://github.com/xinutec/volume/blob/f4b8631bcb8dee485a16ae9ca563b7e526bfa00f/docs/bose-settings.md#L62", "https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-from-bose-app-13.3.4.md#L142"),
    separate(BoseModelId::QcUltraEarbuds2, 0x0107, "https://github.com/guilleml/BoseMenuBar/blob/1c4dd40a008e9ae13625798845ae40fdb9ac2ca7/docs/protocol.md#L140", "https://github.com/depau/bosectl-android/blob/1ece0cd68e9b35496361ef3b186aa4af0783e7b7/README.md#L39"),
    separate(BoseModelId::QcUltraHeadphones, 0x050F, "https://github.com/airvzxf/audiovek/blob/e8ec809a8e4c853e94e5791f50b5bc72c8d00100/docs/protocol.md#L1750", "https://github.com/narendran-kannan/quietcontrol/blob/0030dd9caf7999a743fd11cf30fbb34710b4cd8b/docs/hardware-notes.md#L178"),
    separate(BoseModelId::QcUltraHeadphones, 0x0104, "https://github.com/airvzxf/audiovek/blob/e8ec809a8e4c853e94e5791f50b5bc72c8d00100/docs/protocol.md#L440", "https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bose-models.md#L307"),
    separate(BoseModelId::Nc700, 0x0104, "https://github.com/airvzxf/audiovek/blob/e8ec809a8e4c853e94e5791f50b5bc72c8d00100/docs/protocol.md#L2160", "https://github.com/xarmaq/airbose/blob/1f557b086467e77b20c5a47dbf1d17281f58e7c5/README.md#L78"),
    separate(BoseModelId::QcHeadphones2, 0x1F03, "https://github.com/airvzxf/audiovek/blob/e8ec809a8e4c853e94e5791f50b5bc72c8d00100/docs/protocol.md#L1860", "https://github.com/aaronsb/bosectl/blob/67386bff61e3810c4af703215a4c2761bc62aaf0/python/pybmap/catalog.py#L52"),
];
