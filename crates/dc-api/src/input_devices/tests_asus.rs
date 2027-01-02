//! ASUS mice in the service. The answers are those of a real ROG Keris II Origin behind the Omni receiver, `observed` in
//! `phifogg/squire-gear` `b1062ce2`, `protocol.json` 121-260 and 1674 (firmware 01.00.10). The mouse that keeps what it is told is made up.

use std::collections::BTreeMap;

use dc_core::{LinkState, Percent, Timestamp};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use dc_core::input_keys::{KeyChange, KeyPosition, MouseButton};

use super::*;
use crate::peripherals::Charge;

const PAIRED: &str = "a0 00 02 00 06 1b 02 04 0e 1c 03 05";
const PROFILE: &str = "12 00 00 00 08 00 07 00 05 07 00 03 ff ff 10 00 01 00 04";
const SAYS: [&str; 9] = [
    PROFILE,
    "12 07 00 00 50 02 14 a8 0f 00 00 01",
    "12 04 00 00 ff ff ff ff ff ff ff ff 62 06 02 00 01",
    "12 04 02 00 0f 00 0f 00 1f 00 1f 00 27 00 27 00 3f 00 3f",
    "12 04 03 00 ff 00 00 c1 00 ff 00 3d ff 31 ff",
    "12 03 00 00 00 50 ff",
    "12 03 01 00 01 48 00 00 ff",
    "12 03 02 00 01 48 00 3d ff",
    "7d 20 02",
];

fn bytes(text: &str) -> Vec<u8> {
    let all = text.split_whitespace();
    all.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

#[derive(Default)]
struct State {
    product: u16,
    paired: String,
    says: BTreeMap<Vec<u8>, Vec<u8>>,
    asleep: bool,
    /// It takes a change and does not keep it.
    forgetful: bool,
    unplugged: bool,
    /// What opening it says: a refusal on Linux without the helper program.
    refusal: Option<HidError>,
    changes: Vec<Vec<u8>>,
    store: Store,
    /// A note that another program takes away while a button is written.
    takes_away: Option<std::path::PathBuf>,
}

/// What it does when it is told to store.
#[derive(Default, PartialEq, Eq)]
enum Store {
    #[default]
    Does,
    Refuses,
    /// It says nothing to it.
    Silent,
    /// It is unplugged before it takes it.
    Unplugs,
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let (number, body) = (frame[0], &frame[1..]);
        if body.starts_with(&[0x50, 0x03]) {
            self.changes.push(body[..6].to_vec());
            if self.store == Store::Unplugs {
                self.unplugged = true;
                return Vec::new();
            }
            if self.store == Store::Silent {
                return Vec::new();
            }
        }
        let mut said = match (number, body) {
            (1, _) => bytes(&self.paired),
            _ if self.asleep => bytes("ff aa"),
            (_, [0x50, 0x03, ..]) if self.store == Store::Refuses => bytes("ff aa"),
            (_, [0x50 | 0x51, ..]) => {
                if let (0x51, Some(note)) = (body[0], &self.takes_away) {
                    let _ = std::fs::remove_file(note);
                }
                if is_not_the_save(body) {
                    self.changes.push(body[..6].to_vec());
                }
                if !self.forgetful {
                    self.keep(body);
                }
                body.to_vec()
            }
            _ => {
                let known = self.says.get(&body[..3]).cloned();
                known.unwrap_or_else(|| bytes("ff aa"))
            }
        };
        said.resize(body.len(), 0);
        said.insert(0, number);
        said
    }

    /// Only the rate and the first stage.
    fn keep(&mut self, a: &[u8]) {
        let sensor = self.says.get_mut(&[0x12, 4, 0][..]).unwrap();
        match a[..3] {
            // `51 21 00 00 <button> 01 <code> <kind>`, for the buttons of `KEYS`.
            [0x51, 0x21, _] => {
                let codes = [0xF0, 0xF1, 0xF2, 0xE4, 0xE5, 0xE6, 0xE8, 0xE9];
                let slot = codes.iter().position(|c| *c == a[4]).unwrap();
                let map = self.says.get_mut(&[0x12, 5, 0][..]).unwrap();
                map[slot.saturating_mul(2).saturating_add(4)..][..2].copy_from_slice(&a[6..8]);
            }
            [0x51, 0x31, 4] => sensor[12] = sensor[12] & 0xF8 | a[4],
            [0x51, 0x31, 0] => sensor[4..6].copy_from_slice(&a[4..6]),
            _ => {}
        }
    }
}

