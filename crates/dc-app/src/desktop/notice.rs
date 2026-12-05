//! The words of a notification (design/mock/index.html `TOASTS`).

use dc_api::DeviceSnapshot;
use dc_api::alerts::BatteryAlert;
use dc_api::desktop::notify::Notice;
use dc_core::{Freshness, Part, Reading};
use jiff::tz::TimeZone;

use crate::view::device::display_name;
use crate::view::time::clock_time;

/// The low-battery notification of `alert`, from the same device list it was found in: the
/// device's name, its part, the level and when it was read. `None` when the device or the part's
/// current reading is no longer in the list (nothing is guessed, rule A1).
///
/// A reading the device sent by itself is "reported at"; one the app asked for is "read at"
/// (scene `alert-read`, coordinator 2026-12-05).
pub fn low_battery(
    alert: &BatteryAlert,
    devices: &[DeviceSnapshot],
    tz: &TimeZone,
) -> Option<Notice> {
    let device = devices.iter().find(|d| d.id == alert.device)?;
    let reading = device.battery.iter().find(|r| r.part == alert.part)?;
    let Reading::Value { freshness, .. } = &reading.reading else {
        return None;
    };
    let (verb, at) = match *freshness {
        Freshness::Live { received_at } => ("reported", received_at),
        Freshness::Snapshot { read_at } => ("read", read_at),
        Freshness::Stale { .. } => return None,
    };
    let name = display_name(device);
    let summary = match alert.part {
        Part::Single => format!("{name} battery is low"),
        Part::Left => format!("{name}: left earbud battery is low"),
        Part::Right => format!("{name}: right earbud battery is low"),
        Part::Case => format!("{name}: case battery is low"),
    };
    Some(Notice {
        summary,
        body: format!(
            "{}% left, {verb} at {}.",
            alert.level.get(),
            clock_time(at, tz)
        ),
    })
}

/// The notification after players were paused because earbuds came out (design/mock/index.html
/// `TOASTS` paused, pausedleft, pausedboth; approved 2026-12-05). `parts`: the earbuds that came
/// out. `None` when no earbud is named.
pub fn music_paused(device: &DeviceSnapshot, parts: &[Part]) -> Option<Notice> {
    let name = display_name(device);
    let body = match (parts.contains(&Part::Left), parts.contains(&Part::Right)) {
        (true, true) => format!("Both earbuds of {name} came out."),
        (true, false) => format!("The left earbud of {name} came out."),
        (false, true) => format!("The right earbud of {name} came out."),
        (false, false) => return None,
    };
    Some(Notice {
        summary: "Music paused".to_owned(),
        body,
    })
}

/// The one-time notice the first time closing the window leaves the app in the tray (scene
/// `background`).
pub fn still_running() -> Notice {
    Notice {
        summary: "Device Center is still running".to_owned(),
        body: "Open or quit it from the tray. Settings has a switch for this.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use dc_core::{Part, PartReading, Percent, Reading};

    use super::*;
    use crate::view::fixtures::{commute_buds, live_at, percent, read_at, studio_cans};

    fn alert(device: &DeviceSnapshot, part: Part, threshold: u8, level: u8) -> BatteryAlert {
        BatteryAlert {
            device: device.id,
            part,
            threshold,
            level: Percent::new(level).unwrap(),
        }
    }

    // derived-doc: design/mock/index.html `TOASTS` (low, lowbud) and the scenes `alert-case`,
    // `alert-read` (coordinator 2026-12-05), with the mock's names and its 14:32.
    #[test]
    fn headphones_say_the_level_and_when_the_device_reported_it() {
        let cans = studio_cans(10);
        let notice = low_battery(&alert(&cans, Part::Single, 10, 10), &[cans], &TimeZone::UTC);
        assert_eq!(
            notice,
            Some(Notice {
                summary: "Studio Cans battery is low".to_owned(),
                body: "10% left, reported at 14:32.".to_owned(),
            })
        );
    }

    #[test]
    fn an_earbud_and_the_case_are_named() {
        let mut buds = commute_buds();
        buds.battery = vec![
            PartReading {
                part: Part::Left,
                reading: Reading::Value {
                    value: percent(5, Some(false)),
                    freshness: live_at("2026-11-25T14:32:00Z"),
                },
            },
            PartReading {
                part: Part::Case,
                reading: Reading::Value {
                    value: percent(20, Some(false)),
                    freshness: live_at("2026-11-25T14:32:00Z"),
                },
            },
        ];
        let devices = [buds.clone()];
        let left = low_battery(&alert(&buds, Part::Left, 5, 5), &devices, &TimeZone::UTC).unwrap();
        assert_eq!(left.summary, "Commute Buds: left earbud battery is low");
        assert_eq!(left.body, "5% left, reported at 14:32.");
        let case =
            low_battery(&alert(&buds, Part::Case, 20, 20), &devices, &TimeZone::UTC).unwrap();
        assert_eq!(case.summary, "Commute Buds: case battery is low");
        assert_eq!(case.body, "20% left, reported at 14:32.");
        let mut right = buds.clone();
        right.battery[0].part = Part::Right;
        let r = low_battery(&alert(&right, Part::Right, 5, 5), &[right], &TimeZone::UTC).unwrap();
        assert_eq!(r.summary, "Commute Buds: right earbud battery is low");
    }

    #[test]
    fn a_reading_the_app_asked_for_says_read_at() {
        let mut cans = studio_cans(10);
        if let Reading::Value { freshness, .. } = &mut cans.battery[0].reading {
            *freshness = read_at("2026-11-25T14:31:00Z");
        }
        let notice = low_battery(&alert(&cans, Part::Single, 10, 10), &[cans], &TimeZone::UTC);
        assert_eq!(notice.unwrap().body, "10% left, read at 14:31.");
    }

    #[test]
    fn nothing_is_said_without_the_device_or_a_current_reading() {
        let cans = studio_cans(10);
        let a = alert(&cans, Part::Single, 10, 10);
        assert_eq!(low_battery(&a, &[], &TimeZone::UTC), None);
        assert_eq!(
            low_battery(
                &alert(&cans, Part::Left, 10, 10),
                std::slice::from_ref(&cans),
                &TimeZone::UTC
            ),
            None
        );
        let stale = crate::view::fixtures::lost(cans);
        assert_eq!(low_battery(&a, &[stale], &TimeZone::UTC), None);
    }

    #[test]
    fn the_background_notice_has_the_mocks_words() {
        // derived-doc: design/mock/index.html `TOASTS.background`.
        assert_eq!(still_running().summary, "Device Center is still running");
        assert_eq!(
            still_running().body,
            "Open or quit it from the tray. Settings has a switch for this."
        );
    }

    // derived-doc: design/mock/index.html `TOASTS` (paused, pausedleft, pausedboth), approved
    // 2026-12-05, with the device's own name.
    #[test]
    fn music_paused_names_the_earbuds_that_came_out() {
        let buds = commute_buds();
        let name = display_name(&buds);
        let body = |parts: &[Part]| music_paused(&buds, parts).map(|n| (n.summary, n.body));
        assert_eq!(
            body(&[Part::Right]),
            Some((
                "Music paused".to_owned(),
                format!("The right earbud of {name} came out.")
            ))
        );
        assert_eq!(
            body(&[Part::Left]).map(|b| b.1),
            Some(format!("The left earbud of {name} came out."))
        );
        assert_eq!(
            body(&[Part::Left, Part::Right]).map(|b| b.1),
            Some(format!("Both earbuds of {name} came out."))
        );
        assert_eq!(body(&[]), None);
        assert_eq!(body(&[Part::Case]), None);
    }
}
