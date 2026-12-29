//! Keys, with the real conversation for a Basilisk V3 Pro and a made-up mouse that keeps what it is told. The mouse
//! is synthetic, built from the behaviour `docs/research/input/remapping.md` describes; its layouts are that
//! file's. These tests are about the copies on disk and what the service says.

use std::path::{Path, PathBuf};

use dc_core::{Freshness, Timestamp};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const BACK: KeyPosition = KeyPosition(4);
const FORWARD: KeyPosition = KeyPosition(5);

type Block = [u8; 7];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Mood {
    #[default]
    Well,
    Asleep,
    /// It takes a change and does not keep it.
    Forgetful,
    /// Nothing comes back once it was written to.
    SilentAfterAWrite,
    UnpluggedByAWrite,
}

/// The mouse, its receiver, and what happened.
#[derive(Default)]
struct State {
    /// By profile, layer and button; profile 0 is what it does now.
    keys: BTreeMap<(u8, u8, u8), Block>,
    profile: u8,
    writes: Vec<Vec<u8>>,
    mood: Mood,
    /// Is told of each question about a key.
    on_question: Option<Box<dyn FnMut() + Send>>,
    /// Where the copy must be before anything is written.
    copy: PathBuf,
    /// What tells this mouse from others: its port is in it.
    port: &'static str,
    by_cable: bool,
}

