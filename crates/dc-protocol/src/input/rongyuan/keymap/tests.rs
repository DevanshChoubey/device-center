use dc_core::input_keys::{KeyDepth, PressDepth};
use proptest::prelude::*;

use super::*;
use crate::input::keys::{back_up, read};
use crate::input::{Channel, Kind, Plug};

/// A keyboard on its cable, as inarisound/OpenFun60 2da31a06, docs/PROTOCOL.md lines 7 to 10 gives it. It is not in
/// the list of models.
static CABLE: Model = Model {
    vendor: 0x3151,
    product: 0x5030,
    maker: "MonsGeek",
    name: "FUN60 Ultra",
    kind: Kind::Keyboard,
    plug: Plug::Cable,
    family: Family::RongYuan,
    interface: 2,
    usage: (0xFFFF, 2),
    channel: Channel::Feature(REPORT),
    variant: 0,
    charging: false,
    wait: Duration::from_millis(20),
};

/// A keyboard built from the layouts the sources describe. Synthetic: no bytes of a real one.
struct Board {
    id: u32,
    firmware: u16,
    profile: u8,
    keys: Vec<u8>,
    depths: Vec<u8>,
    modes: Vec<u8>,
    asked: Vec<u8>,
    /// Gives the question back this many times first.
    busy: usize,
    /// Gives the answer before instead of a page.
    late: bool,
}

impl Board {
    fn new() -> Self {
        // Every key types A.
        let keys = [[0, 0, 4, 0]; 128].concat();
        // derived-upstream: OpenFun60, docs/PROTOCOL.md lines 74 to 80: the factory depth is 200.
        let depths = [200_u16; 128].iter().flat_map(|d| d.to_le_bytes());
        Self {
            id: FUN60_ULTRA,
            firmware: 0x0306,
            profile: 0,
            keys,
            depths: depths.collect(),
            modes: vec![0; 128],
            asked: Vec::new(),
            busy: 0,
            late: false,
        }
    }

    fn respond(&mut self, frame: &[u8], last: &[u8]) -> Vec<u8> {
        self.asked.push(frame[0]);
        if self.busy > 0 {
            self.busy = self.busy.saturating_sub(1);
            return frame.to_vec();
        }
        let page = |table: &[u8], page: u8| table.chunks(REPORT).nth(page.into()).unwrap().to_vec();
        let mut answer = vec![0; REPORT];
        match frame[0] {
            INFO => {
                answer[0] = INFO;
                answer[1..5].copy_from_slice(&self.id.to_le_bytes());
                answer[7..9].copy_from_slice(&self.firmware.to_le_bytes());
            }
            PROFILE => {
                answer.copy_from_slice(frame);
                answer[1] = self.profile;
            }
            _ if self.late => return last.to_vec(),
            KEYS => {
                assert_eq!(frame[1], self.profile);
                return page(&self.keys, frame[3]);
            }
            magnetic::TABLE if frame[1] == 0 => return page(&self.depths, frame[3]),
            magnetic::TABLE if frame[1] == 7 => return page(&self.modes, frame[3]),
            other => panic!("{other:02X}"),
        }
        answer
    }

    fn run(&mut self) -> KeyOutcome {
        let mut talk = read(&CABLE).unwrap();
        let mut last = vec![0; REPORT];
        while let Some(next) = talk.next() {
            assert!(self.asked.len() < 200, "it never ends");
            last = self.respond(next.frame.unwrap().bytes(), &last);
            talk.answer(&last);
        }
        talk.outcome()
    }
}

// derived-upstream: ravileal/epomaker-linux 792cf516, README.md line 158 (8A, profile, FF, page, layer), and
// dniminenn/sharkfin 5402ec28, docs/PROTOCOL.md line 648 (E5, table, 1, page); byte 7 is FF minus the sum.
#[test]
fn the_questions_are_the_ones_of_the_sources() {
    let start = |bytes: Vec<u8>| bytes[..8].to_vec();
    let keys = packet_with(KEYS, [1, PAGE, 7, LAYER]);
    assert_eq!(start(keys), [0x8A, 1, 0xFF, 7, 0, 0, 0, 0x6E]);
    let depth = packet_with(magnetic::TABLE, [0, 1, 3, 0]);
    assert_eq!(start(depth), [0xE5, 0, 1, 3, 0, 0, 0, 0x16]);
}

#[test]
fn only_pages_that_exist_pass_the_guard() {
    let passes = |command, args| Frame::new(Family::RongYuan, packet_with(command, args)).is_ok();
    assert!(passes(KEYS, [3, PAGE, 7, 0]));
    assert!(passes(magnetic::TABLE, [0, 1, 3, 0]) && passes(magnetic::TABLE, [7, 1, 1, 0]));
    for args in [
        [4, PAGE, 0, 0],
        [0, PAGE, 8, 0],
        [0, PAGE, 0, 1],
        [0, PAGE, 0, 0x40],
        [0, 1, 0, 0],
    ] {
        assert!(!passes(KEYS, args), "{args:?}");
    }
    // FE is what is pressed right now.
    for args in [
        [0xFE, 1, 0, 0],
        [0, 1, 4, 0],
        [7, 1, 2, 0],
        [1, 1, 0, 0],
        [0, 0, 0, 0],
    ] {
        assert!(!passes(magnetic::TABLE, args), "{args:?}");
    }
    // Setting keys and depths.
    for command in [0x0A, 0x65, 0x10, 0x13] {
        assert!(!passes(command, [0, 7, 0, 0]));
    }
}

