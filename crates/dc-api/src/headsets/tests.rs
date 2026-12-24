use std::sync::Arc;

use dc_core::{Clock, Freshness};
use dc_protocol::headsets::models::MODELS;
use dc_transport::hid::RecordedHid;

use super::*;
use crate::{ApiError, WriteOutcome};

const T0: i64 = 1_797_900_000_000;

/// A headset played from a recording, once it was read for the first time.
struct Rig {
    headsets: Headsets,
    recorded: RecordedHid,
    clock: Clock,
}

impl Rig {
    fn new(recording: &str) -> Self {
        let recorded = RecordedHid::parse(recording).unwrap();
        let clock = Clock::fixed(Timestamp::from_millis(T0));
        let headsets = Headsets::on(
            Box::new(recorded.clone()),
            [7; 32],
            clock.clone(),
            Arc::new(|| {}),
        )
        .unwrap();
        let rig = Self {
            headsets,
            recorded,
            clock,
        };
        rig.headsets.listed().wait().unwrap();
        rig
    }

    fn one(&self) -> HeadsetSnapshot {
        let mut all = self.headsets.snapshots();
        assert_eq!(all.len(), 1);
        all.remove(0)
    }

    /// Reads it again a second later, with more of the recording.
    fn again(&self, recording: &str) -> HeadsetSnapshot {
        self.recorded.then(recording).unwrap();
        self.clock.advance(1000);
        self.headsets.refresh();
        self.headsets.listed().wait().unwrap();
        self.one()
    }

    fn set(&self, recording: &str, setting: HeadsetSetting) -> Result<WriteOutcome, ApiError> {
        self.recorded.then(recording).unwrap();
        self.headsets.set(&self.one().peripheral.id, setting).wait()
    }
}

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(T0.saturating_add(ms))
}

fn read<T>(value: T, ms: i64) -> Reading<T> {
    Reading::Value {
        value,
        freshness: Freshness::Snapshot { read_at: at(ms) },
    }
}

fn battery(charge: Charge, charging: Option<bool>, ms: i64) -> Reading<PeripheralBattery> {
    read(PeripheralBattery { charge, charging }, ms)
}

fn percent(p: u8) -> Charge {
    Charge::Percent(Percent::new(p).unwrap())
}

const NOVA: &str = "dongle 1038 227e\n";
/// derived-upstream: the layout of docs/headset-id-audit.md, "Frames": 80 %, on battery,
/// game 100, chat 60; sidetone 1; 30 minutes.
const NOVA_READ: &str = "
out 00 b0
in b0 03 50 03 64 3c 00 00 00 00
out 00 20
in b7 50          # an event in between
in 20 07 01 00
out 00 a0
in a0 1e 03 00
";

#[test]
fn a_nova_7_is_read_in_full() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.peripheral.link, LinkState::Connected { since: at(0) });
    assert_eq!(
        s.peripheral.name.as_deref(),
        Some("SteelSeries Arctis Nova 7 Gen 2")
    );
    assert_eq!(
        (s.peripheral.kind, s.peripheral.source),
        (Kind::Headset, Source::HeadsetDongle)
    );
    assert_eq!(s.battery(), Some(&battery(percent(80), Some(false), 0)));
    assert_eq!(
        s.balance,
        read(
            Balance {
                game: 100,
                chat: 60
            },
            0
        )
    );
    assert_eq!(s.sidetone, read(WriteState::Confirmed(1), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(30), 0));
    assert!(!s.sidetone_said_on_change);
    assert!(rig.recorded.finished());
    assert_eq!(rig.headsets.peripherals(), [s.peripheral]);
}

// Rule A2: nothing of a headset that went off stays current. The dongle repeats the old level.
#[test]
fn a_headset_that_is_switched_off_has_only_stale_values() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let s = rig.again(&format!("{NOVA}out 00 b0\nin b0 02 50 03 64 3c\n"));
    assert_eq!(s.state, HeadsetState::Off);
    assert_eq!(
        s.peripheral.link,
        LinkState::NotConnected {
            last_seen: Some(at(1000))
        }
    );
    let stale = Freshness::Stale { since: at(1000) };
    for f in [
        s.battery().and_then(freshness),
        freshness(&s.sidetone),
        freshness(&s.power_off),
        freshness(&s.balance),
    ] {
        assert_eq!(f, Some(stale));
    }
    let s = rig.again(&format!("{NOVA}{NOVA_READ}"));
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.peripheral.link, LinkState::Connected { since: at(2000) });
    assert_eq!(
        freshness(&s.sidetone),
        Some(Freshness::Snapshot { read_at: at(2000) })
    );
}

