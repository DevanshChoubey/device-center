//! A Wooting 60HE+ through the whole service, with the real conversations. Its messages are those captured from a real one (`dc-protocol`,
//! `input/wooting/tests.rs`); what it does with a change is what both sources say.
//!
//! What matters most here: the keyboard gives every program that has it open the answers to Wootility's questions for the live depth of each key, and so
//! what is typed. Nothing of that may be used, kept or shown.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use std::collections::VecDeque;
use std::fmt::{Debug, Write as _};

use dc_core::{Freshness, Timestamp};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const A: KeyPosition = KeyPosition(64);
const S: KeyPosition = KeyPosition(65);
const READ_BY_ANOTHER: &str =
    "another program, such as Wootility, is reading this keyboard now. Close it, then try again";
/// Where the depths start in an answer.
const HEAD: [u8; 7] = [3, 0xD1, 0xDA, 0x4A, 0x88, 0xA8, 0];
/// A made-up depth, for each key.
const TYPED: u8 = 0xE7;

const BASE: [u8; 20] = [
    0x08, 0x99, 0xB3, 0x01, 0x10, 0x01, 0x18, 0x00, 0x20, 0xE6, 0x8C, 0x01, 0x28, 0x00, 0x30, 0x02,
    0x38, 0x01, 0x48, 0x00,
];

#[derive(Default, PartialEq, Eq)]
enum JobFault {
    #[default]
    None,
    SwitchProfile,
    Ignore,
    DamageBackup,
}

/// The core and the two pages of a profile, in use and stored.
type Lights = ([Vec<u8>; 3], [Vec<u8>; 3]);

#[derive(Default)]
struct State {
    depths: Vec<u8>,
    rapids: Vec<u8>,
    product: Option<u16>,
    identity: Option<u8>,
    firmware: Option<[u8; 3]>,
    jobs: Vec<u8>,
    pending_jobs: Vec<u8>,
    stored: usize,
    reloaded: usize,
    // A competing program can change the list or the active profile.
    job_fault: JobFault,
    after_reload: Option<Vec<u8>>,
    before_write: Option<std::path::PathBuf>,
    stop_after_stage: Option<Arc<Shared>>,
    live_after_write: bool,
    waiting: VecDeque<Vec<u8>>,
    /// The profile in use, and the lights of each one that was looked at: the core and the two pages, in use and stored.
    profile: u8,
    lights: std::collections::BTreeMap<u8, Lights>,
    /// Which read gets an answer to another program's question, counted from 0 since the interface was opened.
    live_at: Option<usize>,
    reads: usize,
    /// How often it was opened, and is still open.
    opened: usize,
    open: usize,
    /// The changes it got.
    writes: usize,
    sent: usize,
    denied: bool,
}

#[derive(Clone, Default)]
struct Keyboard(Arc<Mutex<State>>);

