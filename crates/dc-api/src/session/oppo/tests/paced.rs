//! The paced session of the Nord rows, over a fake link that records the time of every write.
//!
//! derived-private: PN-OPPO-404 (init order and timing), PN-OPPO-405 (sequence numbers),
//! PN-OPPO-407 (battery every 5 min), PN-OPPO-408 (8 s silent rule), PN-OPPO-410 (bitmap),
//! PN-OPPO-411 (event codes, subscription) and PN-OPPO-412 (batch). The bits of the write gates and
//! the extra reads: 3 gestures, 5 find my earbuds, 7 switch changes, 29 the dual connection list, 34
//! the custom equalizer (`oppo/bitmap.rs` cites each). The frames are laid out by hand
//! with `raw`; the Buds 4 bitmap bytes are the ones PN-OPPO-410 quotes. The Nord rows' own bitmap
//! is not known, so both bitmap paths are tested.
//!
//! Recorded transport replays in lockstep and cannot see when a frame goes out; this fake link
//! answers like the earbuds and keeps the time of every write, so the pacing is pinned.

use std::sync::Mutex;

use dc_core::LinkState;
use dc_protocol::oppo::models::{NoiseMode, OppoEqPreset};
use dc_transport::Link;

use super::*;
use crate::oppo::{CUSTOM_EQ_CAPS_NOT_READ, HOSTS_CAPS_NOT_READ, OppoSetting};

mod gates;
mod issue207;
mod recording;

/// The Buds 4 bitmap (bit 56, the batch, set).
const BITMAP_BATCH: [u8; 9] = [0x00, 0xFF, 0x77, 0x5A, 0xEA, 0x67, 0x0E, 0x20, 0x07];
/// The same without bit 56: every read goes out alone.
const BITMAP_ALONE: [u8; 9] = [0x00, 0xFF, 0x77, 0x5A, 0xEA, 0x67, 0x0E, 0x20, 0x06];
/// The event codes the Buds 4 offers.
const OFFERED: [u8; 9] = [0x01, 0x02, 0x03, 0x04, 0x08, 0x0B, 0xF1, 0xF2, 0xF3];
/// The Nord Buds 4 switch ids we ask for.
const NORD4_IDS: [u8; 4] = [0x04, 0x11, 0x1b, 0x1d];
const NORD4: &str = "OnePlus Nord Buds 4";
const NORD4_PID: [u8; 3] = [0x14, 0x70, 0x06];
const AIR7_PID: [u8; 3] = [0x12, 0x48, 0x06];

const BATTERY: [u8; 8] = [0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c];
const NOISE_OFF: [u8; 4] = [0x00, 1, 1, 0x08];

fn version() -> Vec<u8> {
    let mut v = vec![0x00, 0x00];
    v.extend(b"BT,1.2.3.4\0");
    v
}

fn switches() -> Vec<u8> {
    let pairs: Vec<(u8, u8)> = NORD4_IDS.iter().map(|id| (*id, 1)).collect();
    feature_reply(&pairs)
}

/// One frame the session wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Written {
    at: u64,
    command: u16,
    seq: u8,
    payload: Vec<u8>,
}

fn parse_written(at: u64, bytes: &[u8]) -> Written {
    // AA, len (one byte below 128), 00, 00, cmd lo, cmd hi, seq, len lo, len hi, payload
    assert_eq!(bytes.first(), Some(&0xAA), "{bytes:02x?}");
    Written {
        at,
        command: u16::from_le_bytes([bytes[4], bytes[5]]),
        seq: bytes[6],
        payload: bytes[9..].to_vec(),
    }
}

/// What the fake earbuds do.
#[derive(Clone)]
struct Buds {
    /// The reply to the handshake; `None`: no reply.
    bitmap: Option<Vec<u8>>,
    product: [u8; 3],
    /// The event codes offered; `None`: no reply.
    offered: Option<Vec<u8>>,
    /// The reply payload of each read, by request command.
    reads: Vec<(u16, Vec<u8>)>,
    /// Requests never answered (alone or, for a read, in a batch).
    unanswered: Vec<u16>,
    /// Reads whose reply comes in two pieces of a longer message.
    pieced: Vec<u16>,
    /// A batch is answered in two frames, the second 20 ms after the first.
    split: bool,
    /// Frames written before this time are lost.
    deaf_until: u64,
    /// Requests of the earbuds' own: time, bytes.
    pushes: Vec<(u64, Vec<u8>)>,
    /// Nothing at all comes back.
    mute: bool,
    /// The hearing profile's read is answered.
    hearing: bool,
    /// The reply to a write, and the read value it leaves.
    after_write: Option<(u16, Vec<u8>)>,
    /// How many times the product id is asked for before it is answered.
    product_unheard: usize,
    /// How long the product id's answer takes.
    product_delay: u64,
    /// Every frame arrives cut into pieces of this many bytes, each on its own.
    cut: Option<usize>,
    /// These bytes come in front of every reply, in the same packet.
    glued: Vec<u8>,
    /// The link closes then.
    drop_at: Option<u64>,
    /// Frames written from this time on are lost.
    deaf_from: Option<u64>,
    /// The payload of the answer to the subscription.
    subscribed: Vec<u8>,
}

