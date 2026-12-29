//! Melomania Connect sessions. Commands and values are derived from Cambridge's Connect app;
//! these models have not been tested on hardware.
use super::{
    SessionCommand,
    reading::{first_read_over, observe, time_out, update},
    sony_v1::SessionEnd,
};
use crate::cambridge::{CambridgeReadings, CambridgeSetting};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT, Setting, WriteOutcome};
use dc_core::{
    Battery, Clock, Freshness, LinkState, Part, PartReading, Percent, ReadError, Reading,
    WriteState,
};
use dc_protocol::cambridge::{
    frame::{Decoder, VENDOR},
    guard::encode_connect,
    models::connect_caps,
};
use dc_transport::Link;
use std::collections::{HashMap, VecDeque};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep_until};

const GAP: Duration = Duration::from_millis(100);
// Replies have no transaction ID. After a read times out, discard its late replies for this
// additional period before an explicit refresh may ask again. This is a bounded assumption,
// not proof that the device cannot send an older response after the period has elapsed.
const LATE_REPLY_QUARANTINE: Duration = Duration::from_secs(30);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value {
    Byte(u8),
    Bool(bool),
    Seconds(u32),
}
struct Pending {
    set: u16,
    read: u16,
    value: Value,
    matches: u8,
    due: Instant,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}
struct Request {
    id: u16,
    payload: Vec<u8>,
    read: bool,
}
struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    clock: Clock,
    model: &'static str,
    queue: VecDeque<Request>,
    outstanding: HashMap<u16, Instant>,
    next_send: Instant,
    first_due: Instant,
    write: Option<Pending>,
    api: Option<(u8, u8)>,
    initialised: bool,
}

pub(crate) async fn run_cambridge_connect(
    link: Link,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    model: &'static str,
) -> SessionEnd {
    let now = clock.now();
    state.send_modify(|s| {
        if s.cambridge.is_none() {
            crate::cambridge::cambridge_unreadable(s, &ReadError::NotReadYet);
        }
        s.make_stale(now);
        for part in &mut s.battery {
            not_read_yet(&mut part.reading);
        }
        not_read_yet(&mut s.firmware);
        if let Some(c) = &mut s.cambridge {
            reset_errors(c);
        }
        s.link = LinkState::Connected { since: now };
        s.awaiting_first_read = true;
    });
    let mut session = Session {
        rx: link.rx,
        tx: link.tx,
        decoder: Decoder::new(),
        state,
        commands,
        clock,
        model,
        queue: VecDeque::new(),
        outstanding: HashMap::new(),
        next_send: Instant::now(),
        first_due: Instant::now()
            .checked_add(REPLY_WAIT)
            .and_then(|t| t.checked_add(Duration::from_secs(2)))
            .unwrap_or_else(Instant::now),
        write: None,
        api: None,
        initialised: false,
    };
    session.refresh();
    let lost = session.serve().await;
    session.finish(lost);
    SessionEnd {
        initialised: session.initialised,
    }
}

