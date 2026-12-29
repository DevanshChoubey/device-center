//! The Audeze Maxwell. The frames and answers are typed from the sources in `docs/headset-id-audit.md`,
//! "Audeze Maxwell" (derived-upstream: audezectl f6dc2c5 `docs/PROTOCOL.md`, `HeadsetControl` 580e62d
//! `audeze_maxwell_device.hpp`); no real capture.

use super::*;

const DONGLE: &str = "dongle 3329 4b19\n";

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A request to the headset (`route` 80) or the dongle (00).
fn out(route: u8, body: &[u8]) -> String {
    let n = u8::try_from(body.len()).unwrap();
    let head = [6, n.saturating_add(4), route, 5, 0x5A, n, 0];
    format!("out {}\n", hex(&[&head[..], body].concat()))
}

/// The reply report of the headset with these messages.
fn reply(messages: &[(u8, &[u8])]) -> String {
    reply_on(0x80, messages)
}

/// The same on a route: a reply has the one of its request (audezectl f6dc2c5 `docs/PROTOCOL.md` L80-L82).
fn reply_on(route: u8, messages: &[(u8, &[u8])]) -> String {
    let mut fresh = Vec::new();
    for (kind, body) in messages {
        fresh.extend([5, *kind, u8::try_from(body.len()).unwrap(), 0]);
        fresh.extend_from_slice(body);
    }
    let n = u8::try_from(fresh.len()).unwrap();
    format!("in {}\n", hex(&[&[7, n, route][..], &fresh].concat()))
}

fn battery_is(level: u8) -> String {
    out(0x80, &[0xD6, 0x0C, 0])
        + &reply(&[(0x5B, &[0xD6, 0x0C, 0]), (0x5D, &[0xD6, 0x0C, 0, 0, level])])
}

fn key(key: u8, value: u8) -> String {
    out(0x80, &[1, 9, key, 0]) + &reply(&[(0x5B, &[1, 9, key, 0, 0, value])])
}

fn parameter(parameter: u8, value: &[u8]) -> String {
    let answer = [&[0x83, 0x2C, 0, parameter, 0][..], value].concat();
    out(0x80, &[0x83, 0x2C, parameter, 0]) + &reply(&[(0x5B, &answer)])
}

/// Sidetone on at level `level`, or off with that level kept.
fn sidetone(on: u8, level: u8) -> String {
    parameter(7, &[on]) + &key(0x2C, level)
}

/// 900 seconds, as audezectl read them on a real one.
const QUARTER: [u8; 8] = [1, 0, 0x84, 3, 1, 0, 0x84, 3];

fn all_read() -> String {
    battery_is(83)
        + &sidetone(1, 5)
        + &parameter(1, &QUARTER)
        + &key(0, 3)
        + &key(0x28, 0x88)
        + &key(0x24, 2)
        + &key(0x20, 7)
}

#[test]
fn a_maxwell_is_read_in_full() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.peripheral.name.as_deref(), Some("Audeze Maxwell"));
    assert_eq!(s.battery(), Some(&battery(percent(83), None, 0)));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(5), 0));
    assert_eq!(s.sidetone_max, 31);
    assert_eq!(s.power_off, read(WriteState::Confirmed(15), 0));
    assert_eq!(s.equalizer, read(WriteState::Confirmed(3), 0));
    assert_eq!(s.equalizer_presets[2], "Bass Boost");
    assert_eq!(s.volume_limiter, read(true, 0));
    assert!(matches!(s.balance, Reading::Unsupported { .. }));
    assert_eq!(s.extras.len(), 2);
    assert_eq!(s.extras[1].offer.what, Extra::VoicePrompts);
    assert_eq!(s.extras[1].reading, read(WriteState::Confirmed(7), 0));
    assert_eq!(s.extras[0].offer.what, Extra::NoiseFilter);
    assert_eq!(s.extras[0].reading, read(WriteState::Confirmed(2), 0));
    assert_eq!(s.tried, Tried::ByOthers);
    let said = s.settings_not_tried().unwrap();
    assert!(said.starts_with("Others have changed"), "{said}");
    assert!(rig.recorded.finished());
}

// Nobody was seen to change a setting on the Xbox dongle.
#[test]
fn the_xbox_dongle_says_that_its_changes_are_untried() {
    let rig = Rig::new(&format!("dongle 3329 4b18\n{}", all_read()));
    let said = rig.one().settings_not_tried().unwrap();
    assert!(
        said.starts_with("As far as we know, nobody has tried"),
        "{said}"
    );
}

