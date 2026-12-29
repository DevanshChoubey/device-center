// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonySocketV1.js, sonySocketV2.js, sonySocketBase.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Sony session (protocol v1, and v2 through the same code): init exchange, ACKs, reads,
//! confirmed writes, stale on drop. What differs per protocol goes through [`Protocol`]; see the
//! v2 notes at the end.
//!
//! Behaviour ported from upstream:
//! - Our commands carry seq 0, 1, 0, ... from 0 per link; the seq toggles on every command we
//!   send, including a re-asked read, and never on our ACKs (`_encodeSonyMessage`).
//! - Every incoming command-1 or command-2 frame is acknowledged with seq `1 - seq` and an empty payload
//!   before it is handled (`_parseData`, `_encodeAck`). Any ACK frame from the device counts as
//!   the ACK of the request in flight; its seq is not checked (`_parseData`).
//! - One request in flight: after sending, wait up to 300 ms for an ACK, then send the next
//!   (`_sendAndWaitAck`). A missing ACK is logged and is not a reason to resend.
//! - Init (`sendInit`, `_requestDeviceInfoSupportFunctions`, `_getCurrentState`): protocol info
//!   (wait 5 s for the reply, ask up to 3 times), firmware, support functions (5 s, 3 times),
//!   then battery per part kind, equalizer and noise control as the model table lists them.
//!   Upstream (`_getCurrentState`) goes on to read, in this order, voice notifications (before
//!   the equalizer), DSEE, pause when taken off, speak-to-chat and its configuration. It never
//!   reads the paired hosts at init, and in practice never reads auto power off either: that GET
//!   sits behind `this._automaticPowerOffWhenTakenOffSupported` (`sonySocketV1.js:1015`), a field
//!   `SonySocketV1` never assigns (it assigns `_automaticPowerOffWhenTakenOff` at `:61`;
//!   `sonyDevice.js:159` assigns the `Supported` name on a different object). A probable upstream
//!   bug. See the deviations below.
//!
//! Our deviations (rule A5 and friends), not upstream:
//! - Silence check (our addition; see `watchdog`): 60 s with no frame while idle sends one status
//!   request, and no frame within 5 s of it marks the snapshot `Silence::Silent`. Any frame clears
//!   it.
//! - After the state above, init reads voice notifications, DSEE, pause when taken off, auto
//!   power off, speak-to-chat, its configuration and the paired hosts, in that order and only
//!   those the model has. This differs from upstream in three ways: voice notifications come
//!   after the equalizer and noise control (upstream reads them before the equalizer); auto
//!   power off (`F6 04`) is read on every model that has it, where upstream v1 never reads it at
//!   init because of the field-name mismatch above; and the paired hosts are read at init
//!   (upstream does not). A refresh reads them again, with the state.
//! - Reads other than protocol info and support functions are asked once; a reading still
//!   unanswered 5 s after the last request becomes `Error(NoReply)` (upstream re-queues them).
//! - A write is sent once and never re-sent. It is confirmed by a read-back: after the SET's ACK
//!   window we always send the matching GET and wait 5 s for a reply or notification that arrives
//!   after it; a report received before the device sent its ACK of the SET does not decide the write.
//!   Upstream sets and forgets.
//! - Write ordering (rule A5): before a write is built, every chunk already received is handled;
//!   the SET is then built from the readings and sent with nothing handled in between. Owed
//!   replies never hold or refuse a write. The protocol has no request identity, so the write
//!   counts the GETs of its setting owed before its own; each reply pays off one, oldest first,
//!   never several, and an expired GET stays owed. Only the reply to the write's own read-back
//!   GET, the first after every older one is paid, decides it; earlier replies and notifications
//!   are held, not applied to that reading. A write not decided in its window ends
//!   `NotConfirmed`, and its read-back stays owed for 5 s more when an older reply was paid. An
//!   owed GET is forgotten 30 s after its window closed; when one is paid, the entry behind it
//!   takes the earlier forget time (the debt clock does not roll forward under polling). A
//!   garbled notification never counts as a reply. The read-back GET is asked, and waited for,
//!   only after the first ACK that follows the SET (a device slow to ACK is still answering an
//!   older request); without that ACK within 5 s the write ends `NotConfirmed`. An entry
//!   forgotten before its natural time (expiry + 30 s), by the hand-over or by the early
//!   forgetting of a write's own read-back, leaves a ghost of that setting until then (Amendment
//!   3b): while one is live no reply confirms a write of it (the write ends `NotConfirmed`), as a
//!   forgotten read's late reply, which may arrive in order after the read-back GET, cannot be
//!   told from the write's own. Quarantined replies still pay off their entries (Ruling 3b-c).
//!   Residual: one dropped reply costs spurious `NotConfirmed` for writes for up to about 80 s
//!   after the drop (the heal bound the code gives; two drops are accepted at the same bound); a
//!   notification the device sent after the read-back GET but before it handled our SET is not
//!   told apart; owed counts start at 0 on every link. A write that ends unanswered after a reply
//!   was quarantined for it leaves a short ghost until its window end + 5 s (Ruling 3b-d), so
//!   its own slightly late reply cannot confirm the next write. Short ghosts never chain: a write
//!   held only by another write's short ghost ends `NotConfirmed` and leaves none (Ruling 3b-e).
//!   Residual (Ruling 3b-d): a write's own reply arriving later than its short ghost, behind a late
//!   ghost reply (two late replies in a row), is not told apart; and a run where every reply is one
//!   write slot late is indistinguishable from the honest run: after a single late ghost reply,
//!   back-to-back writes whose replies each come one slot late are each decided by the previous
//!   write's reply.
//! - Out-of-range values become typed errors on that reading; nothing is clamped (rule A1).
//! - When the session starts, readings that said another app holds the control channel go back
//!   to "not read on this link yet" (rule A1): this session holds the channel now.
//! - A bud or the case reporting level 0 becomes `Error(NotReported)` for that part (rules A1,
//!   A2). Upstream skips a bud at 0, keeping its old level, and shows a case at 0 as 0%.
//!
//! Protocol v2 (`sonySocketV2.js`), as upstream:
//! - Init (`sendInit` :1493-1497, `_requestDeviceInfoSupportFunctions` :1479-1485,
//!   `_requestDeviceInfoSupportFunctionsV2` :1487-1491): protocol info, firmware, the T1 support
//!   list, then the T2 list (Command 2), each list asked up to three times 5 s apart; init fails
//!   if protocol info or either list goes unanswered.
//! - The T1 list decides the battery type codes, the EQ inquiry type, the ambient-sound type and
//!   the paired-host connection type (`_getCurrentState` :1383-1466; see [`v2::Context`]). An
//!   empty T1 list reads nothing more (:1370-1371).
//!
//! Our v2 deviations (rule A1 and friends):
//! - A reading the T1 list rules out is `Unsupported` with a reason naming the device's list: a
//!   battery part with no listed function, noise control with no listed type, every reading but
//!   the firmware for an empty list. Upstream leaves them unset.
//! - The settings are read in the v1 order above, after the state. Upstream's
//!   `_getCurrentState` (:1383-1474) reads auto power off before the equalizer, DSEE before noise
//!   control, voice notifications after the speak-to-chat configuration, and the pairing mode
//!   before the hosts; we do not read the pairing mode.
//! - The touch sensor functions (`F6 03`) and the noise control cycle (the ambient-sound button,
//!   `66 30`) are read last, after the paired hosts, and only when the model has them and the
//!   T1 list names them (`ASSIGNABLE_SETTING` 0xF3, `AMBIENT_SOUND_CONTROL_MODE_SELECT` 0x69, as
//!   mos9527 `Headphones.cpp` L484-488 tests them). Upstream reads the touch functions on the
//!   model flag alone (:1442) and the button whenever the model has the speak-to-chat
//!   configuration (:1448). A list naming only the limited touch setting (0xFE, which mos9527
//!   asks with inquiry type 0x0E) is not read; on v1 neither is read (upstream reads them in
//!   `sonySocketV2.js` only).
//! - The ten-band equalizer (:1414-1415) has its own reading and setting; the six-band one is
//!   `Unsupported` on such a model. Its bands are written as the custom preset, only on a model
//!   two sources agree on; upstream writes them, and its presets, on every ten-band model.
//! - Noise control of the adaptive-ambient type (0x19) is written with the auto and sensitivity
//!   bytes the device last reported on this link, and refused before it reported them; upstream
//!   sends its stored settings.
//!
//! [`v2::Context`]: dc_protocol::sony::v2::Context

use std::collections::VecDeque;
use std::convert::Infallible;
use std::time::Duration;

