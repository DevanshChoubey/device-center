//! What `dc` prints: every value with its freshness, or a dash and the reason it has none
//! (rules A1, A2). Times are local wall-clock `HH:MM:SS`.

use dc_api::{DeviceSnapshot, EqPreset, Equalizer, ListeningMode, NcAsmSetting};
use dc_core::{
    Battery, Freshness, LinkState, Part, PartReading, ReadError, Reading, Timestamp, WriteState,
};
use jiff::tz::TimeZone;

/// Local wall-clock time of `t`, `HH:MM:SS`.
pub(crate) fn clock_time(t: Timestamp) -> String {
    match jiff::Timestamp::from_millisecond(t.as_millis()) {
        Ok(at) => at
            .to_zoned(TimeZone::system())
            .strftime("%H:%M:%S")
            .to_string(),
        Err(_) => format!("(time {} ms out of range)", t.as_millis()),
    }
}

pub(crate) fn freshness(f: Freshness) -> String {
    match f {
        Freshness::Live { received_at } => format!("live, {}", clock_time(received_at)),
        Freshness::Snapshot { read_at } => format!("read {}", clock_time(read_at)),
        Freshness::Stale { since } => format!("stale since {}", clock_time(since)),
    }
}

pub(crate) fn link(l: LinkState) -> String {
    match l {
        LinkState::Connecting => "connecting".to_owned(),
        LinkState::Connected { since } => format!("connected since {}", clock_time(since)),
        LinkState::Reconnecting { lost_at } => {
            format!("reconnecting (link lost at {})", clock_time(lost_at))
        }
        LinkState::Lost { at } => format!("link lost at {}", clock_time(at)),
        LinkState::NotConnected { last_seen: None } => "not connected".to_owned(),
        LinkState::NotConnected { last_seen: Some(t) } => {
            format!("not connected (last seen {})", clock_time(t))
        }
    }
}

pub(crate) fn mode(m: ListeningMode) -> &'static str {
    match m {
        ListeningMode::NoiseCancelling => "Noise Cancelling",
        ListeningMode::Ambient => "Ambient Sound",
        ListeningMode::Wind => "Wind Noise Reduction",
        ListeningMode::Off => "Off",
    }
}

pub(crate) fn preset(p: EqPreset) -> String {
    match p {
        EqPreset::Off => "Off (flat)".to_owned(),
        EqPreset::Bright => "Bright".to_owned(),
        EqPreset::Excited => "Excited".to_owned(),
        EqPreset::Mellow => "Mellow".to_owned(),
        EqPreset::Relaxed => "Relaxed".to_owned(),
        EqPreset::Vocal => "Vocal".to_owned(),
        EqPreset::TrebleBoost => "Treble Boost".to_owned(),
        EqPreset::BassBoost => "Bass Boost".to_owned(),
        EqPreset::Speech => "Speech".to_owned(),
        EqPreset::Manual => "Manual".to_owned(),
        EqPreset::Custom1 => "Custom 1".to_owned(),
        EqPreset::Custom2 => "Custom 2".to_owned(),
        EqPreset::Unknown(raw) => format!("unknown preset 0x{raw:02x}"),
    }
}

/// A noise-control setting in one phrase ("Noise Cancelling", "Ambient Sound, level 12, focus
/// on voice off").
pub(crate) fn listening(s: NcAsmSetting) -> String {
    match s.mode {
        ListeningMode::Ambient => format!(
            "{}, level {}, focus on voice {}",
            mode(s.mode),
            s.ambient_level,
            on_off(s.focus_on_voice)
        ),
        ListeningMode::NoiseCancelling | ListeningMode::Wind | ListeningMode::Off => {
            mode(s.mode).to_owned()
        }
    }
}

pub(crate) fn equalizer(e: Equalizer) -> String {
    let bands: Vec<String> = e
        .bands
        .iter()
        .map(|b| {
            if *b > 0 {
                format!("+{b}")
            } else {
                b.to_string()
            }
        })
        .collect();
    format!("{}, bands {}", preset(e.preset), bands.join(" "))
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn battery(b: Battery) -> String {
    match b.charging {
        Some(true) => format!("{}% (charging)", b.percent.get()),
        Some(false) | None => format!("{}%", b.percent.get()),
    }
}

fn part(p: Part) -> &'static str {
    match p {
        Part::Single => "Battery",
        Part::Left => "Battery, left",
        Part::Right => "Battery, right",
        Part::Case => "Battery, case",
    }
}