impl Buds {
    fn nord4(bitmap: &[u8]) -> Self {
        Self {
            bitmap: Some(bitmap.to_vec()),
            product: NORD4_PID,
            offered: Some(OFFERED.to_vec()),
            reads: vec![
                (0x010D, switches()),
                (0x010C, NOISE_OFF.to_vec()),
                (0x0106, BATTERY.to_vec()),
                (0x0105, version()),
                (0x010F, vec![0x00, 0x01]),
                (0x0124, BASS_ONE.to_vec()),
                (0x012C, BASS_THREE.to_vec()),
                (0x0108, gesture_reply(&SYNTHETIC_TABLE)),
                (0x0122, CUSTOM_LIST.to_vec()),
                (0x0112, HOSTS_LIST.to_vec()),
            ],
            unanswered: Vec::new(),
            pieced: Vec::new(),
            split: false,
            deaf_until: 0,
            pushes: Vec::new(),
            mute: false,
            hearing: true,
            after_write: None,
            product_unheard: 0,
            product_delay: 10,
            cut: None,
            glued: Vec::new(),
            drop_at: None,
            deaf_from: None,
            subscribed: vec![0x00],
        }
    }

    fn read_reply(&self, command: u16) -> Option<Vec<u8>> {
        if self.unanswered.contains(&command) {
            return None;
        }
        self.reads
            .iter()
            .find(|(c, _)| *c == command)
            .map(|(_, p)| p.clone())
    }

    /// The frames to send back for `w`, each with its delay.
    fn respond(&mut self, w: &Written) -> Vec<(u64, Vec<u8>)> {
        if self.mute
            || w.at < self.deaf_until
            || self.deaf_from.is_some_and(|from| w.at >= from)
            || w.command & 0x8000 != 0
            || self.unanswered.contains(&w.command)
        {
            return Vec::new();
        }
        let reply = |payload: Vec<u8>| vec![(10, raw(w.command | 0x8000, w.seq, &payload))];
        match w.command {
            0x0100 => self.bitmap.clone().map_or_else(Vec::new, reply),
            0x0103 if self.product_unheard > 0 => {
                self.product_unheard = self.product_unheard.saturating_sub(1);
                Vec::new()
            }
            0x0103 => {
                let mut p = vec![0x00];
                p.extend(self.product);
                vec![(self.product_delay, raw(0x8103, w.seq, &p))]
            }
            0x0200 => self.offered.clone().map_or_else(Vec::new, |codes| {
                let mut p = vec![0x00, u8::try_from(codes.len()).unwrap()];
                p.extend(codes);
                reply(p)
            }),
            0x0205 | 0x0201 => reply(self.subscribed.clone()),
            0x012F => self.batch(w),
            // the hearing profile's own switch read
            0x010D if w.payload == HEARING_QUERY => {
                if self.hearing {
                    reply(HEARING_OFF.to_vec())
                } else {
                    Vec::new()
                }
            }
            0x0400..=0x04FF => {
                let Some((command, value)) = self.after_write.clone() else {
                    return Vec::new();
                };
                self.reads.retain(|(c, _)| *c != command);
                self.reads.push((command, value));
                reply(vec![0x00])
            }
            command if self.pieced.contains(&command) => {
                let payload = self.read_reply(command).unwrap();
                pieces(&raw(command | 0x8000, w.seq, &payload))
            }
            command => self.read_reply(command).map_or_else(Vec::new, reply),
        }
    }

