use dc_core::Timestamp;
use proptest::prelude::*;

use dc_core::input_keys::{ComputerKey, KeyStroke, MediaKey, MouseButton};

use super::*;
use crate::input::find;
use crate::input::keys::{back_up, change, change_depth, read, restore};

/// Every keyboard whose keys can be changed, on each of its ids.
fn products() -> impl Iterator<Item = u16> {
    let changed = KEYBOARDS.iter().filter(|k| k.layout.is_some());
    changed.flat_map(|k| k.products).copied()
}

#[test]
fn only_those_with_analog_keys_are_only_read() {
    let read = KEYBOARDS.iter().filter(|k| k.layout.is_none());
    for product in read.flat_map(|k| k.products) {
        let model = model(*product);
        assert!(crate::input::razer::hall::is(model), "{product:04X}");
        // No message sets one of its keys: a change is refused before one is built.
        assert_eq!(super::layout(model), None);
    }
}

fn model(product: u16) -> &'static Model {
    find(VENDOR, product).unwrap()
}

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

/// A keyboard built from the behaviour the sources describe. Synthetic.
struct Keyboard {
    model: &'static Model,
    keys: std::collections::BTreeMap<u8, Block>,
    /// The same while the Fn key is held.
    above: std::collections::BTreeMap<u8, Block>,
    profile: u8,
    writes: Vec<Vec<u8>>,
    /// Holds this instead of what is written.
    stubborn: Option<Block>,
    /// Takes a write and does not answer.
    silent: bool,
}

impl Keyboard {
    /// Every key types what is printed on it.
    fn new(product: u16) -> Self {
        let model = model(product);
        let keys = super::mouse(model)
            .unwrap()
            .buttons
            .iter()
            .map(|(place, name, _)| {
                let types = |usage| [2, 2, 0, usage, 0, 0, 0];
                (
                    *place,
                    printed::usage(name).map_or([0x11, 1, 1, 0, 0, 0, 0], types),
                )
            });
        let keys: std::collections::BTreeMap<u8, Block> = keys.collect();
        Self {
            model,
            above: keys.clone(),
            keys,
            profile: 1,
            writes: Vec::new(),
            stubborn: None,
            silent: false,
        }
    }

    fn layer(&mut self, layer: u8) -> &mut std::collections::BTreeMap<u8, Block> {
        match layer {
            0 => &mut self.keys,
            1 => &mut self.above,
            other => panic!("layer {other}"),
        }
    }

    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let (_, _, length) = super::mouse(self.model).unwrap().commands();
        let mut answer = frame.to_vec();
        match u16::from_be_bytes([frame[CLASS], frame[ID]]) {
            PROFILE => answer[ARGS] = self.profile,
            GET_KEY => {
                assert_eq!((frame[LENGTH], frame[8]), (length, self.profile));
                answer[11..18].copy_from_slice(&self.layer(frame[10])[&frame[9]]);
            }
            SET_KEY => {
                assert_eq!((frame[LENGTH], frame[8]), (length, self.profile));
                let block = frame[11..18].try_into().unwrap();
                let block = self.stubborn.unwrap_or(block);
                self.layer(frame[10]).insert(frame[9], block);
                self.writes.push(frame[8..18].to_vec());
                if self.silent {
                    return Vec::new();
                }
            }
            other => panic!("{other:04X}"),
        }
        answer[STATUS] = 2;
        answer[CHECKSUM] = checksum(&answer);
        answer
    }

    fn run(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        let mut last = Vec::new();
        for _ in 0..2_000 {
            let Some(next) = dialog.next() else {
                return dialog.outcome();
            };
            if let Some(frame) = next.frame {
                last = self.respond(frame.bytes());
            }
            dialog.answer(&last);
        }
        panic!("it never ends");
    }

    fn backup(&mut self) -> KeyBackup {
        let KeyOutcome::Read(reading) = self.run(read(self.model, 0, (0, 0)).unwrap()) else {
            panic!("not read");
        };
        back_up(&reading).unwrap()
    }
}

fn stroke(modifiers: u8, usage: u8) -> KeyChange {
    KeyChange::Key(KeyStroke::new(modifiers, usage).unwrap())
}

