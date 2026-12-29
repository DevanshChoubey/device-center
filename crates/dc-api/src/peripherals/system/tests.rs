#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test helpers outside #[test] functions: a wrong recording or script must stop the test"
)]

use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{Receiver, Sender, channel};

use dc_core::peripheral::{Charge, Kind, PeripheralBattery};
use dc_core::{Freshness, Percent};
use dc_desktop::power::{Identity, Supply};

use super::*;

const KEY: [u8; 32] = [7; 32];
const BUDS: &str = "02:00:00:00:00:01";

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

fn supply(name: &str, serial: &str, percent: u8, read_at: i64) -> Supply {
    Supply {
        identity: Identity::new(serial, "entry"),
        name: Some(name.to_owned()),
        kind: Kind::Mouse,
        battery: Reading::Value {
            value: PeripheralBattery {
                charge: Charge::Percent(Percent::new(percent).unwrap()),
                charging: None,
            },
            freshness: Freshness::Snapshot {
                read_at: at(read_at),
            },
        },
        may_be_off: false,
    }
}

#[expect(clippy::unnecessary_wraps, reason = "what a read answers")]
fn listed(supplies: Vec<Supply>) -> Result<Listed, DesktopError> {
    Ok(Listed {
        via: Via::Service,
        supplies,
    })
}

fn view(supplies: Vec<Supply>) -> SystemView {
    SystemView::new(SystemStatus::NotReadYet).after(listed(supplies), &KEY, at(1_000))
}

/// What is shown after one more read, for the tests of the controllers.
pub(in crate::peripherals) fn after(
    before: Option<&SystemView>,
    read: Result<Listed, DesktopError>,
    now: Timestamp,
) -> SystemView {
    let first = SystemView::new(SystemStatus::NotReadYet);
    before.unwrap_or(&first).after(read, &KEY, now)
}

fn own(address: [u8; 6], model: Option<&'static str>) -> DeviceSnapshot {
    let id = crate::device_id::device_id(&KEY, BtAddr(address));
    DeviceSnapshot::not_connected(id, Some("Studio Buds".to_owned()), model, None)
}

#[test]
fn a_device_our_session_shows_is_not_listed_again() {
    let view = view(vec![
        supply("Studio Buds", BUDS, 80, 900),
        supply("Desk Mouse", "aa-01", 62, 900),
    ]);
    let names =
        |others: Vec<Peripheral>| -> Vec<_> { others.into_iter().map(|p| p.name).collect() };
    let mouse = Some("Desk Mouse".to_owned());
    let buds = own([2, 0, 0, 0, 0, 1], Some("Galaxy Buds2 Pro"));
    let (ours, others) = view.beside(std::slice::from_ref(&buds));
    assert_eq!((ours.len(), names(others)), (1, vec![mouse.clone()]));
    // Another device of ours takes nothing away.
    let other = own([2, 0, 0, 0, 0, 2], Some("Galaxy Buds2 Pro"));
    let (ours, others) = view.beside(&[other]);
    assert_eq!(
        (ours.len(), names(others)),
        (1, vec![mouse.clone(), Some("Studio Buds".to_owned())])
    );
}

// A paired mouse is in our list as "not recognised", with no level; the system knows it.
#[test]
fn a_paired_device_we_do_not_recognise_is_shown_as_the_system_has_it() {
    let mouse = own([2, 0, 0, 0, 0, 1], None);
    let (ours, others) =
        view(vec![supply("Desk Mouse", BUDS, 62, 900)]).beside(std::slice::from_ref(&mouse));
    assert_eq!((ours.len(), others.len()), (0, 1));
    let (ours, others) = view(Vec::new()).beside(&[mouse]);
    assert_eq!((ours.len(), others.len()), (1, 0));
}