fn freshness<T>(r: &Reading<T>) -> Option<Freshness> {
    match r {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

#[test]
fn a_headset_that_was_off_from_the_start_has_no_level_and_never_0() {
    let rig = Rig::new(&format!("{NOVA}out 00 b0\nin b0 01 00 00 64 64\n"));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::Off);
    assert_eq!(s.battery(), Some(&Reading::Error(ReadError::NotConnected)));
    assert_eq!(s.balance, Reading::Error(ReadError::NotConnected));
}

#[test]
fn an_unplugged_dongle_keeps_its_entry_and_comes_back() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let id = rig.one().peripheral.id;
    rig.recorded.unplug();
    rig.clock.advance(1000);
    rig.headsets.refresh();
    rig.headsets.listed().wait().unwrap();
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::Unplugged);
    assert!(!s.peripheral.has_current_value());
    assert_eq!(
        rig.headsets.set(&id, HeadsetSetting::Sidetone(1)).wait(),
        Err(ApiError::NotConnected)
    );
    let s = rig.again(&format!("{NOVA}{NOVA_READ}"));
    assert_eq!((s.state, s.peripheral.id), (HeadsetState::On, id));
}

#[test]
fn a_dongle_pulled_out_while_it_is_read_is_unplugged() {
    let rig = Rig::new(&format!("{NOVA}out 00 b0\nunplug\n"));
    assert_eq!(rig.one().state, HeadsetState::Unplugged);
}

#[test]
fn without_access_nothing_is_read_and_the_reason_says_what_to_do() {
    let rig = Rig::new(&format!("{NOVA}denied\n"));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::NoAccess);
    assert_eq!(s.battery(), Some(&Reading::Error(ReadError::NotConnected)));
    assert_eq!(
        rig.headsets
            .set(&s.peripheral.id, HeadsetSetting::Sidetone(1))
            .wait(),
        Err(ApiError::Refused { reason: NO_ACCESS })
    );
    // The file the text names is the one the packages install.
    if cfg!(not(windows)) {
        assert!(NO_ACCESS.contains("60-device-center-headsets.rules"));
    }
    let s = rig.again(&format!("{NOVA}{NOVA_READ}"));
    assert_eq!(s.state, HeadsetState::On);
}

#[test]
fn the_systems_own_level_is_used_and_needs_no_access() {
    let void = "dongle 1b1c 0a51\nsystem Discharging 62\n";
    // No `out`: a question would be an error.
    let rig = Rig::new(void);
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.battery(), Some(&battery(percent(62), Some(false), 0)));

    let rig = Rig::new(&format!("{void}denied\n"));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::NoAccess);
    assert_eq!(s.battery(), Some(&battery(percent(62), Some(false), 0)));
    assert_eq!(s.peripheral.link, LinkState::Connected { since: at(0) });
    let s = rig.again(&format!("{void}denied\n"));
    assert_eq!(s.peripheral.link, LinkState::Connected { since: at(0) });
}

#[test]
fn the_systems_placeholder_is_not_used_and_the_dongle_is_asked() {
    let rig = Rig::new("dongle 1b1c 0a51\nsystem Unknown 100\nout c9 64\nin 64 00 00 33 00\n");
    assert_eq!(rig.one().state, HeadsetState::Off);
}

#[test]
fn a_headset_that_does_not_answer_says_so() {
    let rig = Rig::new("dongle 03f0 018b\nout 06 ff bb 02\n");
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::NoAnswer);
    assert_eq!(s.battery(), Some(&Reading::Error(ReadError::NoReply)));
}

// ---- changes: only the headset's own answer counts (rule A5)

/// The question whether a Nova 7 is on, around a change.
const NOVA_ON: &str = "out 00 b0\nin b0 03 50 03 64 3c 00\n";

fn nova_sidetone(after: &str) -> String {
    format!("{NOVA}{NOVA_ON}out 00 39 02\nout 00 09\n{NOVA_ON}out 00 20\n{after}")
}