#[test]
fn reads_keys_and_depths() {
    let mut board = Board::new();
    board.profile = 2;
    board.keys[8 * 4..8 * 4 + 4].copy_from_slice(&[3, 0, 0xE9, 0]);
    board.keys[9 * 4..9 * 4 + 4].copy_from_slice(&[0, 0, 0xE1, 0]);
    board.modes[13] = 0x80;
    board.modes[19] = 2;
    board.depths[13 * 2..13 * 2 + 2].copy_from_slice(&150_u16.to_le_bytes());
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    let action = |p| reading.map.action(KeyPosition(p)).unwrap();
    assert_eq!(reading.map.profile, 2);
    assert_eq!(action(8), KeyAction::Media(MediaKey::VolumeUp));
    assert_eq!(action(9), KeyAction::Key(KeyStroke::new(2, 0).unwrap()));
    assert_eq!(action(19), KeyAction::Other(OtherAction::ByPress));
    assert!(reading.depths.contains(&KeyDepth {
        position: KeyPosition(13),
        press: PressDepth(150),
        rapid: true,
    }));
    assert_eq!(reading.map.action(KeyPosition(65)), None, "not settled");
    assert!(reading.offers.iter().all(|o| o.read_only.is_some()));
    assert!(back_up(&reading).is_none());
}

#[test]
fn a_busy_keyboard_is_asked_again_and_an_old_answer_is_no_page() {
    let mut board = Board::new();
    board.busy = 2;
    assert!(matches!(board.run(), KeyOutcome::Read(_)));
    for (busy, late) in [(3, false), (0, true)] {
        let mut board = Board::new();
        board.busy = busy;
        board.late = late;
        assert_eq!(board.run(), KeyOutcome::NotRead(ReadError::NoReply));
    }
}

#[test]
fn another_model_or_firmware_is_asked_nothing_more() {
    for (id, firmware) in [
        (2949, 0x0306),
        (2352, 0x0306),
        (FUN60_ULTRA, 0x02FF),
        (FUN60_ULTRA, 0x0500),
    ] {
        let mut board = Board::new();
        (board.id, board.firmware) = (id, firmware);
        let unknown = KeyOutcome::NotRead(ReadError::ModelNotRecognised);
        assert_eq!(board.run(), unknown);
        assert_eq!(board.asked, [INFO]);
    }
}

#[test]
fn values_that_cannot_be_are_not_shown() {
    let mut board = Board::new();
    board.profile = 4;
    assert!(matches!(
        board.run(),
        KeyOutcome::NotRead(ReadError::InvalidValue { .. })
    ));
    for wrong in [0_u16, 341, 0xFFFF] {
        let mut board = Board::new();
        board.depths[2..4].copy_from_slice(&wrong.to_le_bytes());
        assert!(matches!(
            board.run(),
            KeyOutcome::NotRead(ReadError::InvalidValue { .. })
        ));
    }
    let mut older = Board::new();
    older.keys.fill(0xFF);
    assert_eq!(older.run(), KeyOutcome::NotRead(ReadError::NoReply));
}

#[test]
fn a_profile_that_changes_meanwhile_ends_it() {
    let mut board = Board::new();
    let mut talk = read(&CABLE).unwrap();
    let mut last = Vec::new();
    while let Some(next) = talk.next() {
        if board.asked.len() == 5 {
            board.profile = 1;
        }
        last = board.respond(next.frame.unwrap().bytes(), &last);
        talk.answer(&last);
    }
    assert_eq!(talk.outcome(), KeyOutcome::NotRead(ReadError::NotReadYet));
}

#[test]
fn every_place_is_named_once() {
    let mut places: Vec<u8> = PLACES.iter().map(|p| p.0).collect();
    places.sort_unstable();
    places.dedup();
    assert_eq!(places.len(), PLACES.len());
    for unsettled in [59, 65, 71, 77, 83] {
        assert!(!places.contains(&unsettled));
    }
}

proptest! {
    #[test]
    fn any_bytes_can_be_shown(bytes in any::<[u8; 4]>()) {
        let off = decode(bytes) == KeyAction::Off;
        prop_assert_eq!(off, bytes == [0; 4]);
    }

    #[test]
    fn any_answer_is_survived(answers in proptest::collection::vec(
        proptest::collection::vec(any::<u8>(), 0..70), 0..40,
    )) {
        let mut talk = Keys::new(&CABLE);
        for answer in answers {
            if talk.next().is_none() { break; }
            talk.answer(&answer);
        }
        prop_assert!(matches!(talk.outcome(), KeyOutcome::NotRead(_)));
    }
}
