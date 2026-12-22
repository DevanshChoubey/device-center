//! The sub pages' values and the writes their controls ask for: which preset segment is on, how a
//! band is written, what the Auto power off switch sends. No egui here, so each is tested
//! without a window.
//!
//! A write is always built from the value the device last confirmed (`WriteState::shown`), never
//! from the one a pending or unconfirmed request asked for.

use std::ops::RangeInclusive;

use dc_api::sony::auto_power_off_choices;
use dc_api::{ApiError, AutoPowerOff, DeviceSnapshot, EqPreset, Equalizer, PowerOffTime, Setting};
use dc_core::{Freshness, Reading, Timestamp, WriteState};

use super::device::{Scope, can_write, display_name, drawn_freshness, model_label};
use super::galaxy::WriteLine;
use super::kit::{Kit, Page};
use super::time::Now;
use crate::route::SubPage;
use crate::writes::Writes;

/// The preset control's segments and the preset each one selects (design/mock/index.html:710;
/// "Custom" is the first custom slot, G3).
pub const PRESET_SEGMENTS: [(&str, EqPreset); 5] = [
    ("Off", EqPreset::Off),
    ("Bright", EqPreset::Bright),
    ("Excited", EqPreset::Excited),
    ("Mellow", EqPreset::Mellow),
    ("Custom", EqPreset::Custom1),
];

/// The gains a band can take (`min="-10" max="10"`, design/mock/index.html:711).
pub const BAND_RANGE: RangeInclusive<i8> = -10..=10;

/// Which of the six gains is Clear Bass. derived-upstream: BudsLink sonySocketV1.js
/// `_parseEqualizer` (`customBands[i] = payload[4 + i] - 10`) and
/// src/preferences/devices/sony/configureWindow.js:257 (the labels Bass, 400, 1k, 2.5k, 6.3k,
/// 16k, in that order), commit c7d169b; pinned in the header of
/// `tests/fixtures/xm4_mock_base_derived.txt`.
pub const CLEAR_BASS: usize = 0;

/// The frequencies of the other five gains, in the order of the gains from index 1
/// (design/mock/index.html:707).
pub const BAND_FREQUENCIES: [&str; 5] = ["400", "1k", "2.5k", "6.3k", "16k"];

/// The index of the segment that shows `preset` as on; `None` for a preset the mock's control
/// has no segment for (G3).
pub fn preset_segment(preset: EqPreset) -> Option<usize> {
    match preset {
        EqPreset::Off => Some(0),
        EqPreset::Bright => Some(1),
        EqPreset::Excited => Some(2),
        EqPreset::Mellow => Some(3),
        EqPreset::Custom1 => Some(4),
        EqPreset::Relaxed
        | EqPreset::Vocal
        | EqPreset::TrebleBoost
        | EqPreset::BassBoost
        | EqPreset::Speech
        | EqPreset::Manual
        | EqPreset::Custom2
        | EqPreset::Unknown(_) => None,
    }
}

/// The preset a click on segment `index` asks for, from the confirmed equalizer; `None` when it
/// is the preset already confirmed (nothing to send) or there is no such segment.
pub fn preset_after(state: &WriteState<Equalizer>, index: usize) -> Option<EqPreset> {
    let (_, preset) = PRESET_SEGMENTS.get(index)?;
    (state.shown().preset != *preset).then_some(*preset)
}

/// The six gains to write when gain `index` is let go at `level`: the confirmed gains with that
/// one changed. `None` when it is let go where it was, when the index is not one of the six, or
/// when the level is not one the device accepts.
pub fn bands_after(state: &WriteState<Equalizer>, index: usize, level: i8) -> Option<[i8; 6]> {
    if !BAND_RANGE.contains(&level) {
        return None;
    }
    let mut bands = state.shown().bands;
    let slot = bands.get_mut(index)?;
    if *slot == level {
        return None;
    }
    *slot = level;
    Some(bands)
}

