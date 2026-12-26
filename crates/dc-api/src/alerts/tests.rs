use dc_core::{
    Battery, DeviceId, Freshness, LinkState, Part, PartReading, Percent, ReadError, Reading,
    Timestamp,
};

use super::*;
use crate::Silence;
use crate::peripherals::{Kind, PeripheralBattery, Source};

const BUDS: [u8; 16] = [1; 16];
const CANS: [u8; 16] = [2; 16];

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

/// A connected device whose parts read these levels.
fn device(id: [u8; 16], levels: &[(Part, Reading<Battery>)]) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(DeviceId::from_bytes(id), None, None, None);
    s.link = LinkState::Connected { since: at(0) };
    s.battery = levels
        .iter()
        .map(|(part, reading)| PartReading {
            part: *part,
            reading: reading.clone(),
        })
        .collect();
    s
}

fn level(percent: u8, charging: Option<bool>) -> Reading<Battery> {
    Reading::Value {
        value: Battery {
            percent: Percent::new(percent).unwrap(),
            charging,
        },
        freshness: Freshness::Live { received_at: at(1) },
    }
}

fn cans(percent: u8) -> Vec<DeviceSnapshot> {
    vec![device(CANS, &[(Part::Single, level(percent, None))])]
}

/// The thresholds warned about as the headphones read each level in turn.
fn warned(alerts: &mut BatteryAlerts, levels: &[u8]) -> Vec<u8> {
    levels
        .iter()
        .flat_map(|l| alerts.check(&cans(*l)))
        .map(|a| a.threshold)
        .collect()
}

#[test]
fn each_threshold_warns_once_on_the_way_down() {
    let mut alerts = BatteryAlerts::default();
    let levels = [50, 21, 20, 19, 11, 10, 9, 6, 5, 4, 1, 0];
    assert_eq!(warned(&mut alerts, &levels), [20, 10, 5]);
    let alert = alerts.check(&cans(20));
    assert_eq!(alert, []);
}

#[test]
fn the_alert_names_device_part_threshold_and_level() {
    let mut alerts = BatteryAlerts::default();
    let alert = alerts.check(&cans(19));
    let level = Percent::new(19).unwrap();
    let expected = BatteryAlert {
        device: DeviceId::from_bytes(CANS),
        part: Part::Single,
        threshold: 20,
        level,
    };
    assert_eq!(alert, [expected]);
}

#[test]
fn a_level_that_wavers_around_a_threshold_warns_once() {
    let mut alerts = BatteryAlerts::default();
    assert_eq!(warned(&mut alerts, &[21, 20, 21, 20, 22, 19, 21]), [20]);
}

#[test]
fn a_first_reading_below_several_thresholds_warns_once_for_the_lowest() {
    let mut alerts = BatteryAlerts::default();
    assert_eq!(warned(&mut alerts, &[8, 9, 7]), [10]);
    assert_eq!(warned(&mut alerts, &[5]), [5]);
}

#[test]
fn a_threshold_is_armed_again_only_after_a_charge() {
    let mut alerts = BatteryAlerts::default();
    assert_eq!(warned(&mut alerts, &[19]), [20]);
    // Charging, then unplugged below the threshold: nothing yet.
    let charging = vec![device(CANS, &[(Part::Single, level(19, Some(true)))])];
    assert_eq!(alerts.check(&charging), []);
    assert_eq!(warned(&mut alerts, &[19, 18]), Vec::<u8>::new());
    // Above it again, then down: it warns again.
    assert_eq!(warned(&mut alerts, &[24, 20]), [20]);
}

#[test]
fn a_rise_of_ten_points_counts_as_a_charge_on_a_device_that_does_not_say() {
    let mut alerts = BatteryAlerts::default();
    assert_eq!(warned(&mut alerts, &[18]), [20]);
    // Batteries recover a little at rest; that is no charge.
    assert_eq!(warned(&mut alerts, &[22, 20]), Vec::<u8>::new());
    assert_eq!(warned(&mut alerts, &[28, 20]), [20]);
}

