//! A keyboard that speaks VIA, through the whole service, with the real conversations. The keyboard is synthetic: it does
//! what `docs/research/input/via.md` says of real ones, with the matrix of a DOIO KB03-01.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use dc_core::Timestamp;
use dc_protocol::input::{Frame, via};
use dc_transport::input::{HidError, InputLink};

use super::*;

mod q1;

const COLS: usize = 5;

pub(super) struct State {
    /// Of the protocol. Up to 10 the light has no channel.
    version: u8,
    q1: Option<q1::Profile>,
    /// Four layers of five keys.
    codes: [u16; 4 * COLS],
    /// Brightness, effect, speed, colour.
    pub(super) light: [[u8; 2]; 4],
    pub(super) kept: usize,
    writes: usize,
    /// Every change of a key goes this many keys too far.
    astray: usize,
}

#[derive(Clone)]
pub(super) struct Keyboard(Arc<Mutex<State>>, (u16, u16));

impl Keyboard {
    pub(super) fn new(ids: (u16, u16)) -> Self {
        let mut codes = [1; 4 * COLS];
        // A to E in the first layer.
        for (key, code) in codes.iter_mut().take(COLS).zip(4..) {
            *key = code;
        }
        let state = State {
            version: 12,
            q1: (ids == q1::IDS).then(q1::Profile::new),
            codes,
            light: [[255, 0], [1, 0], [128, 0], [0, 255]],
            kept: 0,
            writes: 0,
            astray: 0,
        };
        Self(Arc::new(Mutex::new(state)), ids)
    }