    fn batch(&self, w: &Written) -> Vec<(u64, Vec<u8>)> {
        let mut answers: Vec<Vec<u8>> = Vec::new();
        let mut rest = &w.payload[1..];
        while let [c0, c1, l0, l1, tail @ ..] = rest {
            let len = usize::from(u16::from_le_bytes([*l0, *l1]));
            let command = u16::from_le_bytes([*c0, *c1]);
            if let Some(payload) = self.read_reply(command) {
                let mut a = command.to_le_bytes().to_vec();
                a.extend(u16::try_from(payload.len()).unwrap().to_le_bytes());
                a.extend(payload);
                answers.push(a);
            }
            rest = &tail[len..];
        }
        let frame = |list: &[Vec<u8>]| {
            let mut p = vec![0x00, u8::try_from(list.len()).unwrap()];
            for a in list {
                p.extend(a);
            }
            raw(0x812F, w.seq, &p)
        };
        if self.split && answers.len() > 1 {
            let (first, second) = answers.split_at(2);
            vec![(10, frame(first)), (30, frame(second))]
        } else {
            vec![(10, frame(&answers))]
        }
    }
}

/// `frame` (one length byte) as two pieces of a longer message: control `01`, `00` and a piece
/// number in front of each half (derived-private: PN-OPPO-35; the control of the last piece, `03`,
/// is made up, as no source gives it).
fn pieces(frame: &[u8]) -> Vec<(u64, Vec<u8>)> {
    let message = &frame[4..];
    let (first, last) = message.split_at(message.len() / 2);
    [(10, 0x01, 0x00, first), (15, 0x03, 0x01, last)]
        .into_iter()
        .map(|(delay, control, number, data)| {
            let body = [&[control, 0x00, number], data].concat();
            let head = [0xAA, u8::try_from(body.len()).unwrap()];
            (delay, [&head[..], &body].concat())
        })
        .collect()
}

fn after(start: Instant, ms: u64) -> Instant {
    start.checked_add(Duration::from_millis(ms)).unwrap()
}

/// A frame on the link: time, direction (0 out, 1 in), bytes.
type WireLine = (u64, u8, Vec<u8>);

struct Paced {
    writes: Arc<Mutex<Vec<Written>>>,
    /// Every frame on the link, in the order a recording has them.
    wire: Arc<Mutex<Vec<WireLine>>>,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
    start: Instant,
    task: JoinHandle<SessionEnd>,
}

/// The earbuds' end of the link; `None` once they closed it.
type ToHost = Arc<Mutex<Option<mpsc::Sender<Vec<u8>>>>>;

/// Delivers `bytes`, in pieces of `cut` bytes if given.
async fn deliver(to_host: &ToHost, bytes: Vec<u8>, cut: Option<usize>) {
    let sender = to_host.lock().unwrap().clone();
    let Some(sender) = sender else {
        return;
    };
    for piece in bytes.chunks(cut.unwrap_or(bytes.len()).max(1)) {
        let _ = sender.send(piece.to_vec()).await;
    }
}

/// A session over the fake link of `buds`, named `name`, on `earlier` if given.
fn paced(buds: Buds, name: &str, earlier: Option<DeviceSnapshot>) -> Paced {
    let (to_host, rx) = mpsc::channel::<Vec<u8>>(64);
    let (tx, mut from_host) = mpsc::channel::<Vec<u8>>(64);
    let start = Instant::now();
    let writes = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&writes);
    let wire = Arc::new(Mutex::new(Vec::new()));
    let mut device = buds;
    let (cut, glued) = (device.cut, device.glued.clone());
    let to_host: ToHost = Arc::new(Mutex::new(Some(to_host)));
    if let Some(at) = device.drop_at {
        let to_host = Arc::clone(&to_host);
        tokio::spawn(async move {
            sleep_until(after(start, at)).await;
            to_host.lock().unwrap().take();
        });
    }
    for (at, bytes) in device.pushes.clone() {
        let to_host = Arc::clone(&to_host);
        let wire = Arc::clone(&wire);
        tokio::spawn(async move {
            sleep_until(after(start, at)).await;
            wire.lock().unwrap().push((at, 1, bytes.clone()));
            deliver(&to_host, bytes, cut).await;
        });
    }
    let tap = Arc::clone(&wire);
    tokio::spawn(async move {
        while let Some(bytes) = from_host.recv().await {
            let at = u64::try_from(start.elapsed().as_millis()).unwrap();
            tap.lock().unwrap().push((at, 0, bytes.clone()));
            let w = parse_written(at, &bytes);
            recorded.lock().unwrap().push(w.clone());
            for (delay, frame) in device.respond(&w) {
                let to_host = Arc::clone(&to_host);
                let tap = Arc::clone(&tap);
                let packet = [glued.as_slice(), &frame].concat();
                tokio::spawn(async move {
                    let due = at.saturating_add(delay);
                    sleep_until(after(start, due)).await;
                    tap.lock().unwrap().push((due, 1, frame));
                    deliver(&to_host, packet, cut).await;
                });
            }
        }
    });
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let seed = earlier.unwrap_or_else(|| {
        let mut seed = DeviceSnapshot::not_connected(
            DeviceId::from_bytes(ID),
            Some(name.to_owned()),
            Some(FAMILY_LABEL),
            Some(dc_core::DeviceClass::Earbuds),
        );
        oppo_unreadable(&mut seed, &ReadError::NotConnected);
        seed
    });
    let (state_tx, state) = watch::channel(seed);
    let (commands, commands_rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_oppo(
        Link { rx, tx },
        OPPO_UUID,
        clock,
        state_tx,
        commands_rx,
        crate::saved_curves::Curves::default(),
    ));
    Paced {
        writes,
        wire,
        state,
        commands,
        start,
        task,
    }
}

