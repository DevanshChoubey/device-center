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
out 00 32 00      # its equalizers, which say nothing here
out 00 32 01
out 00 32 02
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

// derived-upstream: Sapd/HeadsetControl 17fc34f, `corsair_virtuoso_xt.hpp` L27-L58 and `corsair_void_v2w.hpp` L309-L344; battery-hub/battery-hub b4062f7d,
// `src/main/hid/drivers/table.js` L1077-L1093.
#[test]
fn the_newer_corsair_headsets_tell_their_battery() {
    let one = |script: &str| Rig::new(script).one();
    let xt = "dongle 1b1c 0a64\nout 02 09 02 0f\n";
    // The volume wheel, and an answer to another program, come first.
    let s = one(&format!(
        "{xt}in 0e 01 02 00\nin 01 01 02 00 01 00\nin 01 01 02 00 8f 02\nout 02 09 02 10\nin 01 01 02 00 01 00\n\
         out 02 09 02 46\nout 02 09 02 0d\nout 02 09 02 02\n"
    ));
    // Its settings are asked for since 2026-12-29 (`tests/corsair.rs`); this one does not say them.
    assert_eq!(s.battery(), Some(&battery(percent(65), Some(true), 0)));
    assert_eq!(s.sidetone, Reading::Error(ReadError::NoReply));
    let s = one(&format!("{xt}in 01 00 02 05 00 00\n"));
    assert_eq!(s.state, HeadsetState::Off);
    let s = one(xt);
    assert_eq!(s.state, HeadsetState::NoAnswer);
    let v2 = "dongle 1b1c 2a08\nout 02 08 02 13\nin 01 00 02 00 05 04\nout 02 08 02 12\nin 01 00 02 00 08 2a\nout 02 09 02 12\n";
    let s = one(&format!(
        "{v2}in 01 01 02 00 07 2a\nout 02 09 02 0f\nin 01 01 02 00 e8 03\nout 02 09 02 10\nin 01 01 02 00 02 00\n"
    ));
    assert_eq!(s.battery(), Some(&battery(percent(100), Some(false), 0)));
    let s = one(&format!("{v2}in 01 00 02 05 00 00\n"));
    assert_eq!(s.state, HeadsetState::Off);
}

#[test]
fn a_headset_that_does_not_answer_says_so() {
    let rig = Rig::new("dongle 03f0 018b\nout 06 ff bb 02\n");
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::NoAnswer);
    assert_eq!(s.battery(), Some(&Reading::Error(ReadError::NoReply)));
}

// derived-upstream: the layouts of docs/headset-id-audit.md, "Frames".
#[test]
fn an_older_arctis_has_a_battery_and_no_word_about_charging() {
    let one = Rig::new("dongle 1038 12b3\nout 06 12\nin 06 12 03 57 00 00 00 00\n");
    let s = one.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.battery(), Some(&battery(percent(87), None, 0)));
    assert!(matches!(s.sidetone, Reading::Unsupported { .. }));
    assert!(matches!(s.power_off, Reading::Unsupported { .. }));
    assert!(matches!(s.balance, Reading::Unsupported { .. }));
    let s = one.again("dongle 1038 12b3\nout 06 12\nin 06 12 01 57 00 00 00 00\n");
    assert_eq!(s.state, HeadsetState::Off);

    let seven = "dongle 1038 12ad\nout 06 14\nin 06 14 03 00\nout 06 18\nin 06 18 40 00\n";
    let rig = Rig::new(seven);
    assert_eq!(rig.one().battery(), Some(&battery(percent(64), None, 0)));
    assert!(rig.recorded.finished());
}

// derived-upstream: the layouts of docs/headset-id-audit.md, "Frames".
/// An Arctis Pro Wireless that is on, and all its settings: observed as `06 01 0c 00 02 01 0a ...` (Linux-Arctis-Manager 1ccd4e4,
/// `arctis_pro_wireless.yaml` L21-L24); the rest is made up in the layout of `base_arctis_pro_wireless.yaml` L139-L160.
const PRO_ON: &str = "dongle 1038 1290\nout 00 41 aa\nin 04 02 00\nout 00 40 aa\nin 01 00 00\n";
const PRO_SAYS: &str = "in 06 01 0c 00 02 01 0a 00 00 00 00 1e 00 01 00 06 06 06 06 06 00\n";