#[test]
fn a_change_is_confirmed_by_reading_it_back() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let setting = HeadsetSetting::Sidetone(2);
    assert_eq!(
        rig.set(&nova_sidetone("in 20 07 02 00\n"), setting),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(rig.one().sidetone, read(WriteState::Confirmed(2), 0));
    assert!(rig.recorded.finished());

    let timer =
        format!("{NOVA}{NOVA_ON}out 00 a3 0f\nout 00 09\n{NOVA_ON}out 00 a0\nin a0 0f 03 00\n");
    assert_eq!(
        rig.set(&timer, HeadsetSetting::PowerOff(15)),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(rig.one().power_off, read(WriteState::Confirmed(15), 0));
}

#[test]
fn a_change_that_is_not_there_afterwards_is_not_confirmed() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let not = |requested, last_confirmed| {
        read(
            WriteState::NotConfirmed {
                requested,
                last_confirmed,
            },
            0,
        )
    };
    // It still says 1.
    assert_eq!(
        rig.set(
            &nova_sidetone("in 20 07 01 00\n"),
            HeadsetSetting::Sidetone(2)
        ),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert_eq!(rig.one().sidetone, not(2, 1));
    // It says nothing.
    assert_eq!(
        rig.set(&nova_sidetone(""), HeadsetSetting::Sidetone(2)),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert_eq!(rig.one().sidetone, not(2, 1));
}

// docs/headset-id-audit.md, "Open point": no capture of a Nova 7 Gen 2 answering 0xA0 is known. If it
// stays silent, the new time is not confirmed and the reading keeps the time confirmed before it.
#[test]
fn a_timer_whose_read_back_stays_silent_is_not_confirmed() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let silent = format!("{NOVA}{NOVA_ON}out 00 a3 0f\nout 00 09\n{NOVA_ON}out 00 a0\n");
    assert_eq!(
        rig.set(&silent, HeadsetSetting::PowerOff(15)),
        Ok(WriteOutcome::NotConfirmed)
    );
    let state = WriteState::NotConfirmed {
        requested: 15,
        last_confirmed: 30,
    };
    assert_eq!(rig.one().power_off, read(state, 0));
    // Asked again a minute later it is silent too: then no time is known, neither the old nor the new.
    let s = rig.again(&format!(
        "{NOVA}{NOVA_ON}out 00 20\nin 20 07 01 00\nout 00 a0\n"
    ));
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.power_off, Reading::Error(ReadError::NoReply));
}

// The dongle would take the setting and repeat it although no headset heard it.
#[test]
fn nothing_is_sent_to_a_headset_that_is_off() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let off = format!("{NOVA}out 00 b0\nin b0 02 50 03 64 3c\n");
    assert_eq!(
        rig.set(&off, HeadsetSetting::Sidetone(2)),
        Err(ApiError::NotConnected)
    );
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::Off);
    assert_eq!(
        freshness(&s.sidetone),
        Some(Freshness::Stale { since: at(0) })
    );
}

// The headset may have taken it, so this is no "not connected; try again".
#[test]
fn a_link_lost_after_a_change_was_sent_is_not_confirmed() {
    for lost in ["unplug\n", "out 00 09\nout 00 b0\nin b0 02 50 03 64 3c\n"] {
        let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
        let change = format!("{NOVA}{NOVA_ON}out 00 39 02\n{lost}");
        assert_eq!(
            rig.set(&change, HeadsetSetting::Sidetone(2)),
            Ok(WriteOutcome::NotConfirmed),
            "{lost}"
        );
        let Reading::Value { value, freshness } = rig.one().sidetone else {
            panic!("no value");
        };
        assert_eq!(freshness, Freshness::Stale { since: at(0) });
        assert_eq!(
            value,
            WriteState::NotConfirmed {
                requested: 2,
                last_confirmed: 1
            }
        );
    }
}

#[test]
fn a_battery_out_of_range_does_not_make_the_headset_off() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let odd = nova_sidetone("in 20 07 02 00\n").replace("b0 03 50", "b0 03 7f");
    assert_eq!(
        rig.set(&odd, HeadsetSetting::Sidetone(2)),
        Ok(WriteOutcome::Confirmed)
    );
}