impl Paced {
    async fn at(&self, t: u64) {
        sleep_until(after(self.start, t)).await;
    }

    fn snapshot(&self) -> DeviceSnapshot {
        self.state.borrow().clone()
    }

    /// The writes so far, answers to the earbuds' own requests left out.
    fn requests(&self) -> Vec<Written> {
        self.writes
            .lock()
            .unwrap()
            .iter()
            .filter(|w| w.command & 0x8000 == 0)
            .cloned()
            .collect()
    }

    fn all_writes(&self) -> Vec<Written> {
        self.writes.lock().unwrap().clone()
    }
}

fn w(at: u64, command: u16, seq: u8, payload: &[u8]) -> Written {
    Written {
        at,
        command,
        seq,
        payload: payload.to_vec(),
    }
}

/// One read of a batch: `<cmd LE> <len LE> <payload>`.
fn item(command: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = command.to_le_bytes().to_vec();
    out.extend(u16::try_from(payload.len()).unwrap().to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// The batch of a paced init: the switches `ids`, noise, battery, version, EQ and the bass (`bass`), if it is asked.
fn batch_of(ids: &[u8], bass: Option<u16>) -> Vec<u8> {
    let mut p = vec![if bass.is_some() { 0x06 } else { 0x05 }];
    p.extend(item(0x010D, &feature_request(ids)));
    p.extend(item(0x010C, &[0x01, 0x01]));
    p.extend(item(0x0106, &[]));
    p.extend(item(0x0105, &[]));
    p.extend(item(0x010F, &[]));
    p.extend(bass.into_iter().flat_map(|b| item(b, &[])));
    p
}

/// The batch of the Nord Buds 4 init.
fn nord4_batch() -> Vec<u8> {
    batch_of(&NORD4_IDS, Some(0x0124))
}

/// The four reads that go one by one, 200 ms apart, the first at `at` with the counter's `seq`.
fn one_by_one(at: u64, seq: u8) -> [Written; 4] {
    let nth = |n: u8| (at.saturating_add(200 * u64::from(n)), seq.saturating_add(n));
    let read = |n, command, payload| w(nth(n).0, command, nth(n).1, payload);
    [
        read(0, 0x0108, &[]),
        read(1, 0x0122, &[]),
        read(2, 0x0112, &[]),
        read(3, 0x010D, &HEARING_QUERY),
    ]
}

/// The head every paced init shares: 300 ms, then the handshake, product id and event codes 200 ms
/// apart, then the subscription.
fn head() -> Vec<Written> {
    vec![
        w(300, 0x0100, 0x01, &[]),
        w(500, 0x0103, 0x02, &[]),
        w(700, 0x0200, 0x03, &[]),
        w(900, 0x0205, 0x04, &[0x03, 0x01, 0x02, 0x03]),
    ]
}

fn value<T>(value: T, freshness: Freshness) -> Reading<T> {
    Reading::Value { value, freshness }
}

fn nord4_read_at(s: &DeviceSnapshot, t: i64) {
    let o = s.oppo.as_ref().unwrap();
    assert_eq!(s.model, Some("Nord Buds 4"));
    assert_eq!(o.noise_control, confirmed(NoiseMode::Off, snapshot_at(t)));
    assert_eq!(o.eq_preset, confirmed(OppoEqPreset::Vocal, snapshot_at(t)));
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(t)));
    assert_eq!(
        part_battery(s, Part::Left),
        &value(battery(80, false), snapshot_at(t))
    );
    assert_eq!(s.firmware, value("1.2.3.4".to_owned(), snapshot_at(t)));
}