/// `value  freshness`, or `—  reason`.
fn reading<T>(r: &Reading<T>, show: impl Fn(&T) -> String) -> String {
    match r {
        Reading::Value {
            value,
            freshness: f,
        } => format!("{}  {}", show(value), freshness(*f)),
        Reading::Unsupported { reason } => format!("—  {reason}"),
        Reading::Error(e) => format!("—  {e}"),
    }
}

/// The value shown for a setting: the last one the device confirmed, and what is in flight.
fn write_state<T>(w: &WriteState<T>, show: impl Fn(&T) -> String) -> String {
    match w {
        WriteState::Confirmed(v) => show(v),
        WriteState::Pending {
            requested,
            last_confirmed,
            ..
        } => format!(
            "{} (change to {} waiting for the device)",
            show(last_confirmed),
            show(requested)
        ),
        WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } => format!(
            "{} (change to {} not confirmed)",
            show(last_confirmed),
            show(requested)
        ),
    }
}

/// The status block's value lines, as (label, text). The labels are stable, so `watch` can
/// print only the lines that changed.
pub(crate) fn status_lines(s: &DeviceSnapshot) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    // Why a part has no reading in the snapshot.
    let not_read = || match s.link {
        LinkState::Connected { .. } => "not read yet".to_owned(),
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => ReadError::NotConnected.to_string(),
    };
    if s.parts.is_empty() && s.battery.is_empty() {
        let why = match (s.model, s.link) {
            (None, LinkState::Connected { .. }) => ReadError::ModelNotRecognised.to_string(),
            (Some(_), _)
            | (
                None,
                LinkState::Connecting
                | LinkState::Reconnecting { .. }
                | LinkState::Lost { .. }
                | LinkState::NotConnected { .. },
            ) => not_read(),
        };
        lines.push(("Battery".to_owned(), format!("—  {why}")));
    }
    // Every part of the model, in the model's order, then any other part read.
    for p in s.parts {
        let text = match s.battery.iter().find(|b| b.part == *p) {
            Some(b) => reading(&b.reading, |v| battery(*v)),
            None => format!("—  {}", not_read()),
        };
        lines.push((part(*p).to_owned(), text));
    }
    for PartReading {
        part: p,
        reading: r,
    } in s.battery.iter().filter(|b| !s.parts.contains(&b.part))
    {
        lines.push((part(*p).to_owned(), reading(r, |b| battery(*b))));
    }
    let nc = |show: fn(&NcAsmSetting) -> String| reading(&s.listening, |w| write_state(w, show));
    lines.push(("Listening mode".to_owned(), nc(|v| mode(v.mode).to_owned())));
    lines.push((
        "Ambient level".to_owned(),
        nc(|v| format!("{} of 20", v.ambient_level)),
    ));
    lines.push((
        "Focus on voice".to_owned(),
        nc(|v| on_off(v.focus_on_voice).to_owned()),
    ));
    lines.push((
        "Equalizer".to_owned(),
        reading(&s.equalizer, |w| write_state(w, |e| equalizer(*e))),
    ));
    lines.push(("Firmware".to_owned(), reading(&s.firmware, String::clone)));
    lines
}

/// `  Label            text`
pub(crate) fn value_line(label: &str, text: &str) -> String {
    format!("  {label:<16} {text}")
}

/// The device as messages name it: its name, or its short id.
pub(crate) fn name(s: &DeviceSnapshot) -> String {
    s.name
        .clone()
        .unwrap_or_else(|| format!("device {}", s.id.short()))
}

/// The device and its model, as messages name them: "Studio Cans (WH-1000XM4)".
pub(crate) fn device(s: &DeviceSnapshot) -> String {
    format!(
        "{} ({})",
        name(s),
        s.model.unwrap_or("model not recognised")
    )
}

pub(crate) fn header(s: &DeviceSnapshot) -> String {
    format!("{}, id {}: {}", device(s), s.id.short(), link(s.link))
}

/// `dc list`: short id, name, model, link.
pub(crate) fn list_line(s: &DeviceSnapshot) -> String {
    format!(
        "{}  {:<20}  {:<16}  {}",
        s.id.short(),
        s.name.as_deref().unwrap_or("(no name)"),
        s.model.unwrap_or("not recognised"),
        link(s.link)
    )
}

pub(crate) fn busy(s: &DeviceSnapshot) -> String {
    format!(
        "Another app is using the control channel of {}. Close it (for example: systemctl --user \
         stop sonyd) and try again.",
        device(s)
    )
}

#[cfg(test)]
mod tests {
    use dc_core::{DeviceClass, DeviceId, Percent};

    use super::*;