#[test]
fn a_dongle_that_answers_for_itself_means_the_headset_is_off() {
    let off = out(0x80, &[0xD6, 0x0C, 0])
        + &out(0, &[0xD6, 0x0C, 0])
        + &reply_on(0, &[(0x5B, &[0xD6, 0x0C, 2])]);
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let s = rig.again(&format!("{DONGLE}{off}"));
    assert_eq!(s.state, HeadsetState::Off);
    assert_eq!(
        s.sidetone,
        read(WriteState::Confirmed(5), 0).make_stale(at(1000))
    );
    assert!(rig.recorded.finished());
}

// No source says what an error to the headset's own battery question means, so it is not "off".
#[test]
fn an_error_to_the_battery_question_is_no_answer_and_not_off() {
    let refused = out(0x80, &[0xD6, 0x0C, 0]) + &reply(&[(0x5B, &[0xD6, 0x0C, 2])]);
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let s = rig.again(&format!("{DONGLE}{refused}"));
    assert_eq!(s.state, HeadsetState::NoAnswer);
    assert_eq!(
        s.power_off,
        read(WriteState::Confirmed(15), 0).make_stale(at(1000))
    );
    assert!(rig.recorded.finished());
}

// The rule file does not have the Xbox dongle, so it must not be named as the way out.
#[test]
#[cfg(not(windows))]
fn without_access_the_xbox_dongle_says_that_there_is_no_rule() {
    let rig = Rig::new("dongle 3329 4b18\ndenied\n");
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::NoAccess);
    assert_eq!(s.no_access, NO_ACCESS_NO_RULE);
    assert!(!NO_ACCESS_NO_RULE.contains("60-device-center-headsets.rules"));
    assert_eq!(
        rig.set("dongle 3329 4b18\ndenied\n", HeadsetSetting::Equalizer(2)),
        Err(ApiError::Refused {
            reason: NO_ACCESS_NO_RULE
        })
    );
    let playstation = Rig::new(&format!("{DONGLE}denied\n"));
    assert_eq!(playstation.one().no_access, NO_ACCESS);
    let nova = Rig::new(&format!("{NOVA}denied\n"));
    assert_eq!(nova.one().no_access, NO_ACCESS);
}

#[test]
fn a_dongle_that_says_nothing_is_no_answer_and_has_no_level() {
    let silent = out(0x80, &[0xD6, 0x0C, 0]) + &out(0, &[0xD6, 0x0C, 0]);
    let rig = Rig::new(&format!("{DONGLE}{silent}"));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::NoAnswer);
    assert!(!matches!(s.battery(), Some(Reading::Value { .. })));
}

#[test]
fn an_unplugged_dongle_is_said_to_be_so() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let s = rig.again(&format!("{DONGLE}unplug\n"));
    assert_eq!(s.state, HeadsetState::Unplugged);
}

/// Sidetone is off, and the level is written before anything can be heard.
fn level_first(level: u8) -> String {
    battery_is(83)
        + &parameter(7, &[0])
        + &out(0x80, &[0, 9, 0x2C, 0, level])
        + &reply(&[(0x5B, &[0, 9, 0x2C, 0, 0])])
}

fn switched_on() -> String {
    out(0x80, &[0x82, 0x2C, 7, 0, 1]) + &reply(&[(0x5B, &[0x82, 0x2C, 0, 7, 0])])
}

// The level kept in the headset may be louder than the one asked for, so it is never heard.
#[test]
fn switching_sidetone_on_writes_the_level_before_the_switch() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let change =
        level_first(20) + &parameter(7, &[0]) + &key(0x2C, 20) + &switched_on() + &sidetone(1, 20);
    assert_eq!(
        rig.set(&format!("{DONGLE}{change}"), HeadsetSetting::Sidetone(20)),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(rig.one().sidetone, read(WriteState::Confirmed(20), 0));
    assert!(rig.recorded.finished());
}

