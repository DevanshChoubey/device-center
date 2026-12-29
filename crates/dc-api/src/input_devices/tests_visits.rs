//! A made-up Ironclaw RGB Wireless on its cable: synthetic, answering as `OpenMouse` mouse-protocol ef29e64
//! `captures/corsair-ironclaw-rgb-wireless/README.md` says (derived-upstream): in its own mode it refuses every change. What a visit does step by step
//! is tested in `dc_protocol::corsair_visit` and `crate::corsair_visits`; here is what the service makes of it.

use dc_core::Timestamp;
use dc_core::input::LightZone;
use dc_core::more::More;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;
use crate::scenes::{By, Item, Part, Reach, Run, Scene, State as Went, places};

const NOTE: &str = "corsair-visits.json";

struct Mouse {
    mode: u8,
    tenths: u16,
    stage: u8,
    /// The stages that are on; `None` when it does not say.
    stages: Option<u8>,
    /// It does not go back to its own mode.
    stays: bool,
    /// A change does not last when it goes back.
    forgets: bool,
    /// Every report it got.
    got: Vec<Vec<u8>>,
    /// Whether the note was there when it was put into the special mode.
    noted: Option<bool>,
    dir: Option<std::path::PathBuf>,
}

#[derive(Clone)]
struct Cable {
    mouse: Arc<Mutex<Mouse>>,
    plugged: Arc<AtomicBool>,
}

impl Mouse {
    fn answer(&mut self, command: u8, property: u8, value: u16) -> Vec<u8> {
        let [low, high] = value.to_le_bytes();
        let said = |v: u16| [&[0, 2, 0][..], &v.to_le_bytes()].concat();
        match (command, property) {
            (2, 0x01) => said(4),
            (2, 0x02) => said(self.tenths),
            (2, 0x03) => said(self.mode.into()),
            (2, 0x12) => said(0x1B4C),
            (2, 0x21 | 0x22) => said([800, 1600, 2400][usize::from(self.stage)]),
            (2, 0x4F) => said(self.stage.into()),
            (2, 0x1F) if self.stages.is_some() => said(self.stages.unwrap_or(0).into()),
            (1, 0x03) if low == 1 && self.stays => vec![0, 1, 3],
            (1, 0x03) => {
                if low == 2 {
                    let note = self.dir.as_ref().map(|d| d.join(NOTE));
                    let text = note.and_then(|n| std::fs::read_to_string(n).ok());
                    self.noted = Some(text.is_some_and(|t| t.contains("Ironclaw")));
                }
                self.mode = low;
                vec![0, 1, 0]
            }
            // In its own mode it refuses.
            (1, _) if self.mode == 1 => vec![0, 1, 3],
            (1, 0x02) => {
                if !self.forgets {
                    self.tenths = u16::from_le_bytes([low, high]);
                }
                vec![0, 1, 0]
            }
            (1, 0x4F) => {
                self.stage = low;
                vec![0, 1, 0]
            }
            _ => vec![0, command, 5],
        }
    }

    /// The changes it got: number and value.
    fn changes(&self) -> Vec<(u8, u16)> {
        let sets = self.got.iter().filter(|b| b[2] == 1);
        sets.map(|b| (b[3], u16::from_le_bytes([b[5], b[6]])))
            .collect()
    }
}