/// A gain as the mock writes it over a band: "+2", "0", "-1" (design/mock/index.html:711). The
/// mock writes Clear Bass with a plus whatever its sign (:712, "+0" and "+-3"); it is written
/// the same way as the bands here (G40). `None` for a gain the sliders cannot hold: no number is
/// drawn for it.
pub fn gain_text(gain: i8) -> Option<String> {
    if !BAND_RANGE.contains(&gain) {
        return None;
    }
    Some(if gain > 0 {
        format!("+{gain}")
    } else {
        gain.to_string()
    })
}

/// What the Auto power off switch shows and may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerOffView {
    /// Powers off when taken off: the switch is on.
    WhenTakenOff,
    /// Never: the switch is off.
    Off,
    /// A timer the switch cannot say: it is shown on, with the time, and cannot be changed here.
    Timed(PowerOffTime),
}

/// The switch's view of a confirmed setting.
pub fn power_off_view(setting: AutoPowerOff) -> PowerOffView {
    match setting {
        AutoPowerOff::WhenTakenOff => PowerOffView::WhenTakenOff,
        AutoPowerOff::Off => PowerOffView::Off,
        AutoPowerOff::After(time) => PowerOffView::Timed(time),
    }
}

/// What a click on the switch writes, from the confirmed setting: the other of "when taken off"
/// and off. A timed setting is not written from a switch (G40): it would replace the time.
pub fn power_off_toggle(confirmed: AutoPowerOff) -> Option<AutoPowerOff> {
    match confirmed {
        AutoPowerOff::WhenTakenOff => Some(AutoPowerOff::Off),
        AutoPowerOff::Off => Some(AutoPowerOff::WhenTakenOff),
        AutoPowerOff::After(_) => None,
    }
}

/// The row's line under "Auto power off": the mock's for the XM4's two states
/// (design/mock/index.html:731), the time for a timed one.
pub fn power_off_sub(view: PowerOffView) -> String {
    match view {
        PowerOffView::WhenTakenOff | PowerOffView::Off => {
            "Pauses, then powers off, when you take the headphones off. No timer.".to_owned()
        }
        PowerOffView::Timed(time) => format!(
            "Powers off after {}. Changing the time is not supported here yet.",
            time_text(time)
        ),
    }
}

/// The Battery page's footnote (design/mock/index.html `pageSub` "battery").
pub const BATTERY_NOTE: &str = "Battery levels are read from the device itself, not estimated.";

/// The Battery page of a model that powers off by a timer (WH-1000XM3, WH-XB900N): Off and the
/// times as chips, so either can follow the other (design/mock/index.html scenes power-timer,
/// power-timer-wait and power-timer-failed; gap G150). `None` for a model with the "when taken
/// off" switch, and while there is no value: the page says why itself.
pub fn power_off_times(device: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    if !matches!(device.auto_power_off, Reading::Value { .. }) {
        return None;
    }
    let choices = auto_power_off_choices(device.model?);
    if choices.is_empty() || choices.contains(&AutoPowerOff::WhenTakenOff) {
        return None;
    }
    let options: Vec<(String, AutoPowerOff)> = choices
        .into_iter()
        .map(|c| (power_off_words(c), c))
        .collect();
    let mut k = Kit::new(device, writes, now);
    k.group("Battery");
    k.choice(
        "Auto power off",
        &device.auto_power_off,
        &options,
        |v| power_off_words(*v),
        Setting::AutoPowerOff,
    );
    k.footnote(BATTERY_NOTE);
    Some(k.finish())
}

/// An auto power off setting in words, as one of several choices.
pub fn power_off_words(setting: AutoPowerOff) -> String {
    match setting {
        AutoPowerOff::Off => "Off".to_owned(),
        AutoPowerOff::WhenTakenOff => "When taken off".to_owned(),
        AutoPowerOff::After(time) => time_text(time),
    }
}

/// An idle time in words.
fn time_text(time: PowerOffTime) -> String {
    match time {
        PowerOffTime::Min5 => "5 minutes".to_owned(),
        PowerOffTime::Min30 => "30 minutes".to_owned(),
        PowerOffTime::Hour1 => "1 hour".to_owned(),
        PowerOffTime::Hour3 => "3 hours".to_owned(),
        PowerOffTime::Min15 => "15 minutes".to_owned(),
        PowerOffTime::Unknown(_) => "a time this version does not know".to_owned(),
    }
}