// derived-upstream: uncoil 18c6b69f, docs/PROTOCOL.md line 254 and the bytes it wrote to a real keyboard, but in the
// normal layer; OpenRazerProfiler d7ac6710, docs/PROTOCOLO.md lines 70 and 100 to 110.
#[test]
fn a_change_is_the_one_of_the_sources() {
    let mut keyboard = Keyboard::new(0x02B3);
    let mut backup = keyboard.backup();
    let print = stroke(0, 0x46);
    let talk = change(
        keyboard.model,
        0,
        &mut backup,
        KeyPosition(26),
        print,
        at(0),
    )
    .unwrap();
    assert!(matches!(keyboard.run(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(keyboard.writes, [[1, 26, 0, 2, 2, 0, 0x46, 0, 0, 0]]);
}

#[test]
fn a_key_is_changed_and_put_back_to_the_exact_bytes() {
    for product in products() {
        let mut keyboard = Keyboard::new(product);
        keyboard.profile = 3;
        let before = keyboard.keys.clone();
        let mut backup = keyboard.backup();
        for (n, wish) in [
            KeyChange::Off,
            stroke(3, 0x69),
            KeyChange::Media(MediaKey::VolumeUp),
        ]
        .into_iter()
        .enumerate()
        {
            let now = at(i64::try_from(n).unwrap() * 2_000);
            let place = KeyPosition([30, 2, 44][n]);
            let talk = change(keyboard.model, 0, &mut backup, place, wish, now).unwrap();
            let KeyOutcome::Confirmed(reading) = keyboard.run(talk) else {
                panic!("not confirmed");
            };
            assert!(reading.map.action(place).is_some());
        }
        assert_ne!(keyboard.keys, before);
        let talk = restore(keyboard.model, 0, &mut backup, at(10_000)).unwrap();
        assert!(matches!(keyboard.run(talk), KeyOutcome::Confirmed(_)));
        assert_eq!(keyboard.keys, before);
    }
}

#[test]
fn a_keyboard_that_keeps_another_value_or_says_nothing_is_not_called_done() {
    let mut keyboard = Keyboard::new(0x026C);
    let mut backup = keyboard.backup();
    keyboard.stubborn = Some([2, 2, 0, 4, 0, 0, 0]);
    keyboard.silent = true;
    let talk = change(
        keyboard.model,
        0,
        &mut backup,
        KeyPosition(30),
        KeyChange::Off,
        at(0),
    );
    let KeyOutcome::Differs(_, wrong) = keyboard.run(talk.unwrap()) else {
        panic!("it does not say so");
    };
    assert_eq!(wrong, [KeyPosition(30)]);
    assert_eq!(keyboard.writes.len(), 1, "a write is never sent twice");
}

#[test]
fn what_a_keyboard_does_not_do_is_refused() {
    let mut keyboard = Keyboard::new(0x026C);
    let mut backup = keyboard.backup();
    let click = KeyChange::Mouse(MouseButton::Left);
    let mut ask = |place, wish| {
        let refused = change(
            keyboard.model,
            0,
            &mut backup,
            KeyPosition(place),
            wish,
            at(0),
        );
        refused.err()
    };
    assert_eq!(ask(30, click), Some(NotChanged::NotPossible));
    assert!(matches!(
        ask(59, KeyChange::Off),
        Some(NotChanged::ReadOnly(_))
    ));
    for place in [0, 14, 45, 0xA0, 0xC8, 0xFF] {
        assert_eq!(ask(place, KeyChange::Off), Some(NotChanged::NoSuchKey));
    }
    let depth = dc_core::input_keys::DepthChange::Original;
    let refused = change_depth(keyboard.model, &mut backup, KeyPosition(30), depth, at(0));
    assert_eq!(refused.err(), Some(NotChanged::Model));
    // What it does now could not be put back: a macro, or a function of the firmware.
    for block in [[4, 2, 0, 1, 0, 0, 0], [0x11, 1, 4, 0, 0, 0, 0]] {
        keyboard.keys.insert(30, block);
        let talk = change(
            keyboard.model,
            0,
            &mut backup,
            KeyPosition(30),
            KeyChange::Off,
            at(0),
        );
        let refused = KeyOutcome::Refused(NotChanged::NoWayBack);
        assert_eq!(keyboard.run(talk.unwrap()), refused);
        backup = Keyboard::new(0x026C).backup();
    }
    assert_eq!(keyboard.writes, Vec::<Vec<u8>>::new());
}

#[test]
fn a_keyboard_whose_keys_are_somewhere_else_is_not_changed() {
    let mut keyboard = Keyboard::new(0x02B3);
    let mut backup = keyboard.backup();
    let moved = keyboard
        .keys
        .values()
        .copied()
        .cycle()
        .skip(1)
        .take(keyboard.keys.len());
    keyboard.keys = keyboard
        .keys
        .keys()
        .copied()
        .zip(moved.collect::<Vec<_>>())
        .collect();
    let talk = change(
        keyboard.model,
        0,
        &mut backup,
        KeyPosition(30),
        KeyChange::Off,
        at(0),
    );
    let refused = KeyOutcome::Refused(NotChanged::OtherPlaces);
    assert_eq!(keyboard.run(talk.unwrap()), refused);
    assert_eq!(keyboard.writes, Vec::<Vec<u8>>::new());
    let KeyOutcome::Read(reading) = keyboard.run(read(keyboard.model, 0, (0, 0)).unwrap()) else {
        panic!("not read");
    };
    assert!(back_up(&reading).is_none());
    assert!(reading.offers.iter().all(|o| o.read_only.is_some()));
}

#[test]
fn only_exact_changes_of_listed_keys_pass_the_guard() {
    let passes = |id, length, args: [u8; 10]| {
        let bytes = report(OURS, &Command::new(id, length, args.to_vec()));
        Frame::new(Family::Razer, bytes).is_ok()
    };
    let a = [2, 2, 0, 4, 0, 0, 0];
    let args = |profile, place, layer, [x, y, z, v, w, s, t]: Block| {
        [profile, place, layer, x, y, z, v, w, s, t]
    };
    assert!(passes(SET_KEY, 10, args(1, 30, 0, a)));
    assert!(passes(SET_KEY, 80, args(5, 30, 0, a)));
    assert!(passes(GET_KEY, 10, args(1, 30, 0, [0; 7])));
    // What the key does while Fn is held, of those of which that is changed.
    for (length, key) in [(10, 30), (80, 30)] {
        assert!(passes(SET_KEY, length, args(1, key, 1, a)));
        assert!(passes(GET_KEY, length, args(1, key, 1, [0; 7])));
    }
    // No profile that is stored, no key there, Fn, no such layer, a length nobody used, a key only the other has. While Fn is
    // held: Fn itself, no profile that is stored, the menu key, which among the long ones only others have.
    for (length, wrong) in [
        (10, args(0, 30, 0, a)),
        (10, args(6, 30, 0, a)),
        (10, args(1, 14, 0, a)),
        (10, args(1, 59, 0, a)),
        (10, args(1, 30, 2, a)),
        (10, args(1, 59, 1, a)),
        (10, args(0, 30, 1, a)),
        (80, args(1, 129, 1, a)),
        (11, args(1, 30, 0, a)),
        (80, args(1, 127, 0, a)),
    ] {
        assert!(!passes(SET_KEY, length, wrong), "{length} {wrong:?}");
    }
    // A macro, a click, functions of the firmware, the power key.
    for block in [
        [4, 2, 0, 1, 0, 0, 0],
        [1, 1, 1, 0, 0, 0, 0],
        [0x11, 1, 3, 0, 0, 0, 0],
        [9, 1, 0x81, 0, 0, 0, 0],
        [2, 2, 0, 0x66, 0, 0, 0],
    ] {
        assert!(!passes(SET_KEY, 10, args(1, 30, 0, block)), "{block:?}");
    }
    // The commands of a mouse do not reach a key that only keyboards have.
    assert!(!passes(SET, 10, args(1, 30, 0, a)));
}

// openrazer d2ef6275 and Couiz/rztray 6518c4db: a keyboard behind its receiver answers ids with the top bit set.
#[test]
fn a_keyboard_behind_its_receiver_gets_the_id_of_its_receiver() {
    for (product, id) in [(0x0292, 0x1F), (0x0290, 0x9F), (0x02D2, 0x9F)] {
        let mut talk = Buttons::read(model(product)).unwrap();
        let frame = talk.next().unwrap().frame.unwrap();
        assert_eq!(frame.bytes()[TRANSACTION], id, "{product:04X}");
    }
    let bytes = report(0x3F, &Command::new(GET_KEY, 10, vec![1, 30]));
    assert!(Frame::new(Family::Razer, bytes).is_err());
}

// infinityInfinite/secbird 9353e237, CHANGELOG.md line 256: the Ornata V3 X does not take these commands. The maker's
// own list has no keys to store for the others.
#[test]
fn keyboards_that_store_no_keys_are_not_asked() {
    for product in [0x022A, 0x023F, 0x0244, 0x028F, 0x02A1, 0x02A2, 0x02A3] {
        assert!(Buttons::read(model(product)).is_none(), "{product:04X}");
    }
}

#[test]
fn a_keyboard_that_does_not_know_the_question_shows_no_keys() {
    let mut keyboard = Keyboard::new(0x0296);
    for block in keyboard.keys.values_mut() {
        *block = [0; 7];
    }
    let outcome = keyboard.run(read(keyboard.model, 0, (0, 0)).unwrap());
    let unknown = KeyOutcome::NotRead(ReadError::ModelNotRecognised);
    assert_eq!(outcome, unknown);
}

#[test]
fn the_tables_name_every_key_once() {
    for keyboard in KEYBOARDS {
        let mut places: Vec<u8> = keyboard.buttons.iter().map(|b| b.0).collect();
        let all = places.len();
        places.sort_unstable();
        places.dedup();
        assert_eq!(places.len(), all);
        let unnamed = keyboard
            .buttons
            .iter()
            .filter(|b| printed::usage(b.1).is_none());
        assert!(unnamed.eq(keyboard.buttons.iter().filter(|b| b.1 == "Fn")));
    }
}

proptest! {
    #[test]
    fn what_is_chosen_is_what_is_read(modifiers in any::<u8>(), usage in any::<u8>()) {
        let Some(key) = KeyStroke::new(modifiers, usage) else { return Ok(()) };
        let block = encode(KeyChange::Key(key)).unwrap();
        prop_assert!(can_write_key(block));
        prop_assert_eq!(decode_key(block), KeyAction::Key(key));
    }
}

// derived-doc: janeblower/easyrazer 695830eb, docs/en/devices/huntsman-v2-analog/protocol.md lines 103 and 105 (the firmware of a Huntsman V2
// Analog); derived-upstream: Couiz/rztray 6518c4db, docs/protocol.md lines 370 to 371.
#[test]
fn a_key_changes_the_profile_and_puts_the_computer_to_sleep() {
    let mut keyboard = Keyboard::new(0x026C);
    let KeyOutcome::Read(reading) = keyboard.run(read(keyboard.model, 0, (0, 0)).unwrap()) else {
        panic!("not read");
    };
    let computer = MouseFunction::Computer;
    for (at_ms, (function, block)) in (0_i64..).step_by(5_000).zip([
        (MouseFunction::ProfileNext, [7, 1, 4, 0, 0, 0, 0]),
        (MouseFunction::ProfilePrevious, [7, 1, 5, 0, 0, 0, 0]),
        (computer(ComputerKey::Sleep), [9, 1, 0x82, 0, 0, 0, 0]),
        (computer(ComputerKey::Wake), [9, 1, 0x83, 0, 0, 0, 0]),
        (
            computer(ComputerKey::Calculator),
            [0x0A, 2, 1, 0x92, 0, 0, 0],
        ),
    ]) {
        assert!(reading.functions.contains(&function), "{function:?}");
        let mut backup = keyboard.backup();
        let change = change(
            keyboard.model,
            0,
            &mut backup,
            KeyPosition(126),
            KeyChange::Function(function),
            at(at_ms),
        );
        let KeyOutcome::Confirmed(now) = keyboard.run(change.unwrap()) else {
            panic!("not confirmed: {function:?}");
        };
        assert_eq!(
            now.map.action(KeyPosition(126)),
            Some(KeyAction::Function(function))
        );
        assert_eq!(keyboard.writes.last().unwrap()[3..], block);
    }
    // What only a mouse has, and what holds the other layer.
    for none in [
        MouseFunction::DpiUp,
        MouseFunction::DpiHeld(400),
        MouseFunction::ScrollLeft,
        MouseFunction::LayerHeld,
    ] {
        assert!(!reading.functions.contains(&none));
        let mut backup = keyboard.backup();
        let to = KeyChange::Function(none);
        let refused = change(
            keyboard.model,
            0,
            &mut backup,
            KeyPosition(126),
            to,
            at(90_000),
        );
        assert_eq!(refused.err(), Some(NotChanged::NotPossible), "{none:?}");
    }
}

fn above(position: u8) -> KeyPosition {
    KeyPosition::in_layer(1, position)
}

// derived-upstream: justinthevoid/uncoil 46055f5e, docs/PROTOCOL.md lines 275 and 322 to 328, and tools/reference/obm_set_fnp.py: Fn+P of a real
// BlackWidow V4 Pro 75% was 02 02 00 00, became Print Screen with exactly these bytes, and went back.
#[test]
fn what_a_key_does_while_fn_is_held_is_changed_and_put_back() {
    let mut keyboard = Keyboard::new(0x02B3);
    keyboard.above.insert(26, [2, 2, 0, 0, 0, 0, 0]);
    keyboard.above.insert(76, [0x11, 1, 0x4C, 0, 0, 0, 0]);
    let before = (keyboard.keys.clone(), keyboard.above.clone());
    let mut backup = keyboard.backup();
    let print = stroke(0, 0x46);
    let talk = change(keyboard.model, 0, &mut backup, above(26), print, at(0)).unwrap();
    let KeyOutcome::Confirmed(reading) = keyboard.run(talk) else {
        panic!("not confirmed");
    };
    assert_eq!(keyboard.writes, [[1, 26, 1, 2, 2, 0, 0x46, 0, 0, 0]]);
    assert_eq!(keyboard.keys, before.0, "the key alone types what it did");
    assert_ne!(
        reading.map.action(above(26)),
        reading.map.action(KeyPosition(26))
    );
    let offer = |p| reading.offers.iter().find(|o| o.position == p).unwrap();
    assert_eq!(offer(above(26)).name, "Layer 2, P");
    // A function of the firmware could not be put back.
    let refused = change(
        keyboard.model,
        0,
        &mut backup,
        above(76),
        KeyChange::Off,
        at(5_000),
    );
    assert_eq!(refused.err(), Some(NotChanged::NoWayBack));
    let talk = restore(keyboard.model, 0, &mut backup, at(10_000)).unwrap();
    assert!(matches!(keyboard.run(talk), KeyOutcome::Confirmed(_)));
    assert_eq!((keyboard.keys, keyboard.above), before);
}

#[test]
fn an_empty_key_does_nothing_and_can_be_put_back() {
    let empty = [2, 2, 0, 0, 0, 0, 0];
    assert_eq!(decode_key(empty), KeyAction::Off);
    assert!(can_write_key(empty));
}

// Real keyboards of these two took a change of this layer or gave it whole. For the others one list says so, and of the 025A no line says that its
// second layer was read or written on the real one.
#[test]
fn the_second_layer_is_of_the_keyboards_with_a_real_one_behind_it() {
    for product in products() {
        let mut keyboard = Keyboard::new(product);
        let mut backup = keyboard.backup();
        let has = [0x026C, 0x02B3].contains(&product);
        let layers = backup.keys().iter().any(|k| k.layer == 1);
        assert_eq!(layers, has, "{product:04X}");
        let off = KeyChange::Off;
        let talk = change(keyboard.model, 0, &mut backup, above(30), off, at(0));
        assert_eq!(talk.is_ok(), has, "{product:04X}");
        if let Ok(talk) = talk {
            let KeyOutcome::Confirmed(reading) = keyboard.run(talk) else {
                panic!("not confirmed: {product:04X}");
            };
            // Somebody wrote this layer of a BlackWidow V4 Pro 75%.
            assert_eq!(reading.layer_not_tried, product != 0x02B3);
        }
        // Never Fn itself, in neither layer.
        for place in [KeyPosition(59), above(59)] {
            let talk = change(keyboard.model, 0, &mut backup, place, off, at(9_000));
            assert!(talk.is_err(), "{product:04X}");
        }
    }
}

#[test]
fn a_copy_from_before_the_second_layer_gets_it_from_the_next_reading() {
    let mut keyboard = Keyboard::new(0x026C);
    keyboard.above.insert(30, [9, 1, 0x82, 0, 0, 0, 0]);
    let new = keyboard.backup();
    let mut json = serde_json::to_value(&new).unwrap();
    let keys = json["keys"].as_array_mut().unwrap();
    keys.retain(|k| k["layer"] == 0);
    let old: KeyBackup = serde_json::from_value(json).unwrap();
    assert_ne!(old, new);
    let KeyOutcome::Read(reading) = keyboard.run(read(keyboard.model, 0, (0, 0)).unwrap()) else {
        panic!("not read");
    };
    // Without it nothing is changed there, and the first layer goes back alone.
    let mut lone = old.clone();
    let talk = change(
        keyboard.model,
        0,
        &mut lone,
        above(2),
        KeyChange::Off,
        at(0),
    );
    assert_eq!(talk.err(), Some(NotChanged::BadBackup));
    keyboard.keys.insert(2, [0; 7]);
    let talk = restore(keyboard.model, 0, &mut lone, at(5_000)).unwrap();
    assert!(matches!(keyboard.run(talk), KeyOutcome::Confirmed(_)));
    // The first reading adds it.
    let mut whole = old.clone();
    assert!(whole.lacks(&reading) && whole.complete(&reading, &[]));
    assert_eq!(whole, new);
    assert!(!whole.lacks(&reading));
    // Another copy of such a keyboard says that it was something else: then nobody knows.
    keyboard.above.insert(30, [0; 7]);
    let other = keyboard.backup();
    assert!(!old.clone().complete(&reading, &[&other]));
    assert!(old.clone().complete(&reading, &[&new]));
}