async fn settled(
    h: &mut Paced,
    what: &str,
    f: impl FnMut(&DeviceSnapshot) -> bool,
) -> DeviceSnapshot {
    let result = timeout(Duration::from_secs(600), h.state.wait_for(f))
        .await
        .map(|r| r.map(|s| s.clone()));
    match result {
        Ok(Ok(s)) => s,
        Ok(Err(_)) => panic!("session ended before {what}"),
        Err(elapsed) => panic!("{elapsed} waiting for {what}: {:?}", *h.state.borrow()),
    }
}

#[tokio::test(start_paused = true)]
async fn a_nord_by_name_gets_the_paced_init_and_one_batch() {
    let h = paced(Buds::nord4(&BITMAP_BATCH), NORD4, None);
    h.at(1200).await;
    let mut expected = head();
    expected.push(w(1100, 0x012F, 0x05, &nord4_batch()));
    assert_eq!(h.requests(), expected);
    nord4_read_at(&h.snapshot(), 1110);
    assert!(matches!(h.snapshot().link, LinkState::Connected { .. }));
    h.at(7000).await;
    expected.extend(one_by_one(1300, 0x06));
    assert_eq!(h.requests(), expected);
}

#[tokio::test(start_paused = true)]
async fn without_the_batch_bit_each_read_goes_alone_with_its_seq() {
    let h = paced(Buds::nord4(&BITMAP_ALONE), NORD4, None);
    h.at(7000).await;
    let mut expected = head();
    expected.extend([
        // the switch read with 00, the battery with F0, the rest from the counter
        w(1100, 0x010D, 0x00, &feature_request(&NORD4_IDS)),
        w(1300, 0x010C, 0x05, &[0x01, 0x01]),
        w(1500, 0x0106, 0xF0, &[]),
        w(1700, 0x0105, 0x06, &[]),
        w(1900, 0x010F, 0x07, &[]),
        w(2100, 0x0124, 0x08, &[]),
    ]);
    expected.extend(one_by_one(2300, 0x09));
    assert_eq!(h.requests(), expected);
    let s = h.snapshot();
    let o = s.oppo.as_ref().unwrap();
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(1110)));
    assert_eq!(
        o.noise_control,
        confirmed(NoiseMode::Off, snapshot_at(1310))
    );
    assert_eq!(
        part_battery(&s, Part::Left),
        &value(battery(80, false), snapshot_at(1510))
    );
    assert_eq!(s.firmware, value("1.2.3.4".to_owned(), snapshot_at(1710)));
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::Vocal, snapshot_at(1910))
    );
    assert_eq!(o.hearing_profile, confirmed(false, snapshot_at(2910)));
}

#[tokio::test(start_paused = true)]
async fn a_batch_answered_in_two_frames_counts_each_answer() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.split = true;
    let h = paced(buds, NORD4, None);
    h.at(1200).await;
    let s = h.snapshot();
    let o = s.oppo.as_ref().unwrap();
    // switches and noise in the first frame, the rest in the second
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(1110)));
    assert_eq!(
        o.noise_control,
        confirmed(NoiseMode::Off, snapshot_at(1110))
    );
    assert_eq!(
        part_battery(&s, Part::Left),
        &value(battery(80, false), snapshot_at(1130))
    );
    assert_eq!(s.firmware, value("1.2.3.4".to_owned(), snapshot_at(1130)));
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::Vocal, snapshot_at(1130))
    );
}

#[tokio::test(start_paused = true)]
async fn a_read_the_bitmap_leaves_out_is_not_sent_and_not_reported() {
    // bit 8 (0x010C) and bit 22 (0x0205) cleared, no batch: noise is not read, and the events
    // are subscribed one by one, back to back
    let mut bitmap = BITMAP_ALONE;
    bitmap[2] &= !0x01;
    bitmap[3] &= !0x40;
    let h = paced(Buds::nord4(&bitmap), NORD4, None);
    h.at(7000).await;
    assert_eq!(
        h.requests(),
        [
            w(300, 0x0100, 0x01, &[]),
            w(500, 0x0103, 0x02, &[]),
            w(700, 0x0200, 0x03, &[]),
            w(900, 0x0201, 0x04, &[0x01]),
            w(900, 0x0201, 0x05, &[0x02]),
            w(900, 0x0201, 0x06, &[0x03]),
            w(1100, 0x010D, 0x00, &feature_request(&NORD4_IDS)),
            w(1300, 0x0106, 0xF0, &[]),
            w(1500, 0x0105, 0x07, &[]),
            w(1700, 0x010F, 0x08, &[]),
            w(1900, 0x0124, 0x09, &[]),
        ]
        .into_iter()
        .chain(one_by_one(2100, 0x0A))
        .collect::<Vec<_>>()
    );
    let s = h.snapshot();
    assert_eq!(
        s.oppo.as_ref().unwrap().noise_control,
        Reading::Error(ReadError::NotReported)
    );
}