#[test]
fn an_arctis_pro_is_asked_for_its_battery_only_while_it_is_connected() {
    let rig = Rig::new(&format!("{PRO_ON}out 00 12 aa\n{PRO_SAYS}"));
    let low = Charge::Level(Level::Low);
    assert_eq!(rig.one().battery(), Some(&battery(low, None, 0)));
    assert!(rig.recorded.finished());
    let away = Rig::new("dongle 1038 1290\nout 00 41 aa\nin 02 02 00\n");
    assert_eq!(away.one().state, HeadsetState::Off);
    assert!(away.recorded.finished());
}

/// What finds the features of a PRO X 2: the bridge, whether it is connected, and the headset's three.
const PRO_X_2: &str = "dongle 046d 0af7
out 51 05 00 00 0d 00 03
in 51 06 00 00 0d 03 00 01
out 51 03 00 03 0d
in 51 08 00 03 0d 03 7a 00 01 01
out 51 0a 00 03 1d 00 05 00 00 0d 01 04
in 51 03 00 03 1d
in 51 0b 00 03 10 00 06 00 00 0d 04 00 02
out 51 0a 00 03 1d 00 05 00 00 0d 06 04
in 51 0b 00 03 10 00 06 00 00 0d 07 00 01
out 51 0a 00 03 1d 00 05 00 00 0d 01 08
in 51 0b 00 03 10 00 06 00 00 0d 06 00 01
out 51 08 00 03 1d 00 03 00 04 0d
in 51 0b 00 03 10 00 06 00 04 0d 3b 3b 00
";

// derived-upstream: the values are those of a real one (csmarvz/g-lite 584433c, docs/reports/prox2-0af7-20261211-0039.txt
// L36-L59), in the frames of docs/headset-id-audit.md.
#[test]
fn a_pro_x_2_has_a_battery_a_sidetone_and_a_timer() {
    let rig = Rig::new(&format!(
        "{PRO_X_2}out 51 08 00 03 1d 00 03 00 07 0d
in 51 0b 00 03 10 00 06 00 07 0d 01 01 00
out 51 08 00 03 1d 00 03 00 06 0d
in 51 09 00 03 10 00 04 00 06 0d 0a
out 51 0a 00 03 1d 00 05 00 00 0d 06 36
in 51 0b 00 03 10 00 06 00 00 0d 00 00 00
"
    ));
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(s.battery(), Some(&battery(percent(59), Some(false), 0)));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(0), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(10), 0));
    assert!(rig.recorded.finished());

    // A change: it is still connected, then the change, then the question for it again.
    let on = "dongle 046d 0af7
out 51 03 00 03 0d
in 51 08 00 03 0d 03 7a 00 01 01
out 51 08 00 03 1d 00 03 00 04 0d
in 51 0b 00 03 10 00 06 00 04 0d 3b 3b 00
";
    let level = "out 51 0a 00 03 1d 00 05 00 07 1d 01 32
in 51 03 00 03 1d
in 51 08 00 03 10 00 03 00 07 1d
out 51 08 00 03 1d 00 03 00 07 0d
in 51 0b 00 03 10 00 06 00 07 0d 01 01 32
";
    assert_eq!(
        rig.set(&format!("{on}{level}"), HeadsetSetting::Sidetone(50)),
        Ok(WriteOutcome::Confirmed)
    );
    // It keeps its old time.
    let timer = "out 51 09 00 03 1d 00 04 00 06 1d 05
in 51 08 00 03 10 00 03 00 06 1d
out 51 08 00 03 1d 00 03 00 06 0d
in 51 09 00 03 10 00 04 00 06 0d 0a
";
    assert_eq!(
        rig.set(&format!("{on}{timer}"), HeadsetSetting::PowerOff(5)),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert!(rig.recorded.finished());
}

#[test]
fn a_pro_x_2_that_is_off_is_off_and_not_asked_more() {
    let rig = Rig::new(
        "dongle 046d 0af7
out 51 05 00 00 0d 00 03
in 51 06 00 00 0d 03 00 01
out 51 03 00 03 0d
in 51 08 00 03 0d 03 7a 00 00 01
",
    );
    assert_eq!(rig.one().state, HeadsetState::Off);
    assert!(rig.recorded.finished());
    // A dongle with its bridge elsewhere: everything else would go to the wrong place.
    let odd = Rig::new("dongle 046d 0af7\nout 51 05 00 00 0d 00 03\nin 51 06 00 00 0d 04 00 01\n");
    assert_eq!(odd.one().state, HeadsetState::NoAnswer);
    assert!(odd.recorded.finished());
}

