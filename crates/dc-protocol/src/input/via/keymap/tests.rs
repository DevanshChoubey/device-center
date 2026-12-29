//! Keys, with synthetic keyboards that do what the sources say of real ones. The USB ids are of boards in the list with
//! the sizes these tests need; no such board was read.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

mod layered;

use dc_core::Timestamp;
use dc_core::input_keys::{ComputerKey, KeyStroke, MediaKey, MouseFunction};
use dc_core::layers::{LayerKey, does};
use proptest::prelude::*;

use super::super::vial::tests::PACKED;
use super::super::{MESSAGE, MODEL};
use super::*;
use crate::input::keys::{back_up, change, plan as plan_of, read, restore};

/// A Keychron K3 Pro: 6 rows, 16 columns.
const K3: (u16, u16) = (0x3434, 0x0230);
/// A DOIO KB03-01: 1 row, 5 columns.
const KB03: (u16, u16) = (0xD010, 0x0301);

const B: u16 = 0x05;
const FN: u16 = 0x5221;

#[derive(Clone)]
struct Keyboard {
    ids: (u16, u16),
    version: u8,
    layers: u8,
    rows: u8,
    cols: u8,
    codes: Vec<u16>,
    /// It says that it does everything and does nothing.
    deaf: bool,
    /// It does not answer once it was told something.
    mute: bool,
    /// It says 0 for a place outside its matrix. Old firmware says what is in its memory there.
    checks: bool,
    /// Every change goes this many keys too far.
    astray: usize,
    /// The definition of a Vial keyboard, packed.
    vial: Option<Vec<u8>>,
    writes: Vec<[u8; 6]>,
    asked: usize,
}

impl Keyboard {
    /// In the first layer every key types something else; the others leave it to the first.
    fn new(ids: (u16, u16), version: u8, layers: u8, rows: u8, cols: u8) -> Self {
        let places = u16::from(rows) * u16::from(cols);
        let first = (0..places).map(|p| p % 0x60 + 0x04);
        let rest = (places..places * u16::from(layers)).map(|_| 0x0001);
        Self {
            ids,
            version,
            layers,
            rows,
            cols,
            codes: first.chain(rest).collect(),
            deaf: false,
            mute: false,
            checks: true,
            astray: 0,
            vial: None,
            writes: Vec::new(),
            asked: 0,
        }
    }

    fn k3() -> Self {
        Self::new(K3, 12, 4, 6, 16)
    }