    pub(super) fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

impl State {
    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        if let Some(board) = &mut self.q1 {
            return board.respond(sent);
        }
        let mut answer = sent.to_vec();
        let at = |s: &[u8]| usize::from(s[2]) * COLS + usize::from(s[4]);
        match sent[1] {
            1 => answer[3] = self.version,
            0x11 => answer[2] = 4,
            0x12 => {
                let from = usize::from(sent[3]) / 2;
                let codes = &self.codes[from..from + usize::from(sent[4]) / 2];
                for (to, code) in answer[5..].chunks_mut(2).zip(codes) {
                    to.copy_from_slice(&code.to_be_bytes());
                }
            }
            4 if usize::from(sent[4]) >= COLS || sent[3] > 0 => {}
            4 => answer[5..7].copy_from_slice(&self.codes[at(sent)].to_be_bytes()),
            5 => {
                self.writes += 1;
                self.codes[at(sent) + self.astray] = u16::from_be_bytes([sent[5], sent[6]]);
            }
            7 if sent[2] == 3 => {
                let mut value = [sent[4], sent[5]];
                if sent[3] == 1 {
                    // It rounds down, as real ones do.
                    value[0] = value[0].saturating_sub(3);
                }
                self.light[usize::from(sent[3]) - 1] = value;
            }
            8 if sent[2] == 3 => {
                answer[4..6].copy_from_slice(&self.light[usize::from(sent[3]) - 1]);
            }
            7 if self.version < 11 && sent[2] >= 0x80 => {
                self.light[usize::from(sent[2]) - 0x80] = [sent[3], sent[4]];
            }
            8 if self.version < 11 && sent[2] >= 0x80 => {
                answer[3..5].copy_from_slice(&self.light[usize::from(sent[2]) - 0x80]);
            }
            9 if sent[2] == 3 || self.version < 11 => self.kept += 1,
            _ => answer[1] = 0xFF,
        }
        answer
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(vec![Interface {
            model: &via::MODEL,
            ids: self.1,
            name: Some("Hobby Board".to_owned()),
            identity: b"SYNTHETIC-SERIAL".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Keyboard, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.with(|k| k.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(std::mem::take(&mut self.1))
    }
}

struct Rig {
    keyboard: Keyboard,
    service: InputDevices,
    id: DeviceId,
    dir: tempfile::TempDir,
    clock: Clock,
}

fn rig(ids: (u16, u16)) -> Rig {
    let keyboard = Keyboard::new(ids);
    let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
    let bus = Box::new(keyboard.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    let dir = tempfile::tempdir().unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    Rig {
        keyboard,
        service,
        id,
        dir,
        clock,
    }
}

const KB03: (u16, u16) = (0xD010, 0x0301);

#[test]
fn a_key_in_an_upper_layer_is_changed_after_the_whole_map_was_kept() {
    let r = rig(KB03);
    // The second key of the third layer.
    let position = KeyPosition(11);
    let set = r.service.set_key(r.id, position, KeyChange::Off).wait();
    assert_eq!(set, Ok(WriteOutcome::Confirmed));
    assert_eq!(r.keyboard.with(|k| (k.codes[11], k.writes)), (0, 1));
    let keys = r.service.snapshots().remove(0).keys.unwrap();
    assert_eq!(keys.offers.len(), 20);
    assert_eq!(keys.offers[11].name, "Layer 3, row 1, column 2: B");
    let does = keys.map.value().unwrap().action(position);
    assert_eq!((does, keys.has_backup), (Some(KeyAction::Off), true));
    // And what it did before: the same as in the layer below.
    let before = KeyBinding {
        position,
        action: layer_action(LayerKey::Below),
    };
    assert_eq!(keys.changed, [before]);
    let folder = r.dir.path().join("key-backups");
    let file = folder.join(format!("{}-0.json", r.id));
    let copy: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    assert_eq!(copy["keys"].as_array().unwrap().len(), 20);
    assert_eq!(copy["keys"][11]["block"][1], 1);
}

#[test]
fn a_change_that_reached_another_key_is_told_and_is_the_last() {
    let r = rig(KB03);
    r.keyboard.with(|k| k.astray = 1);
    let set = r.service.set_key(r.id, KeyPosition(2), KeyChange::Off);
    assert_eq!(set.wait(), Ok(WriteOutcome::NotConfirmed));
    let keys = r.service.snapshots().remove(0).keys.unwrap();
    let told = KeyWrite::OtherChanged {
        requested: KeyRequest::One(KeyPosition(2), KeyChange::Off),
        changed: vec![KeyPosition(3)],
    };
    assert_eq!(keys.change, Some(told));
    let does = keys.map.value().unwrap().action(KeyPosition(3));
    assert_eq!(does, Some(KeyAction::Off));
    // Nothing more goes to it, not even to put it back, and reading it again does not hide that.
    r.service.read_keys(r.id).wait().unwrap();
    let more = r.service.set_key(r.id, KeyPosition(0), KeyChange::Off);
    assert!(matches!(more.wait(), Err(ApiError::Refused { .. })));
    let back = r.service.restore_keys(r.id).wait();
    assert!(matches!(back, Err(ApiError::Refused { .. })));
    assert_eq!(r.keyboard.with(|k| k.writes), 1);
}

#[test]
fn an_older_copy_names_the_keys_of_its_layers() {
    let r = rig(KB03);
    // The second key of the third layer, and a copy of before under the id of another USB port.
    let off = r.service.set_key(r.id, KeyPosition(11), KeyChange::Off);
    assert_eq!(off.wait(), Ok(WriteOutcome::Confirmed));
    let folder = r.dir.path().join("key-backups");
    let name = format!("{}-0.json", r.id);
    let id = r.id.to_string();
    let (first, rest) = id.split_at(1);
    let other = if first == "0" { "1" } else { "0" };
    std::fs::rename(
        folder.join(name),
        folder.join(format!("{other}{rest}-0.json")),
    )
    .unwrap();
    r.service.read_keys(r.id).wait().unwrap();
    let keys = r.service.snapshots().remove(0).keys.unwrap();
    assert_eq!(keys.older.len(), 1);
    assert_eq!(keys.older[0].differing, [KeyPosition(11)]);
}

#[test]
fn a_keyboard_of_unknown_size_is_left_alone() {
    let r = rig((0xFEED, 0x0001));
    let read = r.service.read_keys(r.id).wait();
    assert!(matches!(read, Err(ApiError::NotSupported { .. })));
    let set = r.service.set_key(r.id, KeyPosition(0), KeyChange::Off);
    assert!(set.wait().is_err());
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
}

#[test]
fn a_brightness_the_keyboard_rounds_is_confirmed_as_it_says_it() {
    let r = rig(KB03);
    let zone = LightZone::Keys;
    let half = InputSetting::Brightness(zone, 50);
    let set = r.service.set(r.id, half).wait();
    assert_eq!(set, Ok(WriteOutcome::Confirmed));
    assert_eq!(r.keyboard.with(|k| (k.light[0][0], k.kept)), (124, 1));
    let settings = r.service.snapshots().remove(0).settings.unwrap();
    let value = settings.values[&InputField::Brightness(zone)].value();
    let as_it_is = InputSetting::Brightness(zone, 49);
    assert_eq!(value, Some(&dc_core::WriteState::Confirmed(as_it_is)));
}

// `09` writes the memory of the keyboard (QMK 0.18.17, `quantum/via.c` L332-L341), and each change of the light ends with it.
// That nobody showed such a change to be there after unplugging does not mean that nothing was written. A program and a game send
// the change without it.
#[test]
fn a_switch_by_program_never_has_an_older_keyboard_keep_its_light() {
    use crate::scenes::{By, Do, Item, Part, Reach, Run, Scene, places};
    let r = rig(KB03);
    r.keyboard.with(|k| k.version = 9);
    r.service.read_settings(r.id).wait().unwrap();
    let zone = LightZone::Whole;
    let dim = InputSetting::Brightness(zone, 0);
    let here = || places(&[], &[], &r.service.snapshots());
    let light = here()[0]
        .found
        .iter()
        .find_map(|f| match &f.now {
            Ok(item @ Item::Input(InputSetting::Light(..))) => Some(item.clone()),
            _ => None,
        })
        .expect("the light is read");
    let items = vec![Item::Input(dim), in_green(&light)];
    let mut scene = Scene::new("Game".to_owned());
    scene.parts.push(Part {
        reach: Reach::Input,
        model: None,
        id: Some(r.id),
        items,
    });
    let mut set = 0;
    let mut run = Run::new(&scene, &here(), By::Program);
    assert_eq!(run.due(&here(), &|_| false), [Do::Read(r.id)]);
    run.was_read(r.id, &Ok(()));
    while let [Do::Set(id, Item::Input(setting))] = &run.due(&here(), &|_| false)[..] {
        let answer = r.service.set_for_now(*id, setting.clone()).wait();
        assert_eq!(answer, Ok(WriteOutcome::Confirmed));
        run.answered(*id, &answer);
        set += 1;
    }
    assert_eq!(r.keyboard.with(|k| k.kept), 0, "the memory was written");
    assert_eq!((run.done(), set), (true, 2), "{:?}", run.steps());
    // A person's own change is still kept, once.
    let by_hand = InputSetting::Brightness(zone, 100);
    let set = r.service.set(r.id, by_hand).wait();
    assert_eq!(
        (set, r.keyboard.with(|k| k.kept)),
        (Ok(WriteOutcome::Confirmed), 1)
    );
}

/// The light in another colour.
fn in_green(item: &crate::scenes::Item) -> crate::scenes::Item {
    let crate::scenes::Item::Input(InputSetting::Light(zone, light)) = item else {
        panic!("not a light");
    };
    let green = dc_core::input::Colour { r: 0, g: 255, b: 0 };
    assert_ne!(light.colour, Some(green));
    let colour = Some(green);
    crate::scenes::Item::Input(InputSetting::Light(
        *zone,
        dc_core::input::Light { colour, ..*light },
    ))
}

fn layer_change(key: LayerKey) -> KeyChange {
    KeyChange::Function(MouseFunction::Layers(key))
}

// The rule is checked here before anything is sent, and by the protocol on what it reads right before the change.
#[test]
fn a_layer_key_keeps_its_way_back_and_goes_back() {
    let r = rig(KB03);
    // The second key: of the first layer, and of the second.
    let (first, above) = (KeyPosition(1), KeyPosition(6));
    let set = |position, change| {
        r.clock.advance(2_000);
        r.service.set_key(r.id, position, change).wait()
    };
    let told = |set| {
        let Err(ApiError::Refused { reason }) = set else {
            panic!("{set:?}")
        };
        reason
    };
    // The layers are counted from 0 here: this keyboard has four.
    let none = told(set(first, layer_change(LayerKey::Held(4))));
    assert!(none.contains("no such layer"), "{none}");
    let confirmed = Ok(WriteOutcome::Confirmed);
    assert_eq!(set(first, layer_change(LayerKey::Held(1))), confirmed);
    assert_eq!(r.keyboard.with(|k| (k.codes[1], k.writes)), (0x5221, 1));
    let stays = told(set(above, KeyChange::Off));
    assert!(stays.contains("always a way back"), "{stays}");
    assert_eq!(r.keyboard.with(|k| k.writes), 1);
    // One on the layer above that is something else is no way back.
    assert_eq!(set(first, KeyChange::Original), confirmed);
    assert_eq!(set(above, KeyChange::Off), confirmed);
    let taken = told(set(first, layer_change(LayerKey::OnOff(2))));
    assert!(taken.contains("something of its own"), "{taken}");
    assert_eq!(r.keyboard.with(|k| (k.codes[1], k.writes)), (5, 3));
}

// Also when another program changed a key since the page was read.
#[test]
fn the_way_back_is_checked_on_what_the_keyboard_says_right_before() {
    let r = rig(KB03);
    r.keyboard.with(|k| k.codes[6] = 0x05);
    let set = r
        .service
        .set_key(r.id, KeyPosition(1), layer_change(LayerKey::Held(1)));
    assert!(matches!(set.wait(), Err(ApiError::Refused { .. })));
    assert_eq!(r.keyboard.with(|k| (k.codes[1], k.writes)), (5, 0));
}