// The level is asked only of an Arctis 7 that says it is connected: it is an old one otherwise.
#[test]
fn an_arctis_7_that_is_not_connected_is_not_asked_for_its_level() {
    let asked = |connection: &str| {
        let rig = Rig::new(&format!(
            "dongle 1038 1260\nout 06 14\nin 06 14 {connection} 00\n"
        ));
        assert!(rig.recorded.finished());
        rig.one()
    };
    assert_eq!(asked("01").state, HeadsetState::Off);
    let unknown = asked("02");
    assert_eq!(
        unknown.battery(),
        Some(&Reading::Error(ReadError::NotReported))
    );
}

// ---- changes: only the headset's own answer counts (rule A5)

/// The question whether a Nova 7 is on, around a change. `09` has it keep the change: only once it said that it has it.
const NOVA_ON: &str = "out 00 b0\nin b0 03 50 03 64 3c 00\n";

fn nova_sidetone(after: &str) -> String {
    format!("{NOVA}{NOVA_ON}out 00 39 02\n{NOVA_ON}out 00 20\n{after}")
}

#[test]
fn a_change_is_confirmed_by_reading_it_back() {
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let setting = HeadsetSetting::Sidetone(2);
    assert_eq!(
        rig.set(&nova_sidetone("in 20 07 02 00\nout 00 09\n"), setting),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(rig.one().sidetone, read(WriteState::Confirmed(2), 0));
    assert!(rig.recorded.finished());

    let timer =
        format!("{NOVA}{NOVA_ON}out 00 a3 0f\n{NOVA_ON}out 00 a0\nin a0 0f 03 00\nout 00 09\n");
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
    let silent = format!("{NOVA}{NOVA_ON}out 00 a3 0f\n{NOVA_ON}out 00 a0\n");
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
    for lost in ["unplug\n", "out 00 b0\nin b0 02 50 03 64 3c\n"] {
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
    let odd = nova_sidetone("in 20 07 02 00\nout 00 09\n").replace("b0 03 50", "b0 03 7f");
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

/// It has neither the equalizer nor the lights: asked for once.
const G933_NO_MORE: &str = "
out 11 ff 00 0d 83 10
in 11 ff 00 0d 00 00 00 00
out 11 ff 00 0d 80 70
in 11 ff 00 0d 00 00 00 00
";

#[test]
fn a_g933_is_read_in_words_and_its_features_are_looked_up_once() {
    let rig = Rig::new(&format!("{G933}{G933_FEATURES}{G933_READ}{G933_NO_MORE}"));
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
    let rig = Rig::new(&format!("{G933}{G933_FEATURES}{G933_READ}{G933_NO_MORE}"));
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
    let s = rig.again(&format!("{G933}{charging}{G933_NO_MORE}"));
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
fn with_the_systems_level_a_g935_is_asked_for_its_settings_only() {
    let g935 = "dongle 046d 0a87\nsystem Discharging 43\n";
    let rig = Rig::new(&format!(
        "{g935}{G933_FEATURES}out 11 ff 07 0d\nin 11 ff 07 0d 00 00\n\
         out 11 ff 08 1d\nin 11 ff 08 1d 0f 00\n{G933_NO_MORE}"
    ));
    let s = rig.one();
    assert_eq!(
        s.battery(),
        Some(&battery(Charge::Level(Level::Normal), Some(false), 0))
    );
    assert_eq!(s.sidetone, read(WriteState::Confirmed(0), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(15), 0));
    assert!(rig.recorded.finished());
}

/// observed: Logitech PRO X Wireless (0ABA), firmware not recorded, 2026-12-06: craftycorvid/famulus
/// 049be0b crates/drivers/tests/recordings/logitech-headset.jsonl L24-L25 and L50-L57: 1F20 is at index 6,
/// version 4; the timer was 30, set to 45 there. The battery, the place of 8300 and its level are ours, in
/// the form of the G933's; 45 is not offered here, so 15 stands for it.
#[test]
fn the_timer_of_a_pro_x_is_set_where_the_headset_says_it_is() {
    let pro = "dongle 046d 0aba\n";
    let rig = Rig::new(&format!(
        "{pro}out 11 ff 00 0d 1f 20\nin 11 ff 00 0d 06 00 04 00\n\
         out 11 ff 00 0d 83 00\nin 11 ff 00 0d 05 00 00 00\n\
         out 11 ff 06 0d\nin 11 ff 06 0d 0f 4f 01 00\n\
         out 11 ff 05 0d\nin 11 ff 05 0d 00 00\n\
         out 11 ff 06 1d\nin 11 ff 06 1d 1e 00\n"
    ));
    assert_eq!(rig.one().power_off, read(WriteState::Confirmed(30), 0));
    let change =
        "out 11 ff 06 2d 0f\nin 11 ff 06 2d 0f 00\nout 11 ff 06 1d\nin 11 ff 06 1d 0f 00\n";
    assert_eq!(
        rig.set(&format!("{pro}{change}"), HeadsetSetting::PowerOff(15)),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(rig.one().power_off, read(WriteState::Confirmed(15), 0));
}

// ---- HyperX

#[test]
fn a_cloud_two_is_read_and_its_timer_is_changed() {
    let cloud = "dongle 03f0 018b\n";
    let rig = Rig::new(&format!(
        "{cloud}out 06 ff bb 02\nin 06 ff bb 02 00 0f 3c 47 00\n\
         out 06 ff bb 03\nin 06 ff bb 03 01\nout 06 ff bb 06\nin 06 ff bb 06 00\n\
         out 06 ff bb 07\nin 06 ff bb 07 14\n"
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
    // derived-doc: lbkeppler/lowerx a427271 README.md L82: a change is echoed with 01 behind it.
    assert_eq!(rig.one().sidetone, read(WriteState::Confirmed(0), 0));
    let sidetone = |now: u8| {
        format!(
            "{cloud}out 06 ff bb 21 01\nin 06 ff bb 21 01 01\nout 06 ff bb 06\nin 06 ff bb 06 0{now}\n"
        )
    };
    for (now, outcome) in [
        (0, WriteOutcome::NotConfirmed),
        (1, WriteOutcome::Confirmed),
    ] {
        assert_eq!(
            rig.set(&sidetone(now), HeadsetSetting::Sidetone(1)),
            Ok(outcome)
        );
    }
}

/// derived-doc: 0zLloen/headset-firmware-re 2d30dba usb-and-hid.md L126-L134 (a real one): on, 85 %, charging,
/// sidetone off, 10 minutes.
const CLOUD_WIRELESS_ON: &str = "
out 66 82
in 66 82 01
out 66 89
in 66 89 10 37 55
out 66 8a
in 66 8a 01
";

#[test]
fn a_cloud_three_wireless_waits_for_the_word_of_the_headset_and_not_of_its_dongle() {
    let cloud = "dongle 03f0 05b7\n";
    let settings = "out 66 84\nin 66 84 00\nout 66 85\nin 66 85 0a\n";
    let rig = Rig::new(&format!("{cloud}{CLOUD_WIRELESS_ON}{settings}"));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(85), Some(true), 0)));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(0), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(10), 0));
    assert_eq!(s.tried, Tried::Seen);
    // Same file L129: `66 02 14` is what the headset sends when it took 20 minutes.
    let timer = "out 66 02 14\nin 66 02 14 00\nout 66 85\nin 66 85 14\n";
    assert_eq!(
        rig.set(
            &format!("{cloud}{CLOUD_WIRELESS_ON}{timer}"),
            HeadsetSetting::PowerOff(20)
        ),
        Ok(WriteOutcome::Confirmed)
    );
    // Without that word nothing is confirmed, whatever the dongle would say.
    assert_eq!(
        rig.set(
            &format!("{cloud}{CLOUD_WIRELESS_ON}out 66 01 01\n"),
            HeadsetSetting::Sidetone(1)
        ),
        Ok(WriteOutcome::NotConfirmed)
    );
    // Same file, 4.4: the dongle answers for a headset that is off, with zeros.
    let s = rig.again(&format!("{cloud}out 66 82\nin 66 82 00\n"));
    assert_eq!(s.state, HeadsetState::Off);
}

/// derived-doc: the frames of `cloud_alpha_replies` (dc-protocol, `hyperx.rs`).
#[test]
fn a_cloud_alpha_is_read_and_its_timer_is_changed() {
    let alpha = "dongle 03f0 098d\n";
    let on = "out 21 bb 03\nin 21 bb 03 02\nout 21 bb 0b\nin 21 bb 0b 2d\n\
              out 21 bb 0c\nin 21 bb 0c 00\n";
    let prompts = "out 21 bb 09\nin 21 bb 09 01\n";
    let rig = Rig::new(&format!(
        "{alpha}{on}out 21 bb 07\nin 21 bb 07 14\n{prompts}"
    ));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(45), Some(false), 0)));
    assert!(matches!(s.sidetone, Reading::Unsupported { .. }));
    let change = "out 21 bb 12 1e\nin 21 bb 12 1e\nout 21 bb 07\nin 21 bb 07 1e\n";
    assert_eq!(
        rig.set(
            &format!("{alpha}{on}{change}"),
            HeadsetSetting::PowerOff(30)
        ),
        Ok(WriteOutcome::Confirmed)
    );
    // The voice prompts are asked for once, and switched.
    let shown = |s: &HeadsetSnapshot| s.extras[0].reading.clone();
    assert_eq!(s.extras[0].offer.what, Extra::VoicePrompts);
    assert_eq!(shown(&s), read(WriteState::Confirmed(1), 0));
    let off = HeadsetSetting::Extra(Extra::VoicePrompts, 0);
    for (says, outcome) in [
        ("01", WriteOutcome::NotConfirmed),
        ("00", WriteOutcome::Confirmed),
    ] {
        let change = format!(
            "{alpha}{on}out 21 bb 13 00\nin 21 bb 13 00\nout 21 bb 09\nin 21 bb 09 {says}\n"
        );
        assert_eq!(rig.set(&change, off), Ok(outcome));
        assert!(rig.recorded.finished());
    }
    assert_eq!(shown(&rig.one()), read(WriteState::Confirmed(0), 0));
    let charging = on.replace("0c 00", "0c 01");
    let s = rig.again(&format!("{alpha}{charging}out 21 bb 07\nin 21 bb 07 1e\n"));
    assert_eq!(
        s.battery(),
        Some(&Reading::Unsupported {
            reason: LEVEL_WHILE_CHARGING.to_owned()
        })
    );
}