#[test]
fn a_part_that_is_charging_does_not_warn() {
    let mut alerts = BatteryAlerts::default();
    let charging = vec![device(CANS, &[(Part::Single, level(15, Some(true)))])];
    assert_eq!(alerts.check(&charging), []);
}

#[test]
fn only_a_current_reading_warns() {
    let mut alerts = BatteryAlerts::default();
    let stale = Reading::Value {
        value: Battery {
            percent: Percent::new(4).unwrap(),
            charging: None,
        },
        freshness: Freshness::Stale { since: at(5) },
    };
    let unknown = Reading::Error(ReadError::NotReadYet);
    let unsupported = Reading::Unsupported {
        reason: "no battery".to_owned(),
    };
    for reading in [stale, unknown, unsupported] {
        let devices = vec![device(CANS, &[(Part::Single, reading)])];
        assert_eq!(alerts.check(&devices), [], "{devices:?}");
    }
    // A link that is down, or silent, shows nothing current either.
    let mut down = device(CANS, &[(Part::Single, level(4, None))]);
    down.link = LinkState::Reconnecting { lost_at: at(5) };
    let mut silent = device(CANS, &[(Part::Single, level(4, None))]);
    silent.silence = Silence::Silent { last_frame: at(5) };
    for devices in [vec![down], vec![silent]] {
        assert_eq!(alerts.check(&devices), [], "{devices:?}");
    }
    // None of that used a threshold up.
    assert_eq!(warned(&mut alerts, &[4]), [5]);
}

#[test]
fn a_reconnect_does_not_warn_again() {
    let mut alerts = BatteryAlerts::default();
    assert_eq!(warned(&mut alerts, &[15]), [20]);
    let mut gone = device(CANS, &[(Part::Single, level(15, None))]);
    gone.link = LinkState::NotConnected {
        last_seen: Some(at(9)),
    };
    assert_eq!(alerts.check(&[gone]), []);
    assert_eq!(warned(&mut alerts, &[14]), Vec::<u8>::new());
}

#[test]
fn each_part_and_each_device_warns_for_itself() {
    let mut alerts = BatteryAlerts::default();
    let buds = |l, r, case| {
        device(
            BUDS,
            &[
                (Part::Left, level(l, None)),
                (Part::Right, level(r, None)),
                (Part::Case, level(case, None)),
            ],
        )
    };
    let warned =
        |alerts: &mut BatteryAlerts, devices: &[DeviceSnapshot]| -> Vec<(DeviceId, Part, u8)> {
            let found = alerts.check(devices);
            found
                .iter()
                .map(|a| (a.device, a.part, a.threshold))
                .collect()
        };
    let first = [buds(19, 60, 9), cans(30).remove(0)];
    assert_eq!(
        warned(&mut alerts, &first),
        [
            (DeviceId::from_bytes(BUDS), Part::Left, 20),
            (DeviceId::from_bytes(BUDS), Part::Case, 10)
        ]
    );
    let second = [buds(19, 18, 9), cans(20).remove(0)];
    assert_eq!(
        warned(&mut alerts, &second),
        [
            (DeviceId::from_bytes(BUDS), Part::Right, 20),
            (DeviceId::from_bytes(CANS), Part::Single, 20)
        ]
    );
}

#[test]
fn a_device_that_is_no_longer_listed_is_forgotten() {
    let mut alerts = BatteryAlerts::default();
    assert_eq!(warned(&mut alerts, &[15]), [20]);
    assert_eq!(alerts.check(&[]), []);
    // Paired again: a new device as far as warnings go.
    assert_eq!(warned(&mut alerts, &[15]), [20]);
}

/// A connected mouse whose battery says this.
fn mouse(reading: Reading<PeripheralBattery>) -> Vec<Peripheral> {
    vec![Peripheral {
        presence: crate::peripherals::Presence::Told,
        id: DeviceId::from_bytes([3; 16]),
        name: None,
        kind: Kind::Mouse,
        source: Source::System,
        link: LinkState::Connected { since: at(0) },
        batteries: vec![PartReading {
            part: Part::Single,
            reading,
        }],
    }]
}

