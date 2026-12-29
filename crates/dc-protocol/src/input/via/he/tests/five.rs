//! Version 5, with a synthetic keyboard after the only source there is, a reading of the maker's web app (`OpenMouse-Project/keyboard-protocol` 518e27c7,
//! `src/keychron/index.ts`; the lines are with each). No such keyboard was read, and no firmware of one is published.

use dc_core::input_keys::JobChange;

use super::*;

/// The places in a profile: a slot of 7 bytes for all keys and for each of 96 (L253), 20 of 21 bytes (L255-L256), 20 pairs of 3, and the last 32 (L492).
const PAIRS_AT: usize = 7 * 97 + 20 * 21;
const SIZE: usize = PAIRS_AT + 20 * 3 + 32;

/// Its unit is 0.01 mm unless a test says otherwise.
struct Five {
    /// What it does as every keyboard with VIA.
    via: Keyboard,
    profile: Vec<u8>,
    size: u16,
    unit: u8,
    sent: Vec<Vec<u8>>,
}

/// L516-L525: 2 bits, three times 14, 4 bits, and a byte.
fn slot5([mode, act, down, up]: [u64; 4], job: u64) -> [u8; 7] {
    let bits = mode | act << 2 | down << 16 | up << 30 | job << 44;
    bits.to_le_bytes()[..7].try_into().unwrap()
}

fn at(place: u16) -> usize {
    7 + usize::from(place) * 7
}

impl Five {
    fn new() -> Self {
        let mut keyboard = Self {
            via: Keyboard::new(),
            profile: vec![0; SIZE],
            size: u16::try_from(SIZE).unwrap(),
            unit: 2,
            sent: Vec::new(),
        };
        keyboard.put(0, &slot5([1, 200, 40, 40], 0));
        keyboard
    }

    fn put(&mut self, at: usize, bytes: &[u8]) {
        self.profile[at..][..bytes.len()].copy_from_slice(bytes);
    }

    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        if sent[1] != 0xA9 {
            return self.via.respond(sent);
        }
        let mut answer = sent.to_vec();
        match sent[2] {
            0x01 => answer[3] = 5,
            0x10 => {
                let [low, high] = self.size.to_le_bytes();
                // L478-L488: the unit is in byte 8 of the answer.
                answer[3..10].copy_from_slice(&[0, 3, low, high, 20, 20, self.unit]);
            }
            0x12 => {
                let from = usize::from(u16::from_le_bytes([sent[4], sent[5]]));
                let bytes = self.profile[from..].iter().take(sent[6].into());
                for (to, byte) in answer[7..].iter_mut().zip(bytes) {
                    *to = *byte;
                }
            }
            other => panic!("{other:02X} is never sent"),
        }
        answer
    }

    fn talk(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        self.sent.clear();
        let mut answer = None;
        while let Some(next) = dialog.next() {
            if let Some(frame) = next.frame {
                let sent = frame.bytes().to_vec();
                assert!(self.sent.len() < 600, "it never ends");
                answer = Some(self.respond(&sent));
                self.sent.push(sent);
            }
            dialog.answer(&answer.take().unwrap_or_default());
        }
        dialog.outcome()
    }

    fn read(&mut self) -> KeyReading {
        let outcome = self.talk(read(&MODEL, 0, K2).unwrap());
        let KeyOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}");
        };
        reading
    }
}

#[test]
fn it_tells_how_every_key_reacts_and_takes_no_change() {
    let mut keyboard = Five::new();
    keyboard.put(at(A), &slot5([2, 125, 33, 51], 0));
    keyboard.put(at(D), &slot5([0, 80, 0, 0], 5));
    // Row 2, column 2 with row 2, column 3 (L603-L609): the last one wins, but how it is changed is not known.
    keyboard.put(PAIRS_AT, &[2 << 3 | 2, 3 << 3 | 2, 3]);
    let reading = keyboard.read();
    let a = depth(&reading, A);
    assert_eq!((a.press, a.rapid), (PressDepth(125), true));
    let moves = a.moves.unwrap();
    assert_eq!(moves.press.thousandths(), 330);
    assert_eq!(moves.release.thousandths(), 510);
    let d = depth(&reading, D);
    assert_eq!((d.press, d.rapid), (PressDepth(80), false));
    assert_eq!(d.job, Some(KeyJob::Stays { repeats: false }));
    let w = depth(&reading, W);
    assert_eq!((w.press, w.job), (PressDepth(200), Some(KeyJob::Other)));
    assert_eq!(reading.depths.len(), 84);
    assert!(reading.limits.is_none() && reading.jobs.by_depth.is_none());
    assert!(!reading.jobs.stays && !reading.jobs.last_wins && reading.jobs.one_of.is_none());

    let mut backup = back_up(&reading).unwrap();
    let key = [KeyPosition(A)];
    let deeper = DepthChange::To(PressDepth(150));
    assert!(change_depths(&MODEL, &mut backup, &key, deeper, later()).is_err());
    let stays = JobChange::Use(KeyJob::Stays { repeats: false });
    assert!(change_job(&MODEL, &mut backup, key[0], stays, later()).is_err());
}

