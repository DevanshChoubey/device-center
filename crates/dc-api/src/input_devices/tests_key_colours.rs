//! The colours of the keys, through the whole service. The keyboard is synthetic: a Keychron K2 HE that does what the published firmware does
//! (`Keychron/qmk_firmware` 57e682ca, `keyboards/keychron/common/rgb/keychron_rgb.c`), with its lights numbered as the places of its matrix that have a key.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use dc_core::Timestamp;
use dc_core::input::Colour;
use dc_protocol::input::{Frame, via};
use dc_transport::input::{HidError, InputLink};

use super::*;

const K2: (u16, u16) = (0x3434, 0x0E20);
const RED: Colour = Colour { r: 255, g: 0, b: 0 };
const W: KeyPosition = KeyPosition(2 * 16 + 2);
const A: KeyPosition = KeyPosition(3 * 16 + 1);

struct State {
    ram: Vec<[u8; 3]>,
    flash: Vec<[u8; 3]>,
    effect: u8,
    /// How often colours were written, and the copies on the disk at the first time.
    writes: usize,
    stubborn: bool,
    /// The zone of every light, and the two lists of five effects; `None` for a keyboard without zones.
    zones: Option<(Vec<u8>, Vec<[u8; 8]>)>,
    unplugged: bool,
    /// Where the copy has to be before anything is written.
    copy: std::path::PathBuf,
}

#[derive(Clone)]
struct Keyboard(Arc<Mutex<State>>);

impl Keyboard {
    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

impl State {
    fn zones_of(&mut self, command: u8, sent: &[u8], answer: &mut [u8]) {
        let (zones, lists) = self.zones.as_mut().unwrap();
        let data = &sent[3..];
        let (from, count) = (usize::from(data[0]), usize::from(data[1]));
        match command {
            12 => answer[4..4 + count].copy_from_slice(&zones[from..from + count]),
            13 => {
                assert!(self.copy.exists(), "the old zones are not on the disk");
                zones[from..from + count].copy_from_slice(&data[2..2 + count]);
            }
            14 => {
                for n in 0..usize::from(data[2]) {
                    answer[4 + n * 8..][..8].copy_from_slice(&lists[from * 5 + count + n]);
                }
            }
            _ => {
                assert!(self.copy.exists(), "the old effects are not on the disk");
                for n in 0..usize::from(data[2]) {
                    lists[from * 5 + count + n] = data[3 + n * 8..][..8].try_into().unwrap();
                }
            }
        }
    }

