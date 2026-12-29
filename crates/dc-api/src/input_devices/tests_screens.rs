//! Made-up Apex keyboards with a screen: synthetic, answering as `mdapex` 2d194462 `PROTOCOL.md` L68-L69 says (derived-upstream). What is sent is tested
//! in `dc_protocol::input::screen`; here is when it is sent, and that the screen always goes back.

use dc_core::Timestamp;
use dc_protocol::input::{Channel, Frame, Model, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const NOTE: &str = "input-screens.json";
const T0: i64 = 1_797_900_000_000;

struct Keyboard {
    product: u16,
    firmware: Option<u16>,
    /// A picture of ours is there.
    shows: bool,
    /// It does not answer when it is to give its screen back, and does not do it.
    stubborn: bool,
    /// What was sent, by its first bytes, and whether the note was there then.
    got: Vec<(Vec<u8>, bool)>,
    note: std::path::PathBuf,
}

#[derive(Clone)]
struct Cable {
    keyboard: Arc<Mutex<Keyboard>>,
    plugged: Arc<AtomicBool>,
}

impl InputBus for Cable {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        if !self.plugged.load(Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        let ids = (0x1038, self.keyboard.lock().unwrap().product);
        Ok(vec![Interface {
            model: find(ids.0, ids.1).unwrap(),
            ids,
            name: None,
            identity: b"SYNTHETIC".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        self.open_for(interface, interface.model)
    }

    fn open_for(&self, _: &Interface, way: &'static Model) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), way.channel, Vec::new())))
    }
}

struct Link(Cable, Channel, Vec<u8>);

impl InputLink for Link {
    fn firmware(&self) -> Option<u16> {
        self.0.keyboard.lock().unwrap().firmware
    }

    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let bytes = frame.bytes();
        assert!(self.1.kind_of(bytes).is_some(), "it was opened another way");
        if !self.0.plugged.load(Ordering::Relaxed) {
            return Err(HidError::Unplugged);
        }
        let mut keyboard = self.0.keyboard.lock().unwrap();
        self.2 = Vec::new();
        let picture = match bytes {
            [0x61, ..] | [0x1F, 0x81, ..] => true,
            [0, 0x69, ..] | [0, 0x1F, 0x82, ..] => false,
            // It is asked for what its keys do, to see that it is there.
            [0xB6, ..] => {
                self.2 = bytes.to_vec();
                self.2[1..].rotate_right(1);
                return Ok(());
            }
            other => panic!("{:02X?}", &other[..4]),
        };
        let noted = std::fs::read_to_string(&keyboard.note).is_ok_and(|text| text != "[]");
        keyboard.got.push((bytes[..3].to_vec(), noted));
        if picture || !keyboard.stubborn {
            keyboard.shows = picture;
        }
        if bytes[1] == 0x1F && !keyboard.stubborn {
            let mut answer = vec![0, 0x1F, 0, 0x82];
            answer.resize(65, 0);
            self.2 = answer;
        }
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(std::mem::take(&mut self.2))
    }
}

struct Rig {
    cable: Cable,
    service: InputDevices,
    id: DeviceId,
    clock: Clock,
}

fn cable(product: u16, dir: &std::path::Path) -> Cable {
    Cable {
        keyboard: Arc::new(Mutex::new(Keyboard {
            product,
            firmware: Some(0x0416),
            shows: false,
            stubborn: false,
            got: Vec::new(),
            note: dir.join(NOTE),
        })),
        plugged: Arc::new(AtomicBool::new(true)),
    }
}

fn started(cable: &Cable, dir: Option<&std::path::Path>) -> Rig {
    talk::QUICK.set(true);
    let begin = Begin {
        open: true,
        dialogs: Dialogs::REAL,
        data_dir: dir,
        screens_dir: dir,
        slept: None,
    };
    let clock = Clock::fixed(Timestamp::from_millis(T0));
    let bus = Box::new(cable.clone());
    let service =
        InputDevices::begin(bus, [7; 32], clock.clone(), Arc::new(|| {}), &begin).unwrap();
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    Rig {
        cable: cable.clone(),
        service,
        id,
        clock,
    }
}

impl Rig {
    fn stage(&self) -> ScreenStage {
        self.service.snapshots()[0].screen.unwrap().stage
    }

    fn show(&self, minutes: u16) -> Result<Timestamp, ApiError> {
        let picture = Picture::default().swapped();
        self.service.show_picture(self.id, picture, minutes).wait()
    }

    fn back(&self) -> Result<Timestamp, ApiError> {
        self.service.give_screen_back(self.id).wait()
    }

    /// Has the service look at the clock.
    fn look(&self) {
        self.service.refresh();
        self.service.listed().wait().unwrap();
    }

    fn shows(&self) -> bool {
        self.cable.keyboard.lock().unwrap().shows
    }

    fn got(&self) -> Vec<(Vec<u8>, bool)> {
        std::mem::take(&mut self.cable.keyboard.lock().unwrap().got)
    }
}

fn at(millis: i64) -> Timestamp {
    Timestamp::from_millis(T0.saturating_add(millis))
}

fn says(end: Result<Timestamp, ApiError>, part: &str) {
    match end {
        Err(ApiError::Refused { reason }) => assert!(reason.contains(part), "{reason}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_picture_is_sent_for_a_time_and_goes_back_by_itself() {
    for (product, confirmed) in [(0x1640, false), (0x1628, true)] {
        let dir = tempfile::tempdir().unwrap();
        let rig = started(&cable(product, dir.path()), Some(dir.path()));
        assert_eq!(rig.stage(), ScreenStage::Own);
        assert_eq!(rig.show(10), Ok(at(0)));
        let until = at(600_000);
        assert_eq!(rig.stage(), ScreenStage::Sent { at: at(0), until });
        assert!(rig.shows());
        let sent = rig.got();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].1, "the note is on the disk before the picture");
        rig.clock.advance(599_000);
        rig.look();
        assert!(rig.shows(), "too early");
        rig.clock.advance(1000);
        rig.look();
        rig.look();
        assert!(!rig.shows());
        let stage = ScreenStage::Back {
            at: until,
            confirmed,
        };
        assert_eq!(rig.stage(), stage);
        assert_eq!(rig.got().len(), 1, "once");
        assert_eq!(
            std::fs::read_to_string(dir.path().join(NOTE)).unwrap(),
            "[]"
        );
    }
}

#[test]
fn it_goes_back_when_device_center_ends() {
    let dir = tempfile::tempdir().unwrap();
    let cable = cable(0x1610, dir.path());
    let rig = started(&cable, Some(dir.path()));
    assert!(rig.show(60).is_ok());
    drop(rig);
    assert!(!cable.keyboard.lock().unwrap().shows);
    // Nothing is left to be said of it.
    assert_eq!(started(&cable, Some(dir.path())).stage(), ScreenStage::Own);
}

/// What a program leaves that shows a picture and dies: the picture and the note. Its lock goes with it.
fn left(cable: &Cable, dir: &std::path::Path, id: DeviceId) {
    let left = serde_json::to_string(&[id]).unwrap();
    std::fs::write(dir.join(NOTE), left).unwrap();
    cable.keyboard.lock().unwrap().shows = true;
}

fn note(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join(NOTE)).unwrap()
}

#[test]
fn a_picture_that_was_left_there_goes_back_by_itself_at_the_next_start() {
    for (product, confirmed) in [(0x1628, true), (0x1640, false)] {
        let dir = tempfile::tempdir().unwrap();
        let cable = cable(product, dir.path());
        let id = started(&cable, Some(dir.path())).id;
        left(&cable, dir.path(), id);
        let rig = started(&cable, Some(dir.path()));
        assert!(!rig.shows());
        let stage = ScreenStage::Back {
            at: at(0),
            confirmed,
        };
        assert_eq!(rig.stage(), stage);
        rig.look();
        assert_eq!(rig.got().len(), 1, "once");
        assert_eq!(note(dir.path()), "[]");
        // It was still there when the keyboard comes back to a program that runs.
        rig.cable.plugged.store(false, Ordering::Relaxed);
        rig.look();
        left(&cable, dir.path(), id);
        rig.cable.plugged.store(true, Ordering::Relaxed);
        rig.look();
        assert!(!rig.shows() && matches!(rig.stage(), ScreenStage::Back { .. }));
    }
}

#[test]
fn a_picture_that_another_program_shows_now_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let cable = cable(0x1628, dir.path());
    let dcx = started(&cable, Some(dir.path()));
    assert!(dcx.show(10).is_ok());
    dcx.got();
    let app = started(&cable, Some(dir.path()));
    app.look();
    assert_eq!(app.stage(), ScreenStage::ShownByAnother);
    says(app.show(1), "another program");
    assert_eq!(app.got(), [], "nothing is sent");
    assert!(app.shows());
    // That one ends as it should, and gives it back itself.
    drop(dcx);
    assert_eq!(app.got().len(), 1);
    app.look();
    assert_eq!((app.stage(), app.shows()), (ScreenStage::Own, false));
    assert!(app.show(1).is_ok());
}

#[test]
fn a_program_that_dies_while_another_one_runs_leaves_nothing_there() {
    let dir = tempfile::tempdir().unwrap();
    let cable = cable(0x1628, dir.path());
    let app = started(&cable, Some(dir.path()));
    // Another program shows one: its note and its lock.
    left(&cable, dir.path(), app.id);
    let lock = std::fs::File::create(dir.path().join(format!("input-screen-{}.lock", app.id)));
    let lock = lock.unwrap();
    lock.lock().unwrap();
    app.look();
    assert_eq!(app.stage(), ScreenStage::ShownByAnother);
    drop(lock);
    app.look();
    assert!(!app.shows());
    assert_eq!(note(dir.path()), "[]");
}

#[test]
fn without_a_note_nothing_is_given_back_whoever_has_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let cable = cable(0x1628, dir.path());
    let id = started(&cable, Some(dir.path())).id;
    let path = dir.path().join(format!("input-screen-{id}.lock"));
    let lock = std::fs::File::create(path).unwrap();
    for held in [false, true] {
        if held {
            lock.lock().unwrap();
        }
        let rig = started(&cable, Some(dir.path()));
        rig.look();
        assert_eq!((rig.stage(), rig.got().len()), (ScreenStage::Own, 0));
    }
}