#[test]
fn what_a_key_does_is_changed_and_put_back_as_on_any_keyboard_with_via() {
    let mut keyboard = Five::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let to = KeyChange::Key(stroke(5));
    let dialog = change(&MODEL, 0, &mut backup, KeyPosition(A), to, later()).unwrap();
    let reading = confirmed(keyboard.talk(dialog));
    assert_eq!(changed(&backup, &reading).unwrap().len(), 1);
    assert_eq!(reading.depths.len(), 84);
    let back = restore(&MODEL, 0, &mut backup, later()).unwrap();
    let reading = confirmed(keyboard.talk(back));
    assert_eq!(changed(&backup, &reading), Ok(vec![]));
}

// Every sign that the source is wrong for it: then only its keys are known, as before.
#[test]
fn what_does_not_fit_together_leaves_only_its_keys() {
    let only_its_keys = |keyboard: &mut Five| {
        let reading = keyboard.read();
        reading.depths.is_empty() && reading.offers.len() == 84 * 4
    };
    let small = u16::try_from(super::SIZE).unwrap();
    let whole = u16::try_from(SIZE).unwrap();
    for size in [small, whole - 1, whole + 7, 0] {
        let mut keyboard = Five::new();
        keyboard.size = size;
        assert!(only_its_keys(&mut keyboard), "{size}");
        assert!(keyboard.sent.iter().all(|s| s[1] != 0xA9 || s[2] != 0x12));
    }
    // A unit nobody knows, and one in which the keys would be 20 mm deep.
    for unit in [4, 1] {
        let mut keyboard = Five::new();
        keyboard.unit = unit;
        assert!(only_its_keys(&mut keyboard), "{unit}");
    }
    for wrong in [[1, 501, 40, 40], [3, 200, 40, 40]] {
        let mut keyboard = Five::new();
        keyboard.put(at(W), &slot5(wrong, 0));
        assert!(only_its_keys(&mut keyboard), "{wrong:?}");
    }
}

#[test]
fn the_unit_decides_how_deep_a_key_is() {
    for (unit, count) in [(1, 20), (2, 200), (3, 2000)] {
        let mut keyboard = Five::new();
        keyboard.unit = unit;
        keyboard.put(0, &slot5([1, count, count / 5, count / 5], 0));
        let reading = keyboard.read();
        assert_eq!(depth(&reading, A).press, PressDepth(200), "{unit}");
    }
}

// The firmware was changed from 4 to 5 since the copy was made: what differs is said, and nothing is written.
#[test]
fn a_copy_of_version_4_is_not_said_to_be_back() {
    let mut four = Keyboard::new();
    four.put(A, slot(2, 12, 3, 5, 0));
    let mut backup = back_up(&four.read()).unwrap();
    let mut keyboard = Five::new();
    let back = keyboard.talk(restore(&MODEL, 0, &mut backup, later()).unwrap());
    let KeyOutcome::Differs(_, places) = back else {
        panic!("{back:?}");
    };
    // Every other key is the same in both.
    assert_eq!(places, [KeyPosition(A)]);
    // One that tells nothing of its depths any more.
    let mut keyboard = Five::new();
    keyboard.unit = 4;
    let back = keyboard.talk(restore(&MODEL, 0, &mut backup, later()).unwrap());
    assert!(matches!(back, KeyOutcome::Differs(_, places) if places.len() == 84));
}