// Writing the level is reported to switch sidetone on, and any write of the switch to turn it over
// (audezectl f6dc2c5 `docs/PROTOCOL.md` L227-L232): writing it now would switch sidetone off again.
#[test]
fn a_level_that_switches_sidetone_on_leaves_the_switch_alone() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let change = level_first(20) + &parameter(7, &[1]) + &sidetone(1, 20);
    assert_eq!(
        rig.set(&format!("{DONGLE}{change}"), HeadsetSetting::Sidetone(20)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
}

#[test]
fn sidetone_stays_off_when_the_headset_did_not_take_the_level() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let change = level_first(2) + &parameter(7, &[0]) + &key(0x2C, 31);
    assert_eq!(
        rig.set(&format!("{DONGLE}{change}"), HeadsetSetting::Sidetone(2)),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert!(rig.recorded.finished());
}

// A late error of the headset is not the dongle's word that it is alone.
#[test]
fn a_reply_on_the_other_route_is_not_the_dongles() {
    let late = out(0x80, &[0xD6, 0x0C, 0])
        + &out(0, &[0xD6, 0x0C, 0])
        + &reply(&[(0x5B, &[0xD6, 0x0C, 2])]);
    let rig = Rig::new(&format!("{DONGLE}{late}"));
    assert_eq!(rig.one().state, HeadsetState::NoAnswer);
}

#[test]
fn sidetone_off_keeps_the_level_and_touches_only_the_switch() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let change = battery_is(83)
        + &parameter(7, &[1])
        + &out(0x80, &[0x82, 0x2C, 7, 0, 0])
        + &reply(&[(0x5B, &[0x82, 0x2C, 0, 7, 0])])
        + &sidetone(0, 5);
    assert_eq!(
        rig.set(&format!("{DONGLE}{change}"), HeadsetSetting::Sidetone(0)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
}

#[test]
fn a_change_that_reads_back_unchanged_is_not_confirmed() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let change = battery_is(83)
        + &out(0x80, &[0, 9, 0, 0, 7])
        + &reply(&[(0x5B, &[0, 9, 0, 0, 0])])
        + &key(0, 3);
    assert_eq!(
        rig.set(&format!("{DONGLE}{change}"), HeadsetSetting::Equalizer(7)),
        Ok(WriteOutcome::NotConfirmed)
    );
}

#[test]
fn the_timer_is_written_whole_and_read_back() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let never = [0; 8];
    let change = battery_is(83)
        + &out(0x80, &[&[0x82, 0x2C, 1, 0][..], &never].concat())
        + &reply(&[(0x5B, &[0x82, 0x2C, 0, 1, 0])])
        + &parameter(1, &never);
    assert_eq!(
        rig.set(&format!("{DONGLE}{change}"), HeadsetSetting::PowerOff(0)),
        Ok(WriteOutcome::Confirmed)
    );
}

// Rule: the headset answers a read before anything is written.
#[test]
fn nothing_is_written_to_a_headset_that_does_not_answer() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let off = out(0x80, &[0xD6, 0x0C, 0])
        + &out(0, &[0xD6, 0x0C, 0])
        + &reply_on(0, &[(0x5B, &[0xD6, 0x0C, 2])]);
    let result = rig.set(&format!("{DONGLE}{off}"), HeadsetSetting::Sidetone(3));
    assert_eq!(result, Err(ApiError::NotConnected));
    assert!(rig.recorded.finished());
}

#[test]
fn an_unknown_preset_or_limiter_value_is_invalid_not_guessed() {
    let read = battery_is(50)
        + &sidetone(1, 5)
        + &parameter(1, &QUARTER)
        + &key(0, 11)
        + &key(0x28, 0x80)
        + &key(0x24, 2)
        + &key(0x20, 7);
    let rig = Rig::new(&format!("{DONGLE}{read}"));
    let s = rig.one();
    assert!(matches!(
        s.equalizer,
        Reading::Error(ReadError::InvalidValue { .. })
    ));
    assert!(matches!(
        s.volume_limiter,
        Reading::Error(ReadError::InvalidValue { .. })
    ));
}

#[test]
fn equalizer_presets_are_offered_only_on_a_maxwell() {
    for m in MODELS {
        let offered = session::Session::allowed(m, HeadsetSetting::Equalizer(1), false).is_ok();
        assert_eq!(offered, m.maker == "Audeze", "{}", m.name);
        assert!(session::Session::allowed(m, HeadsetSetting::Equalizer(11), false).is_err());
    }
}

/// The settings a Maxwell 2 is asked for: no timer and no limiter.
fn second_read() -> String {
    battery_is(83) + &sidetone(1, 5) + &key(0, 3) + &key(0x24, 1)
}

