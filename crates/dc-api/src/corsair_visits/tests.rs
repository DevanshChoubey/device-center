use std::collections::{BTreeMap, VecDeque};

use dc_protocol::corsair_visit::Change;

use super::*;

const NOW: i64 = 1_797_900_000_000;
const DAY: i64 = 24 * 60 * 60 * 1000;

/// A made-up mouse on a cable that can be pulled.
struct Mouse {
    values: BTreeMap<u8, u32>,
    waiting: VecDeque<Vec<u8>>,
    log: Vec<String>,
    /// The cable is pulled before this report.
    pulled_at: usize,
    folder: PathBuf,
}

impl Mouse {
    fn new(folder: &Path) -> Self {
        Self {
            values: [(3, 1), (2, 1000), (0x4F, 1)].into(),
            // From before: it must not be taken for an answer.
            waiting: [vec![0, 0, 2, 0, 2, 0, 0, 0]].into(),
            log: Vec::new(),
            pulled_at: usize::MAX,
            folder: folder.to_owned(),
        }
    }
}

impl Wire for Mouse {
    type Error = &'static str;

    fn send(&mut self, frame: &Frame) -> Result<(), Self::Error> {
        if self.log.len() >= self.pulled_at {
            return Err("pulled");
        }
        assert!(self.waiting.is_empty(), "an old answer waits");
        let bytes = frame.bytes();
        let (sets, number) = (bytes[2] == 1, bytes[3]);
        let value = u32::from(u16::from_le_bytes([bytes[5], bytes[6]]));
        self.log.push(format!("{} {number:02x} {value}", bytes[2]));
        if sets && number == 3 && value == 2 {
            assert!(load(&self.folder).is_ok_and(|n| n.len() == 1), "no note");
        }
        let mut answer = vec![0, 0, bytes[2], 0];
        if sets {
            self.values.insert(number, value);
        }
        answer.extend(self.values[&number].to_le_bytes());
        self.waiting.extend([vec![9; 8], answer]);
        Ok(())
    }

    fn next(&mut self, _limit: Duration) -> Result<Option<Vec<u8>>, Self::Error> {
        Ok(self.waiting.pop_front())
    }
}

fn change(mouse: &mut Mouse, notes: &Notes, serial: Option<&str>, visit: Visit) -> End {
    let with = With {
        device: Device::Ironclaw,
        serial,
        notes,
        now: Timestamp::from_millis(NOW),
        stop: &AtomicBool::new(false),
    };
    run(visit, mouse, with)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .end
}

fn dimmer() -> Visit {
    Visit::new(Device::Ironclaw, Change::Brightness(60)).unwrap()
}

fn owed(notes: &Notes, serial: Option<&str>, days: i64) -> bool {
    let now = Timestamp::from_millis(NOW.saturating_add(days.saturating_mul(DAY)));
    notes.owes(Device::Ironclaw, serial, now).unwrap()
}

#[test]
fn the_note_is_there_during_the_visit_and_gone_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let notes = Notes::within(dir.path());
    let mut mouse = Mouse::new(dir.path());
    assert_eq!(
        change(&mut mouse, &notes, Some("A"), dimmer()),
        End::Confirmed
    );
    assert_eq!((mouse.values[&2], mouse.values[&3]), (600, 1));
    assert!(!owed(&notes, Some("A"), 0));
    assert_eq!(
        read(&mut mouse, Device::Ironclaw, Property::Brightness),
        Ok(Some(600))
    );
}

