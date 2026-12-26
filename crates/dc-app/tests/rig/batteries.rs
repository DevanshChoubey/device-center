//! The states of the Batteries mock (`STATES` of design/mock/batteries.js, approved by the owner
//! 2026-12-22) as made-up devices: the names, levels and times are that file's. "Now" is the
//! mock's 14:32 on 2026-11-25; what the system read is a minute old, and what went away left at
//! 14:29.

use dc_api::DeviceSnapshot;
use dc_api::peripherals::{
    Charge, Kind, Level, Peripheral, PeripheralBattery, Source, SystemBatteries, SystemStatus,
    SystemView,
};
use dc_app::view::batteries::{BatteriesPage, TrayOthers, batteries_page, tray_others};
use dc_app::view::time::Now;
use dc_core::{
    Battery, Brand, DeviceClass, DeviceId, Freshness, LinkState, Part, PartReading, Percent,
    ReadError, Reading, Timestamp,
};

/// A state of the mock.
pub struct State {
    /// The app's own devices.
    pub own: Vec<DeviceSnapshot>,
    /// The others.
    pub others: Vec<Peripheral>,
    /// Whether the system's list can be read.
    pub status: SystemStatus,
}

impl State {
    /// The page of this state.
    pub fn page(&self) -> BatteriesPage {
        batteries_page(&self.own, &self.others, self.status, true, &now())
    }

    /// The tray's "Other devices" in this state.
    pub fn tray(&self) -> Option<TrayOthers> {
        tray_others(&self.others, self.status, &now())
    }
}

/// `others` as the system's list, for `AppCore::use_batteries`.
pub fn system(status: SystemStatus, others: Vec<Peripheral>) -> SystemBatteries {
    let devices = others.into_iter().map(|p| (None, p)).collect();
    SystemBatteries::showing(SystemView::made_up(status, devices))
}

#[expect(clippy::expect_used, reason = "test support: a fixed time")]
pub fn at(hh_mm: &str) -> Timestamp {
    let text = format!("2026-11-25T{hh_mm}:00Z");
    let t: jiff::Timestamp = text.parse().expect("a time");
    Timestamp::from_millis(t.as_millisecond())
}

pub fn now() -> Now {
    Now {
        at: at("14:32"),
        tz: jiff::tz::TimeZone::UTC,
    }
}

#[expect(clippy::expect_used, reason = "test support: a fixed level")]
fn percent(value: u8) -> Percent {
    Percent::new(value).expect("a percentage")
}

fn own(id: u8, name: &str, model: &'static str, class: DeviceClass) -> DeviceSnapshot {
    let id = DeviceId::from_bytes([id; 16]);
    let mut d = DeviceSnapshot::not_connected(id, Some(name.to_owned()), Some(model), Some(class));
    d.link = LinkState::Connected { since: at("14:00") };
    d
}

fn live(part: Part, level: u8) -> PartReading<Battery> {
    PartReading {
        part,
        reading: Reading::Value {
            value: Battery {
                percent: percent(level),
                charging: Some(false),
            },
            freshness: Freshness::Live {
                received_at: at("14:32"),
            },
        },
    }
}

/// `cans`: Studio Cans, 72%.
pub fn cans() -> DeviceSnapshot {
    let mut d = own(1, "Studio Cans", "WH-1000XM4", DeviceClass::Headphones);
    d.brand = Some(Brand::Sony);
    d.parts = &[Part::Single];
    d.battery = vec![live(Part::Single, 72)];
    d
}

/// `buds`: Commute Buds, 64% and 61%, the case not reported.
pub fn buds() -> DeviceSnapshot {
    let mut d = own(2, "Commute Buds", "Galaxy Buds Pro", DeviceClass::Earbuds);
    d.brand = Some(Brand::Samsung);
    d.parts = &[Part::Left, Part::Right, Part::Case];
    d.battery = vec![
        live(Part::Left, 64),
        live(Part::Right, 61),
        PartReading {
            part: Part::Case,
            reading: Reading::Error(ReadError::NotReported),
        },
    ];
    d
}

