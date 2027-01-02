//! AULA mice in the service: the block of settings, its copy and putting it back. The mouse is made up and written from the
//! source, not from our code: `aulaar` `564ad4e8`, `docs/PROTOCOL.md` and `tests/fake_device.py` (every answer repeats the first
//! seven bytes; byte 7 of the base information is the model, bytes 20 and 21 the firmware).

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
    // Every piece of a cable and of a receiver holds something.
    b[73] = 0x5A;
    b[100] = 0xC3;
    b[124] = 0x11;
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
    /// The model it says it is, and the second byte of its firmware, when not those of [`Mouse::new`].
    model: Option<u8>,
    firmware: Option<u8>,
    /// It says nothing at all.
    silent: bool,
    /// Its DPI button is pressed just after it was written to.
    pressed: bool,
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        if self.silent {
            return Vec::new();
        }
        let mut said = frame.to_vec();
        let at = usize::from(u16::from_le_bytes([frame[5], frame[6]]));
        let length = usize::from(frame[4]);
        match frame[3] {
            0xAA => said[8] = 1,
            0x1A => said[8] = 70,
            0x03 => {
                let mut info = [0; 22];
                info[7] = self.model.unwrap_or(6);
                (info[20], info[21]) = (0x10, self.firmware.unwrap_or(0x05));
                said[8..][..length].copy_from_slice(&info[at..][..length]);
            }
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
                if self.pressed {
                    self.block[12] = 2;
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

/// The blocks kept on disk, each file's, the one in use last.
fn kept_blocks(dir: &std::path::Path) -> Vec<Vec<u8>> {
    let mut files: Vec<_> = std::fs::read_dir(dir.join("kept-settings"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    // Those set aside by their number, then the one in use.
    files.sort_by_key(|f| {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        let number = name.strip_suffix(".json").and_then(|n| n.rsplit_once('-'));
        number.map_or(u32::MAX, |(_, n)| n.parse().unwrap())
    });
    let block = |f: &std::path::PathBuf| {
        let text = std::fs::read_to_string(f).unwrap();
        let record: serde_json::Value = serde_json::from_str(&text).unwrap();
        serde_json::from_value(record["kept"].clone()).unwrap()
    };
    files.iter().map(block).collect()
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

    fn keep(&self) -> Result<WriteOutcome, ApiError> {
        self.service.keep_settings_as_they_are(self.id).wait()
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
    // What the mouse made of it is not ours: nothing is put back over it, and the old block stays on disk.
    mouse.with(|m| m.also = None);
    let (now, written) = (rig.block(), mouse.with(|m| m.written));
    assert!(rig.put_back().is_err());
    assert_eq!(
        (rig.block(), mouse.with(|m| m.written)),
        (now.clone(), written)
    );
    assert_eq!(kept_blocks(dir.path()), [block()]);
    // The next change keeps what it finds, and does not write over the older copy.
    rig.set(InputSetting::MotionSync(true)).unwrap();
    assert_eq!(kept_blocks(dir.path()), [block(), now]);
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

#[test]
fn a_change_that_is_already_so_shows_what_was_read() {
    let mouse = Mouse::new();
    let rig = rig(&mouse, Some(tempfile::tempdir().unwrap().path()));
    mouse.with(|m| m.block[71] = 1);
    let done = rig.set(InputSetting::MotionSync(true));
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    let settings = rig.service.snapshots().remove(0).settings.unwrap();
    let value = settings.values.get(&InputField::MotionSync).unwrap();
    let shown = value.value().map(|v| v.shown().clone());
    assert_eq!(shown, Some(InputSetting::MotionSync(true)));
    assert_eq!(mouse.with(|m| m.written), 0);
}

#[test]
fn a_press_of_the_dpi_button_after_a_write_is_not_a_cut_off() {
    let mouse = Mouse::new();
    let dir = tempfile::tempdir().unwrap();
    let rig = rig(&mouse, Some(dir.path()));
    mouse.with(|m| m.pressed = true);
    let done = rig.set(InputSetting::Debounce(8));
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.kept(), Some(KeptCopy::PutBack));
}

/// A receiver whose write of two stages stops after the first piece.
fn cut_off(dir: &std::path::Path) -> (Mouse, Rig) {
    let mouse = Mouse::new();
    mouse.with(|m| m.by_receiver = true);
    let first = rig(&mouse, Some(dir));
    let stages = [450, 850, 800].map(|d| Dpi { x: d, y: d }).to_vec();
    let wanted = InputSetting::DpiStages(DpiStages { stages, active: 0 });
    mouse.with(|m| m.cut_after = Some(m.written.saturating_add(1)));
    assert_eq!(first.set(wanted), Ok(WriteOutcome::NotConfirmed));
    mouse.with(|m| m.cut_after = None);
    (mouse, first)
}

#[test]
fn after_a_cut_off_nothing_is_changed_until_it_is_put_back_or_kept() {
    let dir = tempfile::tempdir().unwrap();
    let (mouse, first) = cut_off(dir.path());
    let written = mouse.with(|m| m.written);
    assert!(first.set(InputSetting::Debounce(8)).is_err());
    let second = rig(&mouse, Some(dir.path()));
    assert_eq!(second.kept(), Some(KeptCopy::CutOff));
    assert!(second.set(InputSetting::Debounce(8)).is_err());
    assert_eq!(mouse.with(|m| m.written), written);
    let keep = second.service.keep_settings_as_they_are(second.id).wait();
    assert_eq!(keep, Ok(WriteOutcome::Confirmed));
    assert_eq!(second.kept(), None);
    // The old block is still on disk.
    assert_eq!(kept_blocks(dir.path()), [block()]);
    assert_eq!(
        second.set(InputSetting::Debounce(8)),
        Ok(WriteOutcome::Confirmed)
    );
}

#[test]
fn a_put_back_that_is_cut_off_is_named_and_can_be_done_again() {
    let dir = tempfile::tempdir().unwrap();
    let (mouse, first) = cut_off(dir.path());
    mouse.with(|m| m.cut_after = Some(m.written));
    assert_ne!(first.put_back(), Ok(WriteOutcome::Confirmed));
    mouse.with(|m| m.cut_after = None);
    let second = rig(&mouse, Some(dir.path()));
    assert_eq!(second.kept(), Some(KeptCopy::CutOff));
    assert_eq!(second.put_back(), Ok(WriteOutcome::Confirmed));
    assert_eq!(second.block(), block());
}

#[test]
fn a_cut_off_that_left_something_else_keeps_the_old_block_and_offers_no_put_back() {
    let dir = tempfile::tempdir().unwrap();
    let (mouse, _) = cut_off(dir.path());
    mouse.with(|m| m.block[100] = 0x01);
    let second = rig(&mouse, Some(dir.path()));
    assert_eq!(second.kept(), Some(KeptCopy::CutOffUnknown));
    assert!(second.put_back().is_err());
    assert!(second.set(InputSetting::Debounce(8)).is_err());
    assert_eq!(kept_blocks(dir.path()), [block()]);
}

#[test]
fn a_damaged_copy_stops_changes_and_is_set_aside_by_the_person() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new();
    let first = rig(&mouse, Some(dir.path()));
    first.set(InputSetting::Debounce(8)).unwrap();
    let file = dir
        .path()
        .join("kept-settings")
        .join(format!("{}.json", first.id));
    std::fs::write(&file, "not a copy").unwrap();
    let second = rig(&mouse, Some(dir.path()));
    assert_eq!(second.kept(), Some(KeptCopy::Damaged));
    let written = mouse.with(|m| m.written);
    assert!(second.set(InputSetting::Debounce(2)).is_err());
    assert!(second.put_back().is_err());
    assert_eq!(mouse.with(|m| m.written), written);
    second
        .service
        .keep_settings_as_they_are(second.id)
        .wait()
        .unwrap();
    assert_eq!(second.kept(), None);
    assert_eq!(
        second.set(InputSetting::Debounce(2)),
        Ok(WriteOutcome::Confirmed)
    );
}

#[test]
fn another_mouse_or_firmware_does_not_take_the_place_of_a_kept_block() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new();
    let first = rig(&mouse, Some(dir.path()));
    first.set(InputSetting::Debounce(8)).unwrap();
    // The same model with other settings on the same receiver: or this mouse after other software.
    mouse.with(|m| {
        m.block = block();
        m.block[72] = 1;
    });
    let other = mouse.with(|m| m.block.clone());
    let second = rig(&mouse, Some(dir.path()));
    assert_eq!(second.kept(), None);
    second.set(InputSetting::Debounce(2)).unwrap();
    assert_eq!(kept_blocks(dir.path()), [block(), other]);
    // With other firmware nothing of the copy is offered.
    mouse.with(|m| m.firmware = Some(0x06));
    let third = rig(&mouse, Some(dir.path()));
    assert_eq!(third.kept(), None);
    assert!(third.put_back().is_err());
}

#[test]
fn no_put_back_is_offered_where_it_would_be_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new();
    let first = rig(&mouse, Some(dir.path()));
    first.set(InputSetting::Debounce(8)).unwrap();
    mouse.with(|m| m.block[70] = 0xEE);
    let second = rig(&mouse, Some(dir.path()));
    assert_eq!(second.kept(), None);
}

#[test]
fn the_copy_of_another_model_says_nothing_of_this_mouse() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new();
    let first = rig(&mouse, Some(dir.path()));
    first.set(InputSetting::Debounce(8)).unwrap();
    mouse.with(|m| m.model = Some(7));
    let second = rig(&mouse, Some(dir.path()));
    assert_eq!(second.kept(), None);
    assert!(second.put_back().is_err());
}

// One rule: a change is refused if and only if a notice that stops changes is shown, whatever the mouse now says it is.
#[test]
fn a_cut_off_that_stops_changes_is_always_shown_with_a_way_out() {
    for change in [
        |m: &mut State| m.model = Some(7),
        |m: &mut State| m.firmware = Some(0x06),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (mouse, _) = cut_off(dir.path());
        mouse.with(change);
        let second = rig(&mouse, Some(dir.path()));
        assert_eq!(second.kept(), Some(KeptCopy::CutOffUnknown));
        assert!(second.set(InputSetting::Debounce(8)).is_err());
        assert!(second.put_back().is_err());
        assert_eq!(second.keep(), Ok(WriteOutcome::Confirmed));
        assert_eq!(second.kept(), None);
        assert_eq!(
            second.set(InputSetting::Debounce(8)),
            Ok(WriteOutcome::Confirmed)
        );
        assert_eq!(kept_blocks(dir.path()).first(), Some(&block()));
    }
}

#[test]
fn a_cut_off_put_back_records_what_it_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new();
    mouse.with(|m| m.by_receiver = true);
    let first = rig(&mouse, Some(dir.path()));
    let stages = [450, 850, 800].map(|d| Dpi { x: d, y: d }).to_vec();
    let wanted = InputSetting::DpiStages(DpiStages { stages, active: 0 });
    assert_eq!(first.set(wanted), Ok(WriteOutcome::Confirmed));
    let written = first.block();
    mouse.with(|m| m.cut_after = Some(m.written.saturating_add(1)));
    assert_ne!(first.put_back(), Ok(WriteOutcome::Confirmed));
    let file = dir
        .path()
        .join("kept-settings")
        .join(format!("{}.json", first.id));
    let record: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let from: Vec<u8> = serde_json::from_value(record["from"].clone()).unwrap();
    assert_eq!(from, written);
}