/// The title of the pause row of the Controls page (design/mock/index.html `pageSub`, "Wearing").
pub const PAUSE_TITLE: &str = "Pause when you take them off";

/// The pause row's line while the switch can be used.
pub const PAUSE_SUB: &str = "The headphones pause the music themselves.";

/// What the "Wearing" group of the Controls page draws for the headphones' own pause when taken
/// off (design/mock/index.html `pageSub` "controls", scenes ear-sony, ear-sony-wait and
/// ear-sony-failed; approved by the coordinator 2026-12-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PauseRow {
    /// The switch, showing what the headphones confirmed, on a connected link with a current
    /// value.
    Switch {
        /// The confirmed value.
        on: bool,
        /// A write of it waits for the headphones.
        pending: bool,
        /// The line under the group about the write.
        line: WriteLine,
        /// What "Try again" sends after a write that was not confirmed.
        retry: Option<Setting>,
    },
    /// Not connected, or the value is from an earlier link: "Last known: on" and a dash, no
    /// switch (mock: `can ? ... : "Last known: on"`).
    LastKnown(bool),
    /// The value could not be read: why, and a dash.
    Unreadable(String),
}

/// The "Wearing" group of `device`, or `None` for a model without the setting. `refusal` is the
/// app's refusal of the last write, if it was of this setting.
pub fn pause_row(device: &DeviceSnapshot, refusal: Option<&ApiError>) -> Option<PauseRow> {
    let reading = &device.pause_when_taken_off;
    match reading {
        Reading::Unsupported { .. } => None,
        Reading::Error(error) => Some(PauseRow::Unreadable(error.to_string())),
        Reading::Value { value, .. } => {
            let on = *value.shown();
            if !can_write(device, reading) {
                return Some(PauseRow::LastKnown(on));
            }
            let name = display_name(device);
            let (line, retry) = match value {
                WriteState::Pending { .. } => (
                    WriteLine::Waiting(format!("Waiting for {name} to confirm\u{2026}")),
                    None,
                ),
                WriteState::NotConfirmed { requested, .. } => (
                    WriteLine::NotConfirmed {
                        text: format!(
                            "{name} did not confirm the change. Still {}.",
                            if on { "on" } else { "off" }
                        ),
                    },
                    Some(Setting::PauseWhenTakenOff(*requested)),
                ),
                WriteState::Confirmed(_) => (
                    refusal.map_or(WriteLine::None, |e| {
                        WriteLine::Refused(crate::view::kit::sentence(&e.to_string()))
                    }),
                    None,
                ),
            };
            Some(PauseRow::Switch {
                on,
                pending: matches!(value, WriteState::Pending { .. }),
                line,
                retry,
            })
        }
    }
}

/// The line of the "Taps and swipes" row: the app cannot change them on this model (mock
/// `pageSub` "controls"; feature 7 brings the controls).
pub fn taps_sub(device: &DeviceSnapshot) -> String {
    format!(
        "Device Center cannot change this on {}.",
        model_label(device)
    )
}

/// When the newest value of `page` that is still from an earlier link is from, if any (G40).
///
/// Only readings the page draws count (`drawn_freshness`): Sound reads the equalizer and DSEE,
/// Controls Speak-to-Chat and pause when taken off, Battery auto power off, About the firmware.
pub fn stale_since(page: SubPage, device: &DeviceSnapshot) -> Option<Timestamp> {
    drawn_freshness(device, Scope::Sub(page))
        .into_iter()
        .filter_map(|f| match f {
            Freshness::Stale { since } => Some(since),
            Freshness::Live { .. } | Freshness::Snapshot { .. } => None,
        })
        .max()
}

#[cfg(test)]
mod tests {
    use dc_core::Timestamp;

    use super::*;
    use crate::view::fixtures::{live_at, lost, now, studio_cans};
    use crate::view::kit::{Choice, Row};