/// The audio settings of a Nova 5 with `level` as its sidetone: ten equalizer bands of six bytes and the
/// microphone volume before it (`a_nova_5_has_its_sidetone_after_the_equalizer`, dc-protocol, `nova.rs`).
fn nova_five_audio(level: u8) -> String {
    format!("in 20 {}0f {level:02x} 00\n", "00 ".repeat(60))
}

#[test]
fn a_nova_5_is_changed_without_a_save_and_only_while_it_is_on() {
    let five = "dongle 1038 2232\n";
    let on = "out 00 b0\nin b0 03 00 4c 03 64 64 00\n";
    let timer = "out 00 a0\nin a0 1e 0a 00 00\n";
    let rig = Rig::new(&format!(
        "{five}{on}out 00 20\n{}{timer}out 00 22\n",
        nova_five_audio(0)
    ));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(76), Some(false), 0)));
    assert_eq!((s.sidetone_max, s.tried), (10, Tried::Seen));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(0), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(30), 0));
    let change = format!(
        "{five}{on}out 00 39 07\n{on}out 00 20\n{}",
        nova_five_audio(7)
    );
    assert_eq!(
        rig.set(&change, HeadsetSetting::Sidetone(7)),
        Ok(WriteOutcome::Confirmed)
    );
    let off = "out 00 b0\nin b0 02 00 4c 03 64 64 00\n";
    assert_eq!(
        rig.set(&format!("{five}{off}"), HeadsetSetting::Sidetone(3)),
        Err(ApiError::NotConnected)
    );
}

