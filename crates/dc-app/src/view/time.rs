//! Clock times and "N min ago" copy.

use dc_core::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;

/// The moment a screen is drawn for and the zone it shows times in. Passed in, never read from
/// the system here (rule C6), so a test fixes both.
#[derive(Debug, Clone)]
pub struct Now {
    /// The current time.
    pub at: Timestamp,
    /// The zone times are shown in.
    pub tz: TimeZone,
}

/// Month abbreviations, in English like the rest of the copy.
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// What shows when a timestamp is outside what the calendar can hold.
const UNKNOWN_TIME: &str = "an unknown time";

fn civil(at: Timestamp, tz: &TimeZone) -> Option<DateTime> {
    let instant = jiff::Timestamp::from_millisecond(at.as_millis()).ok()?;
    Some(tz.to_datetime(instant))
}

fn hh_mm(at: DateTime) -> String {
    format!("{:02}:{:02}", at.hour(), at.minute())
}

/// The day of `at` in `tz`, as a file's name has it: `2026-12-23`.
pub fn day(at: Timestamp, tz: &TimeZone) -> String {
    civil(at, tz).map_or_else(|| "undated".to_owned(), |c| c.date().to_string())
}

/// The time of day in `tz`, as "14:29".
pub fn clock_time(at: Timestamp, tz: &TimeZone) -> String {
    civil(at, tz).map_or_else(|| UNKNOWN_TIME.to_owned(), hh_mm)
}

/// A time with the day when it is not today: "14:29", "yesterday, 19:05" or "2 Nov, 19:05"
/// (G10). A time in another year names the year ("2 Nov 2025, 19:05").
pub fn day_time(then: Timestamp, now: &Now) -> String {
    let (Some(t), Some(n)) = (civil(then, &now.tz), civil(now.at, &now.tz)) else {
        return clock_time(then, &now.tz);
    };
    if t.date() == n.date() {
        return hh_mm(t);
    }
    if t.date().tomorrow().ok() == Some(n.date()) {
        return format!("yesterday, {}", hh_mm(t));
    }
    let month = usize::try_from(t.month().saturating_sub(1))
        .ok()
        .and_then(|i| MONTHS.get(i))
        .copied()
        .unwrap_or("?");
    if t.year() == n.year() {
        format!("{} {month}, {}", t.day(), hh_mm(t))
    } else {
        format!("{} {month} {}, {}", t.day(), t.year(), hh_mm(t))
    }
}

/// [`day_time`] for a sentence that reads "at 14:29" for today: "at 14:29", "yesterday, 19:05",
/// "2 Nov, 19:05" (G10).
pub fn at_phrase(then: Timestamp, now: &Now) -> String {
    let same_day = match (civil(then, &now.tz), civil(now.at, &now.tz)) {
        (Some(t), Some(n)) => t.date() == n.date(),
        (None, _) | (_, None) => true,
    };
    let when = day_time(then, now);
    if same_day { format!("at {when}") } else { when }
}

/// How long ago `then` was: "just now" under a minute, "N min ago" under an hour, then the G10
/// forms ([`at_phrase`]). A time ahead of the clock reads "just now".
pub fn ago(then: Timestamp, now: &Now) -> String {
    let secs = now.at.as_millis().saturating_sub(then.as_millis()) / 1000;
    let mins = secs / 60;
    if mins < 1 {
        "just now".to_owned()
    } else if mins < 60 {
        format!("{mins} min ago")
    } else {
        at_phrase(then, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::fixtures::{at, now};

    // derived-doc: design/mock/index.html:542, commit 2428585 ("14:29" is a 24-hour clock time).
    #[test]
    fn clock_time_is_24_hour() {
        assert_eq!(
            clock_time(at("2026-11-25T14:29:00Z"), &TimeZone::UTC),
            "14:29"
        );
        assert_eq!(
            clock_time(at("2026-11-25T07:05:59Z"), &TimeZone::UTC),
            "07:05"
        );
    }

    // derived-doc: design/mock/index.html:540, commit 2428585 ("2 min ago"); under a minute and
    // the hour-or-more forms are G10 of docs/m2-mock-gaps.md (interim, not in the mock).
    #[test]
    fn ago_copy() {
        let n = now();
        let before = |secs: i64| Timestamp::from_millis(n.at.as_millis() - secs * 1000);
        assert_eq!(ago(before(0), &n), "just now");
        assert_eq!(ago(before(59), &n), "just now");
        assert_eq!(ago(before(60), &n), "1 min ago");
        assert_eq!(ago(before(120), &n), "2 min ago");
        assert_eq!(ago(before(59 * 60 + 59), &n), "59 min ago");
        assert_eq!(ago(before(61 * 60), &n), "at 13:31");
    }

    // A time ahead of the clock (clock skew) is not "in the future": it reads as just now.
    #[test]
    fn ago_of_a_future_time_is_just_now() {
        let n = now();
        let later = Timestamp::from_millis(n.at.as_millis() + 5_000);
        assert_eq!(ago(later, &n), "just now");
    }

    // derived-doc: design/mock/index.html:468, commit 2428585 ("yesterday, 19:05"); "2 Nov, 19:05" is G10.
    #[test]
    fn older_times_name_the_day() {
        let n = now();
        assert_eq!(
            ago(at("2026-11-24T19:05:00Z"), &n),
            "yesterday, 19:05",
            "yesterday"
        );
        assert_eq!(ago(at("2026-11-02T19:05:00Z"), &n), "2 Nov, 19:05");
        assert_eq!(
            ago(at("2025-11-02T19:05:00Z"), &n),
            "2 Nov 2025, 19:05",
            "another year is named"
        );
        assert_eq!(day_time(at("2026-11-25T08:00:00Z"), &n), "08:00");
        assert_eq!(at_phrase(at("2026-11-25T08:00:00Z"), &n), "at 08:00");
    }

    // Days are the viewer's days: 23:30 UTC on the 24th is 00:30 on the 25th at UTC+1.
    #[test]
    fn days_follow_the_zone() {
        // A fixed UTC+1 (Berlin in November), so no system zone database is needed.
        let tz = TimeZone::fixed(jiff::tz::offset(1));
        let n = Now {
            at: at("2026-11-25T14:32:00Z"),
            tz,
        };
        assert_eq!(ago(at("2026-11-24T23:30:00Z"), &n), "at 00:30");
        assert_eq!(ago(at("2026-11-24T22:30:00Z"), &n), "yesterday, 23:30");
        assert_eq!(ago(at("2026-11-25T08:00:00Z"), &n), "at 09:00");
    }
}