    fn timed(value: WriteState<AutoPowerOff>) -> DeviceSnapshot {
        let mut s = studio_cans(80);
        s.model = Some("WH-1000XM3");
        s.auto_power_off = Reading::Value {
            value,
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        s
    }

    fn times(s: &DeviceSnapshot) -> Choice {
        match power_off_times(s, &Writes::new(), &now()) {
            Some(Page::Groups { groups, .. }) => {
                match groups.first().and_then(|g| g.rows.first()) {
                    Some(Row::Choice(c)) => c.clone(),
                    other => panic!("no choice: {other:?}"),
                }
            }
            other => panic!("no page: {other:?}"),
        }
    }

    // Scenes power-timer and power-timer-failed (derived-upstream: WH-1000XM3.js
    // automaticPowerOffByTime, c7d169b): Off goes to a time and a time to Off.
    #[test]
    fn a_v1_model_with_a_timer_has_off_and_the_times_and_no_taken_off() {
        let off = times(&timed(WriteState::Confirmed(AutoPowerOff::Off)));
        let labels: Vec<_> = off.options.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Off", "5 minutes", "30 minutes", "1 hour", "3 hours"]
        );
        let half_hour = AutoPowerOff::After(PowerOffTime::Min30);
        assert_eq!(off.write(0), None, "already off");
        assert_eq!(off.write(2), Some(Setting::AutoPowerOff(half_hour)));
        let on = times(&timed(WriteState::Confirmed(half_hour)));
        assert_eq!(on.write(0), Some(Setting::AutoPowerOff(AutoPowerOff::Off)));
        // The link is gone: nothing can be sent.
        let gone = times(&lost(timed(WriteState::Confirmed(half_hour))));
        assert_eq!(gone.write(0), None);
    }

    // The WH-1000XM4 keeps its approved switch, and a page without a value says why itself.
    #[test]
    fn the_times_are_for_a_timed_model_with_a_value() {
        let mut s = timed(WriteState::Confirmed(AutoPowerOff::Off));
        s.model = Some("WH-1000XM4");
        assert_eq!(power_off_times(&s, &Writes::new(), &now()), None);
        s.model = Some("WH-1000XM3");
        s.auto_power_off = Reading::Error(dc_core::ReadError::NotReadYet);
        assert_eq!(power_off_times(&s, &Writes::new(), &now()), None);
    }

    fn eq(preset: EqPreset, bands: [i8; 6]) -> Equalizer {
        Equalizer { preset, bands }
    }

    const MOCK: [i8; 6] = [2, 2, 3, 0, -1, 1];

    fn pending() -> WriteState<Equalizer> {
        WriteState::Pending {
            requested: eq(EqPreset::Custom1, [9; 6]),
            last_confirmed: eq(EqPreset::Custom1, MOCK),
            since: Timestamp::from_millis(0),
        }
    }

    fn unconfirmed() -> WriteState<Equalizer> {
        WriteState::NotConfirmed {
            requested: eq(EqPreset::Custom1, [9; 6]),
            last_confirmed: eq(EqPreset::Custom1, MOCK),
        }
    }

    // derived-doc: design/mock/index.html:710 (the five segments), :449 (Custom is on), commit 2428585.
    #[test]
    fn the_mocks_preset_is_a_segment_and_the_others_are_none() {
        assert_eq!(preset_segment(EqPreset::Custom1), Some(4));
        assert_eq!(preset_segment(EqPreset::Off), Some(0));
        assert_eq!(preset_segment(EqPreset::BassBoost), None);
        assert_eq!(preset_segment(EqPreset::Unknown(0x7f)), None);
        for (i, (_, preset)) in PRESET_SEGMENTS.iter().enumerate() {
            assert_eq!(preset_segment(*preset), Some(i));
        }
    }

    #[test]
    fn a_preset_click_is_built_from_the_confirmed_preset() {
        let on = WriteState::Confirmed(eq(EqPreset::Custom1, MOCK));
        assert_eq!(preset_after(&on, 1), Some(EqPreset::Bright));
        assert_eq!(preset_after(&on, 4), None, "already on");
        assert_eq!(preset_after(&on, 5), None, "no such segment");
        // The preset a pending request asks for is not the one compared against.
        assert_eq!(preset_after(&pending(), 4), None);
        let other = WriteState::Pending {
            requested: eq(EqPreset::Bright, MOCK),
            last_confirmed: eq(EqPreset::Custom1, MOCK),
            since: Timestamp::from_millis(0),
        };
        assert_eq!(preset_after(&other, 1), Some(EqPreset::Bright));
    }

