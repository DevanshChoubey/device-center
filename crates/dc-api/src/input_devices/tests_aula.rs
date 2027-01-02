//! AULA mice in the service: the block of settings, its copy and putting it back. The mouse is made up and answers as the
//! source describes (`dc-protocol`, `aula/settings.rs`).

use dc_core::Timestamp;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const BLOCK: usize = 128;

fn block() -> Vec<u8> {
    let mut b = vec![0; BLOCK];
    b[1..12].copy_from_slice(&[0, 3, 2, 1, 0, 10, 20, 30, 7, 3, 3]);
    for i in 0..6 {
        let at = 14_usize.saturating_add(9_usize.saturating_mul(i));
        b[at] = u8::from(i < 3);
        let [low, high] = 800u16.to_le_bytes();
        b[at..]
            .iter_mut()
            .skip(2)
            .zip([low, high, low, high])
            .for_each(|(to, v)| *to = v);
    }
    b[68..70].copy_from_slice(&300u16.to_le_bytes());
    b[70] = 4;
    b
}

#[derive(Default)]
struct State {
    block: Vec<u8>,
    /// Through a receiver, where a piece is 24 bytes.
    by_receiver: bool,
    /// How many pieces were written.
    written: usize,
    /// It says nothing from this piece of a write on.
    cut_after: Option<usize>,
    /// It changes this byte when it is written to.
    also: Option<usize>,
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let mut said = frame.to_vec();
        let at = usize::from(u16::from_le_bytes([frame[5], frame[6]]));
        let length = usize::from(frame[4]);
        match frame[3] {
            0xAA => said[8] = 1,
            0x1A => said[8] = 70,
            0x03 => said[8] = 6,
            0x01 | 0x02 => {}
            0x05 => said[8..][..length].copy_from_slice(&self.block[at..][..length]),
            0x06 => {
                if self.cut_after.is_some_and(|n| self.written >= n) {
                    return Vec::new();
                }
                self.written = self.written.saturating_add(1);
                self.block[at..][..length].copy_from_slice(&frame[8..][..length]);
                if let Some(other) = self.also {
                    self.block[other] = 0xEE;
                }
            }
            other => panic!("{other:02x} is not sent"),
        }
        said
    }
}

#[derive(Clone)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(State {
            block: block(),
            ..State::default()
        })))
    }

    fn product(&self) -> u16 {
        if self.with(|m| m.by_receiver) {
            0x22A0
        } else {
            0x22B8
        }
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let product = self.product();
        Ok(vec![Interface {
            model: find(0x320F, product).unwrap(),
            ids: (0x320F, product),
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.with(|m| m.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(std::mem::take(&mut self.1))
    }
}

struct Rig {
    mouse: Mouse,
    service: InputDevices,
    id: DeviceId,
}

fn rig(mouse: &Mouse, dir: Option<&std::path::Path>) -> Rig {
    let clock = Clock::fixed(Timestamp::from_millis(0));
    talk::QUICK.set(true);
    let bus = Box::new(mouse.clone());
    let service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    if let Some(dir) = dir {
        service.keep_backups_in(dir);
    }
    let id = service.snapshots().remove(0).peripheral.id;
    service.read_settings(id).wait().unwrap();
    Rig {
        mouse: mouse.clone(),
        service,
        id,
    }
}

impl Rig {
    fn set(&self, setting: InputSetting) -> Result<WriteOutcome, ApiError> {
        self.service.set(self.id, setting).wait()
    }

    fn kept(&self) -> Option<KeptCopy> {
        self.service
            .snapshots()
            .remove(0)
            .settings
            .unwrap()
            .kept_copy
    }

    fn put_back(&self) -> Result<WriteOutcome, ApiError> {
        self.service.put_settings_back(self.id).wait()
    }

    fn block(&self) -> Vec<u8> {
        self.mouse.with(|m| m.block.clone())
    }
}

#[test]
fn a_change_keeps_the_block_and_it_can_be_put_back() {
    let dir = tempfile::tempdir().unwrap();
    let rig = rig(&Mouse::new(), Some(dir.path()));
    assert_eq!(rig.kept(), None);
    let done = rig.set(InputSetting::Debounce(8));
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.block()[70], 8);
    assert_eq!(rig.kept(), Some(KeptCopy::PutBack));
    // A second change keeps the block from before the first.
    assert_eq!(
        rig.set(InputSetting::MotionSync(true)),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(rig.put_back(), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.block(), block());
    assert_eq!(rig.kept(), None);
    assert!(rig.put_back().is_err());
}

#[test]
fn a_change_that_moved_something_else_is_not_done_and_offers_the_block_from_before() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new();
    let rig = rig(&mouse, Some(dir.path()));
    mouse.with(|m| m.also = Some(100));
    let done = rig.set(InputSetting::Debounce(8));
    assert_eq!(done, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(rig.kept(), Some(KeptCopy::OthersChanged));
    mouse.with(|m| m.also = None);
    assert_eq!(rig.put_back(), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.block(), block());
}

#[test]
fn a_write_that_was_cut_off_is_named_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new();
    mouse.with(|m| m.by_receiver = true);
    let first = rig(&mouse, Some(dir.path()));
    // Two stages lie in two pieces of a receiver: the first is taken, the second never.
    let stages = [450, 850, 800].map(|d| Dpi { x: d, y: d }).to_vec();
    let wanted = InputSetting::DpiStages(DpiStages { stages, active: 0 });
    mouse.with(|m| m.cut_after = Some(1));
    assert_eq!(first.set(wanted), Ok(WriteOutcome::NotConfirmed));
    assert_ne!(first.block(), block());
    assert_eq!(first.kept(), Some(KeptCopy::CutOff));
    mouse.with(|m| m.cut_after = None);
    let second = rig(&mouse, Some(dir.path()));
    assert_eq!(second.kept(), Some(KeptCopy::CutOff));
    assert_eq!(second.put_back(), Ok(WriteOutcome::Confirmed));
    assert_eq!(second.block(), block());
    assert_eq!(second.kept(), None);
}

#[test]
fn without_a_copy_nothing_is_written() {
    let rig = rig(&Mouse::new(), None);
    assert!(rig.set(InputSetting::Debounce(8)).is_err());
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("kept-settings"), "in the way").unwrap();
    let blocked = self::rig(&Mouse::new(), Some(dir.path()));
    assert!(blocked.set(InputSetting::Debounce(8)).is_err());
    for mouse in [rig.mouse, blocked.mouse] {
        assert_eq!(mouse.with(|m| m.written), 0);
    }
}

#[test]
fn settings_that_something_else_wrote_are_not_put_back_over() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new();
    let first = rig(&mouse, Some(dir.path()));
    first.set(InputSetting::Debounce(8)).unwrap();
    mouse.with(|m| m.block[72] = 1);
    let second = rig(&mouse, Some(dir.path()));
    assert_eq!(second.kept(), None);
    let written = mouse.with(|m| m.written);
    assert!(second.put_back().is_err());
    assert_eq!(mouse.with(|m| m.written), written);
    // The next change keeps what it found.
    let found = second.block();
    second.set(InputSetting::Debounce(2)).unwrap();
    assert_eq!(second.put_back(), Ok(WriteOutcome::Confirmed));
    assert_eq!(second.block(), found);
}