    fn index(&self, at: &[u8]) -> usize {
        let [layer, row, col] = [0, 1, 2].map(|i| usize::from(at[i]));
        (layer * usize::from(self.rows) + row) * usize::from(self.cols) + col
    }

    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        self.asked += 1;
        let mut answer = sent.to_vec();
        // Behind the map: nothing, or what is left in the memory of an old one.
        let behind = u16::from(!self.checks);
        let code = |index: usize| self.codes.get(index).copied().unwrap_or(behind);
        match sent[1] {
            1 => answer[3] = self.version,
            0x11 => answer[2] = self.layers,
            0x12 => {
                let from = usize::from(u16::from_be_bytes([sent[2], sent[3]])) / 2;
                assert!(sent[4] <= 28);
                for i in 0..usize::from(sent[4]) / 2 {
                    answer[5 + i * 2..7 + i * 2].copy_from_slice(&code(from + i).to_be_bytes());
                }
            }
            // For a place it does not have, it says 0: qmk/qmk_firmware 8994cbeb, `quantum/nvm/eeprom/nvm_dynamic_keymap.c` L86, and Univa/
            // rumcake d73468f7, `rumcake/src/via/handlers.rs` L215-L229.
            4 if !self.checks || sent[3] < self.rows && sent[4] < self.cols => {
                answer[5..7].copy_from_slice(&code(self.index(&sent[2..])).to_be_bytes());
            }
            4 => {}
            5 => {
                self.writes.push(sent[2..8].try_into().unwrap());
                if !self.deaf {
                    let index = self.index(&sent[2..]) + self.astray;
                    self.codes[index] = u16::from_be_bytes([sent[5], sent[6]]);
                }
            }
            0xFE if self.vial.is_some() => {
                let packed = self.vial.clone().unwrap();
                let part = usize::from(u16::from_le_bytes([sent[3], sent[4]]));
                match sent[2] {
                    0 => answer[1..5].copy_from_slice(&[6, 0, 0, 0]),
                    1 => answer[1..5].copy_from_slice(&[
                        packed.len().to_le_bytes()[0],
                        packed.len().to_le_bytes()[1],
                        0,
                        0,
                    ]),
                    2 => {
                        let part = &packed[part * 32..packed.len().min(part * 32 + 32)];
                        answer[1..=part.len()].copy_from_slice(part);
                    }
                    other => panic!("{other}"),
                }
            }
            _ => answer[1] = 0xFF,
        }
        if self.mute && !self.writes.is_empty() {
            return Vec::new();
        }
        answer
    }

    fn talk(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        let mut answer = Vec::new();
        let mut exchanges = 0;
        while let Some(next) = dialog.next() {
            exchanges += 1;
            assert!(exchanges < 2_000, "it never ends");
            if let Some(frame) = next.frame {
                assert_eq!(frame.bytes().len(), MESSAGE + 1);
                answer = self.respond(frame.bytes());
            }
            dialog.answer(&std::mem::take(&mut answer));
        }
        dialog.outcome()
    }

    fn outcome(&mut self) -> KeyOutcome {
        self.talk(read(&MODEL, 0, self.ids).unwrap())
    }

    fn reading(&mut self) -> KeyReading {
        let outcome = self.outcome();
        let KeyOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}");
        };
        reading
    }

    fn change(
        &mut self,
        backup: &KeyBackup,
        position: u16,
        to: KeyChange,
    ) -> Result<KeyOutcome, NotChanged> {
        let mut backup = backup.clone();
        let now = Timestamp::from_millis(0);
        let dialog = change(&MODEL, 0, &mut backup, KeyPosition(position), to, now)?;
        Ok(self.talk(dialog))
    }
}

fn types(usage: u8) -> KeyChange {
    KeyChange::Key(KeyStroke::new(0, usage).unwrap())
}

#[test]
fn every_layer_is_read_and_named_after_the_first() {
    let mut board = Keyboard::k3();
    board.codes[96 + 16] = FN;
    let reading = board.reading();
    // Four times the 84 keys and the layout variants that the board has.
    let places = reading.offers.len() / 4;
    assert!((84..=96).contains(&places) && reading.offers.len() == places * 4);
    assert_eq!(reading.map.keys.len(), reading.offers.len());
    let offer = |p: u16| {
        let mut all = reading.offers.iter();
        all.find(|o| o.position == KeyPosition(p)).unwrap()
    };
    // The 17th key of the first layer types 14 (hexadecimal), which is Q.
    assert_eq!(offer(16).name, "Layer 1, row 2, column 1: Q");
    assert_eq!(offer(96 + 16).name, "Layer 2, row 2, column 1: Q");
    assert_eq!(offer(16).read_only, None);
    let action = |p: u16| reading.map.action(KeyPosition(p)).unwrap();
    assert_eq!(action(96 + 16), does(LayerKey::Held(1)));
    assert_eq!(action(192 + 16), does(LayerKey::Below));
    // No key has this place.
    let empty = (0..96)
        .find(|p| !boards::find(K3).unwrap().has(*p))
        .unwrap();
    let empty = KeyPosition(u16::try_from(empty).unwrap());
    assert_eq!(reading.map.action(empty), None);
    assert_eq!(board.writes.len(), 0);
}