    #[test]
    fn a_band_is_written_with_the_other_five_as_confirmed() {
        let confirmed = WriteState::Confirmed(eq(EqPreset::Custom1, MOCK));
        assert_eq!(
            bands_after(&confirmed, 1, 10),
            Some([2, 10, 3, 0, -1, 1]),
            "400 Hz is index 1"
        );
        assert_eq!(
            bands_after(&confirmed, CLEAR_BASS, -10),
            Some([-10, 2, 3, 0, -1, 1])
        );
        assert_eq!(bands_after(&confirmed, 5, 0), Some([2, 2, 3, 0, -1, 0]));
        // Let go where it was: nothing to send. Not one of the six, or not a level: nothing.
        assert_eq!(bands_after(&confirmed, 2, 3), None);
        assert_eq!(bands_after(&confirmed, 6, 3), None);
        assert_eq!(bands_after(&confirmed, 0, 11), None);
        assert_eq!(bands_after(&confirmed, 0, -11), None);
    }

    #[test]
    fn a_band_is_never_built_from_a_requested_value() {
        // Pending and not confirmed carry `[9; 6]` as the request; the write starts from MOCK.
        for state in [pending(), unconfirmed()] {
            assert_eq!(bands_after(&state, 1, 10), Some([2, 10, 3, 0, -1, 1]));
            assert_eq!(
                bands_after(&state, 0, 2),
                None,
                "equal to the confirmed one"
            );
        }
    }

    // derived-doc: design/mock/index.html:711 (the sign rule of the bands), :712 (Clear Bass
    // writes "+" whatever the sign: not reproduced, G40), commit 2428585.
    #[test]
    fn gains_are_signed_like_the_bands() {
        assert_eq!(gain_text(2).as_deref(), Some("+2"));
        assert_eq!(gain_text(0).as_deref(), Some("0"));
        assert_eq!(gain_text(-1).as_deref(), Some("-1"));
        assert_eq!(gain_text(10).as_deref(), Some("+10"));
        assert_eq!(gain_text(-10).as_deref(), Some("-10"));
        assert_eq!(
            gain_text(11),
            None,
            "no number for a gain the slider cannot hold"
        );
        assert_eq!(gain_text(-128), None);
    }

    #[test]
    fn auto_power_off_toggles_between_taken_off_and_off_and_not_a_timer() {
        assert_eq!(
            power_off_toggle(AutoPowerOff::WhenTakenOff),
            Some(AutoPowerOff::Off)
        );
        assert_eq!(
            power_off_toggle(AutoPowerOff::Off),
            Some(AutoPowerOff::WhenTakenOff)
        );
        assert_eq!(
            power_off_toggle(AutoPowerOff::After(PowerOffTime::Min30)),
            None
        );
    }

    // derived-doc: design/mock/index.html:731 (the sub line, "No timer." only where it is true), commit 2428585.
    #[test]
    fn the_no_timer_line_is_not_said_of_a_timer() {
        let taken_off = power_off_sub(power_off_view(AutoPowerOff::WhenTakenOff));
        assert!(taken_off.ends_with("No timer."), "{taken_off}");
        assert_eq!(taken_off, power_off_sub(power_off_view(AutoPowerOff::Off)));
        let timed = power_off_sub(power_off_view(AutoPowerOff::After(PowerOffTime::Min30)));
        assert!(!timed.contains("No timer"), "{timed}");
        assert!(timed.contains("30 minutes"), "{timed}");
    }

    /// The mock's Studio Cans with pause when taken off read live as `value`.
    fn cans(value: WriteState<bool>) -> DeviceSnapshot {
        let mut s = crate::view::fixtures::studio_cans(72);
        s.pause_when_taken_off = Reading::Value {
            value,
            freshness: crate::view::fixtures::live_at("2026-11-25T14:32:00Z"),
        };
        s
    }