/// Every change but the command to store, which is noted whatever becomes of it.
fn is_not_the_save(body: &[u8]) -> bool {
    !body.starts_with(&[0x50, 0x03])
}

#[derive(Clone)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn new(product: u16, paired: &str, says: &[&str]) -> Self {
        let says = says.iter().map(|text| {
            let mut answer = bytes(text);
            answer.resize(64, 0);
            (answer[..3].to_vec(), answer)
        });
        Self(Arc::new(Mutex::new(State {
            product,
            paired: paired.to_owned(),
            says: says.collect(),
            ..State::default()
        })))
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let (product, unplugged) = self.with(|m| (m.product, m.unplugged));
        if unplugged {
            return Ok(Vec::new());
        }
        Ok(vec![Interface {
            model: find(0x0B05, product).unwrap(),
            ids: (0x0B05, product),
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        if self.with(|m| m.unplugged) {
            return Err(HidError::Unplugged);
        }
        if let Some(refusal) = self.with(|m| m.refusal.clone()) {
            return Err(refusal);
        }
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        if self.0.with(|m| m.unplugged) {
            return Err(HidError::Unplugged);
        }
        self.1 = self.0.with(|m| m.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        if self.0.with(|m| m.unplugged) {
            return Err(HidError::Unplugged);
        }
        Ok(std::mem::take(&mut self.1))
    }
}

struct Rig {
    mouse: Mouse,
    clock: Clock,
    service: InputDevices,
}

fn rig(mouse: Mouse) -> Rig {
    let clock = Clock::fixed(Timestamp::from_millis(0));
    talk::QUICK.set(true);
    let bus = Box::new(mouse.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    Rig {
        mouse,
        clock,
        service,
    }
}

fn keris() -> Rig {
    rig(Mouse::new(0x1ACE, PAIRED, &SAYS))
}

impl Rig {
    fn one(&self) -> InputSnapshot {
        self.service.snapshots().remove(0)
    }

    fn opened(&self) -> InputSnapshot {
        let id = self.one().peripheral.id;
        self.service.read_settings(id).wait().unwrap();
        self.one()
    }

    fn set(&self, setting: InputSetting) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.set(self.one().peripheral.id, setting).wait()
    }
}

#[test]
fn a_mouse_behind_the_omni_receiver_is_named_read_and_changed() {
    let rig = keris();
    let one = rig.opened();
    assert_eq!(one.state, InputState::On);
    let name = one.peripheral.name.as_deref();
    assert_eq!(name, Some("ASUS ROG Keris II Origin"));
    let level = one.battery().and_then(Reading::value).unwrap();
    assert_eq!(level.charge, Charge::Percent(Percent::new(80).unwrap()));
    // Others changed all of it on a real one, and what its buttons do is not known here.
    assert_eq!(one.settings_not_tried(), None);
    // No keyboard is asked, and the page says why a program is between.
    let why = cfg!(target_os = "linux").then_some(THROUGH_HELPER_BESIDE_A_KEYBOARD);
    assert_eq!(one.through_helper(), why);
    let done = rig.set(InputSetting::PollingRate(1000));
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    let sent = [bytes("51 31 04 00 03 00"), bytes("50 03 00 00 00 00")];
    assert_eq!(rig.mouse.with(|m| m.changes.clone()), sent);
}

#[test]
fn a_change_the_mouse_does_not_keep_is_not_done_and_not_stored() {
    let rig = keris();
    rig.opened();
    rig.mouse.with(|m| m.forgetful = true);
    let done = rig.set(InputSetting::PollingRate(1000));
    assert_ne!(done, Ok(WriteOutcome::Confirmed));
    let sent = [bytes("51 31 04 00 03 00")];
    assert_eq!(rig.mouse.with(|m| m.changes.clone()), sent);
    let settings = rig.one().settings.unwrap();
    let Some(Reading::Value { value, .. }) = settings.values.get(&InputField::PollingRate) else {
        panic!("it has a rate");
    };
    assert_eq!(value.shown(), &InputSetting::PollingRate(500));
}

#[test]
fn a_sleeping_mouse_and_an_unplugged_receiver_show_nothing_as_current() {
    let rig = keris();
    rig.opened();
    rig.mouse.with(|m| m.asleep = true);
    rig.clock.advance(61_000);
    assert!(rig.set(InputSetting::PollingRate(1000)).is_err());
    rig.service.refresh();
    tests::settle(&rig.service);
    let one = rig.one();
    assert_eq!(one.state, InputState::Off);
    assert!(!matches!(one.peripheral.link, LinkState::Connected { .. }));

    rig.mouse.with(|m| m.unplugged = true);
    rig.service.refresh();
    tests::settle(&rig.service);
    assert!(rig.set(InputSetting::PollingRate(1000)).is_err());
    assert_eq!(rig.mouse.with(|m| m.changes.len()), 0);
}

#[test]
#[cfg(target_os = "linux")]
fn a_receiver_that_only_the_helper_program_may_ask_says_why() {
    let mouse = Mouse::new(0x1ACE, PAIRED, &SAYS);
    mouse.with(|m| m.refusal = Some(HidError::PermissionDenied));
    let rig = rig(mouse);
    assert_eq!(rig.one().left_alone(), Some(MAY_CARRY_A_KEYBOARD));
    assert!(says_no_access(MAY_CARRY_A_KEYBOARD));
    assert!(rig.set(InputSetting::PollingRate(1000)).is_err());
    assert_eq!(rig.mouse.with(|m| m.changes.len()), 0);
    // One by its cable has a rule.
    let mouse = Mouse::new(0x1C0C, "", &SAYS);
    mouse.with(|m| m.refusal = Some(HidError::PermissionDenied));
    assert_eq!(self::rig(mouse).one().left_alone(), None);
}

#[test]
fn a_receiver_with_only_a_keyboard_shows_no_mouse() {
    let keyboard = "a0 00 01 00 06 1b 02 04";
    let rig = rig(Mouse::new(0x1ACE, keyboard, &SAYS));
    tests::settle(&rig.service);
    let all = rig.service.snapshots();
    let shown = |s: &InputSnapshot| s.state == InputState::On || s.battery().is_some();
    assert!(!all.iter().any(shown), "{all:?}");
}

#[test]
fn a_receiver_of_two_mice_says_why_it_has_no_settings() {
    let level = "12 07 00 00 64 02 14 a9 10 00 00 01";
    let rig = rig(Mouse::new(0x1AD0, "", &[level]));
    let one = rig.opened();
    assert!(one.battery().and_then(Reading::value).is_some());
    let settings = one.settings.unwrap();
    assert_eq!(settings.offers, []);
    assert!(settings.left_out.unwrap().contains("two different mice"));
}

// A Keris: its places are those of libratbag, its numbers made up. No two sources say how its stage is chosen.
#[test]
fn a_stage_that_only_the_button_chooses_is_refused_with_that_reason() {
    let says = [
        "12 00 00 00 00 00 00 00 00 00 00 01",
        "12 04 00 00 07 00 0f 00 1f 00 27 00 03 00 02 00 00",
        "12 03 00 00 00 04 ff 00 00 00 04 00 ff 00",
    ];
    let rig = rig(Mouse::new(0x195C, "", &says));
    let one = rig.opened();
    assert!(one.settings_not_tried().is_some());
    assert_eq!(one.battery(), None);
    let stages = |first: u16, active| {
        let stages = [first, 1600, 3200, 4000].map(|d| Dpi { x: d, y: d });
        InputSetting::DpiStages(DpiStages {
            stages: stages.to_vec(),
            active,
        })
    };
    let Err(ApiError::Refused { reason }) = rig.set(stages(800, 2)) else {
        panic!("it takes no other stage");
    };
    assert!(reason.contains("button on this mouse"), "{reason}");
    assert_eq!(rig.mouse.with(|m| m.changes.len()), 0);
    assert_eq!(rig.set(stages(900, 0)), Ok(WriteOutcome::Confirmed));
}

/// The buttons of a Keris II Origin, as `protocol.json` 235 has them.
const KEYS: &str = "12 05 00 00 f0 01 f1 01 f2 01 e4 01 e5 01 e6 01 e8 01 e9 01";

fn with_keys() -> (Rig, DeviceId, tempfile::TempDir) {
    let mut says = SAYS.to_vec();
    says.push(KEYS);
    let rig = rig(Mouse::new(0x1ACE, PAIRED, &says));
    let dir = tempfile::tempdir().unwrap();
    rig.service.keep_backups_in(dir.path());
    let id = rig.one().peripheral.id;
    rig.service.read_keys(id).wait().unwrap();
    (rig, id, dir)
}

impl Rig {
    fn store(&self, store: Store) {
        self.mouse.with(|m| m.store = store);
    }

    /// The back button as the third one: what is asked in these tests.
    fn to_back(&self, id: DeviceId) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        let to = KeyChange::Mouse(MouseButton::Back);
        self.service.set_key(id, KeyPosition(2), to).wait()
    }

    fn says_not_stored(&self) -> bool {
        let keys = self.one().keys.unwrap();
        matches!(keys.change, Some(KeyWrite::NotStored { .. }))
    }

    /// The changes sent since the last time this was asked.
    fn sent(&self) -> Vec<Vec<u8>> {
        self.mouse.with(|m| std::mem::take(&mut m.changes))
    }
}

#[test]
fn a_button_that_was_changed_and_not_stored_is_told_as_that() {
    for store in [Store::Refuses, Store::Silent] {
        let (rig, id, _dir) = with_keys();
        rig.store(store);
        let done = rig.to_back(id);
        assert_eq!(done, Ok(WriteOutcome::NotStored));
        assert!(rig.says_not_stored());
        let json = super::json::outcome(&rig.one(), WriteOutcome::NotStored);
        assert!(json.contains(r#""outcome":"not-stored""#), "{json}");
    }
}

#[test]
fn asking_again_stores_again_and_the_warning_goes_only_with_an_answer() {
    let save = bytes("50 03 00 00 00 00");
    let (rig, id, _dir) = with_keys();
    rig.store(Store::Refuses);
    rig.to_back(id).unwrap();
    rig.sent();
    assert_eq!(rig.to_back(id), Ok(WriteOutcome::NotStored));
    assert_eq!(rig.sent(), std::slice::from_ref(&save));
    // What is refused in between takes nothing back.
    let left = rig.service.set_key(id, KeyPosition(0), KeyChange::Off);
    assert!(left.wait().is_err());
    assert!(rig.says_not_stored());
    rig.store(Store::Does);
    assert_eq!(rig.to_back(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.sent(), std::slice::from_ref(&save));
    assert!(!rig.says_not_stored());
    // Once stored, nothing is sent for what it does already.
    assert_eq!(rig.to_back(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.sent(), Vec::<Vec<u8>>::new());
}

#[test]
fn putting_back_says_when_it_was_not_stored() {
    let (rig, id, _dir) = with_keys();
    rig.to_back(id).unwrap();
    rig.store(Store::Refuses);
    rig.clock.advance(2_000);
    let done = rig.service.restore_keys(id).wait();
    assert_eq!(done, Ok(WriteOutcome::NotStored));
    assert!(rig.says_not_stored());
}

/// The same mouse after this program was started again, `days` later: the memory of a mouse rests between changes.
fn restarted(mouse: &Mouse, dir: &tempfile::TempDir, days: i64) -> (Rig, DeviceId) {
    let rig = rig(mouse.clone());
    rig.clock.advance(days.saturating_mul(86_400_000));
    rig.service.keep_backups_in(dir.path());
    let id = rig.one().peripheral.id;
    (rig, id)
}

impl Rig {
    /// The mouse now uses this profile.
    fn profile(&self, number: u8) {
        self.mouse.with(|m| {
            let said = m.says.get_mut(&bytes(PROFILE)[..3]).unwrap();
            said[10] = number;
        });
    }

    fn read_keys(&self, id: DeviceId) {
        self.clock.advance(2_000);
        self.service.read_keys(id).wait().unwrap();
    }

    /// The back button does what it did when it was new.
    fn as_new(&self, id: DeviceId) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        let to = KeyChange::Original;
        self.service.set_key(id, KeyPosition(2), to).wait()
    }

    /// It lost its power: what it did not store is gone.
    fn forgets(&self) {
        let mut answer = bytes(KEYS);
        answer.resize(64, 0);
        self.mouse
            .with(|m| m.says.insert(answer[..3].to_vec(), answer));
    }
}

#[test]
fn what_one_profile_did_not_store_is_not_stored_from_another() {
    let save = bytes("50 03 00 00 00 00");
    let (rig, id, _dir) = with_keys();
    rig.store(Store::Refuses);
    rig.to_back(id).unwrap();
    rig.sent();
    rig.store(Store::Does);
    rig.profile(1);
    rig.read_keys(id);
    assert!(!rig.says_not_stored());
    // It does that already there, and nothing of ours waits there.
    assert_eq!(rig.to_back(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.sent(), Vec::<Vec<u8>>::new());
    rig.profile(0);
    rig.read_keys(id);
    assert!(rig.says_not_stored());
    assert_eq!(rig.to_back(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.sent(), [save]);
}

#[test]
fn a_change_that_was_not_stored_is_still_told_after_a_restart() {
    let save = bytes("50 03 00 00 00 00");
    let (first, id, dir) = with_keys();
    first.store(Store::Refuses);
    first.to_back(id).unwrap();
    first.sent();

    // Also when nothing is read before it is asked again, as by a second run of `dcx`.
    let (second, id) = restarted(&first.mouse, &dir, 1);
    assert_eq!(second.to_back(id), Ok(WriteOutcome::NotStored));
    assert_eq!(second.sent(), std::slice::from_ref(&save));

    let (third, id) = restarted(&first.mouse, &dir, 2);
    third.read_keys(id);
    assert!(third.says_not_stored());
    third.store(Store::Does);
    assert_eq!(third.to_back(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(third.sent(), std::slice::from_ref(&save));

    let (fourth, id) = restarted(&first.mouse, &dir, 3);
    fourth.read_keys(id);
    assert!(!fourth.says_not_stored());
    assert_eq!(fourth.to_back(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(fourth.sent(), Vec::<Vec<u8>>::new());
}

#[test]
fn a_change_that_the_mouse_lost_is_forgotten() {
    let (first, id, dir) = with_keys();
    first.store(Store::Refuses);
    first.to_back(id).unwrap();
    first.sent();
    first.forgets();
    let (second, id) = restarted(&first.mouse, &dir, 1);
    assert_eq!(second.as_new(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(second.sent(), Vec::<Vec<u8>>::new());
    assert!(!second.says_not_stored());
}

fn note_of(dir: &tempfile::TempDir, id: DeviceId) -> std::path::PathBuf {
    dir.path()
        .join("key-backups")
        .join(format!("{id}-0.unstored"))
}

// A damaged note says only that nobody knows: nothing is sent because of it.
#[test]
fn a_note_that_cannot_be_read_does_not_mean_stored_and_sends_nothing() {
    let (first, id, dir) = with_keys();
    first.store(Store::Refuses);
    first.to_back(id).unwrap();
    first.sent();
    let note = note_of(&dir, id);
    assert!(note.is_file(), "the note is beside the copy");
    std::fs::write(&note, "not a note").unwrap();
    let (second, id) = restarted(&first.mouse, &dir, 1);
    second.store(Store::Does);
    second.read_keys(id);
    assert!(second.says_not_stored());
    assert_eq!(second.to_back(id), Ok(WriteOutcome::NotStored));
    assert_eq!(second.sent(), Vec::<Vec<u8>>::new());
    assert!(second.says_not_stored());
    // A real change stores as usual, and then all of it is stored.
    assert_eq!(second.as_new(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(second.sent().last(), Some(&bytes("50 03 00 00 00 00")));
    assert!(!note.exists());
}

#[test]
fn only_what_a_put_back_wrote_is_noted() {
    let (first, id, dir) = with_keys();
    first.to_back(id).unwrap();
    let changed = first.mouse.with(|m| m.says[&bytes(KEYS)[..3]].clone());
    first.store(Store::Refuses);
    first.clock.advance(2_000);
    let done = first.service.restore_keys(id).wait();
    assert_eq!(done, Ok(WriteOutcome::NotStored));
    // It lost its power: the button does again what was stored.
    let key = changed[..3].to_vec();
    first.mouse.with(|m| m.says.insert(key, changed));
    first.sent();
    let (second, id) = restarted(&first.mouse, &dir, 1);
    second.read_keys(id);
    assert!(!second.says_not_stored());
    assert_eq!(second.to_back(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(second.sent(), Vec::<Vec<u8>>::new());
}

#[test]
fn a_change_that_was_cut_off_before_it_was_stored_is_stored_when_asked_again() {
    let save = bytes("50 03 00 00 00 00");
    let (first, id, dir) = with_keys();
    first.store(Store::Unplugs);
    assert_eq!(first.to_back(id), Ok(WriteOutcome::NotConfirmed));
    first.mouse.with(|m| m.unplugged = false);
    first.store(Store::Does);
    first.sent();
    let (second, id) = restarted(&first.mouse, &dir, 1);
    second.read_keys(id);
    assert!(second.says_not_stored());
    assert_eq!(second.to_back(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(second.sent(), [save]);
}

// The id is the receiver's, and another mouse can be paired with it later.
#[test]
fn a_note_of_another_mouse_behind_the_receiver_says_nothing_of_this_one() {
    let (first, id, dir) = with_keys();
    first.store(Store::Refuses);
    first.to_back(id).unwrap();
    first.sent();
    let note = note_of(&dir, id);
    let text = std::fs::read_to_string(&note).unwrap();
    let other = text.replacen(r#""Asus":"#, r#""Asus":1"#, 1);
    assert_ne!(other, text);
    std::fs::write(&note, other).unwrap();
    let (second, id) = restarted(&first.mouse, &dir, 1);
    second.read_keys(id);
    assert!(!second.says_not_stored());
    assert_eq!(second.to_back(id), Ok(WriteOutcome::Confirmed));
    assert_eq!(second.sent(), Vec::<Vec<u8>>::new());
}

// The app and `dcx` can run at once: one that drops a part of a note does not bring back what the other took away.
#[test]
fn a_note_that_another_program_took_away_does_not_come_back() {
    let (rig, id, dir) = with_keys();
    rig.store(Store::Refuses);
    rig.to_back(id).unwrap();
    let backups = backups::Backups::in_data_dir(dir.path());
    let read = backups.unstored(id, 0).unwrap();
    backups.note_unstored(id, 0, None, None).unwrap();
    backups
        .note_unstored(id, 0, Some(&read), Some(&read))
        .unwrap();
    assert_eq!(backups.unstored(id, 0), None);
}

// The app can read the keys while `dcx` is part way through a put back, and drop what is not written yet from the note.
#[test]
fn what_was_written_is_noted_again_when_the_save_is_refused() {
    let (rig, id, dir) = with_keys();
    rig.to_back(id).unwrap();
    rig.clock.advance(2_000);
    let to = KeyChange::Mouse(MouseButton::Forward);
    rig.service.set_key(id, KeyPosition(3), to).wait().unwrap();
    rig.store(Store::Refuses);
    rig.mouse.with(|m| m.takes_away = Some(note_of(&dir, id)));
    rig.clock.advance(2_000);
    let done = rig.service.restore_keys(id).wait();
    assert_eq!(done, Ok(WriteOutcome::NotStored));
    assert!(rig.says_not_stored());
    let backups = backups::Backups::in_data_dir(dir.path());
    let noted = backups.unstored(id, 0).map(|note| note.keys.len());
    assert_eq!(noted, Some(2));
}