#[test]
fn values_and_models_that_do_not_fit_are_refused_before_anything_is_sent() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    for (setting, what) in [
        (HeadsetSetting::Sidetone(4), "sidetone level"),
        (HeadsetSetting::PowerOff(17), "power-off time"),
    ] {
        assert_eq!(rig.set(NOVA, setting), Err(ApiError::InvalidValue { what }));
    }
    let rig = Rig::new("dongle 1038 2202\nout 00 b0\nin b0 03 02 03 64 64\n");
    let s = rig.one();
    assert_eq!(
        s.battery(),
        Some(&battery(Charge::Level(Level::Normal), Some(false), 0))
    );
    let Reading::Unsupported { reason } = &s.sidetone else {
        panic!("{:?}", s.sidetone);
    };
    let refused = rig.set("dongle 1038 2202\n", HeadsetSetting::Sidetone(1));
    assert_eq!(refused.unwrap_err().to_string(), *reason);
    let unknown = dc_core::DeviceId::from_bytes([9; 16]);
    assert_eq!(
        rig.headsets
            .set(&unknown, HeadsetSetting::Sidetone(1))
            .wait(),
        Err(ApiError::DeviceUnknown)
    );
}

// ---- Logitech

/// observed: Logitech G933 (0A5B), Windows, ashkitten/g933-utils cb79d38
/// `notes/logitechgaming_startup.pcapng`: where 1F20 is (index 8, version 3), its battery (3698 mV on
/// battery) and the sidetone answer (0A). The place of 8300 and the two readings come from notes.txt of
/// the same project, in the same form.
const G933: &str = "dongle 046d 0a5b\n";
const G933_FEATURES: &str = "
out 11 ff 00 0d 1f 20
in 11 ff 00 0d 08 00 03 00 00 00 00 00 00 00 00 00 00 00 00 00
out 11 ff 00 0d 83 00
in 11 ff 00 0d 07 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
";
const G933_READ: &str = "
out 11 ff 08 0d
in 11 ff 08 01 0e 73 01 00          # the answer to Linux's own question
in 11 ff 08 0d 0e 72 01 00 00 00 00 00 00 00 00 00 00 00 00 00
out 11 ff 07 0d
in 11 ff 07 0d 0a 00 00 00
out 11 ff 08 1d
in 11 ff 08 1d 05 00 00 00
";

#[test]
fn a_g933_is_read_in_words_and_its_features_are_looked_up_once() {
    let rig = Rig::new(&format!("{G933}{G933_FEATURES}{G933_READ}"));
    let s = rig.one();
    assert_eq!(
        s.battery(),
        Some(&battery(Charge::Level(Level::Normal), Some(false), 0))
    );
    assert_eq!(s.sidetone, read(WriteState::Confirmed(10), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(5), 0));
    assert!(matches!(s.balance, Reading::Unsupported { .. }));
    let s = rig.again(&format!("{G933}{G933_READ}"));
    assert_eq!(s.state, HeadsetState::On);
    assert!(rig.recorded.finished());
}

#[test]
fn a_g933_change_needs_the_answer_and_the_read_back() {
    let rig = Rig::new(&format!("{G933}{G933_FEATURES}{G933_READ}"));
    // observed: notes/logitechgaming_sidetone_up_down.pcapng: the headset repeats the level.
    let change =
        "out 11 ff 07 1d 02\nin 11 ff 07 1d 02 00\nout 11 ff 07 0d\nin 11 ff 07 0d 02 00\n";
    assert_eq!(
        rig.set(&format!("{G933}{change}"), HeadsetSetting::Sidetone(2)),
        Ok(WriteOutcome::Confirmed)
    );
    let refused = "out 11 ff 08 2d 0a\nin 11 ff ff 08 2d 05 00\n";
    assert_eq!(
        rig.set(&format!("{G933}{refused}"), HeadsetSetting::PowerOff(10)),
        Err(ApiError::Refused {
            reason: "the headset refused the change; it may be switched off"
        })
    );
    // Refusing one value does not make it a headset that is off.
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(
        s.power_off,
        read(
            WriteState::NotConfirmed {
                requested: 10,
                last_confirmed: 5
            },
            0
        )
    );
    let gone = "out 11 ff 08 0d\nin 11 ff ff 08 0d 05 00\n";
    assert_eq!(rig.again(&format!("{G933}{gone}")).state, HeadsetState::Off);
}