impl InputBus for Cable {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        if !self.plugged.load(Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        let ids = (0x1B1C, 0x1B4C);
        Ok(vec![Interface {
            model: find(ids.0, ids.1).unwrap(),
            ids,
            name: None,
            identity: b"1b1c:1b4c port 1-2 serial MADE-UP".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Cable, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let bytes = frame.bytes();
        assert_eq!((bytes.len(), bytes[0], bytes[1]), (65, 0, 8));
        let mut mouse = self.0.mouse.lock().unwrap();
        mouse.got.push(bytes.to_vec());
        let value = u16::from_le_bytes([bytes[5], bytes[6]]);
        let mut answer = [vec![0], mouse.answer(bytes[2], bytes[3], value)].concat();
        answer.resize(65, 0);
        self.1 = answer;
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(std::mem::take(&mut self.1))
    }
}

struct Rig {
    cable: Cable,
    service: InputDevices,
    id: DeviceId,
    clock: Clock,
}

fn cable(dir: Option<&std::path::Path>) -> Cable {
    Cable {
        mouse: Arc::new(Mutex::new(Mouse {
            mode: 1,
            tenths: 1000,
            stage: 1,
            stages: Some(0b111),
            stays: false,
            forgets: false,
            got: Vec::new(),
            noted: None,
            dir: dir.map(std::path::Path::to_owned),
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
        screens_dir: None,
        slept: None,
    };
    let clock = Clock::fixed(Timestamp::from_millis(1_797_900_000_000));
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
    fn one(&self) -> InputSnapshot {
        self.service.snapshots().remove(0)
    }

    fn set(&self, setting: &InputSetting) -> Result<WriteOutcome, ApiError> {
        self.service.set(self.id, setting.clone()).wait()
    }

    fn has(&self, field: InputField) -> Option<InputSetting> {
        let s = self.one().settings?;
        s.values.get(&field)?.value().map(|v| v.shown().clone())
    }

    fn mouse<T>(&self, f: impl FnOnce(&mut Mouse) -> T) -> T {
        f(&mut self.cable.mouse.lock().unwrap())
    }
}

const STAGE: InputField = InputField::More(More::StageInUse);
const DIM: InputSetting = InputSetting::Brightness(LightZone::Whole, 60);

fn is_refused(end: &Result<WriteOutcome, ApiError>, with: &str) {
    match end {
        Err(ApiError::Refused { reason }) => assert!(reason.contains(with), "{reason}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn it_is_read_without_a_visit_and_its_battery_is_not_shown() {
    let dir = tempfile::tempdir().unwrap();
    let rig = started(&cable(Some(dir.path())), Some(dir.path()));
    rig.service.read_settings(rig.id).wait().unwrap();
    let s = rig.one();
    assert_eq!(
        (&s.state, s.special),
        (&InputState::On, SpecialMode::Before)
    );
    assert_eq!(
        s.peripheral.name.as_deref(),
        Some("Corsair Ironclaw RGB Wireless")
    );
    assert!(matches!(s.battery(), Some(Reading::Unsupported { .. })));
    assert_eq!(
        rig.has(STAGE),
        Some(InputSetting::More(More::StageInUse, 1))
    );
    assert!(s.about_its_special_mode().is_some());
    assert_eq!(rig.mouse(|m| m.changes()), []);
}

#[test]
fn a_change_is_one_visit_with_the_note_on_disk_first() {
    let dir = tempfile::tempdir().unwrap();
    let rig = started(&cable(Some(dir.path())), Some(dir.path()));
    rig.service.read_settings(rig.id).wait().unwrap();
    assert_eq!(rig.set(&DIM), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.has(DIM.field()), Some(DIM));
    assert_eq!(rig.mouse(|m| m.changes()), [(3, 2), (2, 600), (3, 1)]);
    assert_eq!(rig.mouse(|m| m.noted), Some(true));
    // The note is gone with the visit, and the serial number was in nothing that was written.
    let left = std::fs::read_to_string(dir.path().join(NOTE)).unwrap();
    assert_eq!(left, "[]");
    // Another stage is another DPI, which is read again.
    let stage = InputSetting::More(More::StageInUse, 2);
    assert_eq!(rig.set(&stage), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.has(STAGE), Some(stage));
    let dpi = InputSetting::Dpi(dc_core::input::Dpi { x: 2400, y: 2400 });
    assert_eq!(rig.has(InputField::Dpi), Some(dpi.clone()));
    // What it does not offer starts no visit.
    let before = rig.mouse(|m| m.changes().len());
    for no in [
        dpi,
        InputSetting::PollingRate(500),
        InputSetting::More(More::StageInUse, 4),
    ] {
        assert!(rig.set(&no).is_err(), "{no:?}");
    }
    assert_eq!(rig.mouse(|m| m.changes().len()), before);
}

#[test]
fn a_value_that_does_not_last_is_not_confirmed() {
    let dir = tempfile::tempdir().unwrap();
    let rig = started(&cable(Some(dir.path())), Some(dir.path()));
    rig.mouse(|m| m.forgets = true);
    assert_eq!(rig.set(&DIM), Ok(WriteOutcome::NotConfirmed));
    let all = InputSetting::Brightness(LightZone::Whole, 100);
    assert_eq!(rig.has(DIM.field()), Some(all));
    assert_eq!(rig.one().special, SpecialMode::Before);
}

#[test]
fn nothing_is_sent_without_a_note_or_while_another_program_has_it() {
    let without = started(&cable(None), None);
    is_refused(&without.set(&DIM), "save a note");
    assert_eq!(without.one().special, SpecialMode::NoNote);
    assert_eq!(without.mouse(|m| m.changes()), []);

    let dir = tempfile::tempdir().unwrap();
    let rig = started(&cable(Some(dir.path())), Some(dir.path()));
    rig.mouse(|m| m.mode = 2);
    is_refused(&rig.set(&DIM), "another program");
    assert_eq!(rig.one().special, SpecialMode::AnotherProgram);
    assert_eq!(rig.mouse(|m| m.changes()), []);
    // That program let go of it.
    rig.mouse(|m| m.mode = 1);
    rig.service.refresh();
    rig.service.listed().wait().unwrap();
    assert_eq!(rig.one().special, SpecialMode::Before);
}

#[test]
fn one_that_stays_there_is_brought_back_before_anything_else_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let cable = cable(Some(dir.path()));
    {
        let rig = started(&cable, Some(dir.path()));
        rig.service.read_settings(rig.id).wait().unwrap();
        rig.mouse(|m| m.stays = true);
        assert_eq!(rig.set(&DIM), Ok(WriteOutcome::NotConfirmed));
        assert_eq!(rig.one().special, SpecialMode::Owed);
        // Another change sends the way back and nothing else.
        rig.mouse(|m| m.got.clear());
        is_refused(&rig.set(&DIM), "special mode");
        assert!(rig.mouse(|m| m.changes()).iter().all(|c| *c == (3, 1)));
        // Pulled out and plugged in again: its battery kept it running.
        for plugged in [false, true] {
            cable.plugged.store(plugged, Ordering::Relaxed);
            rig.service.refresh();
            rig.service.listed().wait().unwrap();
        }
        assert_eq!(rig.one().special, SpecialMode::StillOwed);
        rig.mouse(|m| m.got.clear());
    }
    // Device Center tried once more when it ended.
    let tried = std::mem::take(&mut cable.mouse.lock().unwrap().got);
    assert!(tried.iter().any(|b| b[2..4] == [1, 3]), "{tried:?}");
    cable.mouse.lock().unwrap().stays = false;
    let rig = started(&cable, Some(dir.path()));
    let got = rig.mouse(|m| std::mem::take(&mut m.got));
    // Its mode, the way back, the mode again; only then which mouse it is.
    let numbers: Vec<_> = got.iter().map(|b| (b[2], b[3])).collect();
    assert_eq!(numbers, [(2, 3), (2, 3), (1, 3), (2, 3), (2, 3), (2, 0x12)]);
    assert_eq!(rig.one().special, SpecialMode::Back);
    // The note is gone, so the next look asks for no mode.
    rig.service.refresh();
    rig.service.listed().wait().unwrap();
    assert!(rig.mouse(|m| m.got.iter().all(|b| b[3] != 3)));
    assert_eq!(rig.set(&DIM), Ok(WriteOutcome::Confirmed));
}

/// Only a person's own hand starts a visit (coordinator, 2026-12-29).
#[test]
fn no_scene_game_or_one_colour_changes_it() {
    let dir = tempfile::tempdir().unwrap();
    let rig = started(&cable(Some(dir.path())), Some(dir.path()));
    rig.service.read_settings(rig.id).wait().unwrap();
    let end = rig.service.set_for_now(rig.id, DIM).wait();
    is_refused(&end, "by hand only");
    let inputs = [rig.one()];
    let all = places(&[], &[], &inputs);
    assert_eq!(all[0].found.len(), 0);
    let mut scene = Scene::new("By hand".to_owned());
    scene.parts.push(Part {
        id: Some(rig.id),
        reach: Reach::Input,
        model: None,
        items: vec![Item::Input(DIM)],
    });
    for by in [By::Hand, By::Game] {
        let run = Run::new(&scene, &all, by);
        assert!(matches!(run.steps()[0].state, Went::Not(_)));
    }
    assert_eq!(crate::scenes::dark(&all, &inputs).can, 0);
    assert!(!crate::one_colour::has_light(&inputs[0]));
    let plan = crate::one_colour::plan(
        &inputs[0],
        crate::one_colour::Wish::Off,
        &crate::one_colour::Kept::default(),
    );
    assert!(
        matches!(plan, crate::one_colour::Plan::LeftOut(_)),
        "{plan:?}"
    );
    assert_eq!(rig.mouse(|m| m.changes()), []);
}

#[test]
fn a_computer_that_just_woke_up_makes_no_visit() {
    let dir = tempfile::tempdir().unwrap();
    let rig = started(&cable(Some(dir.path())), Some(dir.path()));
    rig.service.read_settings(rig.id).wait().unwrap();
    // An hour of the day went by, and no time for this program.
    rig.clock.advance(3_600_000);
    is_refused(&rig.set(&DIM), "woken up");
    assert_eq!(rig.one().special, SpecialMode::JustWoke);
    assert_eq!(rig.mouse(|m| m.changes()), []);
}
