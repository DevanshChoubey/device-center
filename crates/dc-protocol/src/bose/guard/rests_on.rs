// Facts from the projects named at the rows, each at a commit; no code taken.

//! What the changes opened since 2026-12-25 rest on: one row for each model and function. The changes open before have their
//! sources at [`super::lists`] and in `docs/bose-id-audit.md`.
//!
//! Two kinds of rows. Where one model was opened with its own values, two separate sources have them. Where Bose's app writes a
//! setting the same way to every model that answers the question for it, the app is the source, and a valid answer of the
//! device says that this one has it (the coordinator's ruling of 2026-12-28, under the owner's delegation): nothing is offered
//! before that answer, and nobody is known to have tried it on the model.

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

/// A line of the published reading of Bose's app, the table of its settings.
macro_rules! app {
    ($line:literal) => {
        concat!(
            "https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-from-bose-app-13.3.4.md#L",
            $line
        )
    };
}

/// The app writes `function` this way to every model that answers its GET.
const fn official(model: BoseModelId, function: u16) -> Rests {
    let (place, url) = match function {
        0x0103 => ("settings block, function 3, VoicePrompts", app!("135")),
        0x0107 => ("settings block, function 7, RangeControl", app!("139")),
        0x010B => ("settings block, function 11, Sidetone", app!("143")),
        0x0118 => ("settings block, function 24, AutoPlayPause", app!("151")),
        0x011B => ("settings block, function 27, AutoAnswer", app!("153")),
        0x011D => ("settings block, function 29, AutoAwareMode", app!("155")),
        // Fails the test of the rows: no place, no source.
        _ => ("", ""),
    };
    Rests {
        model,
        function,
        on: Basis::Official {
            app: "Bose 13.3.4 for Android",
            place,
            read_in: Source::Command {
                name: "the app's SET_GET packet",
                id: function,
                url,
                date: "2026-12-28",
            },
        },
    }
}

/// The settings that can be changed on a model though no real one was seen to take the change. Words for a sentence.
#[must_use]
pub fn not_tried(model: BoseModelId) -> Vec<&'static str> {
    RESTS_ON
        .iter()
        .filter(|r| r.model == model && matches!(r.on, Basis::Official { .. }))
        .filter_map(|r| match r.function {
            0x0103 => Some("voice prompts"),
            0x0107 => Some("equalizer"),
            0x010B => Some("sidetone"),
            0x0118 => Some("auto pause"),
            0x011B => Some("auto answer"),
            0x011D => Some("auto transparency"),
            _ => None,
        })
        .collect()
}

/// Whether the voice prompts of `model` are changed because the app does it. The app offers their switch only where the
/// device says that the user may use it, so on such a model that is needed, too.
#[must_use]
pub fn prompts_go_by_the_device(model: BoseModelId) -> bool {
    RESTS_ON
        .iter()
        .any(|r| r.model == model && r.function == 0x0103 && matches!(r.on, Basis::Official { .. }))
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
    official(BoseModelId::QcEarbudsIi, 0x0107),
    official(BoseModelId::QcEarbuds, 0x0107),
    official(BoseModelId::SportEarbuds, 0x0107),
    official(BoseModelId::QcHeadphones2, 0x0107),
    official(BoseModelId::QcEarbudsIi, 0x010B),
    official(BoseModelId::QcUltraEarbuds2, 0x010B),
    official(BoseModelId::QcUltraEarbuds, 0x010B),
    official(BoseModelId::QcEarbuds, 0x010B),
    official(BoseModelId::QcHeadphones2, 0x010B),
    official(BoseModelId::QcEarbudsIi, 0x0118),
    official(BoseModelId::QcUltraEarbuds2, 0x0118),
    official(BoseModelId::QcEarbudsIi, 0x011B),
    official(BoseModelId::QcUltraEarbuds2, 0x011B),
    official(BoseModelId::QcEarbudsIi, 0x011D),
    official(BoseModelId::QcEarbudsIi, 0x0103),
    official(BoseModelId::QcUltraEarbuds2, 0x0103),
    official(BoseModelId::QcUltraEarbuds, 0x0103),
    official(BoseModelId::QcEarbuds, 0x0103),
    official(BoseModelId::SportEarbuds, 0x0103),
    official(BoseModelId::UltraOpen, 0x0103),
];