#[test]
fn a_key_is_changed_in_its_layer_and_nothing_else_is() {
    for (version, position) in [(12, 0), (9, 16), (13, 96 + 17), (12, 288 + 32)] {
        let mut board = Keyboard::k3();
        board.version = version;
        let before = board.codes.clone();
        let backup = back_up(&board.reading()).unwrap();
        let outcome = board.change(&backup, position, types(0x05)).unwrap();
        let KeyOutcome::Confirmed(reading) = outcome else {
            panic!("{outcome:?}");
        };
        let mut wanted = before.clone();
        wanted[usize::from(position)] = B;
        assert_eq!(board.codes, wanted);
        let [layer, row, col] = [position / 96, position % 96 / 16, position % 16];
        let at = [layer, row, col].map(|n| u8::try_from(n).unwrap());
        assert_eq!(board.writes, [[at[0], at[1], at[2], 0, 5, 0]]);
        let does = reading.map.action(KeyPosition(position));
        assert_eq!(does, Some(KeyAction::Key(KeyStroke::new(0, 5).unwrap())));
        // And back to what it did.
        let back = board.change(&backup, position, KeyChange::Original);
        assert!(matches!(back, Ok(KeyOutcome::Confirmed(_))), "{back:?}");
        assert_eq!(board.codes, before);
        // Nothing is written for what is so already.
        let again = board.change(&backup, position, KeyChange::Original);
        assert!(matches!(again, Ok(KeyOutcome::Read(_))), "{again:?}");
        assert_eq!(board.writes.len(), 2);
    }
}

#[test]
fn all_keys_go_back() {
    let mut board = Keyboard::k3();
    board.codes[95] = FN;
    let before = board.codes.clone();
    let mut backup = back_up(&board.reading()).unwrap();
    for position in [0, 95, 96, 383] {
        board.codes[position] = 0;
    }
    let plan = plan_of(&backup, &board.reading()).unwrap();
    assert_eq!((plan.writes.len(), plan.left_out.len()), (4, 0));
    let dialog = restore(&MODEL, 0, &mut backup, Timestamp::from_millis(0)).unwrap();
    let outcome = board.talk(dialog);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!(board.codes, before);
    assert_eq!(board.writes.len(), 4);
}

#[test]
fn a_key_that_erases_the_memory_is_left_as_it_is() {
    let mut board = Keyboard::k3();
    // It starts the firmware update.
    board.codes[96] = 0x7C00;
    let reading = board.reading();
    let offer = reading
        .offers
        .iter()
        .find(|o| o.position == KeyPosition(96));
    assert!(offer.unwrap().read_only.is_some());
    let mut backup = back_up(&reading).unwrap();
    let refused = board.change(&backup, 96, KeyChange::Off);
    assert_eq!(refused, Err(NotChanged::NoWayBack));
    // Somebody else took it away. It is not put back, and that is said.
    board.codes[96] = 0;
    let plan = plan_of(&backup, &board.reading()).unwrap();
    assert_eq!(
        (plan.writes.len(), plan.left_out),
        (0, vec![KeyPosition(96)])
    );
    let dialog = restore(&MODEL, 0, &mut backup, Timestamp::from_millis(0)).unwrap();
    let outcome = board.talk(dialog);
    let KeyOutcome::Differs(_, wrong) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(wrong, [KeyPosition(96)]);
    // One that became such a key is not written over.
    let backup = back_up(&Keyboard::k3().reading()).unwrap();
    board.codes[0] = 0x7C03;
    let outcome = board.change(&backup, 0, KeyChange::Off);
    assert_eq!(outcome, Ok(KeyOutcome::Refused(NotChanged::NoWayBack)));
    assert_eq!(board.writes.len(), 0);
}

#[test]
fn a_board_of_another_size_is_not_believed() {
    // The same USB ids, and one column less, or the rows and columns the other way round.
    for (rows, cols) in [(6, 15), (6, 17), (5, 16), (16, 6), (12, 8)] {
        let mut board = Keyboard::new(K3, 12, 4, rows, cols);
        let outcome = board.outcome();
        let other = KeyOutcome::NotRead(ReadError::ModelNotRecognised);
        assert_eq!(outcome, other, "{rows} {cols}");
        let backup = back_up(&Keyboard::k3().reading()).unwrap();
        assert_eq!(board.change(&backup, 40, KeyChange::Off), Ok(other));
        assert_eq!(board.writes.len(), 0);
    }
}