#[tokio::test(start_paused = true)]
async fn the_offered_codes_limit_the_subscription() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.offered = Some(vec![0x01, 0x03, 0xF1]);
    let h = paced(buds, NORD4, None);
    h.at(1000).await;
    assert_eq!(h.requests()[3], w(900, 0x0205, 0x04, &[0x02, 0x01, 0x03]));
}

#[tokio::test(start_paused = true)]
async fn without_a_bitmap_reply_every_read_is_allowed_and_no_batch() {
    // The earbuds have not said that they take a batch (issue 207: they answered no handshake), and
    // one they ignore would cost every reading in it.
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.bitmap = None;
    buds.offered = None;
    let h = paced(buds, NORD4, None);
    h.at(7000).await;
    let mut expected = head();
    expected.extend([
        w(1100, 0x010D, 0x00, &feature_request(&NORD4_IDS)),
        w(1300, 0x010C, 0x05, &[0x01, 0x01]),
        w(1500, 0x0106, 0xF0, &[]),
        w(1700, 0x0105, 0x06, &[]),
        w(1900, 0x010F, 0x07, &[]),
        w(2100, 0x0124, 0x08, &[]),
        w(2300, 0x0108, 0x09, &[]),
        w(2500, 0x010D, 0x0A, &HEARING_QUERY),
    ]);
    assert_eq!(h.requests(), expected);
    // what is read only where a bitmap lists it says why it is not
    let s = h.snapshot();
    let o = s.oppo.as_ref().unwrap();
    // every reading of the five, each at its own answer
    assert_eq!(s.model, Some("Nord Buds 4"));
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(1110)));
    assert_eq!(
        o.noise_control,
        confirmed(NoiseMode::Off, snapshot_at(1310))
    );
    assert_eq!(
        part_battery(&s, Part::Left),
        &value(battery(80, false), snapshot_at(1510))
    );
    assert_eq!(s.firmware, value("1.2.3.4".to_owned(), snapshot_at(1710)));
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::Vocal, snapshot_at(1910))
    );
    assert_eq!(
        o.custom_eq,
        Reading::Unsupported {
            reason: CUSTOM_EQ_CAPS_NOT_READ.to_owned()
        }
    );
    assert_eq!(
        o.hosts,
        Reading::Unsupported {
            reason: HOSTS_CAPS_NOT_READ.to_owned()
        }
    );
}