impl Keyboard {
    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

/// A page of colours, every place with the same one: 16 bits as a varint, three rows of 21.
fn page_of(colour: u16) -> Vec<u8> {
    let bytes: Vec<u8> = if colour < 128 {
        vec![u8::try_from(colour).unwrap()]
    } else {
        let low = u8::try_from(colour & 0x7F).unwrap() | 0x80;
        vec![low, u8::try_from(colour >> 7).unwrap()]
    };
    let packed = bytes.repeat(21);
    let length = u8::try_from(packed.len()).unwrap();
    let row = [&[0x0A, length + 2, 0x0A, length][..], &packed].concat();
    row.repeat(3)
}

/// The core of the light at full brightness, and the two pages in one colour.
fn lit(colour: u16) -> [Vec<u8>; 3] {
    let core = vec![0x0A, 0x07, 0x08, 0xFF, 0x01, 0x10, 0xFF, 0xFF, 0x03];
    [core, page_of(colour), page_of(colour)]
}

/// Blue in the first profile, and green in the others.
const BLUE_565: u16 = 0x001F;
const GREEN_565: u16 = 0x07E0;

impl State {
    fn light(&mut self) -> &mut Lights {
        let colour = if self.profile == 0 {
            BLUE_565
        } else {
            GREEN_565
        };
        let new = || (lit(colour), lit(colour));
        self.lights.entry(self.profile).or_insert_with(new)
    }
}

fn rows() -> Vec<u8> {
    let mut all = Vec::new();
    for row in 0..6 {
        let mut codes = [0xFF_u8; 21];
        if row == 2 {
            codes[2] = 23; // W
        }
        if row == 3 {
            // Caps Lock, A, S and D.
            codes[..4].copy_from_slice(&[0x36, 1, 19, 4]);
        }
        all.extend([0x0A, 23, 0x0A, 21]);
        all.extend(codes);
    }
    all
}

impl State {
    fn respond(&mut self, sent: &[u8]) {
        self.sent += 1;
        if sent.len() != 8 {
            self.writes += 1;
            let length = usize::from(u16::from_le_bytes([sent[5], sent[6]]));
            let message = sent[7..7 + length].to_vec();
            match (sent[3], sent[4]) {
                (0x15, 1) => self.depths = message,
                (0x1D, 1) => self.rapids = message,
                (0x18, 0) => {
                    if let Some(path) = &self.before_write {
                        let data = std::fs::read(path).unwrap();
                        let _: dc_protocol::input::keys::KeyBackup =
                            serde_json::from_slice(&data).unwrap();
                        if self.job_fault == JobFault::DamageBackup {
                            std::fs::write(path, b"unreadable copy").unwrap();
                        }
                    }
                    self.pending_jobs = message;
                    if let Some(shared) = self.stop_after_stage.take() {
                        shared.stop.store(true, Ordering::Relaxed);
                    }
                }
                (0x16, _) => self.light().0[0] = message,
                (0x0E, _) => self.light().0[1] = message,
                (0x0F, _) => self.light().0[2] = message,
                other => panic!("{other:02X?}"),
            }
            return;
        }
        let body = match sent[3] {
            0x01 => self.firmware.unwrap_or([2, 14, 1]).to_vec(),
            0x0B if self.job_fault == JobFault::SwitchProfile && self.writes > 0 => vec![1],
            0x0B => vec![self.profile],
            0x32 => self.light().1[0].clone(),
            0x23 => self.light().1[1].clone(),
            0x24 => self.light().1[2].clone(),
            0x08 => {
                let light = self.light();
                light.1 = light.0.clone();
                Vec::new()
            }
            0x27 => BASE.to_vec(),
            0x30 => rows(),
            0x31 => self.depths.clone(),
            0x3D => self.rapids.clone(),
            0x34 => self.jobs.clone(),
            0x35 => {
                self.stored += 1;
                if self.job_fault != JobFault::Ignore {
                    self.jobs.clone_from(&self.pending_jobs);
                }
                Vec::new()
            }
            0x26 => {
                let light = self.light();
                light.0 = light.1.clone();
                self.reloaded += 1;
                if let Some(other) = self.after_reload.take() {
                    self.jobs = other;
                }
                self.pending_jobs.clone_from(&self.jobs);
                Vec::new()
            }
            other => panic!("{other:02X}"),
        };
        let mut answer = vec![3, 0xD1, 0xDA, sent[3], 0x88];
        answer.extend(u16::try_from(body.len()).unwrap().to_le_bytes());
        answer.extend(body);
        answer.resize(255, 0);
        self.waiting.push_back(answer);
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let product = self.with(|k| k.product.unwrap_or(0x1320));
        let one = Interface {
            model: find(0x31E3, product).unwrap(),
            ids: (0x31E3, product),
            name: None,
            identity: self.with(|k| {
                k.identity
                    .map_or_else(|| b"SYNTHETIC-SERIAL".to_vec(), |id| vec![id])
            }),
            node: "made-up".to_owned(),
            layout: None,
        };
        Ok(vec![one])
    }

    fn may_open(&self, _: &Interface) -> Result<(), HidError> {
        if self.with(|k| k.denied) {
            return Err(HidError::PermissionDenied);
        }
        Ok(())
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        self.with(|k| {
            (k.opened, k.open, k.reads) = (k.opened + 1, k.open + 1, 0);
            k.waiting.clear();
        });
        Ok(Box::new(Link(self.clone())))
    }
}

struct Link(Keyboard);

impl Drop for Link {
    fn drop(&mut self) {
        self.0.with(|k| k.open -= 1);
    }
}

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.0.with(|k| k.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.0.with(|k| {
            let live = k.live_at == Some(k.reads) || (k.live_after_write && k.writes > 0);
            if live {
                k.live_after_write = false;
            }
            k.reads += 1;
            if live {
                let mut report = HEAD.to_vec();
                report.resize(255, TYPED);
                return report;
            }
            k.waiting.pop_front().unwrap_or_default()
        }))
    }
}

struct Rig {
    keyboard: Keyboard,
    service: InputDevices,
    clock: Clock,
    id: DeviceId,
    dir: tempfile::TempDir,
}

impl Rig {
    fn keys(&self) -> InputKeys {
        self.service.snapshots().remove(0).keys.unwrap()
    }

    fn press(&self) -> PressDepth {
        let depths = self.keys().depths;
        depths.iter().find(|d| d.position == A).unwrap().press
    }

    fn is_old(&self) -> bool {
        match self.keys().map {
            Reading::Value { freshness, .. } => matches!(freshness, Freshness::Stale { .. }),
            Reading::Unsupported { .. } | Reading::Error(_) => true,
        }
    }
}