// audezeforlinux e158a4e `docs/PROTOCOL.md` L69-L103, L119-L152 (derived-upstream).
#[test]
fn a_maxwell_2_has_no_limiter_and_no_timer() {
    let rig = Rig::new(&format!("dongle 3329 4b28\n{}", second_read()));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.peripheral.name.as_deref(), Some("Audeze Maxwell 2"));
    assert_eq!(s.battery(), Some(&battery(percent(83), None, 0)));
    assert_eq!(s.extras[0].reading, read(WriteState::Confirmed(1), 0));
    assert!(matches!(s.power_off, Reading::Unsupported { .. }));
    assert!(matches!(s.volume_limiter, Reading::Unsupported { .. }));
    assert!(rig.recorded.finished());
    assert!(matches!(
        rig.set("dongle 3329 4b28\n", HeadsetSetting::PowerOff(15)),
        Err(ApiError::Refused { .. })
    ));
}

#[test]
fn a_maxwell_2_that_is_off_is_off() {
    let off = out(0x80, &[0xD6, 0x0C, 0])
        + &out(0, &[0xD6, 0x0C, 0])
        + &reply_on(0, &[(0x5B, &[0xD6, 0x0C, 2])]);
    let rig = Rig::new(&format!("dongle 3329 4b29\n{off}"));
    assert_eq!(rig.one().state, HeadsetState::Off);
}

#[test]
fn the_noise_filter_is_written_once_and_read_back() {
    let change = |says| {
        battery_is(83)
            + &out(0x80, &[0, 9, 0x24, 0, 0])
            + &reply(&[(0x5B, &[0, 9, 0x24, 0, 0])])
            + &key(0x24, says)
    };
    for (says, outcome) in [
        (0, WriteOutcome::Confirmed),
        (2, WriteOutcome::NotConfirmed),
    ] {
        let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
        let setting = HeadsetSetting::Extra(Extra::NoiseFilter, 0);
        assert_eq!(
            rig.set(&format!("{DONGLE}{}", change(says)), setting),
            Ok(outcome)
        );
        assert_eq!(
            rig.one().extras[0].reading.value().map(|v| *v.shown()),
            Some(says)
        );
        assert!(rig.recorded.finished());
    }
}

// derived-upstream: audezectl f6dc2c5 `docs/PROTOCOL.md` L201 (Audeze's Android app 1.0.119): 0 to 15, 0 is off.
#[test]
fn the_voice_prompts_have_a_loudness() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let quiet = battery_is(83)
        + &out(0x80, &[0, 9, 0x20, 0, 0])
        + &reply(&[(0x5B, &[0, 9, 0x20, 0, 0])])
        + &key(0x20, 0);
    let setting = HeadsetSetting::Extra(Extra::VoicePrompts, 0);
    assert_eq!(
        rig.set(&format!("{DONGLE}{quiet}"), setting),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
    for m in MODELS.iter().filter(|m| m.maker == "Audeze") {
        let allowed =
            |v| session::Session::allowed(m, HeadsetSetting::Extra(Extra::VoicePrompts, v), false);
        assert_eq!(allowed(15).is_ok(), m.name == "Maxwell", "{}", m.name);
        assert!(allowed(16).is_err());
    }
}

#[test]
fn a_noise_filter_is_only_where_the_model_has_one_and_takes_only_its_values() {
    for m in MODELS {
        let allowed =
            |v| session::Session::allowed(m, HeadsetSetting::Extra(Extra::NoiseFilter, v), false);
        assert_eq!(allowed(2).is_ok(), m.maker == "Audeze", "{}", m.name);
        assert!(allowed(3).is_err());
    }
}

// The noise filter goes with the headset, as every value (rule A2).
#[test]
fn a_noise_filter_of_a_headset_that_is_gone_is_stale() {
    let rig = Rig::new(&format!("{DONGLE}{}", all_read()));
    let s = rig.again(&format!("{DONGLE}unplug\n"));
    assert_eq!(
        s.extras[0].reading,
        read(WriteState::Confirmed(2), 0).make_stale(at(1000))
    );
}

// The rule for Linux is for interface 5, which a Maxwell 2 has while it is on. The other one stays closed, and that is
// nothing the person should mend.
#[test]
#[cfg(not(windows))]
fn a_closed_interface_0_means_that_the_headset_seems_off() {
    let rig = Rig::new("dongle 3329 4b28\ninterface 0\ndenied\n");
    assert_eq!(rig.one().state, HeadsetState::SeemsOff);
    assert_eq!(
        rig.set(
            "dongle 3329 4b28\ninterface 0\ndenied\n",
            HeadsetSetting::Equalizer(2)
        ),
        Err(ApiError::NotConnected)
    );
    let on = Rig::new("dongle 3329 4b28\ninterface 5\ndenied\n").one();
    assert_eq!(on.state, HeadsetState::NoAccess);
    assert_eq!(on.no_access, NO_ACCESS);
}