use dc_core::{
    Battery, Clock, Freshness, LinkState, Part, PartReading, ReadError, Reading, Timestamp,
    WriteState,
};
use dc_protocol::model::ModelEntry;
use dc_protocol::sony::frame::{Decoder, Frame, MessageType, encode};
use dc_protocol::sony::v1::{
    ListeningMode, Message, MessageError, NcAsmSetting, PairedHostRaw, Request, SpeakToChatConfig,
    asm_type_for,
};
use dc_transport::Link;
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod listed;
mod probe;
mod protocol;
mod reads;
mod touch;
mod values;
mod write;

use self::protocol::{Failed, Protocol};
use self::reads::forget_list_reasons;
use self::values::{
    Replies, Want, freshness, gate, parts_of, read_error, support_read_error, text_read_error,
    unsupported,
};
use self::write::{PendingWrite, equalizer_met};
use super::reading::{first_read_over, observe, observe_as, time_out, update};
use super::watchdog::{Watchdog, until};
use super::{COMMAND_CAPACITY, SessionCommand};
use crate::manager::EVENTS_CLOSED_HINT;
use crate::{
    ApiError, DeviceSnapshot, Equalizer, PairedHost, Silence, TenBandEqualizer, TouchFunctions,
    WriteOutcome,
};

/// How long to wait for the ACK of a request (`sonySocketBase.js` `_sendAndWaitAck`).
const ACK_WAIT: Duration = Duration::from_millis(300);
/// How long to wait for a reply (`sonySocketBase.js` `waitForResponse` default).
const REPLY_WAIT: Duration = crate::REPLY_WAIT;
/// Attempts for the init requests that are re-asked (`waitForResponse` default).
const INIT_ATTEMPTS: u32 = 3;

const FEATURE_LISTENING: &str = "Noise control";
const FEATURE_EQUALIZER: &str = "Equalizer";
const FEATURE_NOISE_CANCELLING: &str = "Noise cancelling";
const FEATURE_SPEAK_TO_CHAT: &str = "Speak-to-chat";
const FEATURE_SPEAK_TO_CHAT_CONFIG: &str = "The speak-to-chat configuration";
const FEATURE_DSEE: &str = "DSEE";
const FEATURE_PAUSE: &str = "Pause when taken off";
const FEATURE_AUTO_POWER_OFF: &str = "Auto power off";
const FEATURE_VOICE_NOTIFICATIONS: &str = "Voice notifications";
const FEATURE_PAIRED_HOSTS: &str = "The paired-device list";
const FEATURE_TOUCH: &str = "The touch sensor setting";
const FEATURE_NC_CYCLE: &str = "The noise control cycle";
/// Both touch settings on a v1 link: upstream reads and writes them in `sonySocketV2.js` only.
const V2_ONLY: &str = "touch controls are read and set on protocol v2 only";
/// The ten-band equalizer on a v1 link, which has no such message.
const TEN_BANDS_V2_ONLY: &str =
    "The ten-band equalizer is not supported yet on this connection: only protocol v2 has it.";

/// The settings read at init after the state, in read order.
const SETTING_READS: [Want; 9] = [
    Want::VoiceNotifications,
    Want::Dsee,
    Want::PauseWhenTakenOff,
    Want::AutoPowerOff,
    Want::SpeakToChat,
    Want::SpeakToChatConfig,
    Want::PairedHosts,
    Want::TouchFunctions,
    Want::NcCycle,
];

/// Drives one Sony v1 device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped).
///
/// `state` must already hold the device's id, name, model and class; the session publishes every
/// change to the readings and the link state through it. On return every value is stale, any
/// pending write is answered [`WriteOutcome::NotConfirmed`], and queued writes are refused with
/// [`ApiError::NotConnected`].
pub(crate) async fn run_sony_v1(
    link: Link,
    model: &'static ModelEntry,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    Session::new(link, model, clock, state, commands)
        .run()
        .instrument(span)
        .await
}

/// Drives one Sony v2 device over `link`, as [`run_sony_v1`] does a v1 device.
pub(crate) async fn run_sony_v2(
    link: Link,
    model: &'static ModelEntry,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let mut session = Session::new(link, model, clock, state, commands);
    session.protocol = Protocol::V2 { context: None };
    session.run().instrument(span).await
}

/// How a session ended, for the device manager's reconnect policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SessionEnd {
    /// The init exchange completed on this link (the reconnect backoff starts over).
    pub(crate) initialised: bool,
}

/// Why a reading holds no value while no session runs.
enum Why<'a> {
    /// The read failed with this error.
    Error(&'a ReadError),
    /// The OS refused to open the channel, with this user-facing text.
    Refused(&'a str),
}

impl Why<'_> {
    fn reading<T>(&self) -> Reading<T> {
        match self {
            Why::Error(error) => Reading::Error((*error).clone()),
            Why::Refused(text) => Reading::Unsupported {
                reason: (*text).to_owned(),
            },
        }
    }
}

/// [`gate`] for a [`Why`]: a feature the model lacks stays `Unsupported` with its own text.
fn gate_why<T>(
    reading: &mut Reading<T>,
    supported: bool,
    feature: &str,
    model: &ModelEntry,
    why: &Why<'_>,
) {
    if supported {
        *reading = why.reading();
    } else {
        *reading = unsupported(feature, model);
    }
}

/// Every reading of `model` becomes `why`, except features the model lacks, which are
/// `Unsupported` exactly as a running session shows them. Used while no session can run (the
/// control channel is busy, or the device went away).
fn fill(s: &mut DeviceSnapshot, model: &ModelEntry, why: &Why<'_>) {
    s.battery = model
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: why.reading(),
        })
        .collect();
    s.listening = if model.caps.ambient_sound_control {
        why.reading()
    } else {
        unsupported(FEATURE_LISTENING, model)
    };
    s.equalizer = if model.caps.equalizer_six_bands {
        why.reading()
    } else if model.caps.equalizer_ten_bands {
        // The model has another equalizer; say so, as a running session does.
        Reading::Unsupported {
            reason: reads::ten_bands_reason(model).to_owned(),
        }
    } else {
        unsupported(FEATURE_EQUALIZER, model)
    };
    s.ten_band_equalizer = model.caps.equalizer_ten_bands.then(|| why.reading());
    s.firmware = why.reading();
    let caps = &model.caps;
    gate_why(
        &mut s.speak_to_chat,
        caps.speak_to_chat,
        FEATURE_SPEAK_TO_CHAT,
        model,
        why,
    );
    gate_why(
        &mut s.speak_to_chat_config,
        caps.speak_to_chat_config,
        FEATURE_SPEAK_TO_CHAT_CONFIG,
        model,
        why,
    );
    gate_why(&mut s.dsee, caps.audio_upsampling, FEATURE_DSEE, model, why);
    gate_why(
        &mut s.pause_when_taken_off,
        caps.pause_when_taken_off,
        FEATURE_PAUSE,
        model,
        why,
    );
    gate_why(
        &mut s.auto_power_off,
        auto_power_off_on(model),
        FEATURE_AUTO_POWER_OFF,
        model,
        why,
    );
    gate_why(
        &mut s.voice_notifications,
        caps.voice_notifications,
        FEATURE_VOICE_NOTIFICATIONS,
        model,
        why,
    );
    gate_why(
        &mut s.paired_hosts,
        caps.dual_connection.is_some(),
        FEATURE_PAIRED_HOSTS,
        model,
        why,
    );
    gate_why(
        &mut s.touch_functions,
        !caps.touch_functions.is_empty(),
        FEATURE_TOUCH,
        model,
        why,
    );
    gate_why(&mut s.nc_cycle, caps.nc_cycle, FEATURE_NC_CYCLE, model, why);
}

/// Every reading of `model` becomes `error`, except features the model lacks, which are
/// `Unsupported` exactly as a running session shows them. Used while no session can run (the
/// control channel is busy, or the device went away).
pub(crate) fn unreadable(s: &mut DeviceSnapshot, model: &ModelEntry, error: &ReadError) {
    fill(s, model, &Why::Error(error));
}

/// Like [`unreadable`], but the OS refused the open: every reading becomes `Unsupported` with
/// `text` (the refusal's reason, and the retry hint when a retry can change it), so the user sees
/// why and what to do.
pub(crate) fn refused(s: &mut DeviceSnapshot, model: &ModelEntry, text: &str) {
    fill(s, model, &Why::Refused(text));
}

/// Like [`refused`], but the Bluetooth event stream has ended too: the reason carries
/// `EVENTS_CLOSED_HINT` instead of the retry hint, because the link itself is now unknown.
pub(crate) fn refused_events_closed(s: &mut DeviceSnapshot, model: &ModelEntry, reason: &str) {
    let text = format!("{reason} {EVENTS_CLOSED_HINT}");
    fill(s, model, &Why::Refused(&text));
}

