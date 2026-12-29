//! A Razer Huntsman V3 Pro Mini, and a Mini Analog, through the whole service, with the real conversations. The keyboard is synthetic: it does what the reading of its
//! firmware says (`dc-protocol`, `input/razer/hall.rs`).
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use dc_core::Timestamp;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const A: KeyPosition = KeyPosition(31);
const D: KeyPosition = KeyPosition(33);

const OLDER: u16 = 0x0282;

struct State {
    /// Release, press, whether rapid trigger is on, up and down; by the number of the key.
    keys: Vec<[u8; 9]>,
    pair: [u8; 3],
    /// The same in its stored profile, which is the first.
    rest: (Vec<[u8; 9]>, [u8; 3]),
    /// It takes this many changes of the stored profile, and then nothing any more.
    takes: usize,
    plugged: bool,
    product: u16,
    /// Of the Mini Analog: press and release, by the number of the key.
    bytes: Vec<[u8; 2]>,
}

#[derive(Clone)]
struct Keyboard(Arc<Mutex<State>>);

/// 1.2 mm, let go a little above, and 0.5 mm for rapid trigger, which is off.
const FIRST: [u8; 9] = [0x46, 0x62, 0x4C, 0xC8, 0, 0x1F, 0xFE, 0x1F, 0xFE];

/// What is printed on the letters and digits, which is most of its keys; of the others something else.
fn printed(key: u8) -> u8 {
    const LETTERS: &[(u8, &[u8])] = &[
        (17, &[20, 26, 8, 21, 23, 28, 24, 12, 18, 19]),
        (31, &[4, 22, 7, 9, 10, 11, 13, 14, 15]),
        (46, &[29, 27, 6, 25, 5, 17, 16]),
        (2, &[30, 31, 32, 33, 34, 35, 36, 37, 38, 39]),
    ];
    let mut rows = LETTERS.iter();
    rows.find_map(|(first, usages)| usages.get(usize::from(key.checked_sub(*first)?)))
        .copied()
        .unwrap_or(0x68)
}

