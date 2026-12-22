//! The Galaxy Noise Control sub page's view model (Galaxy Task 6): a pure function of the
//! device's snapshot and the writes in flight, no egui. Every text is the approved mock's
//! (`design/mock/index.html`, commit ad7aa27) at the line each item names.

use dc_api::{
    ApiError, ConversationTimeout, DeviceSnapshot, GalaxyReadings, GalaxySetting, Setting,
};
use dc_core::{Freshness, Reading, Timestamp, WriteState};

use super::{
    Cell, Field, WriteLine, can_change_field, cell, cell_enum, field_of, out_of_range,
    unrecognised, write_line,
};
use crate::writes::Writes;

/// The title of the first group (mock :1078).
pub const VOICE_GROUP: &str = "Voice detection";
/// The title of the second group (mock :1081).
pub const EARBUDS_GROUP: &str = "Earbuds";
/// The footnote under the Earbuds group (mock :1081).
pub const FOOTNOTE: &str = "Each setting shows what the earbuds last confirmed. A change shows as pending until they confirm it.";
/// The title of the voice detection switch row (mock :1079).
pub const DETECT_TITLE: &str = "Voice detection";
/// The line under the voice detection switch's title (mock :1079).
pub const DETECT_SUB: &str = "Detect conversations";
/// The title of the wait row (mock :1080).
pub const TIMEOUT_TITLE: &str = "Wait before it ends";
/// The title of the one earbud switch row (mock :1081).
pub const ONE_EARBUD_TITLE: &str = "Noise control with one earbud";
/// The segments of the wait, in the order of [`TIMEOUTS`] (mock :1080).
pub const TIMEOUT_SEGMENTS: [&str; 3] = ["5 s", "10 s", "15 s"];
/// The wait each segment sets, in the order of [`TIMEOUT_SEGMENTS`].
pub const TIMEOUTS: [ConversationTimeout; 3] = [
    ConversationTimeout::Seconds5,
    ConversationTimeout::Seconds10,
    ConversationTimeout::Seconds15,
];

/// A row with a switch, or the reason it has no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchRow {
    /// The title.
    pub title: &'static str,
    /// The line under the title: the reason the reading has no value, else the row's own line.
    pub sub: Option<String>,
    /// What the earbuds last confirmed. `None`: no value, so the row draws "—" and no switch.
    pub state: Option<bool>,
    /// A write of this switch waits for the earbuds.
    pub pending: bool,
    /// The switch can be used (the device can be written and no write waits).
    pub enabled: bool,
    /// When the value went stale (the link dropped), if it did.
    pub stale: Option<Timestamp>,
}

/// The line under a group, and the write "Try again" sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupLine {
    /// The line (mock `gMsg`, :1019-1027).
    pub line: WriteLine,
    /// What "Try again" asks for: the value that was not confirmed.
    pub retry: Option<GalaxySetting>,
    /// Whether "Try again" can be used (the device can be written and no write waits).
    pub retry_enabled: bool,
}

/// The wait before voice detection ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeoutRow {
    /// Why there is no segment control, when the reading has no usable value (mock :1080).
    pub reason: Option<String>,
    /// The segment the earbuds last confirmed. `None` selects nothing.
    pub on: Option<usize>,
    /// The segment whose write waits.
    pub pending: Option<usize>,
    /// The segments can be used.
    pub enabled: bool,
    /// "Wait: Unrecognised value (n). Pick a value to set it." (mock :1080).
    pub note: Option<String>,
    /// When the value went stale, if it did.
    pub stale: Option<Timestamp>,
}

/// The Noise Control page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoisePage {
    /// Voice detection.
    pub detect: SwitchRow,
    /// The wait.
    pub timeout: TimeoutRow,
    /// The line under the Voice detection group.
    pub voice_line: GroupLine,
    /// Noise control with one earbud.
    pub one_earbud: SwitchRow,
    /// The line under the Earbuds group.
    pub earbuds_line: GroupLine,
}

/// What a reading with no value says (the mock's `gnote` and `gOut`, :1005-1011, :938), or `None`
/// for a value.
pub fn reason<T>(c: &Cell<T>) -> Option<String> {
    match c {
        Cell::Value(_) => None,
        Cell::Unrecognised(n) => Some(unrecognised(*n)),
        Cell::OutOfRange(n) => Some(out_of_range(*n)),
        Cell::Missing(text) => Some((*text).to_owned()),
        Cell::Unsupported(text) | Cell::Error(text) => Some(text.clone()),
    }
}

/// When a reading's value went stale.
pub fn stale_of<T>(r: &Reading<T>) -> Option<Timestamp> {
    match r {
        Reading::Value {
            freshness: Freshness::Stale { since },
            ..
        } => Some(*since),
        Reading::Value {
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_) => None,
    }
}

/// Whether a write of the reading waits for the earbuds.
pub fn is_pending<T>(r: &Reading<WriteState<T>>) -> bool {
    match r.value() {
        Some(WriteState::Pending { .. }) => true,
        Some(WriteState::Confirmed(_) | WriteState::NotConfirmed { .. }) | None => false,
    }
}