    fn snapshot() -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some("WH-1000XM4"),
            Some(DeviceClass::Headphones),
        )
    }

    #[test]
    fn unknown_battery_is_a_dash_never_zero() {
        let lines = status_lines(&snapshot());
        assert_eq!(
            lines.first(),
            Some(&(
                "Battery".to_owned(),
                "—  the device is not connected".to_owned()
            ))
        );
        assert!(lines.iter().all(|(_, t)| !t.contains('%')), "{lines:?}");
    }

    #[test]
    fn stale_values_say_stale() {
        let mut s = snapshot();
        s.battery = vec![PartReading {
            part: Part::Left,
            reading: Reading::Value {
                value: Battery {
                    percent: Percent::new(40).unwrap(),
                    charging: Some(true),
                },
                freshness: Freshness::Stale {
                    since: Timestamp::from_millis(0),
                },
            },
        }];
        let lines = status_lines(&s);
        let (label, text) = lines.first().unwrap();
        assert_eq!(label, "Battery, left");
        assert!(text.starts_with("40% (charging)  stale since "), "{text}");
    }

    #[test]
    fn pending_and_not_confirmed_show_the_confirmed_value_first() {
        let nc = NcAsmSetting {
            mode: ListeningMode::NoiseCancelling,
            focus_on_voice: false,
            ambient_level: 0,
        };
        let ambient = NcAsmSetting {
            mode: ListeningMode::Ambient,
            focus_on_voice: true,
            ambient_level: 12,
        };
        let pending = WriteState::Pending {
            requested: ambient,
            last_confirmed: nc,
            since: Timestamp::from_millis(0),
        };
        assert_eq!(
            write_state(&pending, |v| listening(*v)),
            "Noise Cancelling (change to Ambient Sound, level 12, focus on voice on waiting for the device)"
        );
        let not = WriteState::NotConfirmed {
            requested: ambient,
            last_confirmed: nc,
        };
        assert!(write_state(&not, |v| listening(*v)).starts_with("Noise Cancelling (change to"));
    }

    #[test]
    fn equalizer_bands_are_signed() {
        let e = Equalizer {
            preset: EqPreset::Unknown(0x33),
            bands: [0, 2, -3, 10, -10, 1],
        };
        assert_eq!(
            equalizer(e),
            "unknown preset 0x33, bands 0 +2 -3 +10 -10 +1"
        );
    }

    fn connected(mut s: DeviceSnapshot) -> DeviceSnapshot {
        s.link = LinkState::Connected {
            since: Timestamp::from_millis(0),
        };
        s
    }

    // our rule A1 (specified behaviour, not an upstream value): every part of the model has a
    // line, a part not read yet says so, and a part the device did not report says that
    #[test]
    fn every_model_part_is_listed_even_before_it_is_read() {
        let mut s = connected(snapshot());
        s.parts = &[Part::Left, Part::Right, Part::Case];
        s.battery = vec![
            PartReading {
                part: Part::Left,
                reading: Reading::Error(ReadError::NotReported),
            },
            PartReading {
                part: Part::Right,
                reading: Reading::Value {
                    value: Battery {
                        percent: Percent::new(70).unwrap(),
                        charging: Some(false),
                    },
                    freshness: Freshness::Snapshot {
                        read_at: Timestamp::from_millis(0),
                    },
                },
            },
        ];
        let lines = status_lines(&s);
        let battery: Vec<(&str, &str)> = lines
            .iter()
            .take(3)
            .map(|(l, t)| (l.as_str(), t.as_str()))
            .collect();
        assert_eq!(
            battery[0],
            ("Battery, left", "—  the device did not report this part")
        );
        assert_eq!(battery[1].0, "Battery, right");
        assert!(battery[1].1.starts_with("70%  read "), "{}", battery[1].1);
        assert_eq!(battery[2], ("Battery, case", "—  not read yet"));
        assert_eq!(
            lines
                .iter()
                .filter(|(l, _)| l.starts_with("Battery"))
                .count(),
            3
        );
    }

    // our rule A1 (specified behaviour): a connected device of an unknown model has no battery
    // to read, and says why, not "not read yet"
    #[test]
    fn a_connected_unrecognised_device_says_its_model_is_not_recognised() {
        let mut s = connected(snapshot());
        s.model = None;
        let lines = status_lines(&s);
        assert_eq!(
            lines.first(),
            Some(&(
                "Battery".to_owned(),
                "—  this device's model is not recognised".to_owned()
            ))
        );
    }

    #[test]
    fn a_device_without_name_or_model_is_named_by_id() {
        let mut s = snapshot();
        s.name = None;
        s.model = None;
        assert_eq!(device(&s), "device abababab (model not recognised)");
    }
}