impl State {
    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut answer = sent.to_vec();
        let args = sent[8..88].to_vec();
        answer[0] = 2;
        let count = |each: usize| (usize::from(sent[5]) - 2) / each;
        let said = &mut answer[8..88];
        let rapid = matches!(sent[7], 0x99 | 0x9A | 0x19 | 0x1A);
        let stored = (rapid && args[1] == 1) || (matches!(sent[7], 0xA1 | 0x21) && args[0] == 1);
        let is_live = !stored;
        let writes = stored && sent[7] & 0x80 == 0;
        let lost = writes && self.takes == 0;
        if writes {
            self.takes = self.takes.saturating_sub(1);
        }
        let (keys, pair) = if is_live {
            (&mut self.keys, &mut self.pair)
        } else {
            (&mut self.rest.0, &mut self.rest.1)
        };
        match sent[7] {
            _ if lost => {}
            0x84 if sent[6] == 5 => said[0] = 1,
            0x8D => said[3..7].copy_from_slice(&[2, 2, 0, printed(args[1])]),
            0x99 => {
                for i in 0..count(5) {
                    let key = args[2 + i];
                    said[2 + i * 5] = key;
                    said[3 + i * 5..7 + i * 5].copy_from_slice(&keys[usize::from(key)][..4]);
                }
            }
            0x9A => {
                for i in 0..count(6) {
                    let key = args[2 + i];
                    said[2 + i * 6] = key;
                    said[3 + i * 6..8 + i * 6].copy_from_slice(&keys[usize::from(key)][4..]);
                }
            }
            0xA1 => said[1..4].copy_from_slice(&*pair),
            0x1A => {
                for key in args[2..].chunks(6).take(count(6)) {
                    keys[usize::from(key[0])][4..].copy_from_slice(&key[1..]);
                }
            }
            0x19 => {
                for key in args[2..].chunks(5).take(count(5)) {
                    keys[usize::from(key[0])][..4].copy_from_slice(&key[1..]);
                }
            }
            0x92 | 0x12 if self.product != OLDER => answer[0] = 5,
            0x92 => {
                let [press, release] = self.bytes[usize::from(args[1])];
                said[3..9].copy_from_slice(&[press, release, 2, 2, 0, printed(args[1])]);
            }
            0x12 => {
                assert_eq!(args[5..12], [2, 2, 0, printed(args[1]), 0, 0, 0]);
                self.bytes[usize::from(args[1])] = [args[3], args[4]];
            }
            0x21 => *pair = [args[1], args[2], args[3]],
            // Another question about the device.
            _ => answer[0] = 5,
        }
        answer[88] = answer[2..88].iter().fold(0, |sum, b| sum ^ b);
        answer
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let product = self.0.lock().unwrap().product;
        let model = find(0x1532, product).unwrap();
        let one = Interface {
            model,
            ids: (0x1532, product),
            name: None,
            identity: b"SYNTHETIC-SERIAL".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        };
        let plugged = self.0.lock().unwrap().plugged;
        Ok(plugged.then_some(one).into_iter().collect())
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Keyboard, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.0.lock().unwrap().respond(frame.bytes());
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

fn rig() -> (Keyboard, InputDevices, Clock, DeviceId, tempfile::TempDir) {
    rig_with(0x02B0)
}

fn rig_with(product: u16) -> (Keyboard, InputDevices, Clock, DeviceId, tempfile::TempDir) {
    let keyboard = Keyboard(Arc::new(Mutex::new(State {
        keys: vec![FIRST; 256],
        pair: [0; 3],
        rest: (vec![FIRST; 256], [0; 3]),
        takes: usize::MAX,
        plugged: true,
        product,
        bytes: vec![[0, 0]; 256],
    })));
    let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
    let bus = Box::new(keyboard.clone());
    talk::QUICK.set(true);
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    let dir = tempfile::tempdir().unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    (keyboard, service, clock, id, dir)
}

#[test]
fn what_it_forgets_is_not_shown_as_what_it_has() {
    let (keyboard, service, clock, id, _dir) = rig();
    let to = DepthChange::To(PressDepth(80));
    let press = |service: &InputDevices| {
        let keys = service.snapshots().remove(0).keys.unwrap();
        let depth = keys.depths.iter().find(|d| d.position == A).unwrap().press;
        (depth, keys.changed_depths.len())
    };
    assert_eq!(
        service.set_depth(id, A, to).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(press(&service), (PressDepth(80), 1));
    let keys = service.snapshots().remove(0).keys.unwrap();
    assert_eq!(keys.memory, KeyMemory::Working);
    // It was unplugged, and has again what its profile holds.
    keyboard.0.lock().unwrap().keys = vec![FIRST; 256];
    service.read_keys(id).wait().unwrap();
    assert_eq!(press(&service), (PressDepth(120), 0));
    clock.advance(2_000);
    let pair = JobChange::Use(KeyJob::LastWins { with: D });
    assert_eq!(
        service.set_job(id, A, pair).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(keyboard.0.lock().unwrap().pair, [1, 31, 33]);
}

#[test]
fn what_a_key_does_is_only_shown_and_rapid_trigger_waits_for_a_first_key() {
    let (_keyboard, service, _clock, id, _dir) = rig();
    service.read_keys(id).wait().unwrap();
    let keys = service.snapshots().remove(0).keys.unwrap();
    assert!(keys.fixed.is_some());
    let off = service.set_key(id, A, KeyChange::Off).wait();
    assert_eq!(
        off,
        Err(ApiError::Refused {
            reason: keys.fixed.unwrap()
        })
    );
    let on = service.set_depth(id, A, DepthChange::Rapid(true)).wait();
    assert!(matches!(on, Err(ApiError::Refused { reason }) if reason.contains("the maker's app")));
}

#[test]
fn an_older_one_has_a_depth_and_no_rapid_trigger() {
    let (keyboard, service, _clock, id, _dir) = rig_with(OLDER);
    service.read_keys(id).wait().unwrap();
    let s = service.snapshots().remove(0);
    assert!(s.depths_not_tried().is_some() && s.rapid_not_tried().is_none());
    let keys = s.keys.unwrap();
    assert!(!keys.has_rapid() && keys.memory == KeyMemory::Working);
    let on = service.set_depth(id, A, DepthChange::Rapid(true)).wait();
    assert!(
        matches!(on, Err(ApiError::Refused { reason }) if reason.contains("no rapid trigger")),
        "{on:?}"
    );
    let to = DepthChange::To(PressDepth(200));
    let set = service.set_depth(id, A, to).wait();
    assert_eq!(set, Ok(WriteOutcome::Confirmed));
    // (2.0 - 1.5) / 2.1 * 255 is 60.7, and it is let go 12 steps above.
    assert_eq!(keyboard.0.lock().unwrap().bytes[31], [61, 49]);
    let keys = service.snapshots().remove(0).keys.unwrap();
    assert_eq!(keys.changed_depths, [(A, Some(PressDepth(162)))]);
    let too_deep = service.set_depth(id, A, DepthChange::To(PressDepth(360)));
    assert!(matches!(
        too_deep.wait(),
        Err(ApiError::InvalidValue { .. })
    ));
}

#[test]
fn what_it_would_forget_is_stored_on_a_click_and_goes_back() {
    let (keyboard, service, clock, id, dir) = rig();
    let press = |k: &Keyboard| {
        let k = k.0.lock().unwrap();
        (
            k.keys[31][2..4].to_vec(),
            k.rest.0[31][2..4].to_vec(),
            k.rest.1,
        )
    };
    let first = FIRST[2..4].to_vec();
    let to = DepthChange::To(PressDepth(80));
    assert_eq!(
        service.set_depth(id, A, to).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    let keys = || service.snapshots().remove(0).keys.unwrap();
    assert_eq!((keys().to_keep, keys().kept_here), (Some(vec![A]), false));
    assert_eq!(press(&keyboard).1, first, "a change alone stores nothing");
    // Said before the first click, by the page and by `dcx`.
    let said = service.snapshots().remove(0).keep_not_tried().unwrap();
    assert!(said.starts_with(
        "This writes the keyboard's own memory, and as far as we know nobody has tried it on this model."
    ));
    clock.advance(2_000);
    let pair = JobChange::Use(KeyJob::LastWins { with: D });
    assert_eq!(
        service.set_job(id, A, pair).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    clock.advance(2_000);
    // The second message does not arrive.
    keyboard.0.lock().unwrap().takes = 1;
    assert_eq!(service.keep_keys(id).wait(), Ok(WriteOutcome::NotConfirmed));
    let Some(KeyWrite::NotConfirmed {
        requested,
        differing,
    }) = keys().change
    else {
        panic!("{:?}", keys().change);
    };
    assert_eq!((requested, differing), (KeyRequest::Keep, vec![A, D]));
    assert!(keys().kept_here);
    keyboard.0.lock().unwrap().takes = usize::MAX;
    clock.advance(2_000);
    assert_eq!(service.keep_keys(id).wait(), Ok(WriteOutcome::Confirmed));
    assert_eq!((keys().to_keep, keys().kept_here), (Some(Vec::new()), true));
    let eight = vec![0x33, 0x30];
    assert_eq!(press(&keyboard), (eight.clone(), eight, [1, 31, 33]));
    let again = service.keep_keys(id).wait();
    assert!(matches!(again, Err(ApiError::Refused { .. })), "{again:?}");
    // What the profile had was on the disk before it was written to.
    let files = std::fs::read_dir(dir.path().join("key-backups")).unwrap();
    assert_eq!(files.count(), 1);
    clock.advance(2_000);
    assert_eq!(service.restore_keys(id).wait(), Ok(WriteOutcome::Confirmed));
    assert_eq!(press(&keyboard), (first.clone(), first, [0; 3]));
    assert!(!keys().kept_here);
}

#[test]
fn a_ready_set_goes_on_as_far_as_it_can_and_every_byte_goes_back() {
    // With no key, and with one that has rapid trigger: only then it can be turned on, and one must keep it.
    for (product, one_has_it) in [(0x02B0, false), (0x02B0, true), (OLDER, false)] {
        let (keyboard, service, clock, id, _dir) = rig_with(product);
        {
            let mut state = keyboard.0.lock().unwrap();
            state.bytes = vec![[200, 190]; 256];
            state.keys[usize::from(D.0)][..4].copy_from_slice(&[0x60, 0x00, 0x90, 0x00]);
            state.keys[2][4] = u8::from(one_has_it);
        }
        let bytes = || {
            let state = keyboard.0.lock().unwrap();
            (state.keys.clone(), state.bytes.clone(), state.rest.clone())
        };
        let before = bytes();
        let _time = super::tests_ready::Ticking::with(&clock);
        let done = Ok(WriteOutcome::Confirmed);
        let keys = || service.snapshots().remove(0).keys.unwrap();
        for set in ReadySet::ALL {
            service.read_keys(id).wait().unwrap();
            let rapid = keys().ready_plan(set).unwrap().rapid;
            // Off already is as good as turned off.
            let can = product != OLDER && one_has_it != (set == ReadySet::NoSlips);
            assert_eq!(rapid.is_ok(), can);
            assert_eq!(service.use_ready_set(id, set).wait(), done, "{set:?}");
            assert!(keys().ready.unwrap().whole);
            assert_ne!(bytes(), before);
            assert_eq!(service.leave_ready_set(id).wait(), done, "{set:?}");
            assert_eq!(bytes(), before, "{set:?}");
        }
    }
}