// Without the app: the level the system reports, on our device, and no value for the parts.
#[test]
fn an_unread_device_of_ours_has_the_level_the_system_reports() {
    let mut buds = own([2, 0, 0, 0, 0, 1], Some("Galaxy Buds2 Pro"));
    buds.parts = &[Part::Left, Part::Right];
    buds.link = LinkState::Connected { since: at(1) };
    let known = view(vec![supply("Studio Buds", BUDS, 80, 900)]);
    let (ours, others) = known.beside_unread(std::slice::from_ref(&buds));
    assert_eq!((ours.len(), others.len()), (1, 0));
    let parts = crate::json::battery_readings(&ours[0]);
    let shown: Vec<_> = parts
        .iter()
        .map(|(part, r)| {
            (
                *part,
                r.value().map(|b| b.percent.get()),
                crate::json::needs_app(&buds, r),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (Part::Left, None, true),
            (Part::Right, None, true),
            (Part::Single, Some(80), false),
        ]
    );
    let text = crate::json::batteries_without_app(&ours, &others, None);
    assert_eq!(
        text.matches(r#""error":"app-not-running""#).count(),
        2,
        "{text}"
    );
    // Gone from the system's list: its old level is not shown.
    let gone = known.after(listed(Vec::new()), &KEY, at(5_000));
    assert_eq!(gone.beside_unread(&[buds]).0[0].battery, []);
}

// Rule A2.
#[test]
fn a_device_that_left_stays_not_connected_with_its_value_stale() {
    let before = view(vec![supply("Desk Mouse", "aa-01", 62, 900)]);
    let gone = before.after(listed(Vec::new()), &KEY, at(5_000));
    let later = gone.after(listed(Vec::new()), &KEY, at(9_000));
    assert_eq!(gone, later, "it left once");
    let (_, others) = later.beside(&[]);
    assert_eq!(
        others[0].link,
        LinkState::NotConnected {
            last_seen: Some(at(5_000))
        }
    );
    assert!(!others[0].has_current_value());
    assert!(others[0].batteries[0].reading.value().is_some());
    // Back again: the same device, connected since now.
    let back = later.after(
        listed(vec![supply("Desk Mouse", "aa-01", 60, 11_000)]),
        &KEY,
        at(12_000),
    );
    let (_, others) = back.beside(&[]);
    assert_eq!(others.len(), 1);
    assert_eq!(others[0].link, LinkState::Connected { since: at(12_000) });
    assert!(others[0].has_current_value());
}

#[test]
fn a_service_that_does_not_answer_leaves_nothing_current_and_is_told_from_a_missing_one() {
    let before = view(vec![supply("Desk Mouse", "aa-01", 62, 900)]);
    let refused = Err(DesktopError::Refused("no answer".to_owned()));
    let after = before.after(refused, &KEY, at(5_000));
    assert_eq!(after.status(), SystemStatus::NotAnswering);
    let mouse = after.beside(&[]).1.remove(0);
    assert!(!mouse.has_current_value());
    // It may still be there, so it is not called "not connected".
    assert_eq!(mouse.link, LinkState::Lost { at: at(5_000) });
    // The list is back without it: it left.
    let back = after.after(listed(Vec::new()), &KEY, at(8_000));
    let not_connected = LinkState::NotConnected {
        last_seen: Some(at(8_000)),
    };
    assert_eq!(back.beside(&[]).1[0].link, not_connected);
    let missing = before.after(Err(DesktopError::NoService), &KEY, at(5_000));
    assert_eq!(missing.status(), SystemStatus::ServiceMissing);
    assert_ne!(after.status().message(), missing.status().message());
}

#[test]
fn reading_the_same_again_is_no_change_but_growing_old_is() {
    let before = view(vec![supply("Desk Mouse", "aa-01", 62, 900)]);
    let again = |s: Supply| before.after(listed(vec![s]), &KEY, at(40_000));
    assert!(again(supply("Desk Mouse", "aa-01", 62, 30_900)).shows_the_same(&before));
    assert!(!again(supply("Desk Mouse", "aa-01", 61, 30_900)).shows_the_same(&before));
    let mut old = supply("Desk Mouse", "aa-01", 62, 900);
    old.battery = old.battery.make_stale(at(900));
    assert!(!again(old).shows_the_same(&before));
}

#[test]
fn nothing_printed_for_debugging_names_a_device() {
    let view = view(vec![supply("Desk Mouse", BUDS, 62, 900)]);
    let text = format!("{view:?} {:?}", supply("Desk Mouse", BUDS, 62, 900));
    assert!(
        !text.contains("Desk Mouse") && !text.contains("02:00"),
        "{text}"
    );
}

/// A list that answers what the test sends it, and says when it is dropped.
struct Scripted {
    answers: Receiver<Result<Listed, DesktopError>>,
    watched: Sender<Changed>,
    _dropped: Sender<Changed>,
}

impl Supplies for Scripted {
    fn read(&mut self, _now: Timestamp) -> Result<Listed, DesktopError> {
        self.answers.recv().unwrap_or(Err(DesktopError::NoService))
    }
    fn watch(&mut self, changed: Changed) {
        let _ = self.watched.send(changed);
    }
    fn look_again(&self) -> Duration {
        Duration::from_hours(1)
    }
}

#[test]
fn a_change_is_read_and_told_and_dropping_ends_the_thread() {
    let (answer, answers) = channel();
    let (watched, watching) = channel();
    let (dropped, ended) = channel();
    let (told, repaints) = channel();
    let count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&count);
    let batteries = SystemBatteries::follow(
        Some(Box::new(Scripted {
            answers,
            watched,
            _dropped: dropped,
        })),
        || Some(KEY),
        Clock::fixed(at(1_000)),
        Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
            let _ = told.send(());
        }),
    );
    assert_eq!(batteries.view().status(), SystemStatus::NotReadYet);
    let limit = Duration::from_secs(20);
    let changed = watching.recv_timeout(limit).unwrap();
    let mouse = |percent| listed(vec![supply("Desk Mouse", "aa-01", percent, 900)]);
    answer.send(mouse(62)).unwrap();
    repaints.recv_timeout(limit).unwrap();
    assert_eq!(batteries.view().status(), SystemStatus::Listed);
    // The same again is not told; the next change is.
    changed.notify();
    answer.send(mouse(62)).unwrap();
    changed.notify();
    answer.send(mouse(61)).unwrap();
    // The two may be read as one look and a second one an hour later: say so again.
    while repaints.recv_timeout(Duration::from_millis(500)).is_err() {
        assert!(changed.notify());
    }
    assert_eq!(count.load(Ordering::SeqCst), 2);
    drop(batteries);
    drop(answer);
    // The thread ended and let go of the system: its `_dropped` sender is gone.
    assert!(
        ended
            .recv_timeout(limit)
            .is_err_and(|e| { e == std::sync::mpsc::RecvTimeoutError::Disconnected })
    );
}