#[test]
fn a_note_that_other_settings_changed_can_be_dismissed_and_keeps_the_old_block() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new();
    let rig = rig(&mouse, Some(dir.path()));
    mouse.with(|m| m.also = Some(100));
    rig.set(InputSetting::Debounce(8)).unwrap();
    mouse.with(|m| m.also = None);
    assert_eq!(rig.kept(), Some(KeptCopy::OthersChanged));
    assert_eq!(rig.keep(), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.kept(), None);
    assert_eq!(kept_blocks(dir.path()), [block()]);
    rig.set(InputSetting::MotionSync(true)).unwrap();
    assert_eq!(kept_blocks(dir.path()).first(), Some(&block()));
}

#[test]
fn a_copy_is_set_aside_also_when_the_mouse_does_not_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (mouse, _) = cut_off(dir.path());
    let second = rig(&mouse, Some(dir.path()));
    mouse.with(|m| m.silent = true);
    second.service.refresh();
    tests::settle(&second.service);
    assert_eq!(second.keep(), Ok(WriteOutcome::Confirmed));
    mouse.with(|m| m.silent = false);
    assert_eq!(rig(&mouse, Some(dir.path())).kept(), None);
}

// A copy is tiny, and one of them can be the only original: none is ever deleted, also not one that cannot be read.
#[test]
fn ten_changes_in_a_row_leave_every_file_that_was_set_aside() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new();
    let rig = rig(&mouse, Some(dir.path()));
    let folder = dir.path().join("kept-settings");
    rig.set(InputSetting::MotionSync(true)).unwrap();
    std::fs::write(folder.join(format!("{}.json", rig.id)), "damaged").unwrap();
    rig.service.read_settings(rig.id).wait().unwrap();
    rig.keep().unwrap();
    for turn in 1..=10_u8 {
        // Something else wrote the mouse each time, so each copy takes the place of the one before.
        mouse.with(|m| m.block[100] = turn);
        rig.service.read_settings(rig.id).wait().unwrap();
        rig.set(InputSetting::MotionSync(turn % 2 == 0)).unwrap();
    }
    // The damaged one, nine copies set aside, and the one in use.
    let files = std::fs::read_dir(&folder).unwrap().count();
    assert_eq!(files, 11);
}
