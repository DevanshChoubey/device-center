// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonySocketV1.js, sonySocketBase.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Sony protocol v1 session: init exchange, ACKs, reads, confirmed writes, stale on drop.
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
//!   window we send the matching GET (unless a report already arrived) and wait 5 s for a reply or
//!   notification. Upstream sets and forgets.
//! - Out-of-range values become typed errors on that reading; nothing is clamped (rule A1).
//! - When the session starts, readings that said another app holds the control channel go back
//!   to "not read on this link yet" (rule A1): this session holds the channel now.
//! - A bud or the case reporting level 0 becomes `Error(NotReported)` for that part (rules A1,
//!   A2). Upstream skips a bud at 0, keeping its old level, and shows a case at 0 as 0%.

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
    Message, MessageError, NcAsmSetting, Request, asm_type_for, auto_power_off_from, decode,
};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod values;
mod write;

use self::values::{
    Replies, Want, battery_kind, battery_kinds, freshness, gate, observe, parts_of, read_error,
    text_read_error, time_out, unsupported, update,
};
use self::write::PendingWrite;
use super::{COMMAND_CAPACITY, SessionCommand};
use crate::manager::{EVENTS_CLOSED_HINT, REFUSAL_RETRY_HINT};
use crate::{ApiError, DeviceSnapshot, Equalizer, PairedHost, WriteOutcome};

/// How long to wait for the ACK of a request (`sonySocketBase.js` `_sendAndWaitAck`).
const ACK_WAIT: Duration = Duration::from_millis(300);
/// How long to wait for a reply (`sonySocketBase.js` `waitForResponse` default).
const REPLY_WAIT: Duration = Duration::from_secs(5);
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

/// The settings read at init after the state, in read order.
const SETTING_READS: [Want; 7] = [
    Want::VoiceNotifications,
    Want::Dsee,
    Want::PauseWhenTakenOff,
    Want::AutoPowerOff,
    Want::SpeakToChat,
    Want::SpeakToChatConfig,
    Want::PairedHosts,
];

// Reply and notification opcodes (`sonyConfig.js` `PayloadTypeV1T1`), used only to tell which
// reading a message that failed to decode belonged to.
const OP_RET_DEVICE_INFO: u8 = 0x05;
const OP_RET_BATTERY: u8 = 0x11;
const OP_NTFY_BATTERY: u8 = 0x13;
const OP_RET_EQ: u8 = 0x57;
const OP_NTFY_EQ: u8 = 0x59;
const OP_RET_NC_ASM: u8 = 0x67;
const OP_NTFY_NC_ASM: u8 = 0x69;
const OP_RET_SYSTEM_PARAM: u8 = 0xF7;
const OP_NTFY_SYSTEM_PARAM: u8 = 0xF9;
const OP_RET_SYSTEM_EXT: u8 = 0xFB;
const OP_NTFY_SYSTEM_EXT: u8 = 0xFD;
const OP_RET_AUDIO_PARAM: u8 = 0xE7;
const OP_NTFY_AUDIO_PARAM: u8 = 0xE9;
// Parameter ids inside the system families (`sonyConfig.js`).
const PARAM_PAUSE: u8 = 0x03;
const PARAM_AUTO_POWER_OFF: u8 = 0x04;
const PARAM_SPEAK_TO_CHAT: u8 = 0x05;
// Command-2 reply and notification opcodes (`sonyConfig.js` `PayloadTypeV1T2`).
const OP2_RET_PAIRED_HOSTS: u8 = 0x37;
const OP2_NTFY_PAIRED_HOSTS: u8 = 0x39;
const OP2_RET_VOICE_NOTIFICATIONS: u8 = 0x47;
const OP2_NTFY_VOICE_NOTIFICATIONS: u8 = 0x49;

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
    } else {
        unsupported(FEATURE_EQUALIZER, model)
    };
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
}