impl Session {
    fn queue_read(&mut self, id: u16) {
        if !self.outstanding.contains_key(&id) && !self.queue.iter().any(|q| q.read && q.id == id) {
            self.queue.push_back(Request {
                id,
                payload: vec![],
                read: true,
            });
        }
    }
    fn refresh(&mut self) {
        for id in [0x0002, 0x0003, 0x0004, 0x0009, 0x0010, 0x0201, 0x0207] {
            self.queue_read(id);
        }
        let Some(caps) = connect_caps(self.model) else {
            return;
        };
        if caps.mono {
            self.queue_read(0x0209);
        }
        if caps.sleep {
            self.queue_read(0x020b);
        }
        // These are added after the API-level response confirms availability.
        if caps.loudness && self.api.is_some_and(|v| v >= (1, 14)) {
            self.queue_read(0x0015);
        }
        if caps.side_tone && self.api.is_some_and(|v| v >= (1, 17)) {
            self.queue_read(0x001a);
        }
    }
    async fn serve(&mut self) -> bool {
        loop {
            let send_at = if self.queue.is_empty() {
                None
            } else {
                Some(self.next_send)
            };
            let write_at = self.write.as_ref().map(|p| p.due);
            let first = if self.state.borrow().awaiting_first_read {
                Some(self.first_due)
            } else {
                None
            };
            let due = [send_at, write_at, first].into_iter().flatten().min();
            tokio::select! {
                chunk = self.rx.recv() => match chunk { Some(bytes) => self.receive(&bytes), None => return true },
                cmd = self.commands.recv() => match cmd {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply),
                    Some(SessionCommand::Refresh) => {
                        let now = Instant::now();
                        self.outstanding.retain(|_, sent| now.duration_since(*sent) < REPLY_WAIT.checked_add(LATE_REPLY_QUARANTINE).unwrap_or(Duration::MAX));
                        self.refresh();
                    },
                    Some(SessionCommand::Allow(_)) => {},
                    Some(SessionCommand::Close) | None => return false,
                },
                () = wait(due) => {
                    let now = Instant::now();
                    if self.state.borrow().awaiting_first_read && now >= self.first_due { self.first_timeout(); }
                    if self.write.as_ref().is_some_and(|p| now >= p.due) { self.end_write(WriteOutcome::NotConfirmed); }
                    if !self.queue.is_empty() && now >= self.next_send {
                        let Some(q) = self.queue.pop_front() else { continue; };
                        if let Ok(frame) = encode_connect(self.model, q.id, &q.payload) {
                            if self.tx.send(frame).await.is_err() { return true; }
                            if q.read { self.outstanding.insert(q.id, Instant::now()); }
                        }
                        self.next_send = Instant::now().checked_add(GAP).unwrap_or_else(Instant::now);
                    }
                }
            }
        }
    }
    fn set(&mut self, setting: Setting, reply: oneshot::Sender<Result<WriteOutcome, ApiError>>) {
        let result = self.prepare(setting);
        match result {
            Ok((set, read, value, payload)) => {
                self.state.send_modify(|s| {
                    if let Some(c) = &mut s.cambridge {
                        mark_pending(c, read, value, self.clock.now());
                    }
                });
                self.write = Some(Pending {
                    set,
                    read,
                    value,
                    matches: 0,
                    due: Instant::now()
                        .checked_add(REPLY_WAIT)
                        .and_then(|t| t.checked_add(GAP))
                        .unwrap_or_else(Instant::now),
                    reply,
                });
                self.queue.push_front(Request {
                    id: read,
                    payload: vec![],
                    read: true,
                });
                self.queue.push_front(Request {
                    id: set,
                    payload,
                    read: false,
                });
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    }
    fn prepare(&self, setting: Setting) -> Result<(u16, u16, Value, Vec<u8>), ApiError> {
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let Setting::Cambridge(setting) = setting else {
            return Err(ApiError::FeatureNotOnModel {
                feature: "settings of another brand",
                model: self.model,
            });
        };
        let (set, read, value, payload) = match setting {
            CambridgeSetting::AmbientMode(v) if v <= 6 => (0x000f, 0x0010, Value::Byte(v), vec![v]),
            CambridgeSetting::AutoPowerOff(v @ (0 | 1800 | 3600)) => (
                0x0008,
                0x0009,
                Value::Seconds(v),
                match v {
                    1800 => vec![0, 30, 0],
                    3600 => vec![1, 0, 0],
                    _ => vec![0, 0, 0],
                },
            ),
            CambridgeSetting::GameMode(v) => (0x0200, 0x0201, Value::Bool(v), vec![u8::from(v)]),
            CambridgeSetting::WearDetect(v) => (0x0206, 0x0207, Value::Bool(v), vec![u8::from(v)]),
            CambridgeSetting::Mono(v) => (0x0208, 0x0209, Value::Bool(v), vec![u8::from(v)]),
            CambridgeSetting::SleepMode(v) => (0x020a, 0x020b, Value::Bool(v), vec![u8::from(v)]),
            CambridgeSetting::Loudness(v) => (0x0014, 0x0015, Value::Bool(v), vec![u8::from(v)]),
            CambridgeSetting::SideTone(v) => (0x0019, 0x001a, Value::Bool(v), vec![u8::from(v)]),
            CambridgeSetting::AmbientMode(_) | CambridgeSetting::AutoPowerOff(_) => {
                return Err(ApiError::InvalidValue {
                    what: "Cambridge setting",
                });
            }
            CambridgeSetting::NoiseControl(_) => {
                return Err(ApiError::FeatureNotOnModel {
                    feature: "legacy noise control",
                    model: self.model,
                });
            }
        };
        if encode_connect(self.model, set, &payload).is_err() {
            return Err(ApiError::FeatureNotOnModel {
                feature: "Cambridge setting",
                model: self.model,
            });
        }
        if (read == 0x0015 && self.api.is_none_or(|v| v < (1, 14)))
            || (read == 0x001a && self.api.is_none_or(|v| v < (1, 17)))
        {
            return Err(ApiError::StateUnknown {
                feature: "API version",
            });
        }
        if self.outstanding.contains_key(&read)
            || self.queue.iter().any(|q| q.id == read && q.read)
            || !self
                .state
                .borrow()
                .cambridge
                .as_ref()
                .is_some_and(|c| is_live(c, read))
        {
            return Err(ApiError::StateUnknown {
                feature: "Cambridge setting",
            });
        }
        Ok((set, read, value, payload))
    }
    #[allow(
        clippy::too_many_lines,
        reason = "Keep late reply filtering and ordered confirmation transitions together"
    )]
    fn receive(&mut self, bytes: &[u8]) {
        for frame in self.decoder.push(bytes) {
            if frame.vendor != VENDOR {
                continue;
            }
            let kind = frame.command & 0x0180;
            if kind != 0x0100 && kind != 0x0080 {
                continue;
            }
            let id = frame.command & !0x0180;
            if kind != 0x0100 {
                continue;
            }
            let Some(sent) = self.outstanding.get(&id).copied() else {
                continue;
            };
            // Expired questions stay quarantined, even when a late answer arrives. Only an
            // explicit refresh after the quarantine may replace them with a new question.
            if sent.elapsed() >= REPLY_WAIT {
                continue;
            }
            if self.write.as_ref().is_some_and(|p| Instant::now() >= p.due) {
                self.end_write(WriteOutcome::NotConfirmed);
                continue;
            }
            self.outstanding.remove(&id);
            let freshness = Freshness::Snapshot {
                read_at: self.clock.now(),
            };
            if id == 0x0002 {
                if let [major, minor] = frame.payload.as_slice() {
                    self.api = Some((*major, *minor));
                    let Some(caps) = connect_caps(self.model) else {
                        continue;
                    };
                    if caps.loudness && (*major, *minor) >= (1, 14) {
                        self.queue_read(0x0015);
                    }
                    if caps.side_tone && (*major, *minor) >= (1, 17) {
                        self.queue_read(0x001a);
                    }
                    self.initialised = true;
                } else {
                    self.outstanding.insert(id, sent);
                }
                continue;
            }
            if id == 0x0003 {
                if frame.payload.len() != 9 {
                    self.outstanding.insert(id, sent);
                    continue;
                }
                self.battery(&frame.payload, freshness);
                continue;
            }
            if id == 0x0004 {
                if let [a, b, c, d, e, f] = frame.payload.as_slice() {
                    self.state.send_modify(|s| {
                        s.firmware = Reading::Value {
                            value: format!("{a}.{b}.{c} / {d}.{e}.{f}"),
                            freshness,
                        }
                    });
                    self.initialised = true;
                } else {
                    self.outstanding.insert(id, sent);
                }
                continue;
            }
            let Some(caps) = connect_caps(self.model) else {
                continue;
            };
            if (id == 0x0209 && !caps.mono)
                || (id == 0x020b && !caps.sleep)
                || (id == 0x0015 && (!caps.loudness || self.api.is_none_or(|v| v < (1, 14))))
                || (id == 0x001a && (!caps.side_tone || self.api.is_none_or(|v| v < (1, 17))))
            {
                continue;
            }
            let value = match (id, frame.payload.as_slice()) {
                (0x0010, [v @ 0..=6]) => Some(Value::Byte(*v)),
                (0x0009, [h, m, s]) if *m < 60 && *s < 60 => Some(Value::Seconds(
                    u32::from(*h)
                        .saturating_mul(3600)
                        .saturating_add(u32::from(*m).saturating_mul(60))
                        .saturating_add(u32::from(*s)),
                )),
                (0x0201 | 0x0207 | 0x0209 | 0x020b | 0x0015 | 0x001a, [v @ 0..=1]) => {
                    Some(Value::Bool(*v == 1))
                }
                _ => None,
            };
            if let Some(value) = value {
                self.initialised = true;
                // Two separately requested matching readbacks reduce the chance that one delayed
                // duplicate reply confirms a write. The protocol carries no transaction ID, so
                // duplicated replies cannot be ruled out completely.
                let pending = self.write.as_ref().is_some_and(|p| p.read == id);
                if pending {
                    let matching = self.write.as_ref().is_some_and(|p| p.value == value);
                    if !matching {
                        self.end_write(WriteOutcome::NotConfirmed);
                    } else if let Some(p) = self.write.as_mut() {
                        p.matches = p.matches.saturating_add(1);
                        if p.matches >= 2 {
                            self.state.send_modify(|s| {
                                if let Some(c) = &mut s.cambridge {
                                    apply(c, id, value, freshness);
                                }
                            });
                            self.end_write(WriteOutcome::Confirmed);
                        } else {
                            self.queue.push_front(Request {
                                id,
                                payload: vec![],
                                read: true,
                            });
                        }
                    }
                } else {
                    self.state.send_modify(|s| {
                        if let Some(c) = &mut s.cambridge {
                            apply(c, id, value, freshness);
                        }
                    });
                }
            } else if matches!(
                id,
                0x0010 | 0x0009 | 0x0201 | 0x0207 | 0x0209 | 0x020b | 0x0015 | 0x001a
            ) {
                // A malformed reply cannot retire a question: a later valid response might
                // still belong to it, so prevent a new write from claiming that response.
                self.outstanding.insert(id, sent);
            }
        }
    }
    fn battery(&mut self, bytes: &[u8], freshness: Freshness) {
        let [_, lc, rc, cc, l, r, c, _, _] = bytes else {
            return;
        };
        let headphone = matches!(self.model, "Melomania P100" | "Melomania P100 SE");
        let entries: Vec<(Part, u8, u8)> = if headphone {
            vec![(Part::Single, *l, *lc)]
        } else {
            vec![
                (Part::Left, *l, *lc),
                (Part::Right, *r, *rc),
                (Part::Case, *c, *cc),
            ]
        };
        self.state.send_modify(|s| {
            s.battery = entries
                .iter()
                .map(|(part, pct, charging)| PartReading {
                    part: *part,
                    reading: match Percent::new(*pct) {
                        Some(percent) => Reading::Value {
                            value: Battery {
                                percent,
                                charging: match charging {
                                    0 => Some(false),
                                    1 => Some(true),
                                    _ => None,
                                },
                            },
                            freshness,
                        },
                        _ => Reading::Error(ReadError::NotReported),
                    },
                })
                .collect();
        });
        self.initialised = true;
    }
    fn first_timeout(&mut self) {
        first_read_over(&self.state);
        self.state.send_modify(|s| {
            for part in &mut s.battery {
                set_no_reply(&mut part.reading);
            }
            set_no_reply(&mut s.firmware);
            if let Some(c) = &mut s.cambridge {
                no_reply(c);
            }
        });
    }
    fn end_write(&mut self, result: WriteOutcome) {
        if let Some(p) = self.write.take() {
            if result == WriteOutcome::NotConfirmed {
                self.queue.retain(|q| q.id != p.read && q.id != p.set);
                // An in-flight read or a delayed duplicate could otherwise be mistaken for the
                // next write's readback. Recovery requires a later explicit refresh.
                self.outstanding.insert(
                    p.read,
                    Instant::now()
                        .checked_sub(REPLY_WAIT)
                        .unwrap_or_else(Instant::now),
                );
                self.state.send_modify(|s| {
                    if let Some(c) = &mut s.cambridge {
                        expire(c, p.read);
                    }
                });
            }
            let _ = p.reply.send(Ok(result));
        }
    }
    fn finish(&mut self, lost: bool) {
        self.end_write(WriteOutcome::NotConfirmed);
        let now = self.clock.now();
        self.state.send_modify(|s| {
            s.awaiting_first_read = false;
            s.link = if lost {
                LinkState::Lost { at: now }
            } else {
                LinkState::NotConnected {
                    last_seen: Some(now),
                }
            };
            s.make_stale(now);
        });
        self.commands.close();
        while let Ok(cmd) = self.commands.try_recv() {
            if let SessionCommand::Set(_, reply) = cmd {
                let _ = reply.send(Err(ApiError::NotConnected));
            }
        }
    }
}
async fn wait(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

fn is_live(c: &CambridgeReadings, id: u16) -> bool {
    fn live<T>(r: &Reading<WriteState<T>>) -> bool {
        matches!(
            r,
            Reading::Value {
                freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                value: WriteState::Confirmed(_) | WriteState::NotConfirmed { .. }
            }
        )
    }
    match id {
        0x0010 => live(&c.ambient_mode),
        0x0009 => live(&c.auto_power_off),
        0x0201 => live(&c.game_mode),
        0x0207 => live(&c.wear_detect),
        0x0209 => live(&c.mono),
        0x020b => live(&c.sleep_mode),
        0x0015 => live(&c.loudness),
        0x001a => live(&c.side_tone),
        _ => false,
    }
}
fn mark_pending(c: &mut CambridgeReadings, id: u16, v: Value, now: dc_core::Timestamp) {
    fn mark<T: Clone>(r: &mut Reading<WriteState<T>>, v: T, now: dc_core::Timestamp) {
        if let Reading::Value { value, .. } = r
            && let Ok(pending) = value.clone().request(v, now)
        {
            *value = pending;
        }
    }
    match (id, v) {
        (0x0010, Value::Byte(v)) => mark(&mut c.ambient_mode, v, now),
        (0x0009, Value::Seconds(v)) => mark(&mut c.auto_power_off, v, now),
        (0x0201, Value::Bool(v)) => mark(&mut c.game_mode, v, now),
        (0x0207, Value::Bool(v)) => mark(&mut c.wear_detect, v, now),
        (0x0209, Value::Bool(v)) => mark(&mut c.mono, v, now),
        (0x020b, Value::Bool(v)) => mark(&mut c.sleep_mode, v, now),
        (0x0015, Value::Bool(v)) => mark(&mut c.loudness, v, now),
        (0x001a, Value::Bool(v)) => mark(&mut c.side_tone, v, now),
        _ => {}
    }
}
fn apply(c: &mut CambridgeReadings, id: u16, v: Value, f: Freshness) {
    match (id, v) {
        (0x0010, Value::Byte(v)) => observe(&mut c.ambient_mode, v, f),
        (0x0009, Value::Seconds(v)) => observe(&mut c.auto_power_off, v, f),
        (0x0201, Value::Bool(v)) => observe(&mut c.game_mode, v, f),
        (0x0207, Value::Bool(v)) => observe(&mut c.wear_detect, v, f),
        (0x0209, Value::Bool(v)) => observe(&mut c.mono, v, f),
        (0x020b, Value::Bool(v)) => observe(&mut c.sleep_mode, v, f),
        (0x0015, Value::Bool(v)) => observe(&mut c.loudness, v, f),
        (0x001a, Value::Bool(v)) => observe(&mut c.side_tone, v, f),
        _ => {}
    }
}
fn expire(c: &mut CambridgeReadings, id: u16) {
    match id {
        0x0010 => update(&mut c.ambient_mode, time_out),
        0x0009 => update(&mut c.auto_power_off, time_out),
        0x0201 => update(&mut c.game_mode, time_out),
        0x0207 => update(&mut c.wear_detect, time_out),
        0x0209 => update(&mut c.mono, time_out),
        0x020b => update(&mut c.sleep_mode, time_out),
        0x0015 => update(&mut c.loudness, time_out),
        0x001a => update(&mut c.side_tone, time_out),
        _ => {}
    }
}
fn no_reply(c: &mut CambridgeReadings) {
    set_no_reply(&mut c.ambient_mode);
    set_no_reply(&mut c.auto_power_off);
    set_no_reply(&mut c.game_mode);
    set_no_reply(&mut c.wear_detect);
    set_no_reply(&mut c.mono);
    set_no_reply(&mut c.sleep_mode);
    set_no_reply(&mut c.loudness);
    set_no_reply(&mut c.side_tone);
}
fn set_no_reply<T>(r: &mut Reading<T>) {
    if matches!(r, Reading::Error(ReadError::NotReadYet)) {
        *r = Reading::Error(ReadError::NoReply);
    }
}
fn not_read_yet<T>(r: &mut Reading<T>) {
    if matches!(r, Reading::Error(_)) {
        *r = Reading::Error(ReadError::NotReadYet);
    }
}
fn reset_errors(c: &mut CambridgeReadings) {
    not_read_yet(&mut c.ambient_mode);
    not_read_yet(&mut c.auto_power_off);
    not_read_yet(&mut c.game_mode);
    not_read_yet(&mut c.wear_detect);
    not_read_yet(&mut c.mono);
    not_read_yet(&mut c.sleep_mode);
    not_read_yet(&mut c.loudness);
    not_read_yet(&mut c.side_tone);
}
#[cfg(test)]
mod readback_tests;
#[cfg(test)]
mod tests;