#[derive(Clone, Default)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn new(profile: u8) -> Self {
        let mouse = Self::default();
        mouse.with(|m| {
            m.profile = profile;
            for profile in 0..=5 {
                for layer in 0..=1 {
                    for button in [1, 2, 3, 4, 5, 9, 10] {
                        let click = [1, 1, button, 0, 0, 0, 0];
                        m.keys.insert((profile, layer, button), click);
                    }
                    for button in [0x0F, 0x34, 0x35, 0x60, 0x6A, 0x0E] {
                        let dpi = [6, 1, 6, 0, 0, 0, 0];
                        m.keys.insert((profile, layer, button), dpi);
                    }
                }
            }
        });
        mouse
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn does(&self, profile: u8, key: KeyPosition) -> Block {
        self.with(|m| m.keys[&(profile, 0, u8::try_from(key.0).unwrap())])
    }

    fn writes(&self) -> usize {
        self.with(|m| m.writes.len())
    }
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Result<Vec<u8>, HidError> {
        let mut answer = frame.to_vec();
        let at = (frame[8], frame[10], frame[9]);
        answer[0] = if self.mood == Mood::Asleep { 4 } else { 2 };
        match u16::from_be_bytes([frame[6], frame[7]]) {
            0x0780 => answer[9] = 0xD9,
            0x0784 => {}
            0x0584 => answer[8] = self.profile,
            0x028C => {
                if let Some(tell) = &mut self.on_question {
                    tell();
                }
                if self.mood == Mood::SilentAfterAWrite && !self.writes.is_empty() {
                    return Ok(Vec::new());
                }
                answer[11..18].copy_from_slice(&self.keys[&at]);
            }
            0x020C => {
                let copy = std::fs::read_to_string(&self.copy).unwrap();
                assert!(
                    !copy.contains("\"written\":[]"),
                    "the change is noted first"
                );
                self.writes.push(frame.to_vec());
                if self.mood == Mood::UnpluggedByAWrite {
                    return Err(HidError::Unplugged);
                }
                if self.mood != Mood::Forgetful {
                    let block = frame[11..18].try_into().unwrap();
                    self.keys.insert(at, block);
                    self.keys.insert((0, at.1, at.2), block);
                }
            }
            other => panic!("{other:04X}"),
        }
        answer[88] = answer[2..88].iter().fold(0, |sum, b| sum ^ b);
        Ok(answer)
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let (port, by_cable) = self.with(|m| (m.port, m.by_cable));
        let ids = (0x1532, if by_cable { 0x00AA } else { 0x00AB });
        Ok(vec![Interface {
            model: find(ids.0, ids.1).unwrap(),
            ids,
            name: None,
            identity: format!("SYNTHETIC-SERIAL{port}{by_cable}").into_bytes(),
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
        self.1 = self.0.with(|m| m.respond(frame.bytes()))?;
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

struct Rig {
    mouse: Mouse,
    service: InputDevices,
    clock: Clock,
    id: DeviceId,
    file: PathBuf,
}

fn rig_in(dir: &Path, mouse: &Mouse) -> Rig {
    let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
    let bus = Box::new(mouse.clone());
    talk::QUICK.set(true);
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir);
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    let file = dir
        .join("key-backups")
        .join(format!("{id}-{}.json", mouse.with(|m| m.profile)));
    mouse.with(|m| m.copy.clone_from(&file));
    Rig {
        mouse: mouse.clone(),
        service,
        clock,
        id,
        file,
    }
}

impl Rig {
    fn keys(&self) -> InputKeys {
        self.service.snapshots().remove(0).keys.unwrap()
    }

    fn set(&self, key: KeyPosition, change: KeyChange) -> Result<WriteOutcome, ApiError> {
        // The memory of the mouse rests between two changes.
        self.clock.advance(2_000);
        self.service.set_key(self.id, key, change).wait()
    }

    fn put_all_back(&self) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.restore_keys(self.id).wait()
    }

    /// The keys in the copy on disk.
    fn kept(&self) -> serde_json::Value {
        let text = std::fs::read(&self.file).unwrap();
        serde_json::from_slice::<serde_json::Value>(&text).unwrap()["keys"].clone()
    }

    fn is_stale(&self) -> bool {
        matches!(
            self.keys().map,
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
        )
    }
}

fn says(result: &Result<WriteOutcome, ApiError>, text: &str) -> bool {
    result.as_ref().is_err_and(|e| e.to_string().contains(text))
}

#[test]
fn reading_the_keys_keeps_no_copy() {
    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    assert_eq!(r.service.snapshots()[0].keys, None);
    assert_eq!(r.service.read_keys(r.id).wait(), Ok(()));
    let keys = r.keys();
    // Thirteen buttons, in both layers.
    assert_eq!((keys.offers.len(), keys.has_backup), (26, false));
    let map = keys.map.value().unwrap();
    assert_eq!(map.profile, 1);
    assert_eq!(map.action(BACK), Some(KeyAction::Mouse(MouseButton::Back)));
    assert!(!r.file.exists());
    let nothing = r.put_all_back();
    assert!(says(&nothing, "nothing to put back"), "{nothing:?}");
    assert!(says(
        &r.set(BACK, KeyChange::Original),
        "nothing to put back"
    ));
    assert_eq!(r.mouse.writes(), 0);
}

#[test]
fn the_first_copy_stays_and_one_key_goes_back_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    // The mouse itself checks that the copy is there before it is written to.
    assert_eq!(r.set(BACK, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    let first = r.kept();
    assert_eq!(first.as_array().unwrap().len(), 26);
    assert_eq!(first[3]["block"], serde_json::json!([1, 1, 4, 0, 0, 0, 0]));
    let keys = r.keys();
    assert!(keys.has_backup && keys.change.is_none());
    // It says which key is not as in the copy, and what that did.
    let did = KeyBinding {
        position: BACK,
        action: KeyAction::Mouse(MouseButton::Back),
    };
    assert_eq!(keys.changed, [did]);
    assert_eq!(keys.map.value().unwrap().action(BACK), Some(KeyAction::Off));
    let mute = KeyChange::Media(MediaKey::Mute);
    assert_eq!(r.set(BACK, mute), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.kept(), first);
    assert_eq!(
        r.set(BACK, KeyChange::Original),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(r.mouse.does(1, BACK), [1, 1, 4, 0, 0, 0, 0]);
    assert_eq!((r.kept(), r.mouse.writes()), (first, 3));
    assert!(r.keys().has_backup && r.keys().changed.is_empty());
    // Its serial number is neither in the file nor in its name, and nothing else was left there.
    let text = std::fs::read_to_string(&r.file).unwrap() + r.file.to_str().unwrap();
    assert!(!text.contains("SYNTHETIC"));
    assert_eq!(
        std::fs::read_dir(r.file.parent().unwrap()).unwrap().count(),
        1
    );
}

#[test]
fn all_keys_go_back_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(1);
    let r = rig_in(dir.path(), &mouse);
    assert_eq!(r.set(BACK, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.set(FORWARD, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    // Too soon after the change before, also for another run of the program.
    let again = |r: &Rig| r.service.set_key(r.id, BACK, KeyChange::Off).wait();
    assert!(says(&again(&r), "too often"), "{:?}", again(&r));
    drop(r);
    let r = rig_in(dir.path(), &mouse);
    r.clock.advance(4_000);
    assert!(says(&again(&r), "too often"));
    assert_eq!(r.put_all_back(), Ok(WriteOutcome::Confirmed));
    for key in [BACK, FORWARD] {
        let click = u8::try_from(key.0).unwrap();
        assert_eq!(mouse.does(1, key), [1, 1, click, 0, 0, 0, 0]);
    }
    assert_eq!(mouse.writes(), 4);
}

#[test]
fn each_profile_has_a_copy_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(1);
    let r = rig_in(dir.path(), &mouse);
    assert_eq!(r.set(BACK, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    // Its button switches it: the change is for the profile that was shown, so nothing is written.
    mouse.with(|m| m.profile = 2);
    let result = r.set(FORWARD, KeyChange::Off);
    assert!(says(&result, "another profile"), "{result:?}");
    assert!(r.is_stale());
    assert_eq!(mouse.writes(), 1);
    let second = r.file.with_file_name(format!("{}-2.json", r.id));
    mouse.with(|m| m.copy.clone_from(&second));
    assert_eq!(r.set(FORWARD, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    assert!(r.file.exists() && second.exists());
    assert_eq!(r.keys().map.value().unwrap().profile, 2);
    assert_eq!(mouse.does(1, FORWARD), [1, 1, 5, 0, 0, 0, 0]);
}

#[test]
fn without_a_copy_nothing_is_written() {
    // A file that is no copy is left as it is.
    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    std::fs::create_dir_all(r.file.parent().unwrap()).unwrap();
    std::fs::write(&r.file, "{\"layout\":").unwrap();
    for result in [r.set(BACK, KeyChange::Off), r.put_all_back()] {
        assert!(says(&result, "cannot be read"), "{result:?}");
    }
    assert_eq!(std::fs::read_to_string(&r.file).unwrap(), "{\"layout\":");
    assert_eq!(r.mouse.writes(), 0);

    // The folder cannot be made.
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("key-backups"), "a file").unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    assert!(says(&r.set(BACK, KeyChange::Off), "nothing was changed"));
    assert_eq!(r.mouse.writes(), 0);

    // Nobody said where.
    *r.service.shared.backups.lock().unwrap() = None;
    assert!(says(&r.set(BACK, KeyChange::Off), "no place to keep"));
    assert_eq!(r.service.read_keys(r.id).wait(), Ok(()));
}

#[test]
fn a_key_that_does_not_change_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    r.mouse.with(|m| m.mood = Mood::Forgetful);
    assert_eq!(r.set(BACK, KeyChange::Off), Ok(WriteOutcome::NotConfirmed));
    let told = Some(KeyWrite::NotConfirmed {
        requested: KeyRequest::One(BACK, KeyChange::Off),
        differing: vec![BACK],
    });
    let keys = r.keys();
    assert_eq!(keys.change, told);
    let does = keys.map.value().unwrap().action(BACK);
    assert_eq!(does, Some(KeyAction::Mouse(MouseButton::Back)));
    // Another look that shows the same does not hide it, and nothing is sent again.
    r.service.read_keys(r.id).wait().unwrap();
    assert_eq!((r.keys().change, r.mouse.writes()), (told, 1));
}

#[test]
fn a_mouse_that_goes_away_during_a_change_leaves_no_current_keys() {
    for mood in [Mood::SilentAfterAWrite, Mood::UnpluggedByAWrite] {
        let dir = tempfile::tempdir().unwrap();
        let r = rig_in(dir.path(), &Mouse::new(1));
        r.mouse.with(|m| m.mood = mood);
        assert_eq!(r.set(BACK, KeyChange::Off), Ok(WriteOutcome::NotConfirmed));
        assert!(r.is_stale());
        assert!(matches!(
            r.keys().change,
            Some(KeyWrite::NotConfirmed { differing, .. }) if differing.is_empty()
        ));
        assert_eq!(r.mouse.writes(), 1, "it is not sent again");
    }
}

#[test]
fn a_key_that_stays_as_it_is_and_a_sleeping_mouse_are_not_written_to() {
    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    r.service.read_keys(r.id).wait().unwrap();
    let main = r.set(KeyPosition(1), KeyChange::Off);
    assert!(says(&main, "stay as they are"), "{main:?}");
    assert_eq!(
        r.set(KeyPosition(77), KeyChange::Off),
        Err(ApiError::InvalidValue { what: "key" })
    );
    r.mouse.with(|m| m.mood = Mood::Asleep);
    r.service.refresh();
    r.service.listed().wait().unwrap();
    assert!(r.is_stale());
    assert_eq!(r.set(BACK, KeyChange::Off), Err(ApiError::NotConnected));
    assert!(!r.file.exists());
    assert_eq!(r.mouse.writes(), 0);
}

#[test]
fn a_change_of_a_key_that_was_never_sent_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    assert_eq!(r.set(BACK, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    r.mouse.with(|m| m.mood = Mood::Asleep);
    let ended = r.set(BACK, KeyChange::Original);
    assert!(says(&ended, "was not sent"), "{ended:?}");
    assert_eq!(r.mouse.writes(), 1, "only the first change");
    assert_eq!(r.keys().change, None);
    assert!(r.is_stale());
}

#[test]
fn a_reading_of_the_keys_gives_way_to_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    r.service.read_keys(r.id).wait().unwrap();
    let (shared, id) = (Arc::clone(&r.service.shared), r.id);
    let asked = Arc::new(Mutex::new(0));
    let count = Arc::clone(&asked);
    r.mouse.with(|m| {
        m.on_question = Some(Box::new(move || {
            let mut count = count.lock().unwrap();
            *count += 1;
            // Someone changes a setting while the third button is asked.
            if *count == 3 {
                shared.changing().insert(id);
            }
        }));
    });
    let read = r.service.read_keys(r.id).wait();
    assert_eq!(read, Err(ApiError::WritePending));
    assert_eq!(*asked.lock().unwrap(), 3, "nothing more was asked");
    assert!(!r.is_stale(), "what was read before stands");
    // A change itself reads all it needs.
    r.service.shared.changing().remove(&r.id);
    assert_eq!(r.set(BACK, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.service.read_keys(r.id).wait(), Ok(()));
}

#[test]
fn a_change_of_a_key_waits_for_a_change_of_a_setting() {
    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    r.service.shared.changing().insert(r.id);
    assert_eq!(r.set(BACK, KeyChange::Off), Err(ApiError::WritePending));
    assert_eq!(r.put_all_back(), Err(ApiError::WritePending));
}

#[test]
fn a_first_copy_never_takes_the_place_of_another() {
    use dc_protocol::input::keys::KeyBackup;

    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    assert_eq!(r.set(BACK, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    let mut other: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&r.file).unwrap()).unwrap();
    other["keys"][3]["block"] = serde_json::json!([0, 0, 0, 0, 0, 0, 0]);
    let other: KeyBackup = serde_json::from_value(other).unwrap();
    // As when another program made the first copy a moment before.
    let backups = Backups::in_data_dir(dir.path());
    let before = std::fs::read(&r.file).unwrap();
    let other = backups::Kept {
        backup: other,
        made: None,
        wooting_jobs: None,
    };
    let kept = backups.keep_first(r.id, other.clone()).unwrap();
    assert_ne!(kept, other);
    assert_eq!(std::fs::read(&r.file).unwrap(), before);
}

/// A mouse whose back button was changed at its first port, and the same mouse at another port or on its cable.
fn moved(dir: &Path, by_cable: bool) -> (Mouse, Rig, DeviceId) {
    let mouse = Mouse::new(1);
    let first = rig_in(dir, &mouse);
    assert_eq!(first.set(BACK, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    let old = first.id;
    drop(first);
    mouse.with(|m| {
        m.port = " port 2";
        m.by_cable = by_cable;
    });
    let r = rig_in(dir, &mouse);
    assert_ne!(r.id, old);
    r.clock.advance(5_000);
    (mouse, r, old)
}

#[test]
fn at_another_port_or_by_cable_the_older_copy_is_told_and_not_used_by_itself() {
    for by_cable in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (mouse, r, old) = moved(dir.path(), by_cable);
        r.service.read_keys(r.id).wait().unwrap();
        let keys = r.keys();
        assert!(!keys.has_backup);
        let told = OlderCopy {
            id: old,
            made: Some(Timestamp::from_millis(1_002_000)),
            differing: vec![BACK],
        };
        assert_eq!(keys.older, [told]);
        for result in [
            r.set(FORWARD, KeyChange::Off),
            r.set(BACK, KeyChange::Original),
            r.put_all_back(),
        ] {
            assert!(says(&result, "older copy"), "{result:?}");
        }
        assert!(!r.file.exists());
        assert_eq!(mouse.writes(), 1);
    }
}

#[test]
fn the_older_copy_is_carried_over_when_chosen_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (mouse, r, old) = moved(dir.path(), true);
    let old_file = r.file.with_file_name(format!("{old}-1.json"));
    let before = std::fs::read(&old_file).unwrap();
    let choose = |choice| r.service.choose_key_copy(r.id, choice).wait();
    let missing = KeyCopyChoice::Older(DeviceId::from_bytes([1; 16]));
    assert_eq!(
        choose(missing),
        Err(ApiError::InvalidValue { what: "copy" })
    );
    assert_eq!(choose(KeyCopyChoice::Older(old)), Ok(()));
    let keys = r.keys();
    assert!(keys.has_backup && keys.older.is_empty());
    assert_eq!(mouse.writes(), 1, "choosing changes nothing on the mouse");
    // The one it has now is never replaced.
    assert!(choose(KeyCopyChoice::New).is_err());
    assert_eq!(r.put_all_back(), Ok(WriteOutcome::Confirmed));
    assert_eq!(mouse.does(1, BACK), [1, 1, 4, 0, 0, 0, 0]);
    assert_eq!(std::fs::read(&old_file).unwrap(), before);
    // The date is the one of the first copy, also after it was written again.
    let made = |file: &Path| {
        let file: serde_json::Value =
            serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        file["made"].clone()
    };
    assert_eq!(made(&r.file), made(&old_file));
}

#[test]
fn a_new_copy_is_made_of_changed_keys_only_when_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let (mouse, r, _) = moved(dir.path(), false);
    let new = r.service.choose_key_copy(r.id, KeyCopyChoice::New).wait();
    assert_eq!(new, Ok(()));
    assert_eq!(r.set(FORWARD, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.put_all_back(), Ok(WriteOutcome::Confirmed));
    assert_eq!(mouse.does(1, FORWARD), [1, 1, 5, 0, 0, 0, 0]);
    assert_eq!(mouse.does(1, BACK), OFF);
}

const OFF: Block = [0; 7];

#[test]
fn a_second_mouse_of_the_model_as_it_was_made_needs_no_choice() {
    let dir = tempfile::tempdir().unwrap();
    let first = rig_in(dir.path(), &Mouse::new(1));
    assert_eq!(first.set(BACK, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    let other = Mouse::new(1);
    other.with(|m| m.port = " port 2");
    // Its keys are as in the copy of the first one, so a copy of its own is the same.
    let r = rig_in(dir.path(), &other);
    assert_eq!(r.set(FORWARD, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.keys().older, []);
    assert_eq!(r.kept(), first.kept());
    assert_eq!(first.put_all_back(), Ok(WriteOutcome::Confirmed));
    assert_eq!(other.does(1, FORWARD), OFF, "the other mouse is left alone");
}

#[test]
fn a_copy_without_a_date_or_of_another_model_is_handled() {
    let dir = tempfile::tempdir().unwrap();
    let (_, r, old) = moved(dir.path(), false);
    let file = r.file.with_file_name(format!("{old}-1.json"));
    let mut copy: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    copy.as_object_mut().unwrap().remove("made");
    std::fs::write(&file, copy.to_string()).unwrap();
    // What is no copy, or no file of ours, is left out.
    std::fs::write(file.with_file_name("notes.txt"), "x").unwrap();
    std::fs::write(
        file.with_file_name(format!("{}-1.json", "0".repeat(32))),
        "x",
    )
    .unwrap();
    r.service.read_keys(r.id).wait().unwrap();
    let older = r.keys().older;
    assert_eq!(older.len(), 1);
    assert_eq!(older[0].made, None);
    copy["layout"] = serde_json::json!("BasiliskV3Pro35k");
    std::fs::write(&file, copy.to_string()).unwrap();
    r.service.read_keys(r.id).wait().unwrap();
    assert_eq!(r.keys().older, []);
}

/// A FUN60 Ultra on its cable, as `docs/research/input/remapping.md` describes it. Synthetic: the letters
/// and digits type what is printed on them, the others A, and each is pressed after 2 mm.
#[derive(Clone)]
struct Keyboard(Arc<Mutex<Tables>>);

struct Tables {
    keys: Vec<u8>,
    depths: Vec<u8>,
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(vec![Interface {
            model: find(0x3151, 0x5030).unwrap(),
            ids: (0x3151, 0x5030),
            name: None,
            identity: b"SYNTHETIC-SERIAL".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Cable(self.clone(), Vec::new())))
    }
}

struct Cable(Keyboard, Vec<u8>);

impl InputLink for Cable {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let frame = frame.bytes();
        let page = |table: &[u8]| table.chunks(64).nth(frame[3].into()).unwrap().to_vec();
        let put = |table: &mut [u8], place: u8, value: &[u8]| {
            let mut places = table.chunks_mut(value.len());
            places.nth(place.into()).unwrap().copy_from_slice(value);
            Vec::new()
        };
        let mut tables = self.0.0.lock().unwrap();
        self.1 = match (frame[0], frame[1]) {
            // Model 2307, firmware 3.06.
            (0x8F, _) => [&[0x8F, 3, 9, 0, 0, 0, 0, 6, 3][..], &[0; 55]].concat(),
            // The first profile.
            (0x84, _) => [&[0x84, 0][..], &frame[2..]].concat(),
            // No key has a second job: no other key, no time, and nothing for a tap.
            (0x8A, _) if frame[4] == 1 => page(&[0; 512]),
            (0xE5, 9) => page(&[255; 128]),
            (0x8A, _) => page(&tables.keys),
            (0xE5, 0) => page(&tables.depths),
            (0xE5, 5 | 7) => page(&[0; 128]),
            // How far a key moves for rapid trigger, down and up: 0.50 mm.
            (0xE5, 2 | 3) => page(&[50, 0].repeat(128)),
            // For letting go 2.80 mm, and a dead zone of 0.30 mm.
            (0xE5, 1) => page(&280_u16.to_le_bytes().repeat(128)),
            (0xE5, 6) => page(&[30, 0].repeat(128)),
            (0x0A, _) => put(&mut tables.keys, frame[2], &frame[8..12]),
            (0x65, 0) => put(&mut tables.depths, frame[3], &frame[8..10]),
            other => panic!("{other:02X?}"),
        };
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

fn letters_in_place() -> Vec<u8> {
    // From the first place of a row, one every six; the numbers are those of the USB HID usage tables.
    let digits: Vec<u8> = (0x1E..=0x27).collect();
    let letters = |row: &str| -> Vec<u8> {
        let usage = |c: char| (4_u8..).zip('A'..='Z').find(|(_, l)| *l == c).unwrap().0;
        row.chars().map(usage).collect()
    };
    let mut keys = [0, 0, 4, 0].repeat(128);
    for (first, row) in [
        (7, digits),
        (8, letters("QWERTYUIOP")),
        (9, letters("ASDFGHJKL")),
        (16, letters("ZXCVBNM")),
    ] {
        let places = keys.chunks_mut(4).skip(first).step_by(6);
        for (key, usage) in places.zip(row) {
            key[2] = usage;
        }
    }
    keys
}

// A change of a key reads only the keys: what was read of the depths before belongs to the same profile and stays.
#[test]
fn it_says_which_keys_and_depths_were_changed() {
    const A: KeyPosition = KeyPosition(9);
    const S: KeyPosition = KeyPosition(15);
    let dir = tempfile::tempdir().unwrap();
    let keyboard = Keyboard(Arc::new(Mutex::new(Tables {
        keys: letters_in_place(),
        depths: [200, 0].repeat(128),
    })));
    let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
    talk::QUICK.set(true);
    let service = InputDevices::on(
        Box::new(keyboard),
        [7; 32],
        clock.clone(),
        Arc::new(|| {}),
        true,
    )
    .unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    service.read_keys(id).wait().unwrap();
    let keys = || service.snapshots().remove(0).keys.unwrap();
    assert_eq!((keys().depths.len(), keys().changed_depths), (61, vec![]));
    let depth = service.set_depth(id, S, DepthChange::To(PressDepth(40)));
    assert_eq!(depth.wait(), Ok(WriteOutcome::Confirmed));
    clock.advance(2_000);
    let off = service.set_key(id, A, KeyChange::Off);
    assert_eq!(off.wait(), Ok(WriteOutcome::Confirmed));
    let after = keys();
    assert_eq!(after.changed_depths, [(S, Some(PressDepth(200)))]);
    assert_eq!(after.changed.len(), 1);
    assert_eq!(after.changed[0].position, A);
    let deep = |p| after.depths.iter().find(|d| d.position == p).unwrap().press;
    assert_eq!((deep(S), deep(A)), (PressDepth(40), PressDepth(200)));
    clock.advance(2_000);
    let back = service.restore_keys(id);
    assert_eq!(back.wait(), Ok(WriteOutcome::Confirmed));
    let after = keys();
    assert!(after.changed.is_empty() && after.changed_depths.is_empty());
}

#[test]
fn a_function_the_mouse_has_is_set_in_either_layer_and_another_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    r.service.read_keys(r.id).wait().unwrap();
    let set = |place, function| r.set(KeyPosition(place), KeyChange::Function(function));
    for (place, function) in [
        (4, MouseFunction::DpiNext),
        (0x104, MouseFunction::DpiHeld(1200)),
    ] {
        assert_eq!(set(place, function), Ok(WriteOutcome::Confirmed));
        let map = r.keys().map.value().unwrap().clone();
        let does = map.action(KeyPosition(place));
        assert_eq!(does, Some(KeyAction::Function(function)));
    }
    // What the layer that is held has is in the copy, too, and told as changed.
    let changed: Vec<u16> = r.keys().changed.iter().map(|b| b.position.0).collect();
    assert_eq!(changed, [4, 0x104]);
    let none = set(4, MouseFunction::DpiShift);
    assert!(
        says(&none, "a button of this device cannot do this"),
        "{none:?}"
    );
    let beyond = set(4, MouseFunction::DpiHeld(6401));
    assert_eq!(beyond, Err(ApiError::InvalidValue { what: "DPI" }));
    let main = set(0x101, MouseFunction::DpiUp);
    assert!(says(&main, "the main buttons"), "{main:?}");
    assert_eq!(r.put_all_back(), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.keys().changed, []);
}

#[test]
fn the_json_has_the_functions_and_the_words_for_them() {
    let dir = tempfile::tempdir().unwrap();
    let r = rig_in(dir.path(), &Mouse::new(1));
    r.set(
        KeyPosition(4),
        KeyChange::Function(MouseFunction::LayerHeld),
    )
    .unwrap();
    let json = crate::input_devices::json_device(&r.service.snapshots()[0]);
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    let keys = &json["device"]["keys"];
    let words = [
        "dpi-up",
        "dpi-down",
        "dpi-next",
        "dpi-400",
        "dpi-800",
        "dpi-1600",
        "dpi-3200",
        "dpi-6400",
        "scroll-left",
        "scroll-right",
        "next-profile",
        "previous-profile",
        "layer-2",
        "screen-brighter",
        "screen-darker",
        "browser",
        "mail",
        "calculator",
    ];
    assert_eq!(keys["functions"], serde_json::json!(words));
    let all = keys["map"]["value"]["keys"].as_array().unwrap();
    let of = |place: u16| all.iter().find(|k| k["position"] == place).unwrap()["does"].clone();
    assert_eq!((of(4), of(0x104)), ("layer-2".into(), "layer-2".into()));
}

/// A copy of a device that is away: its original key must not be given to an action.
#[cfg(feature = "desktop")]
#[test]
fn the_keys_in_a_copy_are_known_without_the_device() {
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mouse = Mouse::new(1);
    let f16 = KeyStroke::new(0, 0x6B).unwrap();
    let r = rig_in(first.path(), &mouse);
    assert_eq!(
        r.set(BACK, KeyChange::Key(f16)),
        Ok(WriteOutcome::Confirmed)
    );
    // The copy has what the button did before.
    assert!(!backups::keys_in_copies(first.path()).contains(&f16));
    drop(r);
    // On another computer the first copy of it has that key.
    let r = rig_in(second.path(), &mouse);
    assert_eq!(r.set(BACK, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    assert!(backups::keys_in_copies(second.path()).contains(&f16));
    std::fs::write(&r.file, "{").unwrap();
    assert_eq!(backups::keys_in_copies(second.path()), []);
}