#[test]
fn a_cable_that_is_pulled_leaves_a_note_for_that_mouse_alone() {
    let dir = tempfile::tempdir().unwrap();
    let notes = Notes::within(dir.path());
    let mut mouse = Mouse::new(dir.path());
    // Four questions, then the special mode.
    mouse.pulled_at = 5;
    assert_eq!(change(&mut mouse, &notes, Some("A"), dimmer()), End::Owed);
    assert_eq!(mouse.values[&3], 2);
    assert!(owed(&notes, Some("A"), 0));
    assert!(!owed(&notes, Some("B"), 0), "another one of the same model");
    assert!(!owed(&notes, None, 0), "one without a number");
    let other = notes.owes(Device::VirtuosoXt, Some("A"), Timestamp::from_millis(NOW));
    assert_eq!(other, Ok(false));
    // The mark says nothing by itself, and is another one in each note.
    let text = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
    let first = load(dir.path()).unwrap();
    assert!(!text.contains("\"A\""), "{text}");
    // A change on the other one leaves the note of the first.
    let mut other = Mouse::new(dir.path());
    let visit = Visit::way_back(Device::Ironclaw);
    assert_eq!(change(&mut other, &notes, Some("B"), visit), End::Back);
    assert!(owed(&notes, Some("A"), 0));
    // Plugged in again, its battery kept it in that mode.
    (mouse.pulled_at, _) = (usize::MAX, mouse.log.drain(..));
    let visit = Visit::way_back(Device::Ironclaw);
    assert_eq!(change(&mut mouse, &notes, Some("A"), visit), End::Back);
    assert_eq!(
        mouse.log,
        ["2 03 0", "2 03 0", "1 03 1", "2 03 0", "2 03 0"]
    );
    assert!(!owed(&notes, Some("A"), 0));
    let held = notes.hold().unwrap_or_else(|e| panic!("{e:?}"));
    let now = Timestamp::from_millis(NOW);
    assert_eq!(held.write(Device::Ironclaw, Some("A"), now), Ok(()));
    let again = load(dir.path()).unwrap();
    assert_ne!(
        (again[0].mark, again[0].random),
        (first[0].mark, first[0].random)
    );
}

#[test]
fn a_note_lives_for_thirty_days() {
    let dir = tempfile::tempdir().unwrap();
    let notes = Notes::within(dir.path());
    let now = Timestamp::from_millis(NOW);
    let write = |serial| {
        notes
            .hold()
            .ok()
            .unwrap()
            .write(Device::Ironclaw, serial, now)
    };
    assert_eq!(write(Some("A")), Ok(()));
    assert!(owed(&notes, Some("A"), 30));
    assert!(!owed(&notes, Some("A"), 31));
    // A clock that was set back does not make it old.
    assert!(owed(&notes, Some("A"), -400));
}

#[test]
fn without_a_place_for_the_note_nothing_is_sent() {
    let dir = tempfile::tempdir().unwrap();
    let mut mouse = Mouse::new(dir.path());
    let stop = AtomicBool::new(false);
    let mut fails = |notes: &Notes| {
        let with = With {
            device: Device::Ironclaw,
            serial: None,
            notes,
            now: Timestamp::from_millis(NOW),
            stop: &stop,
        };
        run(dimmer(), &mut mouse, with).map(|e| e.end)
    };
    assert_eq!(fails(&Notes::default()), Err(NotNow::NoPlace));
    let notes = Notes::within(dir.path());
    let other = notes.hold();
    assert_eq!(fails(&notes), Err(NotNow::Busy));
    drop(other);
    // A file nobody can read may hold a note: it is left as it is.
    std::fs::write(dir.path().join(FILE), "?").unwrap();
    assert_eq!(fails(&notes), Ok(End::NoNote));
    let now = Timestamp::from_millis(NOW);
    assert_eq!(
        notes.owes(Device::Ironclaw, None, now),
        Err(NotNow::NoPlace)
    );
    assert!(
        mouse.log.iter().all(|l| l.starts_with('2')),
        "{:?}",
        mouse.log
    );
    assert_eq!(std::fs::read_to_string(dir.path().join(FILE)).unwrap(), "?");
}

#[test]
fn when_the_app_closes_the_way_back_comes_first() {
    let dir = tempfile::tempdir().unwrap();
    let notes = Notes::within(dir.path());
    let mut mouse = Mouse::new(dir.path());
    mouse.values.insert(3, 2);
    let visit = Visit::way_back(Device::Ironclaw);
    let with = With {
        device: Device::Ironclaw,
        serial: None,
        notes: &notes,
        now: Timestamp::from_millis(NOW),
        stop: &AtomicBool::new(true),
    };
    assert_eq!(run(visit, &mut mouse, with).map(|e| e.end), Ok(End::Back));
    assert_eq!(mouse.values[&3], 1);
    // A change is not begun any more.
    mouse.log.clear();
    assert_eq!(
        run(dimmer(), &mut mouse, with).map(|e| e.end),
        Ok(End::NoAnswer)
    );
    assert_eq!(mouse.log, [""; 0]);
}