#[test]
fn where_it_is_not_available_the_view_says_so() {
    let none = SystemBatteries::none();
    let status = none.view().status();
    assert_eq!(status, SystemStatus::NotOnThisSystem);
    assert!(status.message().unwrap().contains("only on Linux"));
}

// A headset with a dongle that this app reads is also in the system's list: it is shown once, as ours.
// derived-doc: docs/headset-id-audit.md, "When Linux already has the level", for the entry's name.
#[test]
fn a_headset_dongle_is_listed_once() {
    use crate::headsets::{Headsets, beside};
    let dongle = |serial: &str, name: Option<&str>, entry: &str| Supply {
        identity: Identity::new(serial, entry),
        name: name.map(str::to_owned),
        kind: Kind::Headset,
        ..supply("", "", 64, 900)
    };
    let mouse = || supply("Desk Mouse", "aa-01", 62, 900);
    let headsets = |entry: &str| {
        let recording = format!("dongle 1038 227e\nentry {entry}\nsystem Discharging 64\n");
        let clock = Clock::fixed(at(1_000));
        let service = Headsets::replay(&recording, KEY, clock, Arc::new(|| {})).unwrap();
        service.listed().wait().unwrap();
        service.snapshots()
    };
    let names = |view: &SystemView, entry: &str| -> Vec<_> {
        let (_, others) = view.beside(&[]);
        beside(&headsets(entry), others)
            .into_iter()
            .map(|p| (p.name.unwrap(), p.source))
            .collect()
    };
    let once = [
        ("Desk Mouse".to_owned(), Source::System),
        (
            "SteelSeries Arctis Nova 7 Gen 2".to_owned(),
            Source::HeadsetDongle,
        ),
    ];
    let kernel = "steelseries_headset_battery_0";
    let model = Some("Arctis Nova 7");
    // By the entry's name, and by its serial number.
    let seen = view(vec![mouse(), dongle("", model, kernel)]);
    assert_eq!(names(&seen, kernel), once);
    let seen = view(vec![mouse(), dongle("4087-00", model, kernel)]);
    assert_eq!(names(&seen, &format!("{kernel} 4087-00")), once);
    // It left the system's list, where it stays as not connected.
    let left = seen.after(listed(vec![mouse()]), &KEY, at(2_000));
    assert_eq!(names(&left, &format!("{kernel} 4087-00")), once);
    // Another dongle's entry is not ours to take away.
    let other = view(vec![
        mouse(),
        dongle("", model, "steelseries_headset_battery_1"),
    ]);
    assert_eq!(names(&other, kernel).len(), 3);
}