    // derived-doc: design/mock/index.html `pageSub` "controls" (scene ear-sony), approved by the
    // coordinator 2026-12-05.
    #[test]
    fn a_confirmed_pause_setting_is_a_usable_switch_with_no_line() {
        let row = pause_row(&cans(WriteState::Confirmed(true)), None);
        assert_eq!(
            row,
            Some(PauseRow::Switch {
                on: true,
                pending: false,
                line: WriteLine::None,
                retry: None,
            })
        );
    }

    // derived-doc: design/mock/index.html `fmsg("xm4.pause", ...)` (scene ear-sony-wait).
    #[test]
    fn a_waiting_write_shows_the_confirmed_value_and_the_waiting_line() {
        let row = pause_row(
            &cans(WriteState::Pending {
                requested: false,
                last_confirmed: true,
                since: Timestamp::from_millis(0),
            }),
            None,
        );
        assert_eq!(
            row,
            Some(PauseRow::Switch {
                on: true,
                pending: true,
                line: WriteLine::Waiting("Waiting for Studio Cans to confirm\u{2026}".to_owned()),
                retry: None,
            })
        );
    }

    // derived-doc: design/mock/index.html `fmsg("xm4.pause", ...)` (scene ear-sony-failed): "Still
    // on", and "Try again" sends the value that was asked for again.
    #[test]
    fn a_write_not_confirmed_says_what_it_still_is_and_retries_the_request() {
        let row = pause_row(
            &cans(WriteState::NotConfirmed {
                requested: false,
                last_confirmed: true,
            }),
            None,
        );
        assert_eq!(
            row,
            Some(PauseRow::Switch {
                on: true,
                pending: false,
                line: WriteLine::NotConfirmed {
                    text: "Studio Cans did not confirm the change. Still on.".to_owned()
                },
                retry: Some(Setting::PauseWhenTakenOff(false)),
            })
        );
    }

    // derived-doc: docs/m2-mock-gaps.md G8 (a refused write shows under its group).
    #[test]
    fn a_refusal_is_the_line_under_the_group() {
        let busy = ApiError::ControlChannelBusy;
        let row = pause_row(&cans(WriteState::Confirmed(false)), Some(&busy));
        assert_eq!(
            row,
            Some(PauseRow::Switch {
                on: false,
                pending: false,
                line: WriteLine::Refused(
                    "Another app is using the device's control channel; close it and try again."
                        .to_owned()
                ),
                retry: None,
            })
        );
    }

    // derived-doc: design/mock/index.html `pageSub` "controls" (not live: "Last known: on" and a
    // dash). A value from an earlier link on a connected one is not current either (G40).
    #[test]
    fn a_lost_link_or_an_old_value_is_last_known_with_no_switch() {
        let mut lost = cans(WriteState::Confirmed(true));
        lost.link = dc_core::LinkState::Lost {
            at: Timestamp::from_millis(0),
        };
        assert_eq!(pause_row(&lost, None), Some(PauseRow::LastKnown(true)));
        let mut old = cans(WriteState::Confirmed(false));
        old.pause_when_taken_off = Reading::Value {
            value: WriteState::Confirmed(false),
            freshness: Freshness::Stale {
                since: Timestamp::from_millis(0),
            },
        };
        assert_eq!(pause_row(&old, None), Some(PauseRow::LastKnown(false)));
    }

    #[test]
    fn a_model_without_the_setting_has_no_row_and_an_unreadable_one_says_why() {
        let mut s = cans(WriteState::Confirmed(true));
        s.pause_when_taken_off = Reading::Unsupported {
            reason: "not on this model".to_owned(),
        };
        assert_eq!(pause_row(&s, None), None);
        s.pause_when_taken_off = Reading::Error(dc_core::ReadError::NotReadYet);
        assert_eq!(
            pause_row(&s, None),
            Some(PauseRow::Unreadable(
                dc_core::ReadError::NotReadYet.to_string()
            ))
        );
    }

    // derived-doc: design/mock/index.html `pageSub` "controls" ("Device Center cannot change this
    // on Sony WH-1000XM4.").
    #[test]
    fn the_taps_line_names_the_model() {
        assert_eq!(
            taps_sub(&crate::view::fixtures::studio_cans(72)),
            "Device Center cannot change this on Sony WH-1000XM4."
        );
    }
}