#[test]
fn one_that_can_say_so_and_does_not_is_tried_again() {
    let dir = tempfile::tempdir().unwrap();
    let rig = started(&cable(0x1642, dir.path()), Some(dir.path()));
    assert!(rig.show(1).is_ok());
    rig.cable.keyboard.lock().unwrap().stubborn = true;
    says(rig.back(), "did not confirm");
    let again = at(60_000);
    assert_eq!(rig.stage(), ScreenStage::NotBack { again });
    assert_ne!(
        std::fs::read_to_string(dir.path().join(NOTE)).unwrap(),
        "[]"
    );
    rig.cable.keyboard.lock().unwrap().stubborn = false;
    rig.clock.advance(60_000);
    rig.look();
    assert!(!rig.shows());
    assert!(matches!(
        rig.stage(),
        ScreenStage::Back {
            confirmed: true,
            ..
        }
    ));
}

#[test]
fn nothing_is_sent_without_a_note_with_another_firmware_or_for_another_time() {
    let dir = tempfile::tempdir().unwrap();
    let rig = started(&cable(0x1640, dir.path()), None);
    says(rig.show(1), "save a note");
    let rig = started(&cable(0x1640, dir.path()), Some(dir.path()));
    assert!(matches!(rig.show(5), Err(ApiError::InvalidValue { .. })));
    rig.cable.keyboard.lock().unwrap().firmware = Some(0x0417);
    says(rig.show(1), "4.16.8");
    assert_eq!(rig.got(), []);
    assert_eq!(rig.stage(), ScreenStage::Own);
    assert_eq!(
        std::fs::read_to_string(dir.path().join(NOTE)).unwrap(),
        "[]"
    );
}

#[test]
fn a_keyboard_that_is_pulled_out_has_its_own_screen_again() {
    let dir = tempfile::tempdir().unwrap();
    let rig = started(&cable(0x1628, dir.path()), Some(dir.path()));
    assert!(rig.show(10).is_ok());
    for plugged in [false, true] {
        rig.cable.plugged.store(plugged, Ordering::Relaxed);
        rig.look();
    }
    assert_eq!(rig.stage(), ScreenStage::Own);
    assert_eq!(
        std::fs::read_to_string(dir.path().join(NOTE)).unwrap(),
        "[]"
    );
    rig.got();
    rig.clock.advance(3_600_000);
    rig.look();
    assert_eq!(rig.got(), [], "there is nothing to give back");
}

#[test]
fn a_device_without_such_a_screen_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let service = InputDevices::replay(
        "device 1532 00ab\n",
        [7; 32],
        Clock::fixed(at(0)),
        Arc::new(|| {}),
    );
    let service = service.unwrap();
    service.listed().wait().unwrap();
    let s = service.snapshots().remove(0);
    assert_eq!(s.screen, None);
    says(
        service.give_screen_back(s.peripheral.id).wait(),
        "no screen",
    );
    drop(dir);
}