fn read_only(reading: &KeyReading, position: u16) -> bool {
    let mut offers = reading.offers.iter();
    let offer = offers.find(|o| o.position == KeyPosition(position));
    offer.is_none_or(|o| o.read_only.is_some())
}

#[test]
fn an_old_keyboard_with_other_rows_is_changed_only_where_it_is_certain() {
    // It has the USB ids of a K3 Pro and other rows, does not check a place, and its upper layers are unused.
    for (rows, version) in [(5, 9), (5, 12), (7, 9), (7, 12)] {
        let mut board = Keyboard::new(K3, version, 4, rows, 16);
        board.checks = false;
        let KeyOutcome::Read(reading) = board.outcome() else {
            // With more rows, the first key of the second layer is another one.
            assert_eq!(rows, 7);
            continue;
        };
        assert_eq!(rows, 5);
        let backup = back_up(&reading).unwrap();
        for position in [0, 16, 64] {
            assert!(!read_only(&reading, position));
            let mut board = board.clone();
            let outcome = board.change(&backup, position, KeyChange::Off);
            assert!(matches!(outcome, Ok(KeyOutcome::Confirmed(_))));
            assert_eq!(board.codes[usize::from(position)], 0);
        }
        // The sixth row would be in its second layer, and every other layer elsewhere.
        for position in [80, 96, 112, 288] {
            assert!(read_only(&reading, position), "{position}");
            let refused = board.change(&backup, position, KeyChange::Off);
            let why = KeyOutcome::Refused(NotChanged::ReadOnly(NOT_CERTAIN));
            assert_eq!(refused, Ok(why), "{position}");
        }
        assert_eq!(board.writes.len(), 0);
    }
}

#[test]
fn unused_upper_layers_are_certain_only_when_the_keyboard_checks() {
    for (version, checks, certain) in [(12, true, true), (12, false, false), (9, true, false)] {
        let mut board = Keyboard::k3();
        (board.version, board.checks) = (version, checks);
        let reading = board.reading();
        assert_eq!(read_only(&reading, 96), !certain, "{version} {checks}");
        assert!(!read_only(&reading, 80));
        // One key of its own in an upper layer shows where that begins.
        board.codes[96 + 20] = FN;
        assert!(!read_only(&board.reading(), 96), "{version} {checks}");
    }
}

#[test]
fn putting_all_back_leaves_what_is_not_certain() {
    let mut board = Keyboard::k3();
    board.version = 9;
    board.codes[96 + 20] = FN;
    let mut backup = back_up(&board.reading()).unwrap();
    // The one key that showed where the second layer begins is gone.
    board.codes[96 + 20] = 1;
    board.codes[3] = 0;
    let dialog = restore(&MODEL, 0, &mut backup, Timestamp::from_millis(0)).unwrap();
    let outcome = board.talk(dialog);
    let KeyOutcome::Differs(_, wrong) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(wrong, [KeyPosition(96 + 20)]);
    assert_eq!((board.codes[3], board.writes.len()), (7, 1));
}

#[test]
fn a_change_that_reaches_another_key_is_told_and_is_the_last() {
    let mut board = Keyboard::k3();
    let mut backup = back_up(&board.reading()).unwrap();
    board.astray = 2;
    let outcome = board.change(&backup, 20, KeyChange::Off);
    let Ok(KeyOutcome::OtherChanged(reading, changed)) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(changed, [KeyPosition(22)]);
    let does = reading.map.action(KeyPosition(22));
    assert_eq!(does, Some(KeyAction::Off));
    // Of several, only the first goes out.
    let mut board = Keyboard::k3();
    for key in [3, 40, 100] {
        board.codes[key] = 0;
    }
    board.astray = 2;
    let dialog = restore(&MODEL, 0, &mut backup, Timestamp::from_millis(0)).unwrap();
    let outcome = board.talk(dialog);
    assert!(matches!(outcome, KeyOutcome::OtherChanged(_, _)));
    assert_eq!(board.writes.len(), 1);
}