/// Every reading of `model` becomes `error`, except features the model lacks, which are
/// `Unsupported` exactly as a running session shows them. Used while no session can run (the
/// control channel is busy, or the device went away).
pub(crate) fn unreadable(s: &mut DeviceSnapshot, model: &ModelEntry, error: &ReadError) {
    fill(s, model, &Why::Error(error));
}

/// Like [`unreadable`], but the OS refused the open: every reading becomes `Unsupported` with
/// `reason` and the retry hint, so the user sees why and what to do.
pub(crate) fn refused(s: &mut DeviceSnapshot, model: &ModelEntry, reason: &str) {
    let text = format!("{reason} {REFUSAL_RETRY_HINT}");
    fill(s, model, &Why::Refused(&text));
}

/// Like [`refused`], but the Bluetooth event stream has ended too: the reason carries
/// `EVENTS_CLOSED_HINT` instead of the retry hint, because the link itself is now unknown.
pub(crate) fn refused_events_closed(s: &mut DeviceSnapshot, model: &ModelEntry, reason: &str) {
    let text = format!("{reason} {EVENTS_CLOSED_HINT}");
    fill(s, model, &Why::Refused(&text));
}

/// Whether the model has automatic power off (when taken off, or by time).
fn auto_power_off_on(model: &ModelEntry) -> bool {
    model.caps.auto_power_off_by_time || model.caps.auto_power_off_when_taken_off
}

/// Whether the model has the feature behind `want`: the settings read after the state.
fn has_setting(model: &ModelEntry, want: Want) -> bool {
    let caps = &model.caps;
    match want {
        Want::SpeakToChat => caps.speak_to_chat,
        Want::SpeakToChatConfig => caps.speak_to_chat_config,
        Want::Dsee => caps.audio_upsampling,
        Want::PauseWhenTakenOff => caps.pause_when_taken_off,
        Want::AutoPowerOff => auto_power_off_on(model),
        Want::VoiceNotifications => caps.voice_notifications,
        Want::PairedHosts => caps.dual_connection.is_some(),
        Want::Protocol
        | Want::Support
        | Want::Firmware
        | Want::Battery(_)
        | Want::Listening
        | Want::Equalizer => false,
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
        Want::Protocol
        | Want::Support
        | Want::Firmware
        | Want::Battery(_)
        | Want::Listening
        | Want::Equalizer => None,
    }
}