/// The value of a write the earbuds did not confirm, as the setting that asks for it again.
pub fn not_confirmed<T: Clone>(
    r: &Reading<WriteState<T>>,
    make: impl Fn(T) -> GalaxySetting,
) -> Option<GalaxySetting> {
    match r.value()? {
        WriteState::NotConfirmed { requested, .. } => Some(make(requested.clone())),
        WriteState::Confirmed(_) | WriteState::Pending { .. } => None,
    }
}

/// The row of a switch (mock `gSwitch`, :1033-1036).
pub fn switch_row(
    s: &DeviceSnapshot,
    writes: &Writes,
    (field, r): (Field, &Reading<WriteState<bool>>),
    title: &'static str,
    sub: Option<&'static str>,
) -> SwitchRow {
    let c = cell(r);
    let why = reason(&c);
    SwitchRow {
        title,
        sub: why.or_else(|| sub.map(str::to_owned)),
        state: match c {
            Cell::Value(on) => Some(on),
            Cell::Unrecognised(_)
            | Cell::OutOfRange(_)
            | Cell::Missing(_)
            | Cell::Unsupported(_)
            | Cell::Error(_) => None,
        },
        pending: is_pending(r),
        enabled: can_change_field(s, field, r, writes),
        stale: stale_of(r),
    }
}

/// The refusal of the last request, when it was for one of `fields`.
pub(super) fn refusal<'a>(
    s: &DeviceSnapshot,
    writes: &'a Writes,
    fields: &[Field],
) -> Option<&'a ApiError> {
    let (setting, error) = writes.refusal_of(s.id)?;
    let Setting::Galaxy(galaxy) = setting else {
        return None;
    };
    fields.contains(&field_of(galaxy)).then_some(error)
}

/// The line under a group of `fields`, with the write "Try again" sends (the first of `fields`
/// that was not confirmed, the one the line names). `retry_reading` is that reading's gate.
pub fn group_line(
    s: &DeviceSnapshot,
    g: &GalaxyReadings,
    writes: &Writes,
    fields: &[Field],
    retry: Option<(GalaxySetting, bool)>,
) -> GroupLine {
    let line = write_line(s, g, refusal(s, writes, fields), fields);
    let (retry, retry_enabled) = match retry {
        Some((setting, enabled)) => (Some(setting), enabled),
        None => (None, false),
    };
    GroupLine {
        line,
        retry,
        retry_enabled,
    }
}

fn timeout_row(snap: &DeviceSnapshot, writes: &Writes, galaxy: &GalaxyReadings) -> TimeoutRow {
    let read = &galaxy.conversation_timeout;
    let cell = cell_enum(read, |secs| match secs {
        ConversationTimeout::Unknown(n) => Some(*n),
        ConversationTimeout::Seconds5
        | ConversationTimeout::Seconds10
        | ConversationTimeout::Seconds15 => None,
    });
    let index_of = |want: ConversationTimeout| TIMEOUTS.iter().position(|x| *x == want);
    let pending = match read.value() {
        Some(WriteState::Pending { requested, .. }) => index_of(*requested),
        Some(WriteState::Confirmed(_) | WriteState::NotConfirmed { .. }) | None => None,
    };
    let (reason, on, note) = match &cell {
        Cell::Value(val) => (None, index_of(*val), None),
        // The earbuds sent a wait outside the table: the segments stay, none is on, and a pick
        // sets it (mock :1080).
        Cell::Unrecognised(_) => (
            None,
            None,
            reason(&cell).map(|why| format!("Wait: {why}. Pick a value to set it.")),
        ),
        Cell::OutOfRange(_) | Cell::Missing(_) | Cell::Unsupported(_) | Cell::Error(_) => {
            (reason(&cell), None, None)
        }
    };
    TimeoutRow {
        reason,
        on,
        pending,
        enabled: can_change_field(snap, Field::Tmo, read, writes),
        note,
        stale: stale_of(read),
    }
}

/// The Noise Control page of a Galaxy device, or `None` for a device that is not one.
pub fn page(s: &DeviceSnapshot, writes: &Writes) -> Option<NoisePage> {
    let g = s.galaxy.as_ref()?;
    let retry_voice = not_confirmed(&g.detect_conversations, GalaxySetting::DetectConversations)
        .map(|setting| {
            (
                setting,
                can_change_field(s, Field::Detect, &g.detect_conversations, writes),
            )
        })
        .or_else(|| {
            not_confirmed(&g.conversation_timeout, GalaxySetting::ConversationTimeout).map(
                |setting| {
                    (
                        setting,
                        can_change_field(s, Field::Tmo, &g.conversation_timeout, writes),
                    )
                },
            )
        });
    let retry_earbuds = not_confirmed(&g.one_earbud, GalaxySetting::OneEarbud).map(|setting| {
        (
            setting,
            can_change_field(s, Field::OneBud, &g.one_earbud, writes),
        )
    });
    Some(NoisePage {
        detect: switch_row(
            s,
            writes,
            (Field::Detect, &g.detect_conversations),
            DETECT_TITLE,
            Some(DETECT_SUB),
        ),
        timeout: timeout_row(s, writes, g),
        voice_line: group_line(s, g, writes, &[Field::Detect, Field::Tmo], retry_voice),
        one_earbud: switch_row(
            s,
            writes,
            (Field::OneBud, &g.one_earbud),
            ONE_EARBUD_TITLE,
            None,
        ),
        earbuds_line: group_line(s, g, writes, &[Field::OneBud], retry_earbuds),
    })
}