    /// The first 84 places have a light each.
    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut answer = sent.to_vec();
        match sent[1..] {
            [1, ..] => answer[3] = 12,
            [7, 3, 2, effect, ..] => {
                assert!(self.copy.exists(), "the old effect is not on the disk");
                self.effect = effect;
            }
            [8, 3, what, ..] => answer[4] = if what == 2 { self.effect } else { 9 },
            [9, 3, ..] => {}
            [0xA8, command, from, count, ..] => {
                let (from, count) = (usize::from(from), usize::from(count));
                answer[3] = 0;
                match command {
                    1 => answer[4..6].copy_from_slice(&[1, 0]),
                    11 if self.zones.is_none() => answer[3] = 1,
                    11 => answer[4..6].copy_from_slice(&[2, 5]),
                    12..=15 => self.zones_of(command, sent, &mut answer),
                    2 => self.flash = self.ram.clone(),
                    5 => answer[4] = 84,
                    6 => {
                        for col in 0..16 {
                            let light = from * 16 + col;
                            let light = u8::try_from(light).ok().filter(|l| *l < 84);
                            answer[4 + col] = light.unwrap_or(0xFF);
                        }
                    }
                    9 => {
                        let lights = self.ram[from..from + count].concat();
                        answer[4..4 + count * 3].copy_from_slice(&lights);
                    }
                    10 => {
                        assert!(self.copy.exists(), "the old colours are not on the disk");
                        self.writes += 1;
                        for n in 0..count {
                            if !self.stubborn {
                                let new = sent[5 + n * 3..][..3].try_into().unwrap();
                                self.ram[from + n] = new;
                            }
                        }
                    }
                    other => panic!("{other:02X} is never sent"),
                }
            }
            _ => answer[1] = 0xFF,
        }
        answer
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        if self.with(|k| k.unplugged) {
            return Ok(Vec::new());
        }
        Ok(vec![Interface {
            model: &via::MODEL,
            ids: K2,
            name: Some("Keychron K2 HE".to_owned()),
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
    _dir: tempfile::TempDir,
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let lights: Vec<_> = (0..84).map(|n| [170, 255, n]).collect();
    let keyboard = Keyboard(Arc::new(Mutex::new(State {
        flash: lights.clone(),
        ram: lights,
        effect: 5,
        writes: 0,
        stubborn: false,
        zones: None,
        unplugged: false,
        copy: dir.path().join("key-colours.json"),
    })));
    let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
    let bus = Box::new(keyboard.clone());
    let service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    Rig {
        keyboard,
        service,
        id,
        _dir: dir,
    }
}

impl Rig {
    fn colours(&self) -> KeyColours {
        self.service.key_colours(self.id).unwrap()
    }
}

#[test]
fn keys_are_painted_after_a_copy_and_get_their_colours_back() {
    let rig = rig();
    assert!(has_key_colours(&rig.service.snapshots()[0]));
    rig.service.read_key_colours(rig.id).wait().unwrap();
    let before = rig.colours();
    assert!(before.originals.is_empty() && before.changed().is_empty());
    assert!(before.shown == Some(false) && !before.other_effect);
    let old = rig.keyboard.with(|k| k.ram.clone());

    let painted = rig.service.paint_keys(rig.id, vec![(W, RED), (A, RED)]);
    assert_eq!(painted.wait(), Ok(Painted::Confirmed));
    let now = rig.colours();
    assert_eq!(now.changed(), [W, A]);
    assert_eq!(now.originals, before.keys);
    assert!(rig.keyboard.with(|k| k.ram == k.flash && k.ram != old));

    // One, and then the rest. The first copy stays the original.
    let one = rig.service.put_key_colours_back(rig.id, vec![W]);
    assert_eq!(one.wait(), Ok(Painted::Confirmed));
    assert_eq!(rig.colours().changed(), [A]);
    let all = rig.colours().changed();
    let rest = rig.service.put_key_colours_back(rig.id, all);
    assert_eq!(rest.wait(), Ok(Painted::Confirmed));
    assert_eq!(rig.keyboard.with(|k| k.flash.clone()), old);
}

#[test]
fn showing_them_keeps_the_old_effect() {
    let rig = rig();
    let show = rig.service.show_key_colours(rig.id);
    assert_eq!(show.wait(), Ok(Painted::Confirmed));
    let now = rig.colours();
    assert!(now.shown == Some(true) && now.other_effect && now.changed().is_empty());
    let back = rig.service.put_effect_back(rig.id);
    assert_eq!(back.wait(), Ok(Painted::Confirmed));
    assert!(rig.colours().shown == Some(false) && !rig.colours().other_effect);
    assert_eq!(rig.keyboard.with(|k| (k.effect, k.writes)), (5, 0));
}

#[test]
fn keys_that_did_not_take_it_are_named_and_nothing_is_kept() {
    let rig = rig();
    rig.keyboard.with(|k| k.stubborn = true);
    let painted = rig.service.paint_keys(rig.id, vec![(W, RED)]);
    assert_eq!(painted.wait(), Ok(Painted::NotConfirmed(vec![W])));
    assert_eq!(rig.colours().changed(), []);
}

#[test]
fn without_a_copy_there_is_nothing_to_put_back_and_unplugged_it_says_nothing() {
    let rig = rig();
    let back = rig.service.put_key_colours_back(rig.id, vec![W]);
    assert!(matches!(back.wait(), Err(ApiError::Refused { .. })));
    let back = rig.service.put_effect_back(rig.id);
    assert!(matches!(back.wait(), Err(ApiError::Refused { .. })));
    rig.service.read_key_colours(rig.id).wait().unwrap();
    rig.keyboard.with(|k| k.unplugged = true);
    rig.service.refresh();
    tests::settle(&rig.service);
    assert!(!rig.colours().current);
    assert!(
        rig.service
            .paint_keys(rig.id, vec![(W, RED)])
            .wait()
            .is_err()
    );
    assert_eq!(rig.keyboard.with(|k| k.writes), 0);
}

/// A copy of an older version has the colours and no zones. It must not count as all that the keyboard had.
#[test]
fn a_copy_without_zones_is_completed_before_the_first_change_of_a_zone() {
    let rig = rig();
    let mut lists = vec![[0_u8; 8]; 10];
    // The maker's rotation of the first zone: two effects that take turns.
    lists[0] = [5, 0, 255, 127, 0x88, 0x13, 0, 0];
    lists[1] = [2, 10, 255, 127, 0x88, 0x13, 0, 0];
    lists[5] = [2, 0, 255, 127, 0x88, 0x13, 0, 0];
    let had = (vec![0_u8; 84], lists);
    rig.keyboard.with(|k| k.zones = Some(had.clone()));
    // A change of a colour makes the copy; then it is as an older version wrote it.
    let done = Ok(Painted::Confirmed);
    assert_eq!(rig.service.paint_keys(rig.id, vec![(W, RED)]).wait(), done);
    let file = rig.keyboard.with(|k| k.copy.clone());
    let mut kept: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let light = kept[0]["had"].as_object_mut().unwrap();
    light.remove("zones");
    light.remove("lists");
    std::fs::write(&file, serde_json::to_vec(&kept).unwrap()).unwrap();
    rig.service.read_key_colours(rig.id).wait().unwrap();
    assert!(
        !rig.colours().zones.changed,
        "nothing was saved to put back"
    );

    let look = ZoneLook {
        effect: 1,
        colour: RED,
        speed: 127,
    };
    assert_eq!(rig.service.set_zone_look(rig.id, 0, look).wait(), done);
    assert_eq!(
        rig.service.put_keys_in_zone(rig.id, vec![W], 1).wait(),
        done
    );
    assert!(rig.colours().zones.changed);
    assert_eq!(rig.service.put_zones_back(rig.id).wait(), done);
    assert_eq!(rig.keyboard.with(|k| k.zones.clone()), Some(had));
}