/// The gain of its microphone (-6 dB), surround sound, "Smiley", and ten gains: 0 dB but for +3 dB in the first.
const NINE_MORE: &str = "
out 00 15
in fa 00 00 00
out 00 17
in 01 00 00 00
out 00 1b
in 03 00 00 00
out 00 13
in 00 00 80 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
";

// Made up, in the layouts of steelmc 7f97b20b, `arctis/src/protocol.rs` L105-L182.
#[test]
fn an_arctis_9_is_changed_only_with_the_firmware_that_is_known() {
    let nine = "dongle 1038 12c2\n";
    let on = "out 00 20\nin aa 01 0f 20 03 00 f8 01 ee 64 64 01\n";
    let known = "out 00 10\nin 01 01 02 00\n";
    let level = |db: &str| format!("out 00 16\nin {db} 00 00 00\n");
    let timer = "out 00 14\nin 07 08 00 00\n";
    let rig = Rig::new(&format!(
        "{nine}{on}{known}{}{known}{timer}{NINE_MORE}",
        level("ee")
    ));
    let s = rig.one();
    assert_eq!(s.sidetone, read(WriteState::Confirmed(1), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(30), 0));
    // Its voltage is not made into a level.
    assert!(!matches!(s.battery(), Some(Reading::Value { .. })));
    let change = format!(
        "{nine}{known}{on}out 00 06 00 f8\n{on}{known}{}",
        level("f8")
    );
    assert_eq!(
        rig.set(&change, HeadsetSetting::Sidetone(2)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(rig.recorded.finished());
    let hour =
        format!("{nine}{known}{on}out 00 04 00 0e 10\n{on}{known}out 00 14\nin 0e 10 00 00\n");
    assert_eq!(
        rig.set(&hour, HeadsetSetting::PowerOff(60)),
        Ok(WriteOutcome::Confirmed)
    );
    // Another firmware, and a headset that is off: nothing is changed.
    let other = format!("{nine}out 00 10\nin 01 02 02 00\n");
    assert!(matches!(
        rig.set(&other, HeadsetSetting::Sidetone(1)),
        Err(ApiError::Refused { .. })
    ));
    let off = format!("{nine}{known}out 00 20\nin aa 02 00 00\n");
    assert_eq!(
        rig.set(&off, HeadsetSetting::Sidetone(1)),
        Err(ApiError::NotConnected)
    );
}

// Made up, in the layouts of Linux-Arctis-Manager 1ccd4e4, `base_arctis_nova_pro_wireless.yaml` L189-L255.
#[test]
fn a_nova_pro_wireless_is_read_and_changed() {
    let pro = "dongle 1038 12e0\n";
    let wireless = |timer: u8, state: u8| {
        format!("out 06 b0\nin 06 b0 00 00 01 02 08 08 05 00 00 0a {timer:02x} 00 08 {state:02x}\n")
    };
    let audio = |level: u8| {
        let bands = "14 ".repeat(10);
        format!("out 06 20\nin 06 20 00 1e 02 00 04 {bands}0a {level:02x} 01 64 64\n")
    };
    let rig = Rig::new(&format!(
        "{pro}{}{}{}out 06 80\n",
        wireless(5, 8),
        audio(1),
        wireless(5, 8)
    ));
    let s = rig.one();
    assert_eq!(
        s.battery(),
        Some(&battery(Charge::Level(Level::Full), Some(false), 0))
    );
    assert_eq!(s.sidetone, read(WriteState::Confirmed(1), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(30), 0));
    assert!(s.settings_not_tried().is_some());
    let on = wireless(5, 8);
    let change = format!("{pro}{on}out 06 39 03\n{on}{0}out 06 09\n{0}", audio(3));
    assert_eq!(
        rig.set(&change, HeadsetSetting::Sidetone(3)),
        Ok(WriteOutcome::Confirmed)
    );
    // 60 minutes are number 6.
    let hour = format!(
        "{pro}{on}out 06 c1 06\n{0}{0}out 06 09\n{0}",
        wireless(6, 8)
    );
    assert_eq!(
        rig.set(&hour, HeadsetSetting::PowerOff(60)),
        Ok(WriteOutcome::Confirmed)
    );
    // It is told to keep only what it said it has, and once: here it has something else, and no 09 goes out.
    let kept = format!("{pro}{on}out 06 39 03\n{on}{}", audio(1));
    assert_eq!(
        rig.set(&kept, HeadsetSetting::Sidetone(3)),
        Ok(WriteOutcome::NotConfirmed)
    );
    let off = format!("{pro}{}", wireless(5, 1));
    assert_eq!(
        rig.set(&off, HeadsetSetting::Sidetone(0)),
        Err(ApiError::NotConnected)
    );
}

// Made up, in the layout of the Nova 5, which the maker's file gives this one too.
#[test]
fn a_nova_3_wireless_answers_as_a_nova_5() {
    let three = "dongle 1038 2269\n";
    let on = "out 00 b0\nin b0 03 00 4c 03 64 64 00\n";
    let timer = "out 00 a0\nin a0 1e 00 00 00\n";
    let rig = Rig::new(&format!(
        "{three}{on}out 00 20\n{}{timer}out 00 22\n",
        nova_five_audio(4)
    ));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(76), Some(false), 0)));
    assert_eq!((s.sidetone_max, s.tried), (10, Tried::ByNobody));
    assert_eq!(s.sidetone, read(WriteState::Confirmed(4), 0));
    assert_eq!(s.power_off, read(WriteState::Confirmed(30), 0));
}