fn rig() -> Rig {
    on(Keyboard::default(), tempfile::tempdir().unwrap())
}

fn on(keyboard: Keyboard, dir: tempfile::TempDir) -> Rig {
    talk::QUICK.set(true);
    let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
    let bus = Box::new(keyboard.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    Rig {
        keyboard,
        service,
        clock,
        id,
        dir,
    }
}

const TO: DepthChange = DepthChange::To(PressDepth(250));

#[test]
fn it_is_open_only_while_somebody_wants_to_know_about_its_keys() {
    let r = rig();
    assert_eq!(r.service.snapshots()[0].state, InputState::On);
    let _ = r.service.read_settings(r.id).wait();
    assert_eq!(r.keyboard.with(|k| (k.opened, k.open)), (0, 0));
    r.service.read_keys(r.id).wait().unwrap();
    assert_eq!(r.keyboard.with(|k| (k.opened, k.open)), (1, 0));
    assert_eq!(r.press(), PressDepth(160));
    // That the system does not let this user open it is seen without opening it, too.
    r.keyboard.with(|k| k.denied = true);
    r.service.refresh();
    r.service.listed().wait().unwrap();
    assert_eq!(r.keyboard.with(|k| k.opened), 1);
}

#[test]
fn a_change_is_read_back_and_goes_back() {
    let r = rig();
    let done = Ok(WriteOutcome::Confirmed);
    assert_eq!(r.service.set_depth(r.id, A, TO).wait(), done);
    assert_eq!(r.press(), PressDepth(250));
    r.clock.advance(2_000);
    let rapid = DepthChange::Rapid(true);
    assert_eq!(
        r.service
            .set_depths(r.id, KeySet::of([A, S]).unwrap(), rapid)
            .wait(),
        done
    );
    // One report for each: not one for a key.
    assert_eq!(r.keyboard.with(|k| k.writes), 2);
    let keys = r.keys();
    assert_eq!(
        (keys.changed_depths.len(), keys.changed_rapid.len()),
        (1, 2)
    );
    assert_eq!(keys.memory, KeyMemory::Stored);
    r.clock.advance(2_000);
    assert_eq!(r.service.restore_keys(r.id).wait(), done);
    r.keyboard
        .with(|k| assert!(k.depths.is_empty() && k.rapids.is_empty()));
    // What a key does is not changed.
    let off = r.service.set_key(r.id, A, KeyChange::Off).wait();
    assert!(matches!(off, Err(ApiError::Refused { .. })));
}

#[test]
fn while_another_program_reads_the_live_depths_nothing_is_read_and_it_is_said() {
    // Before the first answer, and between two.
    for live_at in [0, 1, 4] {
        let r = rig();
        r.keyboard.with(|k| k.live_at = Some(live_at));
        let read = r.service.read_keys(r.id).wait();
        let why = ApiError::Refused {
            reason: READ_BY_ANOTHER,
        };
        assert_eq!(read, Err(why.clone()));
        assert!(r.service.snapshots()[0].keys.is_none());
        let (reads, sent, open) = r.keyboard.with(|k| (k.reads, k.sent, k.open));
        assert_eq!((reads, sent, open), (live_at + 1, live_at + 1, 0));
        // It is there all the same.
        assert_eq!(r.service.snapshots()[0].state, InputState::On);
        // A change of it is not begun.
        assert_eq!(r.service.set_depth(r.id, A, TO).wait(), Err(why));
        assert_eq!(r.keyboard.with(|k| (k.writes, k.open)), (0, 0));
        r.keyboard.with(|k| k.live_at = None);
        r.clock.advance(2_000);
        let done = Ok(WriteOutcome::Confirmed);
        assert_eq!(r.service.set_depth(r.id, A, TO).wait(), done);
        assert_eq!(r.service.snapshots()[0].read_by_another(), None);
    }
}

#[test]
fn between_a_change_and_its_reading_back_it_counts_as_not_confirmed() {
    let r = rig();
    r.service.read_keys(r.id).wait().unwrap();
    r.keyboard.with(|k| k.live_after_write = true);
    let change = r.service.set_depth(r.id, A, TO).wait();
    assert_eq!(change, Ok(WriteOutcome::NotConfirmed));
    let sent = r.keyboard.with(|k| {
        assert_eq!((k.writes, k.open), (1, 0));
        k.sent
    });
    let snapshot = r.service.snapshots().remove(0);
    assert_eq!(snapshot.read_by_another(), Some(READ_BY_ANOTHER));
    let keys = r.keys();
    assert!(matches!(keys.change, Some(KeyWrite::NotConfirmed { .. })));
    assert!(r.is_old(), "what it has now is not known");
    assert_eq!(
        r.keyboard.with(|k| k.sent),
        sent,
        "and nothing more is sent"
    );
    // The old value is on disk: it can go back once the other program is closed.
    r.keyboard.with(|k| k.live_at = None);
    r.clock.advance(2_000);
    let back = r.service.restore_keys(r.id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    r.keyboard.with(|k| assert_eq!(k.depths, [] as [u8; 0]));
    assert!(!r.is_old() && r.service.snapshots()[0].read_by_another().is_none());
}

/// Every word that is logged, of all of this program.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<String>>);

impl tracing::field::Visit for Log {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn Debug) {
        let _ = writeln!(self.0.lock().unwrap(), "{field}={value:?}");
    }
}

impl tracing::Subscriber for Log {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, attributes: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        attributes.record(&mut self.clone());
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, values: &tracing::span::Record<'_>) {
        values.record(&mut self.clone());
    }
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        event.record(&mut self.clone());
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

#[test]
fn nothing_of_the_live_depths_is_in_a_log_the_state_or_the_report() {
    let log = Log::default();
    tracing::subscriber::set_global_default(log.clone()).unwrap();
    tracing::info!("the log works");
    let r = rig();
    r.service.read_keys(r.id).wait().unwrap();
    r.keyboard.with(|k| k.live_after_write = true);
    let _ = r.service.set_depth(r.id, A, TO).wait();
    r.keyboard.with(|k| k.live_at = Some(2));
    let _ = r.service.read_keys(r.id).wait();
    let report = r.service.check(r.id).wait().unwrap();
    let logged = log.0.lock().unwrap().clone();
    assert!(logged.contains("the log works"));
    let state = format!("{:?}", r.service.snapshots());
    for (what, text) in [
        ("log", &logged),
        ("state", &state),
        ("report", &report.text),
    ] {
        for bytes in ["231", "e7 e7", "e7e7", "d1 da", "d1da", "209, 218"] {
            assert!(!text.to_lowercase().contains(bytes), "{what}: {text}");
        }
    }
}

#[test]
fn the_other_program_is_named_for_the_maker() {
    let mchose = settings::read_by_another(Family::MchoseHe);
    assert!(mchose.contains("M HUB") && !mchose.contains("Wootility"));
    assert_eq!(settings::read_by_another(Family::Wooting), READ_BY_ANOTHER);
}

// The copy that a conversation was given is overwritten, whatever came.
#[test]
fn a_report_is_overwritten_after_the_conversation_had_it() {
    let mut had = Vec::new();
    talk::hear(vec![TYPED; 40], |r| had = r.to_vec());
    assert_eq!(had, [TYPED; 40]);
    let mut report = vec![TYPED; 40];
    talk::overwrite(&mut report);
    assert_eq!(report, [0; 40]);
}

#[test]
fn a_ready_set_goes_on_and_every_byte_goes_back() {
    let r = rig();
    r.service.read_keys(r.id).wait().unwrap();
    assert_eq!(
        r.service.set_depth(r.id, A, TO).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    let bytes = || r.keyboard.with(|k| (k.depths.clone(), k.rapids.clone()));
    let before = bytes();
    let _time = super::tests_ready::Ticking::with(&r.clock);
    let done = Ok(WriteOutcome::Confirmed);
    for set in ReadySet::ALL {
        assert_eq!(r.service.use_ready_set(r.id, set).wait(), done, "{set:?}");
        assert!(r.keys().ready.unwrap().whole);
        assert_eq!(r.service.leave_ready_set(r.id).wait(), done, "{set:?}");
        assert_eq!(bytes(), before, "{set:?}");
    }
}

#[test]
fn the_colours_of_each_profile_have_their_own_copy() {
    let r = rig();
    r.service.read_keys(r.id).wait().unwrap();
    let red = Colour { r: 255, g: 0, b: 0 };
    let done = Ok(Painted::Confirmed);
    assert_eq!(r.service.paint_keys(r.id, vec![(A, red)]).wait(), done);
    r.keyboard.with(|k| k.profile = 1);
    assert_eq!(r.service.paint_keys(r.id, vec![(A, red)]).wait(), done);
    let shown = r.service.key_colours(r.id).unwrap();
    let was = shown.originals.iter().find(|(p, _)| *p == A).unwrap().1;
    assert_eq!(was, key_colour_in_565(Colour { r: 0, g: 255, b: 0 }));
    assert_eq!(r.service.set_key_brightness(r.id, 100).wait(), done);
    assert_eq!(r.service.put_key_colours_back(r.id, vec![A]).wait(), done);
    r.keyboard
        .with(|k| assert_eq!(k.light().1[1..], lit(GREEN_565)[1..]));
    r.keyboard.with(|k| k.profile = 0);
    assert_eq!(r.service.put_key_colours_back(r.id, vec![A]).wait(), done);
    r.keyboard.with(|k| assert_eq!(k.light().1, lit(BLUE_565)));
}

mod jobs;