/// A device of the system's list, read a minute ago.
pub fn other(id: u8, name: &str, kind: Kind, charge: Option<Charge>) -> Peripheral {
    let reading = match charge {
        Some(charge) => Reading::Value {
            value: PeripheralBattery {
                charge,
                charging: Some(false),
            },
            freshness: Freshness::Snapshot {
                read_at: at("14:31"),
            },
        },
        None => Reading::Error(ReadError::NotReported),
    };
    Peripheral {
        presence: dc_api::peripherals::Presence::Told,
        id: DeviceId::from_bytes([id; 16]),
        name: Some(name.to_owned()),
        kind,
        source: Source::System,
        link: LinkState::Connected { since: at("14:00") },
        batteries: vec![PartReading {
            part: Part::Single,
            reading,
        }],
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the devices here take a charge or none, as `mouse(pct(62))` and `keys(None)`"
)]
pub fn pct(level: u8) -> Option<Charge> {
    Some(Charge::Percent(percent(level)))
}

pub fn charging(mut p: Peripheral) -> Peripheral {
    for battery in &mut p.batteries {
        if let Reading::Value { value, .. } = &mut battery.reading {
            value.charging = Some(true);
        }
    }
    p
}

pub fn mouse(charge: Option<Charge>) -> Peripheral {
    other(10, "Desk Mouse", Kind::Mouse, charge)
}

pub fn keys(charge: Option<Charge>) -> Peripheral {
    other(11, "Desk Keyboard", Kind::Keyboard, charge)
}

fn pad() -> Peripheral {
    other(12, "Sofa Controller", Kind::GameController, pct(35))
}

/// A headset on its own USB dongle.
fn game() -> Peripheral {
    let mut p = other(13, "Game Headset", Kind::Headset, pct(90));
    p.source = Source::HeadsetDongle;
    p
}

fn pen() -> Peripheral {
    other(14, "Drawing Pen", Kind::Stylus, None)
}

/// The state `id` of the mock.
///
/// # Panics
/// When the mock has no such state.
#[expect(
    clippy::panic,
    reason = "test support: a misspelt state must stop the test"
)]
pub fn state(id: &str) -> State {
    let word = |level| Some(Charge::Level(level));
    let normal = || keys(word(Level::Normal));
    let both = || vec![cans(), buds()];
    let listed = |own, others| State {
        own,
        others,
        status: SystemStatus::Listed,
    };
    let with = |own, others, status| State {
        own,
        others,
        status,
    };
    let gone = |p: Peripheral| p.gone(at("14:29"));
    match id {
        "bat" => listed(
            both(),
            vec![mouse(pct(62)), normal(), charging(pad()), game()],
        ),
        "bat-low" => listed(
            both(),
            vec![
                mouse(pct(9)),
                keys(word(Level::Low)),
                charging(pad()),
                game(),
            ],
        ),
        "bat-coarse" => listed(
            vec![],
            vec![
                other(20, "Travel Mouse", Kind::Mouse, word(Level::Critical)),
                other(21, "Den Keyboard", Kind::Keyboard, word(Level::Low)),
                charging(mouse(word(Level::Normal))),
                keys(word(Level::High)),
                other(22, "Spare Mouse", Kind::Mouse, word(Level::Full)),
            ],
        ),
        "bat-unknown" => listed(both(), vec![pen(), keys(None)]),
        "bat-stale" => listed(
            vec![cans()],
            vec![mouse(pct(62)), gone(normal()), gone(pad()), gone(pen())],
        ),
        "bat-many" => listed(
            vec![cans()],
            vec![
                mouse(pct(62)),
                normal(),
                charging(pad()),
                game(),
                pen(),
                other(20, "Travel Mouse", Kind::Mouse, pct(12)),
                other(21, "Den Keyboard", Kind::Keyboard, word(Level::High)),
            ],
        ),
        "bat-reading" => with(both(), vec![], SystemStatus::NotReadYet),
        "bat-none" => listed(vec![], vec![]),
        "bat-partly" => with(
            both(),
            vec![mouse(pct(62)), normal()],
            SystemStatus::WithoutService,
        ),
        "bat-missing" => with(both(), vec![], SystemStatus::ServiceMissing),
        "bat-missing-none" => with(vec![], vec![], SystemStatus::ServiceMissing),
        "bat-silent" => with(
            both(),
            vec![
                mouse(pct(62)).out_of_reach(at("14:29")),
                normal().out_of_reach(at("14:29")),
            ],
            SystemStatus::NotAnswering,
        ),
        "bat-os" => with(both(), vec![], SystemStatus::NotOnThisSystem),
        other => panic!("no state {other} in the mock"),
    }
}

/// Every state of the mock, in its order.
pub const STATES: [&str; 13] = [
    "bat",
    "bat-low",
    "bat-coarse",
    "bat-unknown",
    "bat-stale",
    "bat-many",
    "bat-reading",
    "bat-none",
    "bat-partly",
    "bat-missing",
    "bat-missing-none",
    "bat-silent",
    "bat-os",
];