#[test]
fn a_keyboard_that_only_repeats_what_it_is_told_is_found_out() {
    let mut board = Keyboard::k3();
    let backup = back_up(&board.reading()).unwrap();
    board.deaf = true;
    let outcome = board.change(&backup, 20, KeyChange::Media(MediaKey::Mute));
    let Ok(KeyOutcome::Differs(_, wrong)) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(wrong, [KeyPosition(20)]);
    assert_eq!(board.writes, [[0, 1, 4, 0, 0xA8, 0]]);
}

#[test]
fn a_change_is_sent_once_also_when_nothing_comes_back() {
    let mut board = Keyboard::k3();
    let backup = back_up(&board.reading()).unwrap();
    board.mute = true;
    let outcome = board.change(&backup, 20, KeyChange::Off);
    let silent = KeyOutcome::NotConfirmed(ReadError::NoReply);
    assert_eq!(outcome, Ok(silent));
    assert_eq!(board.writes.len(), 1);
}

#[test]
fn a_map_is_only_for_the_keyboard_it_was_read_from() {
    let backup = back_up(&Keyboard::k3().reading()).unwrap();
    // Other firmware since.
    let mut board = Keyboard::k3();
    board.version = 13;
    let mut fewer = Keyboard::new(K3, 12, 3, 6, 16);
    for board in [&mut board, &mut fewer] {
        let outcome = board.change(&backup, 0, KeyChange::Off);
        assert_eq!(outcome, Ok(KeyOutcome::Refused(NotChanged::OtherDevice)));
        assert_eq!(board.writes.len(), 0);
    }
}

#[test]
fn every_version_that_is_known_is_changed_and_no_other() {
    for version in 9..=13 {
        let mut board = Keyboard::k3();
        board.version = version;
        let reading = board.reading();
        let open = |o: &&KeyOffer| o.read_only.is_none();
        let place = reading.offers.iter().find(open).unwrap().position;
        let backup = back_up(&reading).unwrap();
        let outcome = board.change(&backup, place.0, KeyChange::Off);
        assert!(matches!(outcome, Ok(KeyOutcome::Confirmed(_))), "{version}");
        assert_eq!(board.writes.len(), 1);
    }
    // One was seen, by its owner.
    assert!(!Keyboard::k3().reading().not_tried);
    assert!(Keyboard::new(KB03, 12, 4, 1, 5).reading().not_tried);
    for version in [8, 14] {
        let mut board = Keyboard::k3();
        board.version = version;
        let other = KeyOutcome::NotRead(ReadError::ModelNotRecognised);
        assert_eq!((board.outcome(), board.asked), (other, 1));
    }
    for layers in [0, 33] {
        let mut board = Keyboard::k3();
        board.layers = layers;
        let outcome = board.outcome();
        assert!(matches!(
            outcome,
            KeyOutcome::NotRead(ReadError::InvalidValue { .. })
        ));
        assert_eq!(board.asked, 2);
    }
}

#[test]
fn what_the_computer_does_is_offered_where_its_number_is_known() {
    let calculator = KeyChange::Function(MouseFunction::Computer(ComputerKey::Calculator));
    for version in 9..=13 {
        let mut board = Keyboard::k3();
        board.version = version;
        let reading = board.reading();
        assert_eq!(!reading.functions.is_empty(), version >= 11, "{version}");
        let backup = back_up(&reading).unwrap();
        let outcome = board.change(&backup, 20, calculator);
        if version >= 11 {
            assert!(
                matches!(outcome, Ok(KeyOutcome::Confirmed(_))),
                "{outcome:?}"
            );
            assert_eq!(board.writes, [[0, 1, 4, 0, 0xB2, 0]]);
        } else {
            assert_eq!(outcome, Ok(KeyOutcome::Refused(NotChanged::NotPossible)));
            assert_eq!(board.writes.len(), 0);
        }
    }
}