#[tokio::test(start_paused = true)]
async fn earbuds_deaf_for_the_first_250_ms_answer_every_read() {
    // the symptom: the first request after connect is lost. The 300 ms wait sends nothing then.
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.deaf_until = 250;
    buds.pushes = vec![
        (40, raw(0x0500, 0x11, &[])),
        (45, raw(0x0501, 0x12, &[])),
        (400, raw(0x0500, 0x13, &[0x00, 0x00, 0x00, 0x00])),
    ];
    let h = paced(buds, NORD4, None);
    h.at(1200).await;
    nord4_read_at(&h.snapshot(), 1110);
    let answers: Vec<Written> = h
        .all_writes()
        .into_iter()
        .filter(|w| w.command & 0x8000 != 0)
        .collect();
    assert_eq!(
        answers,
        [
            w(40, 0x8500, 0x11, &[0x00, 0x00, 0x00, 0x00, 0x00]),
            w(400, 0x8500, 0x13, &[0x00, 0x00, 0x00, 0x00, 0x00]),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_read_is_no_reply_after_5_s_and_a_late_answer_does_not_count() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.unanswered = vec![0x010F];
    let late = raw(
        0x812F,
        0x05,
        &[[0x00, 0x01].as_slice(), &item(0x010F, &[0x00, 0x02])].concat(),
    );
    buds.pushes = vec![(6200, late)];
    let h = paced(buds, NORD4, None);
    h.at(6099).await;
    let s = h.snapshot();
    assert_eq!(
        s.oppo.as_ref().unwrap().eq_preset,
        Reading::Error(ReadError::NotReadYet)
    );
    h.at(6101).await;
    assert_eq!(
        h.snapshot().oppo.as_ref().unwrap().eq_preset,
        Reading::Error(ReadError::NoReply)
    );
    h.at(6300).await;
    let s = h.snapshot();
    assert_eq!(
        s.oppo.as_ref().unwrap().eq_preset,
        Reading::Error(ReadError::NoReply)
    );
    assert_eq!(
        s.oppo.as_ref().unwrap().noise_control,
        confirmed(NoiseMode::Off, snapshot_at(1110))
    );
}

#[tokio::test(start_paused = true)]
async fn the_battery_is_read_again_every_5_minutes() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    // a push now and then, so the 60 s silence probe stays out of the way
    buds.pushes = (1..=12)
        .map(|i| (i * 50_000, raw(0x0204, 0xFF, &[0x01, 0x01, 0x01, 0x46])))
        .collect();
    let h = paced(buds, NORD4, None);
    h.at(602_000).await;
    let polls: Vec<Written> = h
        .requests()
        .into_iter()
        .filter(|w| w.command == 0x0106)
        .collect();
    // from the end of the init (the hearing profile's read at 1900), with the counter's seq
    assert_eq!(
        polls,
        [w(301_900, 0x0106, 0x0A, &[]), w(601_900, 0x0106, 0x0B, &[])]
    );
    assert_eq!(
        part_battery(&h.snapshot(), Part::Right),
        &value(battery(75, false), snapshot_at(601_910))
    );
}

#[tokio::test(start_paused = true)]
async fn a_link_with_no_byte_for_8_s_ends_with_a_reason() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.mute = true;
    let h = paced(buds, NORD4, None);
    let end = timeout(Duration::from_secs(60), h.task)
        .await
        .unwrap()
        .unwrap();
    assert!(!end.initialised);
    let s = h.state.borrow().clone();
    assert_eq!(s.link, LinkState::Lost { at: ms(8000) });
    // nothing was read: no reading shows a value or "not read yet"
    assert_eq!(
        s.oppo.as_ref().unwrap().noise_control,
        Reading::Error(ReadError::NoReply)
    );
    assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    // the model was never named: the product id did not come, and the name does not count
    assert_eq!(s.model, Some(FAMILY_LABEL));
}

#[tokio::test(start_paused = true)]
async fn one_byte_within_8_s_keeps_the_link() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.mute = true;
    // not a frame: one stray byte is enough
    buds.pushes = vec![(7000, vec![0x00])];
    let h = paced(buds, NORD4, None);
    h.at(9000).await;
    assert!(matches!(h.snapshot().link, LinkState::Connected { .. }));
}

#[tokio::test(start_paused = true)]
async fn a_lockstep_row_is_not_ended_by_the_8_s_rule() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.mute = true;
    let h = paced(buds, "Studio Cans", None);
    h.at(9000).await;
    assert!(matches!(h.snapshot().link, LinkState::Connected { .. }));
    // and the lockstep init: handshake at once
    assert_eq!(h.requests()[0], w(0, 0x0100, 0x01, &[]));
}

#[tokio::test(start_paused = true)]
async fn a_remembered_nord_is_paced_whatever_its_name() {
    let mut first = paced(Buds::nord4(&BITMAP_BATCH), NORD4, None);
    first.at(1200).await;
    let earlier = settled(&mut first, "the model", |s| s.model == Some("Nord Buds 4")).await;
    let h = paced(Buds::nord4(&BITMAP_BATCH), "Studio Cans", Some(earlier));
    h.at(1200).await;
    let mut expected = head();
    expected.push(w(1100, 0x012F, 0x05, &nord4_batch()));
    assert_eq!(h.requests(), expected);
}

#[tokio::test(start_paused = true)]
async fn the_product_id_wins_over_the_name() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.product = AIR7_PID;
    let h = paced(buds, NORD4, None);
    h.at(1200).await;
    let s = h.snapshot();
    assert_eq!(s.model, Some("Buds Air 7"));
    assert_eq!(brand_of(&s), Some(Brand::Realme));
    // the reads are the Air 7's: its nine switches, then the same reads as the Nord's, but no bass: this
    // bitmap has bit 54, its three levels, clear
    let batch = batch_of(
        &[0x04, 0x06, 0x11, 0x1a, 0x09, 0x1b, 0x18, 0x1d, 0x08],
        None,
    );
    assert_eq!(h.requests()[4], w(1100, 0x012F, 0x05, &batch));
}