/// The setting a command payload that did not decode belongs to, from its opcode and (for the
/// system families) its parameter id.
fn failed_setting(kind: MessageType, payload: &[u8]) -> Option<Want> {
    let opcode = payload.first().copied()?;
    let param = payload.get(1).copied();
    match kind {
        MessageType::Command1 => match (opcode, param) {
            (OP_RET_SYSTEM_PARAM | OP_NTFY_SYSTEM_PARAM, Some(PARAM_PAUSE)) => {
                Some(Want::PauseWhenTakenOff)
            }
            (OP_RET_SYSTEM_PARAM | OP_NTFY_SYSTEM_PARAM, Some(PARAM_AUTO_POWER_OFF)) => {
                Some(Want::AutoPowerOff)
            }
            (OP_RET_SYSTEM_PARAM | OP_NTFY_SYSTEM_PARAM, Some(PARAM_SPEAK_TO_CHAT)) => {
                Some(Want::SpeakToChat)
            }
            (OP_RET_SYSTEM_EXT | OP_NTFY_SYSTEM_EXT, Some(PARAM_SPEAK_TO_CHAT)) => {
                Some(Want::SpeakToChatConfig)
            }
            // Upstream accepts only parameter type 01 for DSEE; accepting 02 too is a recorded local
            // ruling, pending a hardware capture.
            (OP_RET_AUDIO_PARAM | OP_NTFY_AUDIO_PARAM, _) => Some(Want::Dsee),
            _ => None,
        },
        MessageType::Command2 => match opcode {
            OP2_RET_VOICE_NOTIFICATIONS | OP2_NTFY_VOICE_NOTIFICATIONS => {
                Some(Want::VoiceNotifications)
            }
            OP2_RET_PAIRED_HOSTS | OP2_NTFY_PAIRED_HOSTS => Some(Want::PairedHosts),
            _ => None,
        },
        MessageType::Ack | MessageType::Unknown(_) => None,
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
    not_read_yet(&mut s.speak_to_chat);
    not_read_yet(&mut s.speak_to_chat_config);
    not_read_yet(&mut s.dsee);
    not_read_yet(&mut s.pause_when_taken_off);
    not_read_yet(&mut s.auto_power_off);
    not_read_yet(&mut s.voice_notifications);
    not_read_yet(&mut s.paired_hosts);
}

fn not_read_yet<T>(reading: &mut Reading<T>) {
    match reading {
        Reading::Error(
            ReadError::NotConnected | ReadError::ControlChannelBusy | ReadError::NotReported,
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
    /// The init exchange completed on this link at least once.
    initialised: bool,
}

impl Session {
    fn new(
        link: Link,
        model: &'static ModelEntry,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
    ) -> Self {
        Self {
            rx: link.rx,
            tx: link.tx,
            decoder: Decoder::new(),
            inbox: VecDeque::new(),
            seq: 0,
            acked: false,
            model,
            clock,
            state,
            commands,
            deferred: VecDeque::new(),
            asm_type: None,
            replies: Replies::default(),
            write: None,
            initialised: false,
        }
    }

    fn listening_on(&self) -> bool {
        self.model.caps.ambient_sound_control
    }

    fn equalizer_on(&self) -> bool {
        self.model.caps.equalizer_six_bands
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
        self.idle().await
    }

    /// Link up: mark the link connected and the features the model lacks unsupported.
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        let (listening_on, equalizer_on) = (self.listening_on(), self.equalizer_on());
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            // Rule A2 by construction: whatever the caller seeded is not current until the
            // device reports it on this link.
            make_all_stale(s, now);
            reset_for_new_link(s);
            if !listening_on {
                s.listening = unsupported(FEATURE_LISTENING, model);
            }
            if !equalizer_on {
                s.equalizer = unsupported(FEATURE_EQUALIZER, model);
            }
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
        });
    }

    async fn init(&mut self) -> Result<(), Stop> {
        let firmware = (Want::Firmware, self.replies.get(Want::Firmware));
        if !self.ask(&Request::ProtocolInfo, Want::Protocol).await? {
            debug!("protocol info not answered; init failed");
            self.init_failed(firmware.1);
            return Ok(());
        }
        self.send_request(&Request::Firmware).await?;
        if !self.ask(&Request::SupportFunctions, Want::Support).await? {
            debug!("support functions not answered; init failed");
            self.init_failed(firmware.1);
            return Ok(());
        }
        self.read_state(vec![firmware]).await?;
        self.read_settings().await?;
        self.initialised = true;
        Ok(())
    }

    /// Sends `request` and waits 5 s for its reply, up to three times.
    async fn ask(&mut self, request: &Request, want: Want) -> Result<bool, Stop> {
        for attempt in 1..=INIT_ATTEMPTS {
            let before = self.replies.get(want);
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
        for kind in battery_kinds(self.model.parts) {
            requests.push((Request::Battery(kind), Want::Battery(kind)));
        }
        if self.equalizer_on() {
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
            if let Some(request) = setting_request(want).filter(|_| has_setting(self.model, want)) {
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
            wanted.push((want, self.replies.get(want)));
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
                self.no_reply(want);
            }
        }
        Ok(())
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
            tokio::select! {
                chunk = self.rx.recv() => self.receive(chunk)?,
                command = self.commands.recv() => match command {
                    Some(command) => self.command(command).await?,
                    None => return Err(Stop::Closed),
                },
            }
        }
    }

    async fn command(&mut self, command: SessionCommand) -> Result<(), Stop> {
        match command {
            SessionCommand::Set(setting, reply) => self.set(setting, reply).await,
            SessionCommand::Refresh if self.asm_type.is_some() => {
                self.read_state(Vec::new()).await?;
                self.read_settings().await
            }
            SessionCommand::Refresh => self.init().await,
            SessionCommand::Close => Err(Stop::Closed),
        }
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
                Ok(frame) => self.inbox.push_back(frame),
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
        match request.payload(&self.model.caps) {
            Ok(payload) => self.send_payload(request.message_type(), payload).await,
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
        self.seq = 1u8.wrapping_sub(self.seq);
        self.acked = false;
        let sent_at = Instant::now();
        self.write(encode(&frame)).await?;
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
        self.write(encode(&ack)).await
    }

    fn apply_payload(&mut self, kind: MessageType, payload: &[u8]) {
        match decode(kind, payload) {
            Ok(message) => self.apply(message),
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
                self.replies.bump(Want::Firmware);
            }
            Message::SupportFunctions(ids) => {
                self.asm_type = Some(asm_type_for(&ids));
                self.replies.bump(Want::Support);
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
                self.replies.bump(Want::Battery(kind));
            }
            Message::NcAsm { setting, pushed } => self.apply_listening(setting, pushed, now),
            Message::Equalizer {
                preset,
                bands,
                pushed,
            } => self.apply_equalizer(Equalizer { preset, bands }, pushed, now),
            message @ (Message::SpeakToChat { .. }
            | Message::SpeakToChatConfig { .. }
            | Message::PauseWhenTakenOff { .. }
            | Message::Dsee { .. }
            | Message::VoiceNotifications { .. }
            | Message::AutoPowerOff { .. }
            | Message::PairedHosts { .. }) => self.apply_settings_message(message, now),
            Message::Unknown { opcode, len } => debug!(opcode, len, "message not handled"),
        }
    }

    /// A report of one of the settings read after the state.
    fn apply_settings_message(&mut self, message: Message, now: Timestamp) {
        match message {
            Message::SpeakToChat { enabled, pushed } => {
                self.apply_setting(Want::SpeakToChat, enabled, pushed, now, |s| {
                    &mut s.speak_to_chat
                });
            }
            Message::SpeakToChatConfig { config, pushed } => {
                self.apply_setting(Want::SpeakToChatConfig, config, pushed, now, |s| {
                    &mut s.speak_to_chat_config
                });
            }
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
            } => match auto_power_off_from(state, time, self.model.caps.auto_power_off_by_time) {
                Ok(setting) => {
                    self.apply_setting(Want::AutoPowerOff, setting, pushed, now, |s| {
                        &mut s.auto_power_off
                    });
                }
                Err(error) => {
                    debug!(%error, "auto power off did not decode");
                    self.fail_setting(Want::AutoPowerOff, read_error(&error), |s| {
                        &mut s.auto_power_off
                    });
                }
            },
            // The hosts hold addresses and names: the address is dropped here, and nothing but
            // the count is logged.
            Message::PairedHosts { hosts, pushed } => {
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
                self.replies.bump(Want::PairedHosts);
            }
            Message::ProtocolInfo { .. }
            | Message::Firmware(_)
            | Message::SupportFunctions(_)
            | Message::Battery { .. }
            | Message::NcAsm { .. }
            | Message::Equalizer { .. }
            | Message::Unknown { .. } => {}
        }
    }

    fn apply_listening(&mut self, setting: NcAsmSetting, pushed: bool, now: Timestamp) {
        if self.listening_on() {
            self.state
                .send_modify(|s| observe(&mut s.listening, setting, freshness(pushed, now)));
        } else {
            debug!("noise-control report from a model without it ignored");
        }
        self.replies.bump(Want::Listening);
    }

    /// The device reported `value` for a setting: it is the confirmed value now. A report for a
    /// feature the model lacks is ignored.
    fn apply_setting<T: PartialEq>(
        &mut self,
        want: Want,
        value: T,
        pushed: bool,
        now: Timestamp,
        pick: fn(&mut DeviceSnapshot) -> &mut Reading<WriteState<T>>,
    ) {
        if has_setting(self.model, want) {
            let freshness = freshness(pushed, now);
            self.state
                .send_modify(|s| observe(pick(s), value, freshness));
        } else {
            debug!("setting report from a model without it ignored");
        }
        self.replies.bump(want);
    }

    /// A report for a setting did not decode: that reading becomes `error` (not on a model
    /// without the feature) and counts as an answer.
    fn fail_setting<T>(
        &mut self,
        want: Want,
        error: ReadError,
        pick: fn(&mut DeviceSnapshot) -> &mut Reading<T>,
    ) {
        if has_setting(self.model, want) {
            self.state.send_modify(|s| *pick(s) = Reading::Error(error));
        }
        self.replies.bump(want);
    }

    /// The setting `want` is unanswered: its reading becomes `Error(NoReply)`.
    fn setting_no_reply(&mut self, want: Want) {
        self.state.send_modify(|s| match want {
            Want::SpeakToChat => s.speak_to_chat = Reading::Error(ReadError::NoReply),
            Want::SpeakToChatConfig => s.speak_to_chat_config = Reading::Error(ReadError::NoReply),
            Want::Dsee => s.dsee = Reading::Error(ReadError::NoReply),
            Want::PauseWhenTakenOff => s.pause_when_taken_off = Reading::Error(ReadError::NoReply),
            Want::AutoPowerOff => s.auto_power_off = Reading::Error(ReadError::NoReply),
            Want::VoiceNotifications => s.voice_notifications = Reading::Error(ReadError::NoReply),
            Want::PairedHosts => s.paired_hosts = Reading::Error(ReadError::NoReply),
            Want::Protocol
            | Want::Support
            | Want::Firmware
            | Want::Battery(_)
            | Want::Listening
            | Want::Equalizer => {}
        });
    }

    /// A setting message that did not decode: the reading it belongs to becomes an error.
    fn setting_failed(&mut self, want: Want, error: &MessageError) {
        let reading_error = read_error(error);
        match want {
            Want::SpeakToChat => {
                self.fail_setting(want, reading_error, |s| &mut s.speak_to_chat);
            }
            Want::SpeakToChatConfig => {
                self.fail_setting(want, reading_error, |s| &mut s.speak_to_chat_config);
            }
            Want::Dsee => self.fail_setting(want, reading_error, |s| &mut s.dsee),
            Want::PauseWhenTakenOff => {
                self.fail_setting(want, reading_error, |s| &mut s.pause_when_taken_off);
            }
            Want::AutoPowerOff => {
                self.fail_setting(want, reading_error, |s| &mut s.auto_power_off);
            }
            Want::VoiceNotifications => {
                self.fail_setting(want, reading_error, |s| &mut s.voice_notifications);
            }
            Want::PairedHosts => {
                let reading_error = text_read_error(error, "host name text");
                self.fail_setting(want, reading_error, |s| &mut s.paired_hosts);
            }
            Want::Protocol
            | Want::Support
            | Want::Firmware
            | Want::Battery(_)
            | Want::Listening
            | Want::Equalizer => {}
        }
    }

    fn apply_equalizer(&mut self, equalizer: Equalizer, pushed: bool, now: Timestamp) {
        if self.equalizer_on() {
            self.state
                .send_modify(|s| observe(&mut s.equalizer, equalizer, freshness(pushed, now)));
        } else {
            debug!("equalizer report from a model without it ignored");
        }
        self.replies.bump(Want::Equalizer);
    }

    /// A message that did not decode: the reading it belongs to becomes an error (rule A9: the
    /// session goes on).
    fn apply_error(&mut self, kind: MessageType, payload: &[u8], error: &MessageError) {
        debug!(%error, "message did not decode");
        if let Some(want) = failed_setting(kind, payload) {
            self.setting_failed(want, error);
            return;
        }
        if kind != MessageType::Command1 {
            // Only the settings above have command-2 readings.
            return;
        }
        let reading_error = read_error(error);
        match payload.first().copied() {
            // An undecodable protocol info is not an answer: the ask goes on (re-asked after
            // 5 s, up to three times). Other opcodes belong to no reading.
            Some(OP_RET_DEVICE_INFO) => {
                self.state
                    .send_modify(|s| s.firmware = Reading::Error(reading_error));
                self.replies.bump(Want::Firmware);
            }
            Some(OP_RET_BATTERY | OP_NTFY_BATTERY) => {
                let kinds = match payload.get(1).copied().and_then(battery_kind) {
                    Some(kind) => vec![kind],
                    None => battery_kinds(self.model.parts),
                };
                for kind in kinds {
                    for part in parts_of(kind) {
                        if self.model.parts.contains(part) {
                            self.set_part(*part, Reading::Error(reading_error.clone()));
                        }
                    }
                    self.replies.bump(Want::Battery(kind));
                }
            }
            Some(OP_RET_NC_ASM | OP_NTFY_NC_ASM) => {
                if self.listening_on() {
                    self.state
                        .send_modify(|s| s.listening = Reading::Error(reading_error));
                }
                self.replies.bump(Want::Listening);
            }
            Some(OP_RET_EQ | OP_NTFY_EQ) => {
                if self.equalizer_on() {
                    self.state
                        .send_modify(|s| s.equalizer = Reading::Error(reading_error));
                }
                self.replies.bump(Want::Equalizer);
            }
            Some(_) | None => {}
        }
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

    fn no_reply(&mut self, want: Want) {
        match want {
            Want::Protocol | Want::Support => {}
            Want::Firmware => self
                .state
                .send_modify(|s| s.firmware = Reading::Error(ReadError::NoReply)),
            Want::Battery(kind) => {
                for part in parts_of(kind) {
                    if self.model.parts.contains(part) {
                        self.set_part(*part, Reading::Error(ReadError::NoReply));
                    }
                }
            }
            Want::Listening => self
                .state
                .send_modify(|s| s.listening = Reading::Error(ReadError::NoReply)),
            Want::Equalizer => self
                .state
                .send_modify(|s| s.equalizer = Reading::Error(ReadError::NoReply)),
            Want::SpeakToChat
            | Want::SpeakToChatConfig
            | Want::Dsee
            | Want::PauseWhenTakenOff
            | Want::AutoPowerOff
            | Want::VoiceNotifications
            | Want::PairedHosts => self.setting_no_reply(want),
        }
    }

    /// Init gave up: every reading the init would have read becomes `NoReply`, except the
    /// firmware if its reply already arrived (`firmware_before` is the reply count at init start).
    fn init_failed(&mut self, firmware_before: u32) {
        if self.replies.get(Want::Firmware) == firmware_before {
            self.no_reply(Want::Firmware);
        }
        for kind in battery_kinds(self.model.parts) {
            self.no_reply(Want::Battery(kind));
        }
        if self.listening_on() {
            self.no_reply(Want::Listening);
        }
        if self.equalizer_on() {
            self.no_reply(Want::Equalizer);
        }
        for want in SETTING_READS {
            if has_setting(self.model, want) {
                self.no_reply(want);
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
            s.link = link;
            update(&mut s.listening, time_out);
            update(&mut s.equalizer, time_out);
            update(&mut s.speak_to_chat, time_out);
            update(&mut s.speak_to_chat_config, time_out);
            update(&mut s.dsee, time_out);
            update(&mut s.pause_when_taken_off, time_out);
            update(&mut s.auto_power_off, time_out);
            update(&mut s.voice_notifications, time_out);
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
                SessionCommand::Refresh | SessionCommand::Close => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