#[test]
fn what_a_key_cannot_do_is_not_begun() {
    let mut board = Keyboard::new(KB03, 12, 4, 1, 5);
    let backup = back_up(&board.reading()).unwrap();
    let both_sides = KeyChange::Key(KeyStroke::new(0x11, 4).unwrap());
    let mouse = KeyChange::Mouse(dc_core::input_keys::MouseButton::Left);
    for wrong in [both_sides, mouse] {
        let refused = board.change(&backup, 0, wrong);
        assert_eq!(refused, Err(NotChanged::NotPossible));
    }
    for nowhere in [20, u16::MAX] {
        let refused = board.change(&backup, nowhere, KeyChange::Off);
        assert_eq!(refused, Err(NotChanged::NoSuchKey));
    }
    // A place of the matrix without a key.
    let mut board = Keyboard::k3();
    let backup = back_up(&board.reading()).unwrap();
    let k3 = boards::find(K3).unwrap();
    let empty = (0..96).find(|p| !k3.has(usize::from(*p))).unwrap();
    let refused = board.change(&backup, empty, KeyChange::Off);
    assert_eq!(refused, Ok(KeyOutcome::Refused(NotChanged::NoSuchKey)));
    assert_eq!(board.writes.len(), 0);
}

#[test]
fn a_vial_keyboard_tells_its_own_size() {
    // Two rows of three keys, one place without a key, and a knob. Not in the list.
    let mut board = Keyboard::new((0xFEED, 0x0001), 9, 2, 2, 3);
    board.vial = Some(PACKED.to_vec());
    board.codes[7] = FN;
    let reading = board.reading();
    assert_eq!(reading.offers.len(), 10);
    assert_eq!(reading.offers[4].name, "Layer 1, row 2, column 3: F");
    let action = |p| reading.map.action(KeyPosition(p));
    // Vial says 9 and has the codes of 12.
    assert_eq!(action(7), Some(does(LayerKey::Held(1))));
    assert_eq!(action(4), None);
    let backup = back_up(&reading).unwrap();
    let outcome = board.change(&backup, 8, types(0x05)).unwrap();
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!((board.codes[8], board.writes.len()), (B, 1));
    let refused = board.change(&backup, 4, KeyChange::Off);
    assert_eq!(refused, Ok(KeyOutcome::Refused(NotChanged::NoSuchKey)));
}

#[test]
fn a_keyboard_nobody_knows_the_size_of_is_left_alone() {
    let other = KeyOutcome::NotRead(ReadError::ModelNotRecognised);
    // Not Vial; a version that cannot be Vial; and a definition with a wrong byte.
    let mut plain = Keyboard::new((0xFEED, 0x0001), 9, 2, 2, 3);
    assert_eq!((plain.outcome(), plain.asked), (other.clone(), 2));
    let mut newer = Keyboard::new((0xFEED, 0x0001), 12, 2, 2, 3);
    newer.vial = Some(PACKED.to_vec());
    assert_eq!((newer.outcome(), newer.asked), (other.clone(), 1));
    let mut broken = PACKED.to_vec();
    broken[60] ^= 1;
    plain.vial = Some(broken);
    assert_eq!(plain.outcome(), other);
}

proptest! {
    #[test]
    fn any_answers_end_and_never_panic(
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..40), 64),
        heads: bool,
    ) {
        let mut talk = Keys::read(K3);
        let mut sent = Vec::new();
        for answer in answers.iter().cycle().take(2_000) {
            let Some(next) = talk.next() else { break };
            if let Some(frame) = next.frame {
                sent = frame.bytes().to_vec();
            }
            let mut answer = answer.clone();
            if heads && sent[1] != 1 && answer.len() >= 5 {
                // The right answer to look at, with anything in it.
                answer.resize(33, 7);
                answer[..5].copy_from_slice(&sent[..5]);
            }
            talk.answer(if heads && sent[1] == 1 { &[
                0, 1, 0, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0,
            ] } else { &answer });
        }
        prop_assert_eq!(talk.next(), None);
        let read = matches!(talk.outcome(), KeyOutcome::NotRead(_) | KeyOutcome::Read(_));
        prop_assert!(read);
    }
}