fn says(charge: Charge, charging: Option<bool>) -> Vec<Peripheral> {
    mouse(Reading::Value {
        value: PeripheralBattery { charge, charging },
        freshness: Freshness::Snapshot { read_at: at(1) },
    })
}

fn lows(alerts: &mut BatteryAlerts, seen: &[Vec<Peripheral>]) -> Vec<Low> {
    seen.iter()
        .flat_map(|p| alerts.check_peripherals(p))
        .map(|a| a.low)
        .collect()
}

#[test]
fn a_peripheral_percentage_warns_by_the_same_thresholds() {
    let mut alerts = BatteryAlerts::default();
    let percent = |n| Percent::new(n).unwrap();
    let seen = [50, 20, 19, 10, 4].map(|n| says(Charge::Percent(percent(n)), None));
    let low = |threshold, level| Low::Percent {
        threshold,
        level: percent(level),
    };
    assert_eq!(
        lows(&mut alerts, &seen),
        [low(20, 20), low(10, 10), low(5, 4)]
    );
    // Our own devices' list does not make it forget.
    assert_eq!(alerts.check(&cans(50)), []);
    assert_eq!(lows(&mut alerts, &seen[4..]), []);
}

// The base of some headsets says the last level while the headset is off (`docs/headset-id-audit.md`, "Astro").
#[test]
fn a_headset_that_may_be_off_warns_only_once_its_level_went_down() {
    let mut alerts = BatteryAlerts::default();
    let at_level = |n, presence| {
        let mut all = says(Charge::Percent(Percent::new(n).unwrap()), None);
        all[0].presence = presence;
        all
    };
    let old = at_level(8, Presence::MayBeOff);
    assert_eq!(lows(&mut alerts, &[old.clone(), old]), []);
    let used = at_level(7, Presence::MayBeOffButUsed);
    assert_eq!(lows(&mut alerts, &[used]).len(), 1);
}

#[test]
fn a_coarse_level_warns_only_when_it_says_low() {
    use Level::{Critical, Full, High, Low as LowWord, Normal};
    let words = |levels: &[Level]| {
        let mut alerts = BatteryAlerts::default();
        let seen: Vec<_> = levels
            .iter()
            .map(|l| says(Charge::Level(*l), None))
            .collect();
        lows(&mut alerts, &seen)
    };
    assert_eq!(words(&[Full, High, Normal]), []);
    assert_eq!(
        words(&[Normal, LowWord, LowWord, Critical, Critical, LowWord]),
        [Low::Level(LowWord), Low::Level(Critical)]
    );
    // It recovers a little at rest: no charge. High or full is one (a new battery).
    assert_eq!(words(&[LowWord, Normal, LowWord]), [Low::Level(LowWord)]);
    assert_eq!(words(&[LowWord, Full, Normal, LowWord]).len(), 2);
}

#[test]
fn a_coarse_level_does_not_warn_while_charging_and_does_after() {
    let mut alerts = BatteryAlerts::default();
    let low = |charging| says(Charge::Level(Level::Low), Some(charging));
    let normal = says(Charge::Level(Level::Normal), Some(true));
    let seen = [low(true), low(false), low(true), normal, low(false)];
    assert_eq!(
        lows(&mut alerts, &seen),
        [Low::Level(Level::Low), Low::Level(Level::Low)]
    );
}

#[test]
fn an_old_or_unknown_peripheral_level_does_not_warn() {
    let mut alerts = BatteryAlerts::default();
    let gone = vec![says(Charge::Level(Level::Low), None).remove(0).gone(at(5))];
    let unknown = mouse(Reading::Error(ReadError::NotReported));
    assert_eq!(lows(&mut alerts, &[gone, unknown]), []);
}