/// Whether `reason` says the device's support list left a touch setting out (see
/// [`crate::not_reported_by_device`]).
pub(crate) fn not_reported(reason: &str) -> bool {
    [
        reads::NOTHING_LISTED,
        reads::NO_TOUCH_FUNCTION,
        reads::NO_NC_CYCLE,
    ]
    .contains(&reason)
}

/// The ten-band equalizer of a model that has one; it is reached over the second protocol only.
fn start_ten_bands(s: &mut DeviceSnapshot, model: &ModelEntry, v1: bool) {
    if model.caps.equalizer_ten_bands {
        let reading = s
            .ten_band_equalizer
            .get_or_insert(Reading::Error(ReadError::NotReadYet));
        if v1 {
            *reading = Reading::Unsupported {
                reason: TEN_BANDS_V2_ONLY.to_owned(),
            };
        }
    } else {
        s.ten_band_equalizer = None;
    }
}

/// [`gate`] for the two touch settings at link up; on v1 a model that has them gets [`V2_ONLY`]
/// (only the v2 dialect reads them).
fn gate_touch(s: &mut DeviceSnapshot, model: &ModelEntry, v1: bool) {
    let caps = &model.caps;
    let has_touch = !caps.touch_functions.is_empty();
    gate(
        &mut s.touch_functions,
        has_touch,
        FEATURE_TOUCH,
        model,
        None,
    );
    gate(
        &mut s.nc_cycle,
        caps.nc_cycle,
        FEATURE_NC_CYCLE,
        model,
        None,
    );
    if v1 && has_touch {
        s.touch_functions = Reading::Unsupported {
            reason: V2_ONLY.to_owned(),
        };
    }
    if v1 && caps.nc_cycle {
        s.nc_cycle = Reading::Unsupported {
            reason: V2_ONLY.to_owned(),
        };
    }
}

/// Whether the model has automatic power off (when taken off, or by time).
fn auto_power_off_on(model: &ModelEntry) -> bool {
    model.caps.auto_power_off_by_time || model.caps.auto_power_off_when_taken_off
}

/// Whether the model has the feature behind `want`: the settings read after the state. The
/// link can rule more out (`Session::setting_on`).
fn has_setting(model: &ModelEntry, want: Want) -> bool {
    let caps = &model.caps;
    match want {
        Want::TouchFunctions => !caps.touch_functions.is_empty(),
        Want::NcCycle => caps.nc_cycle,
        Want::SpeakToChat => caps.speak_to_chat,
        Want::SpeakToChatConfig => caps.speak_to_chat_config,
        Want::Dsee => caps.audio_upsampling,
        Want::PauseWhenTakenOff => caps.pause_when_taken_off,
        Want::AutoPowerOff => auto_power_off_on(model),
        Want::VoiceNotifications => caps.voice_notifications,
        Want::PairedHosts => caps.dual_connection.is_some(),
        Want::Protocol
        | Want::Support
        | Want::Support2
        | Want::Firmware
        | Want::Battery(_)
        | Want::Listening
        | Want::Equalizer
        // The device's list says which it has (`listed`).
        | Want::Listed(_)
        | Want::TouchChoices
        | Want::GeneralName(_)
        | Want::ListedAvailable(_) => false,
    }
}

/// The GET for a setting read at init; `None` for any other reading.
fn setting_request(want: Want) -> Option<Request> {
    match want {
        Want::SpeakToChat => Some(Request::SpeakToChat),
        Want::SpeakToChatConfig => Some(Request::SpeakToChatConfig),
        Want::Dsee => Some(Request::Dsee),
        Want::PauseWhenTakenOff => Some(Request::PauseWhenTakenOff),
        Want::AutoPowerOff => Some(Request::AutoPowerOff),
        Want::VoiceNotifications => Some(Request::VoiceNotifications),
        Want::PairedHosts => Some(Request::PairedHosts),
        Want::TouchFunctions => Some(Request::TouchFunctions),
        Want::TouchChoices => Some(Request::TouchChoices),
        Want::NcCycle => Some(Request::NcCycle),
        Want::Listed(setting) => Some(Request::Listed(setting)),
        Want::GeneralName(slot) => Some(Request::GeneralName(slot)),
        Want::ListedAvailable(setting) => Some(Request::ListedAvailable(setting)),
        Want::Protocol
        | Want::Support
        | Want::Support2
        | Want::Firmware
        | Want::Battery(_)
        | Want::Listening
        | Want::Equalizer => None,
    }
}

/// Every value in the snapshot turns stale as of `now` (values already stale keep their time).
fn make_all_stale(s: &mut DeviceSnapshot, now: Timestamp) {
    s.make_stale(now);
}

/// The link is up and this session has not been answered yet, so a reading that says the device
/// is not connected, that another app holds the control channel, or that a part was not
/// reported is about an earlier link or an earlier state, and none is true now. Each becomes
/// `Error(NotReadYet)`: a battery part keeps its place, and a battery list that is empty stays
/// empty (no part is invented). A value is left as `make_all_stale` made it, and `Unsupported`
/// and any other error are left alone. The device's replies replace these.
fn reset_for_new_link(s: &mut DeviceSnapshot) {
    for part in &mut s.battery {
        not_read_yet(&mut part.reading);
    }
    not_read_yet(&mut s.firmware);
    not_read_yet(&mut s.listening);
    not_read_yet(&mut s.equalizer);
    if let Some(reading) = s.ten_band_equalizer.as_mut() {
        not_read_yet(reading);
    }
    not_read_yet(&mut s.speak_to_chat);
    not_read_yet(&mut s.speak_to_chat_config);
    not_read_yet(&mut s.dsee);
    not_read_yet(&mut s.pause_when_taken_off);
    not_read_yet(&mut s.auto_power_off);
    not_read_yet(&mut s.voice_notifications);
    not_read_yet(&mut s.paired_hosts);
    not_read_yet(&mut s.touch_functions);
    not_read_yet(&mut s.nc_cycle);
    s.listed.values_mut().for_each(not_read_yet);
}

fn not_read_yet<T>(reading: &mut Reading<T>) {
    match reading {
        Reading::Error(
            ReadError::NotConnected
            | ReadError::ControlChannelBusy
            | ReadError::HeldBySystem
            | ReadError::ConnectionRefused
            | ReadError::NotReported,
        ) => *reading = Reading::Error(ReadError::NotReadYet),
        Reading::Error(
            ReadError::NotReadYet
            | ReadError::ModelNotRecognised
            | ReadError::FeatureNotOnModel
            | ReadError::NoReply
            | ReadError::LinkDropped
            | ReadError::InvalidValue { .. },
        )
        | Reading::Value { .. }
        | Reading::Unsupported { .. } => {}
    }
}

/// Why the session ends.
#[derive(Debug, Clone, Copy)]
enum Stop {
    /// The link closed.
    LinkLost,
    /// The owner asked to close, or dropped every command sender.
    Closed,
}

/// How far a write has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The SET is out; the read-back GET is not asked yet, so no reply can be its answer.
    Sent,
    /// The read-back GET is on the wire (or about to be), so a reply can be its answer.
    Armed,
    /// The answer to the read-back GET arrived.
    Decided,
}

/// What decides the write in flight. The protocol has no request ids, so the reply to the
/// write's read-back GET is told by counting: `remaining` replies were owed when the SET went
/// out, each reply of the setting pays one off (oldest first) and is not the answer; the reply
/// after those is. Until then no report of the setting, pushed or not, changes its reading.
#[derive(Debug)]
struct WriteGate {
    want: Want,
    /// The number of the first GET owed from now on: owed GETs below it were sent before the
    /// write, and the replies that pay them off are not its answer.
    mark: u64,
    /// How far the write has got: sent, read-back asked, answered.
    stage: Stage,
    /// A reply was paid off during the write.
    paid: bool,
    /// A reply was quarantined for this write (a ghost was live, Amendment 3b): if it times out
    /// it leaves a short ghost of its own (Ruling 3b-d).
    quarantined: bool,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    /// Frames decoded from received bytes and not handled yet, in arrival order.
    inbox: VecDeque<Frame>,
    /// Seq of our next command.
    seq: u8,
    /// An ACK arrived since the last command was sent.
    acked: bool,
    model: &'static ModelEntry,
    /// The wire dialect: every request is built, every payload decoded, through it.
    protocol: Protocol,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// Commands that arrived while the session was waiting on the device (at most
    /// [`COMMAND_CAPACITY`]).
    deferred: VecDeque<SessionCommand>,
    /// Noise-control flavour, known once the support functions arrived (init succeeded).
    asm_type: Option<u8>,
    replies: Replies,
    write: Option<PendingWrite>,
    /// What decides the write in flight, see [`WriteGate`].
    gate: Option<WriteGate>,
    /// The init exchange completed on this link at least once.
    initialised: bool,
    /// Set when a support list arrived that could not be read; init then ends with this error
    /// on every reading it would have read (rule A1: the device did reply).
    support_error: Option<ReadError>,
    /// The silence timer: one status request after 60 s with no frame (see `probe`).
    watchdog: Watchdog,
    /// Voice focus as the device last reported it with the speak-to-chat configuration on this
    /// link (protocol v1 writes it in the same command). Set together with that reading, so it is
    /// used only while the reading holds a value; `None` when not reported.
    speak_to_chat_focus: Option<bool>,
    /// What the device last answered when asked whether it would take a way of listening.
    available: Option<bool>,
    /// The level of the last report on this link that showed Ambient; `None` before one. Some
    /// devices report level 0 outside Ambient, so switching back needs it.
    ambient_level_seen: Option<u8>,
}