#[tokio::test(start_paused = true)]
async fn an_id_outside_the_table_reads_nothing_whatever_the_name() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.product = [0x56, 0x34, 0x12];
    let h = paced(buds, NORD4, None);
    h.at(7000).await;
    // the head only: no read goes out for a model the earbuds did not name
    assert_eq!(h.requests(), head());
    let s = h.snapshot();
    assert_eq!(s.model, Some(FAMILY_LABEL));
    let o = s.oppo.as_ref().unwrap();
    assert!(
        matches!(&o.noise_control, Reading::Unsupported { reason } if reason.contains("0x123456")),
        "{:?}",
        o.noise_control
    );
    assert!(matches!(o.eq_preset, Reading::Unsupported { .. }));
}

#[tokio::test(start_paused = true)]
async fn missing_acknowledgements_do_not_hold_up_the_init() {
    // no bitmap, no event codes, no subscription ack: once the reads are answered, the session
    // is free, and a write goes out at once
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.bitmap = None;
    buds.offered = None;
    buds.unanswered = vec![0x0205];
    buds.after_write = Some((0x010C, vec![0x00, 1, 1, 0x00, 0x01]));
    let h = paced(buds, NORD4, None);
    h.at(2600).await;
    let (tx, rx) = oneshot::channel();
    h.commands
        .send(SessionCommand::Set(
            Setting::Oppo(OppoSetting::NoiseControl(NoiseMode::Transparency)),
            tx,
        ))
        .await
        .unwrap();
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.requests()[12], w(2600, 0x0404, 0x0B, &[0x01, 0x01, 0x04]));
}

#[tokio::test(start_paused = true)]
async fn a_write_after_the_paced_init_is_confirmed_by_its_read_back() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    // SET slot 2 -> [01 01 04]; the earbuds then report bit 8 (Transparency) -> [00 01]
    buds.after_write = Some((0x010C, vec![0x00, 1, 1, 0x00, 0x01]));
    let h = paced(buds, NORD4, None);
    h.at(7000).await;
    let (tx, rx) = oneshot::channel();
    h.commands
        .send(SessionCommand::Set(
            Setting::Oppo(OppoSetting::NoiseControl(NoiseMode::Transparency)),
            tx,
        ))
        .await
        .unwrap();
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let tail: Vec<Written> = h.requests().into_iter().skip(9).collect();
    assert_eq!(
        tail,
        [
            w(7000, 0x0404, 0x0A, &[0x01, 0x01, 0x04]),
            w(7010, 0x010C, 0x0B, &[0x01, 0x01]),
        ]
    );
    assert_eq!(
        h.snapshot().oppo.as_ref().unwrap().noise_control,
        confirmed(NoiseMode::Transparency, snapshot_at(7020))
    );
}

// derived-doc: device-center issue 207 (OnePlus Nord Buds 4, macOS, 0.1.13), read 2026-12-22: the
// earbuds push their battery right after the link opens and never answer the product id. Left and
// right 0x46 (70%), case 0, which is "not reported".
#[tokio::test(start_paused = true)]
async fn a_battery_is_shown_while_the_earbuds_have_not_named_their_model() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.unanswered = vec![
        0x0103, 0x0106, 0x010C, 0x010D, 0x010F, 0x012F, 0x0108, 0x0122, 0x0112,
    ];
    buds.pushes = vec![(
        50,
        vec![
            0xaa, 0x0f, 0, 0, 0x04, 0x02, 0, 0x08, 0, 0x01, 0x03, 0x01, 0x46, 0x02, 0x46, 0x03, 0,
        ],
    )];
    let h = paced(buds, NORD4, None);
    for at in [100, 20_000] {
        h.at(at).await;
        let s = h.snapshot();
        assert_eq!(s.model, Some(FAMILY_LABEL), "no model is made up");
        assert!(
            crate::oppo::model(&s).is_none(),
            "and nothing can be changed"
        );
        for part in [Part::Left, Part::Right] {
            let Reading::Value { value, .. } = part_battery(&s, part) else {
                panic!("{at}: {part:?}: {s:?}");
            };
            assert_eq!(value.percent.get(), 70);
        }
        assert_eq!(
            part_battery(&s, Part::Case),
            &Reading::Error(ReadError::NotReported)
        );
    }
}

#[tokio::test(start_paused = true)]
async fn an_id_outside_the_table_shows_no_pushed_battery() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.product = [0xEF, 0xBE, 0x0D];
    buds.pushes = vec![(
        3000,
        vec![
            0xaa, 0x0f, 0, 0, 0x04, 0x02, 0, 0x08, 0, 0x01, 0x03, 0x01, 0x46, 0x02, 0x46, 0x03, 0,
        ],
    )];
    let h = paced(buds, NORD4, None);
    h.at(5000).await;
    assert_eq!(h.snapshot().battery, Vec::new());
}