#[test]
fn a_g933_that_is_off_or_charging() {
    let off = "out 11 ff 08 0d\nin 11 ff 08 0d 00 00 00 00\n";
    let rig = Rig::new(&format!("{G933}{G933_FEATURES}{off}"));
    assert_eq!(rig.one().state, HeadsetState::Off);
    // observed: notes/interrupt_plugged_in.pcapng, 3882 mV while charging.
    let charging = G933_READ.replace("0e 72 01", "0f 2a 03");
    let s = rig.again(&format!("{G933}{charging}"));
    assert_eq!(
        s.battery(),
        Some(&Reading::Unsupported {
            reason: LEVEL_WHILE_CHARGING.to_owned()
        })
    );
    let s = rig.again(&format!("{G933}{off}"));
    assert_eq!(s.battery(), Some(&Reading::Error(ReadError::NotConnected)));
}

#[test]
fn an_old_battery_feature_has_no_timer() {
    let old = G933_FEATURES.replace("08 00 03", "08 00 00");
    let read = G933_READ.split("out 11 ff 08 1d").next().unwrap();
    let rig = Rig::new(&format!("{G933}{old}{read}"));
    assert_eq!(
        rig.one().power_off,
        Reading::Unsupported {
            reason: NO_TIMER.to_owned()
        }
    );
}

#[test]
fn with_the_systems_level_a_g935_is_asked_for_its_sidetone_only() {
    let g935 = "dongle 046d 0a87\nsystem Discharging 43\n";
    let rig = Rig::new(&format!(
        "{g935}{G933_FEATURES}out 11 ff 07 0d\nin 11 ff 07 0d 00 00\n"
    ));
    let s = rig.one();
    assert_eq!(
        s.battery(),
        Some(&battery(Charge::Level(Level::Normal), Some(false), 0))
    );
    assert_eq!(s.sidetone, read(WriteState::Confirmed(0), 0));
    assert!(rig.recorded.finished());
}

// ---- HyperX

#[test]
fn a_cloud_two_is_read_and_its_timer_is_changed() {
    let cloud = "dongle 03f0 018b\n";
    let rig = Rig::new(&format!(
        "{cloud}out 06 ff bb 02\nin 06 ff bb 02 00 0f 3c 47 00\n\
         out 06 ff bb 03\nin 06 ff bb 03 01\nout 06 ff bb 07\nin 06 ff bb 07 14\n"
    ));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(71), Some(true), 0)));
    assert_eq!(s.power_off, read(WriteState::Confirmed(20), 0));
    let change = format!(
        "{cloud}out 06 ff bb 22 0a\nin 06 ff bb 22 0a\nout 06 ff bb 07\nin 06 ff bb 07 0a\n"
    );
    assert_eq!(
        rig.set(&change, HeadsetSetting::PowerOff(10)),
        Ok(WriteOutcome::Confirmed)
    );
}

const CLOUD_THREE: &str = "dongle 03f0 02cc\n";
const CLOUD_THREE_ON: &str = "
out 0c 02 03 01 00 02
in 0c 02 03 01 00 02 02
out 0c 02 03 01 00 06
in 0c 02 03 01 00 06 61 10 0d
out 0c 02 03 01 00 48
in 0c 02 03 01 00 48 00
";

