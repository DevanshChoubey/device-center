//! The settings that Sony headphones list themselves: `dcx set <device> listed <setting> <value>` and their lines in
//! `dcx status`.

use dc_api::sony::{listed_choices, listed_key, listed_title, listed_word};
use dc_api::{DeviceSnapshot, Listed, Setting};

use crate::Failure;
use crate::render::{reading, unrecognised, write_state};

fn arg(setting: Listed) -> String {
    listed_key(setting).replace('_', "-")
}

/// The settings that can be changed.
fn changeable() -> impl Iterator<Item = Listed> {
    Listed::ALL
        .into_iter()
        .filter(|s| !listed_choices(*s).is_empty())
}

/// The setting a word names, for the argument parser.
pub(crate) fn setting(text: &str) -> Result<Listed, String> {
    changeable().find(|s| arg(*s) == text).ok_or_else(|| {
        let all: Vec<_> = changeable().map(arg).collect();
        format!("possible values: {}", all.join(", "))
    })
}

/// The change to `value`, one of the setting's own words.
pub(crate) fn change(setting: Listed, value: &str) -> Result<Setting, Failure> {
    let choices = listed_choices(setting);
    let found = choices
        .iter()
        .find(|(word, _)| word.eq_ignore_ascii_case(value));
    found
        .map(|(_, value)| Setting::Listed(setting, *value))
        .ok_or_else(|| {
            let words: Vec<_> = choices.iter().map(|(w, _)| w.to_lowercase()).collect();
            Failure::new(2, format!("{} can be: {}.", arg(setting), words.join(", ")))
        })
}

pub(crate) fn word(setting: Listed, value: u8) -> String {
    listed_word(setting, value).map_or_else(|| unrecognised(value), ToOwned::to_owned)
}

/// One line for each setting the device lists.
pub(crate) fn lines(s: &DeviceSnapshot) -> Vec<(String, String)> {
    let mut lines: Vec<_> = Listed::ALL
        .into_iter()
        .filter_map(|setting| {
            let r = s.listed.get(&setting)?;
            let value = reading(r, |w| write_state(w, |v| word(setting, *v)));
            Some((listed_title(setting).to_owned(), value))
        })
        .collect();
    if !lines.is_empty() {
        lines.extend(
            s.settings_not_tried()
                .map(|text| ("Changes".to_owned(), text)),
        );
    }
    lines
}

#[cfg(test)]
mod tests {
    use dc_core::{DeviceId, Freshness, Reading, Timestamp, WriteState};

    use super::*;

    #[test]
    fn a_setting_takes_its_own_words_only() {
        assert_eq!(setting("head-gestures"), Ok(Listed::HeadGestures));
        assert!(setting("codec-in-use").is_err(), "only shown");
        assert!(
            setting("multipoint")
                .unwrap_err()
                .contains("touch-controls")
        );
        let to = |s, v| change(s, v).ok();
        assert_eq!(
            to(Listed::HeadGestures, "on"),
            Some(Setting::Listed(Listed::HeadGestures, 1))
        );
        assert_eq!(
            to(Listed::RoomSize, "large"),
            Some(Setting::Listed(Listed::RoomSize, 2))
        );
        assert_eq!(to(Listed::RoomSize, "on"), None);
    }

    #[test]
    fn status_shows_what_is_listed_and_what_nobody_tried() {
        let id = DeviceId::from_bytes([1; 16]);
        let mut s = DeviceSnapshot::not_connected(id, None, Some("WF-1000XM5"), None);
        assert_eq!(lines(&s), []);
        let value = |v| Reading::Value {
            value: WriteState::Confirmed(v),
            freshness: Freshness::Snapshot {
                read_at: Timestamp::from_millis(1),
            },
        };
        s.listed.insert(Listed::Codec, value(0x10));
        s.listed.insert(Listed::VoiceInCalls, value(1));
        let shown = lines(&s);
        assert!(
            shown[0].0 == "Codec" && shown[0].1.starts_with("LDAC"),
            "{shown:?}"
        );
        assert_eq!(shown.len(), 2, "both are on record for this model");
        s.listed.insert(Listed::HeadGestures, value(0));
        let shown = lines(&s);
        assert!(
            shown.last().unwrap().1.contains("head gestures"),
            "{shown:?}"
        );
    }
}