#[test]
fn a_model_nobody_tried_says_so() {
    let rig = Rig::new(&format!("dongle 1038 22a1\n{NOVA_READ}"));
    let s = rig.one();
    assert_eq!(s.sidetone, read(WriteState::Confirmed(1), 0));
    let told = s.settings_not_tried().unwrap();
    assert!(
        told.starts_with(crate::input_devices::NOT_TRIED_START),
        "{told}"
    );
    let rig = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    assert_eq!(rig.one().settings_not_tried(), None);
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
/// derived-doc: GabrielRoncari/Hyperx-LINUX a4800a8 docs/devices/cloud3s.md L39-L42 (a real one) and
/// Tomlacko/cloud3s-web-control 033125c docs/PROTOCOL.md L82-L86: 20 minutes are 04B0 seconds.
const CLOUD_THREE_TIMER: &str = "out 0c 02 03 01 00 4b\nin 0c 02 03 01 00 4b 04 b0\n";

#[test]
fn a_cloud_three_s_is_asked_for_its_settings_and_its_timer_is_changed() {
    let sidetone = "out 0c 02 03 01 00 16\nin 0c 02 03 01 00 16 01\n";
    let rig = Rig::new(&format!(
        "{CLOUD_THREE}{CLOUD_THREE_ON}{sidetone}{CLOUD_THREE_TIMER}"
    ));
    let s = rig.one();
    assert_eq!(s.sidetone, read(WriteState::Confirmed(1), 0));
    assert!(!s.sidetone_said_on_change);
    assert_eq!(s.power_off, read(WriteState::Confirmed(20), 0));
    let timer = |answer: &str| {
        format!(
            "{CLOUD_THREE}{CLOUD_THREE_ON}out 0c 02 03 00 00 4a 02 58\n\
             out 0c 02 03 01 00 4b\nin 0c 02 03 01 00 4b {answer}\n"
        )
    };
    let ten = HeadsetSetting::PowerOff(10);
    assert_eq!(
        rig.set(&timer("04 b0"), ten),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert_eq!(rig.set(&timer("02 58"), ten), Ok(WriteOutcome::Confirmed));
    // "Never" is not offered: the sources send two different values for it.
    assert_eq!(
        rig.set(CLOUD_THREE, HeadsetSetting::PowerOff(0)),
        Err(ApiError::InvalidValue {
            what: "power-off time"
        })
    );
}

// One that does not answer the question for its sidetone: the report it sends by itself is the
// confirmation.
#[test]
fn a_cloud_three_s_confirms_a_change_with_its_own_report() {
    let silent = format!("{CLOUD_THREE_ON}out 0c 02 03 01 00 16\n{CLOUD_THREE_TIMER}");
    let rig = Rig::new(&format!("{CLOUD_THREE}{silent}"));
    let s = rig.one();
    assert_eq!(s.battery(), Some(&battery(percent(97), Some(false), 0)));
    assert_eq!(s.sidetone, Reading::Error(ReadError::NotReported));
    assert!(s.sidetone_said_on_change);
    let change =
        |answer: &str| format!("{CLOUD_THREE}{CLOUD_THREE_ON}out 0c 02 03 00 00 0d 01\n{answer}");
    assert_eq!(
        rig.set(
            &change("out 0c 02 03 01 00 16\n"),
            HeadsetSetting::Sidetone(1)
        ),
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
    let s = rig.again(&format!("{CLOUD_THREE}{silent}"));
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
        let s = HeadsetSnapshot::new(dc_core::DeviceId::from_bytes([1; 16]), m, m.products[0]);
        assert_eq!(
            matches!(s.sidetone, Reading::Unsupported { .. }),
            !m.sidetone.is_change()
        );
        assert_eq!(
            s.power_off_choices.is_empty(),
            matches!(s.power_off, Reading::Unsupported { .. })
        );
        assert_eq!(s.power_off_choices, m.power_off_choices);
        // Not every model takes the same times.
        let time = m.power_off_choices.last().copied().unwrap_or(5);
        for (setting, offered) in [
            (HeadsetSetting::Sidetone(1), m.sidetone),
            (HeadsetSetting::PowerOff(time), m.power_off),
        ] {
            assert_eq!(
                session::Session::allowed(m, setting, false).is_ok(),
                offered.is_change(),
                "{}",
                m.name
            );
        }
    }
}

/// derived-doc: `docs/headset-id-audit.md`: 2 of 4 steps on battery, then `39 2` (`dc_protocol::headsets::unread`). Synthetic.
const SEVEN_PLUS: &str = "dongle 1038 220e\nout 00 b0\nin b0 03 02 03 64 64\n";

#[test]
fn what_is_sent_to_a_headset_that_never_answers_is_never_a_reading() {
    let recording = format!(
        "{SEVEN_PLUS}out 00 b0\nin b0 03 02 03 64 64\nout 00 39 02\nout 00 b0\nin b0 03 02 03 64 64\nout 00 09\n"
    );
    let rig = Rig::new(&recording);
    let s = rig.one();
    assert_eq!(s.sends.unwrap().sidetone, [0, 1, 2, 3]);
    let out = |what| rig.headsets.send_unread(&s.peripheral.id, what).wait();
    // Nothing was sent yet, so there is nothing to keep; and no other value than the offered ones goes out.
    assert!(out(HeadsetUnread::Keep).is_err());
    assert!(out(HeadsetUnread::Sidetone(4)).is_err());
    assert_eq!(rig.one().last_sent, None);
    let sent = out(HeadsetUnread::Sidetone(2)).unwrap();
    let now = rig.one();
    assert_eq!((now.last_sent, now.can_keep), (Some(sent), true));
    assert_eq!((&now.sidetone, &now.power_off), (&s.sidetone, &s.power_off));
    assert!(matches!(now.sidetone, Reading::Unsupported { .. }));
    let kept = out(HeadsetUnread::Keep).unwrap();
    let now = rig.one();
    assert_eq!((now.last_sent, now.can_keep), (Some(kept), false));
}

/// derived-doc: `39` as above; `33`, then 24 and two for each decibel (`dc_protocol::headsets::unread`). Synthetic. The dongle comes back at the
/// end: nothing goes out by itself.
#[test]
fn ten_bands_go_out_once_and_are_never_a_reading() {
    let gains = [6, 4, 0, 0, 0, 0, -3, 0, 2, 24];
    let rig = Rig::new(&format!(
        "{SEVEN_PLUS}out 00 b0\nin b0 03 02 03 64 64\nout 00 33 1e 1c 18 18 18 18 15 18 1a 30\n"
    ));
    let s = rig.one();
    assert_eq!(s.sends.unwrap().bands.len(), 10);
    let out = |what| rig.headsets.send_unread(&s.peripheral.id, what).wait();
    assert!(out(HeadsetUnread::Bands([25; 10])).is_err());
    let sent = out(HeadsetUnread::Bands(gains)).unwrap();
    let now = rig.one();
    assert_eq!((now.last_sent, now.can_keep), (Some(sent), true));
    assert!(now.extras.is_empty(), "{:?}", now.extras);
    assert_eq!(
        headset_unread_line(s.sends.unwrap(), sent.what),
        "+3, +2, 0, 0, 0, 0, -1.5, 0, +1, +12 dB"
    );
    // Off and on again, and then plugged in anew: only the usual question is asked.
    rig.again("dongle 1038 220e\nout 00 b0\nin b0 01 02 03 64 64\n");
    assert_eq!(rig.again(SEVEN_PLUS).last_sent, Some(sent));
    rig.recorded.unplug();
    rig.headsets.refresh();
    rig.headsets.listed().wait().unwrap();
    let again = rig.again(SEVEN_PLUS);
    assert_eq!((again.last_sent, again.can_keep), (None, false));
    assert!(rig.recorded.finished());
}

#[test]
fn nothing_is_sent_to_a_headset_that_is_off_or_that_answers() {
    let off = Rig::new(&format!("{SEVEN_PLUS}out 00 b0\nin b0 01 02 03 64 64\n"));
    let id = off.one().peripheral.id;
    let end = off
        .headsets
        .send_unread(&id, HeadsetUnread::PowerOff(30))
        .wait();
    assert_eq!(end, Err(ApiError::NotConnected));
    assert_eq!(
        (off.one().last_sent, off.one().state),
        (None, HeadsetState::Off)
    );
    let other = Rig::new(&format!("{NOVA}{NOVA_READ}"));
    let s = other.one();
    assert_eq!(s.sends, None);
    let end = other
        .headsets
        .send_unread(&s.peripheral.id, HeadsetUnread::PowerOff(30));
    assert!(end.wait().is_err());
}

mod astro;
mod corsair;
mod inzone;
mod later;
mod latest;
mod maxwell;
mod more;
mod razer;
mod razer_pa;
mod razer_x;