impl Session {
    fn new(
        link: Link,
        model: &'static ModelEntry,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
    ) -> Self {
        let now = clock.now();
        Self {
            rx: link.rx,
            tx: link.tx,
            decoder: Decoder::new(),
            inbox: VecDeque::new(),
            seq: 0,
            acked: false,
            model,
            protocol: Protocol::V1,
            clock,
            state,
            commands,
            deferred: VecDeque::new(),
            asm_type: None,
            replies: Replies::default(),
            write: None,
            gate: None,
            initialised: false,
            support_error: None,
            watchdog: Watchdog::new(Instant::now(), now),
            speak_to_chat_focus: None,
            ambient_level_seen: None,
            available: None,
        }
    }

    async fn run(mut self) -> SessionEnd {
        info!(model = self.model.name, "session started");
        self.start();
        let Err(stop) = self.serve().await;
        self.finish(stop);
        info!(?stop, "session ended");
        SessionEnd {
            initialised: self.initialised,
        }
    }

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        self.init().await?;
        first_read_over(&self.state);
        self.idle().await
    }

    /// Link up: mark the link connected and the features the model lacks unsupported.
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        let (listening_on, equalizer_on) = (self.listening_on(), self.equalizer_on());
        let equalizer_unsupported = self.equalizer_unsupported();
        let v1 = matches!(self.protocol, Protocol::V1);
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.silence = Silence::Answering;
            // Rule A2 by construction: whatever the caller seeded is not current until the
            // device reports it on this link.
            make_all_stale(s, now);
            forget_list_reasons(s);
            reset_for_new_link(s);
            if !listening_on {
                s.listening = unsupported(FEATURE_LISTENING, model);
            }
            if !equalizer_on {
                s.equalizer = equalizer_unsupported;
            }
            start_ten_bands(s, model, v1);
            s.touch_choices = None;
            let caps = &model.caps;
            gate(
                &mut s.speak_to_chat,
                caps.speak_to_chat,
                FEATURE_SPEAK_TO_CHAT,
                model,
                None,
            );
            gate(
                &mut s.speak_to_chat_config,
                caps.speak_to_chat_config,
                FEATURE_SPEAK_TO_CHAT_CONFIG,
                model,
                None,
            );
            gate(
                &mut s.dsee,
                caps.audio_upsampling,
                FEATURE_DSEE,
                model,
                None,
            );
            gate(
                &mut s.pause_when_taken_off,
                caps.pause_when_taken_off,
                FEATURE_PAUSE,
                model,
                None,
            );
            gate(
                &mut s.auto_power_off,
                auto_power_off_on(model),
                FEATURE_AUTO_POWER_OFF,
                model,
                None,
            );
            gate(
                &mut s.voice_notifications,
                caps.voice_notifications,
                FEATURE_VOICE_NOTIFICATIONS,
                model,
                None,
            );
            gate(
                &mut s.paired_hosts,
                caps.dual_connection.is_some(),
                FEATURE_PAIRED_HOSTS,
                model,
                None,
            );
            gate_touch(s, model, v1);
        });
    }

    async fn init(&mut self) -> Result<(), Stop> {
        self.support_error = None;
        let firmware = (Want::Firmware, self.replies.get(Want::Firmware));
        if let Some(error) = self.init_exchange().await? {
            self.init_failed(firmware.1, &error);
            return Ok(());
        }
        self.read_device(vec![firmware]).await?;
        self.initialised = true;
        Ok(())
    }

    /// The protocol info and the support lists. `Some(error)` is why init cannot go on: a
    /// request nobody answered, or a list that could not be read.
    async fn init_exchange(&mut self) -> Result<Option<ReadError>, Stop> {
        if !self
            .ask_for_init(&Request::ProtocolInfo, Want::Protocol, "protocol info")
            .await?
        {
            return Ok(Some(ReadError::NoReply));
        }
        self.send_request(&Request::Firmware).await?;
        if !self
            .ask_for_init(
                &Request::SupportFunctions,
                Want::Support,
                "support functions",
            )
            .await?
        {
            return Ok(Some(ReadError::NoReply));
        }
        if let Some(error) = self.unreadable_list("support functions") {
            return Ok(Some(error));
        }
        if self.protocol.asks_support2()
            && !self
                .ask_for_init(
                    &Request::SupportFunctions2,
                    Want::Support2,
                    "command-2 support functions",
                )
                .await?
        {
            return Ok(Some(ReadError::NoReply));
        }
        Ok(self.unreadable_list("command-2 support functions"))
    }

    /// [`Self::ask`] for an init request; an answer that never comes is logged.
    async fn ask_for_init(
        &mut self,
        request: &Request,
        want: Want,
        what: &str,
    ) -> Result<bool, Stop> {
        let answered = self.ask(request, want).await?;
        if !answered {
            debug!("{what} not answered; init failed");
        }
        Ok(answered)
    }

    /// The error of a support list that arrived but could not be read, taken once.
    fn unreadable_list(&mut self, what: &str) -> Option<ReadError> {
        let error = self.support_error.take();
        if error.is_some() {
            debug!("{what} unreadable; init failed");
        }
        error
    }

    /// Reads the state, then the settings, waiting for the replies already awaited in `wanted`
    /// too. When the device listed nothing, only those are awaited.
    async fn read_device(&mut self, wanted: Vec<(Want, u32)>) -> Result<(), Stop> {
        if !self.listed() {
            return self.read_all(Vec::new(), wanted).await;
        }
        self.read_state(wanted).await?;
        self.read_settings().await?;
        self.read_listed().await?;
        self.read_touch_choices().await
    }

    /// Sends `request` and waits 5 s for its reply, up to three times.
    async fn ask(&mut self, request: &Request, want: Want) -> Result<bool, Stop> {
        for attempt in 1..=INIT_ATTEMPTS {
            let before = self.replies.get(want);
            self.replies.expect(want);
            let deadline = self.send_request(request).await?;
            if self
                .pump_until(deadline, |s| s.replies.get(want) != before)
                .await?
            {
                return Ok(true);
            }
            debug!(attempt, "no reply within 5 s");
        }
        Ok(false)
    }

    /// Reads battery, equalizer and noise control (as the model lists them) and waits for the
    /// replies, together with the replies already awaited in `wanted`.
    async fn read_state(&mut self, wanted: Vec<(Want, u32)>) -> Result<(), Stop> {
        let mut requests = Vec::new();
        for kind in self.askable_kinds() {
            requests.push((Request::Battery(kind), Want::Battery(kind)));
        }
        if self.equalizer_on() || self.ten_bands_on() {
            requests.push((Request::Equalizer, Want::Equalizer));
        }
        if self.listening_on() {
            requests.push((self.nc_asm_read(), Want::Listening));
        }
        self.read_all(requests, wanted).await
    }

    /// Reads the settings the model has (voice notifications, DSEE, pause when taken off, auto
    /// power off, speak-to-chat, its configuration, paired hosts) and waits for the replies.
    async fn read_settings(&mut self) -> Result<(), Stop> {
        let mut requests = Vec::new();
        for want in SETTING_READS {
            if let Some(request) = setting_request(want).filter(|_| self.setting_on(want)) {
                requests.push((request, want));
            }
        }
        self.read_all(requests, Vec::new()).await
    }

    /// Sends `requests` one after the other and waits for their replies (and the replies already
    /// awaited in `wanted`) until 5 s after the last request. A reading still unanswered then
    /// becomes `Error(NoReply)`.
    async fn read_all(
        &mut self,
        requests: Vec<(Request, Want)>,
        mut wanted: Vec<(Want, u32)>,
    ) -> Result<(), Stop> {
        let mut deadline = Instant::now();
        for (request, want) in requests {
            if let Some(reason) = self.guard_off(&request) {
                // Turned off by the wire guard: say so now, instead of waiting for a reply to a
                // request that is never sent and showing a timeout.
                self.mark_off(want, reason);
                continue;
            }
            wanted.push((want, self.replies.get(want)));
            self.replies.expect(want);
            deadline = self.send_request(&request).await?;
        }
        self.pump_until(deadline, |s| {
            wanted
                .iter()
                .all(|(want, before)| s.replies.get(*want) != *before)
        })
        .await?;
        for (want, before) in wanted {
            if self.replies.get(want) == before {
                self.unread(want, &ReadError::NoReply);
            }
        }
        Ok(())
    }

    /// Why the wire guard will not send `request`, if it will not (rule H, `dc-protocol`
    /// `sony/guard.rs`).
    fn guard_off(&self, request: &Request) -> Option<&'static str> {
        match self.protocol.payload(request, &self.model.caps) {
            Err(MessageError::Disabled { reason }) => Some(reason),
            Err(MessageError::NeverSent { .. } | MessageError::NotSent) => {
                Some("this command is never sent by this app")
            }
            Ok(_)
            | Err(
                MessageError::Empty
                | MessageError::TooShort { .. }
                | MessageError::OutOfRange { .. }
                | MessageError::UnknownMode { .. }
                | MessageError::BadUtf8
                | MessageError::NotOnModel { .. }
                | MessageError::NotListed { .. }
                | MessageError::NotPorted { .. }
                | MessageError::CurrentUnknown { .. },
            ) => None,
        }
    }

    /// The reading `want` belongs to is `Unsupported` for `reason` (a command the guard turns off).
    fn mark_off(&mut self, want: Want, reason: &'static str) {
        fn off<T>(reading: &mut Reading<T>, reason: &'static str) {
            *reading = Reading::Unsupported {
                reason: reason.to_owned(),
            };
        }
        match want {
            Want::Protocol
            | Want::Support
            | Want::Support2
            | Want::TouchChoices
            | Want::GeneralName(_)
            | Want::ListedAvailable(_) => {}
            Want::Firmware => self.state.send_modify(|s| off(&mut s.firmware, reason)),
            Want::Battery(kind) => {
                for part in parts_of(kind) {
                    if self.model.parts.contains(part) {
                        self.set_part(
                            *part,
                            Reading::Unsupported {
                                reason: reason.to_owned(),
                            },
                        );
                    }
                }
            }
            Want::Listening => self.state.send_modify(|s| off(&mut s.listening, reason)),
            Want::Equalizer => {
                let ten = self.ten_bands_on();
                self.state
                    .send_modify(|s| match s.ten_band_equalizer.as_mut() {
                        Some(reading) if ten => off(reading, reason),
                        Some(_) | None => off(&mut s.equalizer, reason),
                    });
            }
            Want::SpeakToChat => self
                .state
                .send_modify(|s| off(&mut s.speak_to_chat, reason)),
            Want::SpeakToChatConfig => {
                self.state
                    .send_modify(|s| off(&mut s.speak_to_chat_config, reason));
            }
            Want::Dsee => self.state.send_modify(|s| off(&mut s.dsee, reason)),
            Want::PauseWhenTakenOff => {
                self.state
                    .send_modify(|s| off(&mut s.pause_when_taken_off, reason));
            }
            Want::AutoPowerOff => self
                .state
                .send_modify(|s| off(&mut s.auto_power_off, reason)),
            Want::VoiceNotifications => {
                self.state
                    .send_modify(|s| off(&mut s.voice_notifications, reason));
            }
            Want::PairedHosts => self.state.send_modify(|s| off(&mut s.paired_hosts, reason)),
            Want::TouchFunctions => {
                self.state
                    .send_modify(|s| off(&mut s.touch_functions, reason));
            }
            Want::NcCycle => self.state.send_modify(|s| off(&mut s.nc_cycle, reason)),
            Want::Listed(setting) => self.state.send_modify(|s| {
                if let Some(reading) = s.listed.get_mut(&setting) {
                    off(reading, reason);
                }
            }),
        }
    }

    fn nc_asm_read(&self) -> Request {
        // derived-upstream: sonySocketV1.js:_getCurrentState defaults the type to 0x02.
        Request::NcAsm {
            asm_type: self.asm_type.unwrap_or_else(|| asm_type_for(&[])),
        }
    }

    /// Handles commands and incoming frames until the session ends.
    async fn idle(&mut self) -> Result<Infallible, Stop> {
        loop {
            if let Some(frame) = self.inbox.pop_front() {
                self.handle_frame(frame).await?;
                continue;
            }
            if let Some(command) = self.deferred.pop_front() {
                self.command(command).await?;
                continue;
            }
            let silence_due = self.silence_deadline();
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => match command {
                    Some(command) => self.command(command).await?,
                    None => return Err(Stop::Closed),
                },
                () = until(silence_due) => self.watchdog_due().await?,
            }
        }
    }

    async fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply).await,
            SessionCommand::Refresh if self.learned() => self.read_device(Vec::new()).await,
            SessionCommand::Refresh => self.init().await,
            SessionCommand::Allow(_) => Ok(()),
            SessionCommand::Close => Err(Stop::Closed),
        }
    }

    /// Handles everything already received: every chunk waiting in the channel, then every
    /// decoded frame, in arrival order. Nothing is waited for. A write calls this right before
    /// it is built, so that no frame the device sent before our SET is read after it.
    async fn drain(&mut self) -> Result<(), Stop> {
        loop {
            match self.rx.try_recv() {
                Ok(chunk) => self.receive(Some(chunk))?,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.receive(None)?,
            }
        }
        while let Some(frame) = self.inbox.pop_front() {
            self.handle_frame(frame).await?;
        }
        Ok(())
    }

    /// Handles incoming frames (and holds back commands) until `done` or `deadline`. Returns
    /// whether `done` became true.
    async fn pump_until(
        &mut self,
        deadline: Instant,
        done: impl Fn(&Self) -> bool,
    ) -> Result<bool, Stop> {
        loop {
            if done(self) {
                return Ok(true);
            }
            if let Some(frame) = self.inbox.pop_front() {
                self.handle_frame(frame).await?;
                continue;
            }
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => self.hold(command)?,
                () = sleep_until(deadline) => return Ok(false),
            }
        }
    }

    /// A command that arrived while waiting on the device.
    fn hold(&mut self, command: Option<SessionCommand>) -> Result<(), Stop> {
        match command {
            None | Some(SessionCommand::Close) => Err(Stop::Closed),
            Some(SessionCommand::Set(_, reply)) if self.write.is_some() => {
                // One write at a time; writes are never queued behind another write.
                let _ = reply.send(Err(ApiError::WritePending));
                Ok(())
            }
            Some(SessionCommand::Set(_, reply)) if self.deferred.len() >= COMMAND_CAPACITY => {
                // The held-back queue is full (bounded, rule D2); say so rather than claim a
                // write is pending.
                let _ = reply.send(Err(ApiError::TooManyRequests));
                Ok(())
            }
            Some(SessionCommand::Refresh)
                if self
                    .deferred
                    .iter()
                    .any(|c| matches!(c, SessionCommand::Refresh)) =>
            {
                Ok(())
            }
            Some(command) => {
                self.deferred.push_back(command);
                Ok(())
            }
        }
    }

    fn receive(&mut self, chunk: Option<Vec<u8>>) -> Result<(), Stop> {
        let Some(bytes) = chunk else {
            return Err(Stop::LinkLost);
        };
        for result in self.decoder.push(&bytes) {
            match result {
                Ok(frame) => {
                    self.heard();
                    self.inbox.push_back(frame);
                }
                Err(error) => debug!(%error, "frame dropped"),
            }
        }
        Ok(())
    }

    async fn write(&mut self, bytes: Vec<u8>) -> Result<(), Stop> {
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
    }

    /// Sends a request; returns when its reply is due (5 s after sending).
    async fn send_request(&mut self, request: &Request) -> Result<Instant, Stop> {
        match self.protocol.payload(request, &self.model.caps) {
            Ok(payload) => {
                let kind = self.protocol.message_type(request);
                self.send_payload(kind, payload).await
            }
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(Instant::now())
            }
        }
    }

    /// Sends one command frame and waits up to 300 ms for its ACK. Returns when a reply to it is
    /// due (5 s after sending).
    async fn send_payload(&mut self, kind: MessageType, payload: Vec<u8>) -> Result<Instant, Stop> {
        let frame = Frame {
            kind,
            seq: self.seq,
            payload,
        };
        let bytes = match encode(self.protocol.dialect(), &frame) {
            Ok(bytes) => bytes,
            Err(error) => {
                // The guard refused the frame: nothing is sent, the sequence number is not used
                // up, and no reply is waited for.
                debug!(%error, "frame refused by the wire guard");
                return Ok(Instant::now());
            }
        };
        self.seq = 1u8.wrapping_sub(self.seq);
        self.acked = false;
        let sent_at = Instant::now();
        self.write(bytes).await?;
        let ack_by = sent_at.checked_add(ACK_WAIT).unwrap_or(sent_at);
        if !self.pump_until(ack_by, |s| s.acked).await? {
            debug!("no ACK within 300 ms; continuing without resending");
        }
        Ok(sent_at.checked_add(REPLY_WAIT).unwrap_or(sent_at))
    }

    async fn handle_frame(&mut self, frame: Frame) -> Result<(), Stop> {
        match frame.kind {
            MessageType::Ack => self.acked = true,
            MessageType::Command1 => {
                self.write_ack(frame.seq).await?;
                self.apply_payload(MessageType::Command1, &frame.payload);
            }
            MessageType::Command2 => {
                self.write_ack(frame.seq).await?;
                self.apply_payload(MessageType::Command2, &frame.payload);
            }
            MessageType::Unknown(kind) => debug!(kind, "frame of unknown kind ignored"),
        }
        Ok(())
    }

    async fn write_ack(&mut self, seq: u8) -> Result<(), Stop> {
        let ack = Frame {
            kind: MessageType::Ack,
            seq: 1u8.wrapping_sub(seq),
            payload: Vec::new(),
        };
        match encode(self.protocol.dialect(), &ack) {
            Ok(bytes) => self.write(bytes).await,
            Err(error) => {
                debug!(%error, "ack refused by the wire guard");
                Ok(())
            }
        }
    }

    fn apply_payload(&mut self, kind: MessageType, payload: &[u8]) {
        if self.protocol.note(kind, payload) {
            self.offer_modes();
        }
        match self.protocol.decode(kind, payload) {
            Ok(message) => {
                self.protocol.note_listed(&message, payload);
                self.apply(message);
            }
            Err(error) => self.apply_error(kind, payload, &error),
        }
    }

    fn apply(&mut self, message: Message) {
        let now = self.clock.now();
        match message {
            Message::ProtocolInfo { major, minor } => {
                debug!(major, minor, "protocol info");
                self.replies.bump(Want::Protocol);
            }
            Message::Firmware(version) => {
                self.state.send_modify(|s| {
                    s.firmware = Reading::Value {
                        value: version,
                        freshness: Freshness::Snapshot { read_at: now },
                    };
                });
                self.offer_modes();
                self.replies.bump(Want::Firmware);
            }
            Message::SupportFunctions(ids) => {
                self.learn_support(&ids);
                self.replies.bump(Want::Support);
            }
            Message::SupportFunctions2(ids) => {
                // It decides which paired-host list is asked (`v2::Context::learn_t2`).
                self.learn_support2(&ids);
                debug!(count = ids.len(), "command-2 support list");
                self.replies.bump(Want::Support2);
            }
            Message::Battery {
                kind,
                pushed,
                parts,
            } => {
                let freshness = freshness(pushed, now);
                for (part, battery) in parts {
                    // A part the device did not report has no value: not 0%, and not its
                    // previous value, which is not current (rules A1, A2; upstream keeps it).
                    let reading = match battery {
                        Some(value) => Reading::Value { value, freshness },
                        None => Reading::Error(ReadError::NotReported),
                    };
                    self.set_part(part, reading);
                }
                self.replies.report(Want::Battery(kind), pushed);
            }
            Message::NcAsm { setting, pushed } => self.apply_listening(setting, pushed, now),
            Message::Equalizer {
                preset,
                bands,
                pushed,
            } => self.apply_equalizer(Equalizer { preset, bands }, pushed, now),
            Message::TenBandEqualizer {
                preset,
                bands,
                pushed,
            } => self.apply_ten_bands(TenBandEqualizer { preset, bands }, pushed, now),
            message @ (Message::SpeakToChat { .. }
            | Message::SpeakToChatConfig { .. }
            | Message::PauseWhenTakenOff { .. }
            | Message::Dsee { .. }
            | Message::VoiceNotifications { .. }
            | Message::AutoPowerOff { .. }
            | Message::PairedHosts { .. }) => self.apply_settings_message(message, now),
            Message::TouchFunctions {
                left,
                right,
                pushed,
            } => {
                let functions = TouchFunctions { left, right };
                self.apply_setting(Want::TouchFunctions, functions, pushed, now, |s| {
                    &mut s.touch_functions
                });
            }
            Message::TouchChoices(choices) => self.learn_touch_choices(choices),
            Message::NcCycle { cycle, pushed } => {
                self.apply_setting(Want::NcCycle, cycle, pushed, now, |s| &mut s.nc_cycle);
            }
            message @ (Message::Listed { .. }
            | Message::GeneralNamed { .. }
            | Message::ListedAvailable { .. }) => self.apply_listed(&message, now),
            Message::Unknown { opcode, len } => debug!(opcode, len, "message not handled"),
        }
    }

    fn apply_hosts(&mut self, hosts: Vec<PairedHostRaw>, pushed: bool, now: Timestamp) {
        debug!(count = hosts.len(), pushed, "paired hosts");
        if has_setting(self.model, Want::PairedHosts) {
            let hosts: Vec<PairedHost> = hosts
                .into_iter()
                .map(|host| PairedHost {
                    name: host.name,
                    connected: host.connected,
                    playing: host.playing,
                })
                .collect();
            let freshness = freshness(pushed, now);
            self.state.send_modify(|s| {
                s.paired_hosts = Reading::Value {
                    value: hosts,
                    freshness,
                };
            });
        } else {
            debug!("paired-host report from a model without them ignored");
        }
        self.replies.report(Want::PairedHosts, pushed);
    }

    /// A report of one of the settings read after the state.
    fn apply_settings_message(&mut self, message: Message, now: Timestamp) {
        match message {
            Message::SpeakToChat { enabled, pushed } => {
                self.apply_setting(Want::SpeakToChat, enabled, pushed, now, |s| {
                    &mut s.speak_to_chat
                });
            }
            Message::SpeakToChatConfig {
                config,
                focus_on_voice,
                pushed,
            } => self.apply_speak_to_chat_config(config, focus_on_voice, pushed, now),
            Message::PauseWhenTakenOff { enabled, pushed } => {
                self.apply_setting(Want::PauseWhenTakenOff, enabled, pushed, now, |s| {
                    &mut s.pause_when_taken_off
                });
            }
            Message::Dsee { enabled, pushed } => {
                self.apply_setting(Want::Dsee, enabled, pushed, now, |s| &mut s.dsee);
            }
            Message::VoiceNotifications { enabled, pushed } => {
                self.apply_setting(Want::VoiceNotifications, enabled, pushed, now, |s| {
                    &mut s.voice_notifications
                });
            }
            Message::AutoPowerOff {
                state,
                time,
                pushed,
            } => match self.protocol.auto_power_off(
                state,
                time,
                self.model.caps.auto_power_off_by_time,
            ) {
                Ok(setting) => {
                    self.apply_setting(Want::AutoPowerOff, setting, pushed, now, |s| {
                        &mut s.auto_power_off
                    });
                }
                Err(error) => {
                    debug!(%error, "auto power off did not decode");
                    self.fail_setting(Want::AutoPowerOff, pushed, read_error(&error), |s| {
                        &mut s.auto_power_off
                    });
                }
            },
            // The hosts hold addresses and names: the address is dropped here, and nothing but
            // the count is logged.
            Message::PairedHosts { hosts, pushed } => self.apply_hosts(hosts, pushed, now),
            Message::ProtocolInfo { .. }
            | Message::Firmware(_)
            | Message::SupportFunctions(_)
            | Message::SupportFunctions2(_)
            | Message::Battery { .. }
            | Message::NcAsm { .. }
            | Message::Equalizer { .. }
            | Message::TenBandEqualizer { .. }
            | Message::TouchFunctions { .. }
            | Message::TouchChoices(_)
            | Message::NcCycle { .. }
            | Message::Listed { .. }
            | Message::GeneralNamed { .. }
            | Message::ListedAvailable { .. }
            | Message::Unknown { .. } => {}
        }
    }

    /// Whether a report of `want` must leave its reading alone: a write of it waits for the
    /// answer to its read-back GET, and this report is not it. Called once per report.
    fn hold_report(&mut self, want: Want, pushed: bool) -> bool {
        let Some(gate) = self
            .gate
            .as_mut()
            .filter(|g| g.want == want && g.stage != Stage::Decided)
        else {
            return false;
        };
        if pushed {
            return true;
        }
        if self.replies.owed_before(want, gate.mark) > 0 {
            gate.paid = true;
            return true;
        }
        // Only the first reply to the write's own read-back decides, and none does while a ghost
        // of the setting is live: it may be a forgotten read's late reply (Amendment 3b). A held
        // reply still pays off its entry (Ruling 3b-c).
        if gate.stage == Stage::Armed {
            let (held, read_ghost) = self.replies.quarantined(want);
            if held {
                gate.quarantined |= read_ghost;
            } else {
                gate.stage = Stage::Decided;
                return false;
            }
        }
        true
    }

    fn apply_listening(&mut self, setting: NcAsmSetting, pushed: bool, now: Timestamp) {
        let held = self.hold_report(Want::Listening, pushed);
        if held {
            debug!("noise-control report held: a write waits for its read-back");
        } else if self.listening_on() {
            if setting.mode == ListeningMode::Ambient {
                self.ambient_level_seen = Some(setting.ambient_level);
            }
            self.state
                .send_modify(|s| observe(&mut s.listening, setting, freshness(pushed, now)));
        } else {
            debug!("noise-control report from a model without it ignored");
        }
        self.replies.report(Want::Listening, pushed);
    }

    /// A speak-to-chat configuration report: the reading, and with it the voice focus a v1
    /// write must carry (kept only when the report reached the reading).
    fn apply_speak_to_chat_config(
        &mut self,
        config: SpeakToChatConfig,
        focus_on_voice: Option<bool>,
        pushed: bool,
        now: Timestamp,
    ) {
        let applied = self.apply_setting(Want::SpeakToChatConfig, config, pushed, now, |s| {
            &mut s.speak_to_chat_config
        });
        if applied {
            self.speak_to_chat_focus = focus_on_voice;
        }
    }

    /// The device reported `value` for a setting: it is the confirmed value now. A report for a
    /// feature the model lacks is ignored. Returns whether the report reached the reading (not
    /// held, and the model has it).
    fn apply_setting<T: PartialEq>(
        &mut self,
        want: Want,
        value: T,
        pushed: bool,
        now: Timestamp,
        pick: fn(&mut DeviceSnapshot) -> &mut Reading<WriteState<T>>,
    ) -> bool {
        let held = self.hold_report(want, pushed);
        let mut applied = false;
        if held {
            debug!("setting report held: a write waits for its read-back");
        } else if self.setting_on(want) {
            let freshness = freshness(pushed, now);
            self.state
                .send_modify(|s| observe(pick(s), value, freshness));
            applied = true;
        } else {
            debug!("setting report from a model without it ignored");
        }
        self.replies.report(want, pushed);
        applied
    }

    /// A report for a setting did not decode: that reading becomes `error` (not on a model
    /// without the feature) and counts as an answer.
    fn fail_setting<T>(
        &mut self,
        want: Want,
        pushed: bool,
        error: ReadError,
        pick: fn(&mut DeviceSnapshot) -> &mut Reading<T>,
    ) {
        if self.hold_report(want, pushed) {
            debug!("undecodable reply held: a write waits for its read-back");
        } else if self.setting_on(want) {
            self.state.send_modify(|s| *pick(s) = Reading::Error(error));
        }
        self.replies.report(want, pushed);
    }

    /// The setting `want` could not be read: its reading becomes `Error(error)`.
    fn setting_unread(&mut self, want: Want, error: &ReadError) {
        self.state.send_modify(|s| match want {
            Want::SpeakToChat => s.speak_to_chat = Reading::Error(error.clone()),
            Want::SpeakToChatConfig => s.speak_to_chat_config = Reading::Error(error.clone()),
            Want::Dsee => s.dsee = Reading::Error(error.clone()),
            Want::PauseWhenTakenOff => s.pause_when_taken_off = Reading::Error(error.clone()),
            Want::AutoPowerOff => s.auto_power_off = Reading::Error(error.clone()),
            Want::VoiceNotifications => s.voice_notifications = Reading::Error(error.clone()),
            Want::PairedHosts => s.paired_hosts = Reading::Error(error.clone()),
            Want::TouchFunctions => s.touch_functions = Reading::Error(error.clone()),
            Want::NcCycle => s.nc_cycle = Reading::Error(error.clone()),
            Want::Listed(setting) => listed::unread(s, setting, error),
            Want::GeneralName(_)
            | Want::TouchChoices
            | Want::ListedAvailable(_)
            | Want::Protocol
            | Want::Support
            | Want::Support2
            | Want::Firmware
            | Want::Battery(_)
            | Want::Listening
            | Want::Equalizer => {}
        });
    }

    /// A setting message that did not decode: the reading it belongs to becomes an error.
    fn setting_failed(&mut self, want: Want, error: &MessageError, pushed: bool) {
        let reading_error = read_error(error);
        match want {
            Want::SpeakToChat => {
                self.fail_setting(want, pushed, reading_error, |s| &mut s.speak_to_chat);
            }
            Want::SpeakToChatConfig => {
                self.fail_setting(want, pushed, reading_error, |s| &mut s.speak_to_chat_config);
            }
            Want::Dsee => self.fail_setting(want, pushed, reading_error, |s| &mut s.dsee),
            Want::PauseWhenTakenOff => {
                self.fail_setting(want, pushed, reading_error, |s| &mut s.pause_when_taken_off);
            }
            Want::AutoPowerOff => {
                self.fail_setting(want, pushed, reading_error, |s| &mut s.auto_power_off);
            }
            Want::VoiceNotifications => {
                self.fail_setting(want, pushed, reading_error, |s| &mut s.voice_notifications);
            }
            Want::PairedHosts => {
                let reading_error = text_read_error(error, "host name text");
                self.fail_setting(want, pushed, reading_error, |s| &mut s.paired_hosts);
            }
            Want::TouchFunctions => {
                self.fail_setting(want, pushed, reading_error, |s| &mut s.touch_functions);
            }
            Want::NcCycle => self.fail_setting(want, pushed, reading_error, |s| &mut s.nc_cycle),
            Want::Listed(setting) => self.listed_undecodable(setting, &reading_error, pushed),
            // An answer that cannot be read is no list: the model table stays.
            Want::TouchChoices => self.replies.bump(want),
            Want::GeneralName(_)
            | Want::ListedAvailable(_)
            | Want::Protocol
            | Want::Support
            | Want::Support2
            | Want::Firmware
            | Want::Battery(_)
            | Want::Listening
            | Want::Equalizer => {}
        }
    }

    fn apply_equalizer(&mut self, equalizer: Equalizer, pushed: bool, now: Timestamp) {
        if self.hold_report(Want::Equalizer, pushed) {
            debug!("equalizer report held: a write waits for its read-back");
        } else if self.equalizer_on() {
            let v1 = matches!(self.protocol, Protocol::V1);
            let target = self.write.as_ref().map(|w| w.target);
            self.state.send_modify(|s| {
                observe_as(
                    &mut s.equalizer,
                    equalizer,
                    freshness(pushed, now),
                    |requested, reported| match target {
                        Some(target) => equalizer_met(target, v1, *reported),
                        None => requested == reported,
                    },
                );
            });
        } else {
            debug!("equalizer report from a model without it ignored");
        }
        self.replies.report(Want::Equalizer, pushed);
    }

    fn apply_ten_bands(&mut self, equalizer: TenBandEqualizer, pushed: bool, now: Timestamp) {
        if self.hold_report(Want::Equalizer, pushed) {
            debug!("equalizer report held: a write waits for its read-back");
        } else if self.ten_bands_on() {
            let preset = matches!(
                self.write.as_ref().map(|w| w.target),
                Some(write::Target::TenBandPreset(_))
            );
            self.state.send_modify(|s| {
                if let Some(reading) = s.ten_band_equalizer.as_mut() {
                    // As in `conclude`: a chosen preset brings its own bands, and to bands the reply
                    // may name another preset.
                    observe_as(
                        reading,
                        equalizer,
                        freshness(pushed, now),
                        |requested, reported| {
                            if preset {
                                requested.preset == reported.preset
                            } else {
                                requested.bands == reported.bands
                            }
                        },
                    );
                }
            });
        } else {
            debug!("ten-band equalizer report from a model without it ignored");
        }
        self.replies.report(Want::Equalizer, pushed);
    }

    /// Puts `error` in the reading of the equalizer this link reads, if it reads one.
    fn equalizer_error(&mut self, error: ReadError) {
        let (six, ten) = (self.equalizer_on(), self.ten_bands_on());
        self.state.send_modify(|s| {
            if six {
                s.equalizer = Reading::Error(error);
            } else if ten {
                s.ten_band_equalizer = Some(Reading::Error(error));
            }
        });
    }

    /// A message that did not decode: the reading it belongs to becomes an error (rule A9: the
    /// session goes on).
    fn apply_error(&mut self, kind: MessageType, payload: &[u8], error: &MessageError) {
        debug!(%error, "message did not decode");
        // A garbled notification is never a reply: it pays no owed GET and decides no write.
        let pushed = self.protocol.is_notification(kind, payload);
        let Some(failed) = self.protocol.failed_reading(kind, payload) else {
            // Opcodes that belong to no reading. An undecodable protocol info is not an answer
            // either: the ask goes on (re-asked after 5 s, up to three times).
            return;
        };
        let reading_error = read_error(error);
        match failed {
            Failed::Support(want) => {
                self.support_error = Some(support_read_error(error));
                self.replies.bump(want);
            }
            Failed::Setting(want) => self.setting_failed(want, error, pushed),
            Failed::Firmware => {
                self.state
                    .send_modify(|s| s.firmware = Reading::Error(reading_error));
                self.replies.bump(Want::Firmware);
            }
            Failed::Battery(named) => {
                let kinds = match named {
                    Some(kind) => vec![kind],
                    None => self.askable_kinds(),
                };
                for kind in kinds {
                    for part in parts_of(kind) {
                        if self.model.parts.contains(part) {
                            self.set_part(*part, Reading::Error(reading_error.clone()));
                        }
                    }
                    self.replies.report(Want::Battery(kind), pushed);
                }
            }
            Failed::Listening => self.listening_undecodable(reading_error, pushed),
            Failed::Equalizer => self.equalizer_undecodable(reading_error, pushed),
        }
    }

    /// An undecodable listening-mode reply: held while a write waits for its read-back.
    fn listening_undecodable(&mut self, error: ReadError, pushed: bool) {
        if self.hold_report(Want::Listening, pushed) {
            debug!("undecodable reply held: a write waits for its read-back");
        } else if self.listening_on() {
            self.state
                .send_modify(|s| s.listening = Reading::Error(error));
        }
        self.replies.report(Want::Listening, pushed);
    }

    /// An undecodable equalizer reply: held while a write waits for its read-back.
    fn equalizer_undecodable(&mut self, error: ReadError, pushed: bool) {
        if self.hold_report(Want::Equalizer, pushed) {
            debug!("undecodable reply held: a write waits for its read-back");
        } else {
            self.equalizer_error(error);
        }
        self.replies.report(Want::Equalizer, pushed);
    }

    /// Sets the reading of one battery part, keeping the model's part order.
    fn set_part(&mut self, part: Part, reading: Reading<Battery>) {
        let parts = self.model.parts;
        if !parts.contains(&part) {
            debug!(?part, "battery of a part the model does not list ignored");
            return;
        }
        self.state.send_modify(|s| {
            match s.battery.iter_mut().find(|p| p.part == part) {
                Some(entry) => entry.reading = reading,
                None => s.battery.push(PartReading { part, reading }),
            }
            s.battery
                .sort_by_key(|p| parts.iter().position(|q| *q == p.part));
        });
    }

    fn unread(&mut self, want: Want, error: &ReadError) {
        // A reading whose request the wire guard turns off was never asked: it is `Unsupported`
        // with the guard's reason, not an error about a device that was never questioned.
        //
        // Before a v2 device's support list is known, the battery, noise-control and equalizer
        // requests have no id yet (the list picks it), so nothing is said to be turned off: the
        // reading is the error that stopped the init.
        let list_unknown = matches!(self.protocol, Protocol::V2 { context: None });
        let request = match want {
            Want::Battery(_) | Want::Listening | Want::Equalizer if list_unknown => None,
            Want::Battery(kind) => Some(Request::Battery(kind)),
            Want::Listening => Some(self.nc_asm_read()),
            Want::Equalizer => Some(Request::Equalizer),
            Want::Protocol
            | Want::Support
            | Want::Support2
            | Want::Firmware
            | Want::SpeakToChat
            | Want::SpeakToChatConfig
            | Want::Dsee
            | Want::PauseWhenTakenOff
            | Want::AutoPowerOff
            | Want::VoiceNotifications
            | Want::PairedHosts
            | Want::TouchFunctions
            | Want::NcCycle
            | Want::Listed(_)
            | Want::TouchChoices
            | Want::GeneralName(_)
            | Want::ListedAvailable(_) => setting_request(want),
        };
        if let Some(reason) = request.and_then(|r| self.guard_off(&r)) {
            self.mark_off(want, reason);
            return;
        }
        match want {
            Want::Protocol | Want::Support | Want::Support2 => {}
            Want::Firmware => self
                .state
                .send_modify(|s| s.firmware = Reading::Error(error.clone())),
            Want::Battery(kind) => {
                for part in parts_of(kind) {
                    if self.model.parts.contains(part) {
                        self.set_part(*part, Reading::Error(error.clone()));
                    }
                }
            }
            Want::Listening => self
                .state
                .send_modify(|s| s.listening = Reading::Error(error.clone())),
            Want::Equalizer => self.equalizer_error(error.clone()),
            Want::SpeakToChat
            | Want::SpeakToChatConfig
            | Want::Dsee
            | Want::PauseWhenTakenOff
            | Want::AutoPowerOff
            | Want::VoiceNotifications
            | Want::PairedHosts
            | Want::TouchFunctions
            | Want::NcCycle
            | Want::Listed(_)
            | Want::TouchChoices
            | Want::GeneralName(_)
            | Want::ListedAvailable(_) => self.setting_unread(want, error),
        }
    }

    /// Init gave up: every reading the init would have read becomes `Error(error)` (`NoReply`
    /// when the device did not answer, a typed error when it answered with a list we cannot
    /// read), except the firmware, which is `NoReply` if its reply did not arrive
    /// (`firmware_before` is the reply count at init start).
    fn init_failed(&mut self, firmware_before: u32, error: &ReadError) {
        if self.replies.get(Want::Firmware) == firmware_before {
            self.unread(Want::Firmware, &ReadError::NoReply);
        }
        if !self.listed() {
            // An empty v2 list: the other readings are unsupported, not unanswered.
            return;
        }
        for kind in self.askable_kinds() {
            self.unread(Want::Battery(kind), error);
        }
        if self.listening_on() {
            self.unread(Want::Listening, error);
        }
        if self.equalizer_on() || self.ten_bands_on() {
            self.unread(Want::Equalizer, error);
        }
        for want in SETTING_READS {
            if self.setting_on(want) {
                self.unread(want, error);
            }
        }
    }

    /// The session ends: every value turns stale, a pending write is not confirmed, queued
    /// writes are refused.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        let link = match stop {
            Stop::LinkLost => LinkState::Lost { at: now },
            Stop::Closed => LinkState::NotConnected {
                last_seen: Some(now),
            },
        };
        self.state.send_modify(|s| {
            s.awaiting_first_read = false;
            s.link = link;
            s.silence = Silence::Answering;
            update(&mut s.listening, time_out);
            update(&mut s.equalizer, time_out);
            if let Some(reading) = s.ten_band_equalizer.as_mut() {
                update(reading, time_out);
            }
            update(&mut s.speak_to_chat, time_out);
            update(&mut s.speak_to_chat_config, time_out);
            update(&mut s.dsee, time_out);
            update(&mut s.pause_when_taken_off, time_out);
            update(&mut s.auto_power_off, time_out);
            update(&mut s.voice_notifications, time_out);
            update(&mut s.touch_functions, time_out);
            update(&mut s.nc_cycle, time_out);
            for reading in s.listed.values_mut() {
                update(reading, time_out);
            }
            make_all_stale(s, now);
        });
        if let Some(write) = self.write.take() {
            let _ = write.reply.send(Ok(WriteOutcome::NotConfirmed));
        }
        self.commands.close();
        let mut left: Vec<SessionCommand> = self.deferred.drain(..).collect();
        while let Ok(command) = self.commands.try_recv() {
            left.push(command);
        }
        for command in left {
            match command {
                SessionCommand::Set(_, reply) => {
                    let _ = reply.send(Err(ApiError::NotConnected));
                }
                SessionCommand::Refresh | SessionCommand::Allow(_) | SessionCommand::Close => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