// It cannot be asked for its sidetone here; the report it sends by itself is the confirmation.
#[test]
fn a_cloud_three_s_confirms_a_change_with_its_own_report() {
    let rig = Rig::new(&format!("{CLOUD_THREE}{CLOUD_THREE_ON}"));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(97), Some(false), 0)));
    assert_eq!(s.sidetone, Reading::Error(ReadError::NotReported));
    assert!(s.sidetone_said_on_change);
    let change =
        |answer: &str| format!("{CLOUD_THREE}{CLOUD_THREE_ON}out 0c 02 03 00 00 0d 01\n{answer}");
    assert_eq!(
        rig.set(&change(""), HeadsetSetting::Sidetone(1)),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert_eq!(rig.one().sidetone, Reading::Error(ReadError::NotReported));
    assert_eq!(
        rig.set(
            &change("in 0d 02 03 00 05 01\n"),
            HeadsetSetting::Sidetone(1)
        ),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(rig.one().sidetone, read(WriteState::Confirmed(1), 0));
    // Rule A2: while it was off the setting may have changed, and it will not say so.
    let off = "out 0c 02 03 01 00 02\nin 0c 02 03 01 00 02 00\n";
    let s = rig.again(&format!("{CLOUD_THREE}{off}"));
    assert_eq!(s.state, HeadsetState::Off);
    assert!(matches!(s.sidetone.value(), Some(WriteState::Confirmed(1))));
    let s = rig.again(&format!("{CLOUD_THREE}{CLOUD_THREE_ON}"));
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.sidetone, Reading::Error(ReadError::NotReported));
}

#[test]
fn a_cloud_three_s_that_is_off() {
    let rig = Rig::new(&format!(
        "{CLOUD_THREE}out 0c 02 03 01 00 02\nin 0c 02 03 01 00 02 00\n"
    ));
    assert_eq!(rig.one().state, HeadsetState::Off);
}

// ---- the service

// Rule D4.
// `dcx batteries --passive`: a recording with nothing in it fails any question, so the dongle is not
// opened until it may be, and what was read then is not kept.
#[test]
fn a_passive_reader_opens_no_dongle_until_it_may() {
    let recorded = RecordedHid::parse(NOVA).unwrap();
    let clock = Clock::fixed(at(0));
    let bus = Box::new(recorded.clone());
    let headsets = Headsets::with(bus, [7; 32], clock, Arc::new(|| {}), false).unwrap();
    let one = || {
        headsets.listed().wait().unwrap();
        headsets.snapshots().remove(0)
    };
    let needs_app = Reading::Unsupported {
        reason: crate::json::APP_NOT_RUNNING.to_owned(),
    };
    let s = one();
    assert_eq!(s.battery(), Some(&needs_app));
    assert_eq!(s.peripheral.link, LinkState::Connected { since: at(0) });
    let json = crate::json::batteries_without_app(&[], &headsets.peripherals(), None);
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    let part = &json["devices"][0]["parts"][0]["reading"];
    assert_eq!(part["error"], "app-not-running");

    recorded.then(&format!("{NOVA}{NOVA_READ}")).unwrap();
    assert_eq!(one().battery(), Some(&needs_app));
    assert!(!recorded.finished(), "the dongle was asked");
    headsets.open_dongles(true);
    let s = one();
    assert_eq!(s.battery(), Some(&battery(percent(80), Some(false), 0)));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(1), 0));
    assert!(recorded.finished());

    headsets.open_dongles(false);
    let s = one();
    assert_eq!(s.battery(), Some(&needs_app));
    assert_eq!(s.sidetone, Reading::Error(ReadError::NotReadYet));
    // The system's own level needs no dongle.
    recorded
        .then(&format!("{NOVA}system Discharging 64\n"))
        .unwrap();
    headsets.refresh();
    assert_eq!(one().battery(), Some(&battery(percent(64), Some(false), 0)));
}

#[test]
fn stopping_is_prompt() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let started = std::time::Instant::now();
    drop(rig.headsets);
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
}

// Rule A10: the readings and the choices follow the model's row.
#[test]
fn a_new_snapshot_offers_what_the_model_has() {
    for m in MODELS {
        let s = HeadsetSnapshot::new(dc_core::DeviceId::from_bytes([1; 16]), m);
        assert_eq!(
            matches!(s.sidetone, Reading::Unsupported { .. }),
            !m.sidetone.is_change()
        );
        assert_eq!(
            s.power_off_choices.is_empty(),
            matches!(s.power_off, Reading::Unsupported { .. })
        );
        assert_eq!(s.power_off_choices, m.power_off_choices);
        for setting in [HeadsetSetting::Sidetone(1), HeadsetSetting::PowerOff(5)] {
            let offered = match setting {
                HeadsetSetting::Sidetone(_) => m.sidetone,
                HeadsetSetting::PowerOff(_) => m.power_off,
            };
            assert_eq!(
                session::Session::allowed(m, setting).is_ok(),
                offered.is_change(),
                "{}",
                m.name
            );
        }
    }
}
