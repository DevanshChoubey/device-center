//! The XM4 mock-state fixtures (`tests/fixtures/xm4_mock_*_derived.txt`) replayed through the
//! device API on a paused clock, without the app: the values of the mock, the battery variants,
//! and the three answers to a write.
//!
//! Expected values are the mock's (derived-doc: design/mock/index.html:444-451, commit
//! 2428585 of this repository, the approved mock), never what a run printed.

use std::sync::Arc;
use std::time::Duration;

use dc_api::testing::{self, ReplayOptions};
use dc_api::{
    AutoPowerOff, DeviceManager, DeviceSnapshot, EqPreset, Equalizer, ListeningMode, ManagerConfig,
    NcAsmSetting, Repaint, Setting, Ticket, WriteOutcome,
};
use dc_app::boot::REPLAY_ID_KEY;
use dc_core::{Clock, Freshness, LinkState, ReadError, Reading, Timestamp, WriteState};
use tokio::runtime::{Builder, Runtime};

#[expect(
    clippy::unwrap_used,
    reason = "test support: a fixture that cannot be read must stop the test"
)]
fn text(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    std::fs::read_to_string(&path).unwrap()
}

/// A session on a paused runtime; its clock and the runtime move together, 10 ms at a time.
struct Session {
    rt: Runtime,
    clock: Clock,
    manager: Option<DeviceManager>,
    elapsed_ms: u64,
}

impl Session {
    fn start(fixture: &str) -> Session {
        Session::start_with(fixture, ReplayOptions::default())
    }

    #[expect(
        clippy::unwrap_used,
        reason = "test support: a session that cannot start must stop the test"
    )]
    fn start_with(fixture: &str, opts: ReplayOptions) -> Session {
        let rt = Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap();
        let clock = Clock::fixed(Timestamp::from_millis(0));
        let transport = testing::recorded(&text(fixture), opts).unwrap();
        let repaint: Repaint = Arc::new(|| {});
        let manager = testing::start_on(
            rt.handle(),
            transport,
            clock.clone(),
            repaint,
            ManagerConfig::new(REPLAY_ID_KEY),
        );
        Session {
            rt,
            clock,
            manager: Some(manager),
            elapsed_ms: 0,
        }
    }

    #[expect(
        clippy::unwrap_used,
        clippy::arithmetic_side_effects,
        reason = "test support: bounded millisecond counters, and a step that does not fit must stop the test"
    )]
    fn run_to(&mut self, ms: u64) {
        while self.elapsed_ms < ms {
            let step = (ms - self.elapsed_ms).min(10);
            self.clock.advance(i64::try_from(step).unwrap());
            self.rt.block_on(async move {
                tokio::time::sleep(Duration::from_millis(step)).await;
                // Let what became ready at this instant run before the clock moves on.
                for _ in 0..32 {
                    tokio::task::yield_now().await;
                }
            });
            self.elapsed_ms += step;
        }
    }

    #[expect(
        clippy::unwrap_used,
        reason = "test support: the manager is Some until the session drops"
    )]
    fn manager(&self) -> &DeviceManager {
        self.manager.as_ref().unwrap()
    }

    fn device(&self) -> DeviceSnapshot {
        self.manager().devices().remove(0)
    }

    /// Runs until the ticket answers (at most 30 s of session time) and returns its answer and
    /// the milliseconds it took.
    #[expect(
        clippy::unwrap_used,
        clippy::arithmetic_side_effects,
        reason = "test support: bounded millisecond counters; a ticket that errors must stop the test"
    )]
    fn answer(&mut self, ticket: &Ticket<WriteOutcome>) -> (WriteOutcome, u64) {
        let from = self.elapsed_ms;
        loop {
            if let Some(answer) = ticket.poll() {
                return (answer.unwrap(), self.elapsed_ms - from);
            }
            assert!(self.elapsed_ms - from < 30_000, "the write never answered");
            self.run_to(self.elapsed_ms + 10);
        }
    }
}

/// The value of a reading of a setting, whatever its freshness.
fn shown<T: Copy>(reading: &Reading<WriteState<T>>) -> Option<T> {
    reading.value().map(|w| *w.shown())
}

fn ambient_12_with_voice() -> Setting {
    Setting::Listening(NcAsmSetting {
        mode: ListeningMode::Ambient,
        focus_on_voice: true,
        ambient_level: 12,
    })
}

// derived-doc: design/mock/index.html:444-451, commit 2428585 (the xm4 device), approved mock; the frames are
// derived-upstream (sonySocketV1.js parsers, c7d169b) as the fixture's header says.
#[test]
fn base_shows_the_mocks_values() {
    let mut s = Session::start("xm4_mock_base_derived.txt");
    s.run_to(2000);
    let d = s.device();
    // :444
    assert_eq!(d.name.as_deref(), Some("Studio Cans"));
    assert_eq!(d.model, Some("WH-1000XM4"));
    // :445, the link is up
    assert!(
        matches!(d.link, LinkState::Connected { .. }),
        "{:?}",
        d.link
    );
    // :446 battery 72, pushed by the NTFY 100 ms after the init exchange: live
    assert_eq!(d.battery.len(), 1);
    match &d.battery[0].reading {
        Reading::Value { value, freshness } => {
            assert_eq!(value.percent.get(), 72);
            assert!(matches!(freshness, Freshness::Live { .. }), "{freshness:?}");
        }
        other @ (Reading::Unsupported { .. } | Reading::Error(_)) => panic!("{other:?}"),
    }
    // :447 mode NC, ambient level 12, voice on
    assert_eq!(
        shown(&d.listening),
        Some(NcAsmSetting {
            mode: ListeningMode::NoiseCancelling,
            focus_on_voice: true,
            ambient_level: 12,
        })
    );
    // :448 equalizer Custom, Clear Bass 2 (band index 0) and 400 Hz to 16 kHz 2 3 0 -1 1
    assert_eq!(
        shown(&d.equalizer),
        Some(Equalizer {
            preset: EqPreset::Custom1,
            bands: [2, 2, 3, 0, -1, 1],
        })
    );
    // :449 DSEE on, speak-to-chat off, auto power off (when taken off), multipoint
    assert_eq!(shown(&d.dsee), Some(true));
    assert_eq!(shown(&d.speak_to_chat), Some(false));
    assert_eq!(shown(&d.auto_power_off), Some(AutoPowerOff::WhenTakenOff));
    let hosts = d.paired_hosts.value().unwrap();
    assert_eq!(hosts.len(), 2);
    assert!(hosts.iter().all(|h| h.connected), "two connected hosts");
    // :450 firmware 2.5.0
    assert_eq!(d.firmware.value().map(String::as_str), Some("2.5.0"));
}

#[test]
fn snapshot_battery_is_polled_not_live() {
    let mut s = Session::start("xm4_mock_snapshot_derived.txt");
    s.run_to(120_000);
    let d = s.device();
    assert!(matches!(d.link, LinkState::Connected { .. }));
    assert!(matches!(
        d.battery[0].reading,
        Reading::Value {
            freshness: Freshness::Snapshot { .. },
            ..
        }
    ));
}

#[test]
fn battery_unknown_until_the_reply_at_600_s() {
    // derived-doc: design/mock/index.html:429, commit 2428585, "Not reported yet"; the reply is due at 600 s.
    let mut s = Session::start("xm4_mock_batt_unknown_derived.txt");
    s.run_to(2000);
    // Not 0%: nothing is shown as a value until the device reports one.
    assert!(
        s.device()
            .battery
            .iter()
            .all(|p| !matches!(p.reading, Reading::Value { .. })),
        "{:?}",
        s.device().battery
    );
    // The session waits 5 s for a reply (dc-api REPLY_WAIT) and then says so: no reply.
    s.run_to(599_000);
    let d = s.device();
    assert!(
        matches!(d.link, LinkState::Connected { .. }),
        "{:?}",
        d.link
    );
    assert!(
        matches!(d.battery[0].reading, Reading::Error(ReadError::NoReply)),
        "{:?}",
        d.battery
    );
    // The rest of the session is not held up.
    assert!(matches!(d.listening, Reading::Value { .. }));
    s.run_to(601_000);
    assert!(matches!(
        s.device().battery[0].reading,
        Reading::Value {
            freshness: Freshness::Snapshot { .. },
            ..
        }
    ));
}

#[test]
fn battery_charging_and_low() {
    // derived-doc: design/mock/index.html:429, commit 2428585 ("Charging", "Low (12%)"), :529 (pct = 12).
    let mut s = Session::start("xm4_mock_batt_charging_derived.txt");
    s.run_to(2000);
    match &s.device().battery[0].reading {
        Reading::Value { value, freshness } => {
            assert_eq!(value.percent.get(), 72);
            assert_eq!(value.charging, Some(true));
            assert!(matches!(freshness, Freshness::Live { .. }));
        }
        other @ (Reading::Unsupported { .. } | Reading::Error(_)) => panic!("{other:?}"),
    }
    let mut s = Session::start("xm4_mock_batt_low_derived.txt");
    s.run_to(2000);
    match &s.device().battery[0].reading {
        Reading::Value { value, freshness } => {
            assert_eq!(value.percent.get(), 12);
            assert_eq!(value.charging, Some(false));
            assert!(matches!(freshness, Freshness::Live { .. }));
        }
        other @ (Reading::Unsupported { .. } | Reading::Error(_)) => panic!("{other:?}"),
    }
}

/// A write at t = 1000 ms: the ticket's answer, and how long the session took to give it.
fn write_at_1000(fixture: &str, setting: Setting) -> (Session, WriteOutcome, u64) {
    let mut s = Session::start(fixture);
    s.run_to(1000);
    let id = s.device().id;
    let ticket = s.manager().set(&id, setting);
    let (outcome, took) = s.answer(&ticket);
    (s, outcome, took)
}

#[test]
fn write_confirms_450_ms_after_the_write() {
    // derived-doc: design/mock/index.html:868-869, commit 2428585 (confirms after 450 ms).
    let (s, outcome, took) = write_at_1000(
        "xm4_mock_write_confirms_derived.txt",
        ambient_12_with_voice(),
    );
    assert_eq!(outcome, WriteOutcome::Confirmed);
    assert!((450..=500).contains(&took), "{took} ms");
    assert!(matches!(s.device().link, LinkState::Connected { .. }));
    assert_eq!(
        shown(&s.device().listening),
        Some(NcAsmSetting {
            mode: ListeningMode::Ambient,
            focus_on_voice: true,
            ambient_level: 12,
        })
    );
}

#[test]
fn write_slow_confirms_2200_ms_after_the_write() {
    // derived-doc: design/mock/index.html:868-869, commit 2428585 (slow: 2200 ms).
    let mut s = Session::start("xm4_mock_write_slow_derived.txt");
    s.run_to(1000);
    let id = s.device().id;
    let ticket = s.manager().set(&id, ambient_12_with_voice());
    s.run_to(2000);
    // One second after the click the write is pending, and the shown value is still the old one.
    let listening = s.device().listening;
    let Reading::Value {
        value: WriteState::Pending { last_confirmed, .. },
        ..
    } = &listening
    else {
        panic!("{listening:?}");
    };
    assert_eq!(last_confirmed.mode, ListeningMode::NoiseCancelling);
    let (outcome, took) = s.answer(&ticket);
    assert_eq!(outcome, WriteOutcome::Confirmed);
    assert!((1200..=1300).contains(&took), "{took} ms after t = 2000");
}

#[test]
fn write_never_is_not_confirmed_and_the_link_stays_up() {
    // derived-doc: design/mock/index.html:868-869, commit 2428585 (the device never confirms).
    let (s, outcome, _) =
        write_at_1000("xm4_mock_write_never_derived.txt", ambient_12_with_voice());
    assert_eq!(outcome, WriteOutcome::NotConfirmed);
    // The fixture matched every write the app made: the link did not close on a mismatch.
    assert!(matches!(s.device().link, LinkState::Connected { .. }));
    let listening = s.device().listening;
    let Reading::Value {
        value: WriteState::NotConfirmed { last_confirmed, .. },
        ..
    } = &listening
    else {
        panic!("{listening:?}");
    };
    assert_eq!(last_confirmed.mode, ListeningMode::NoiseCancelling);
}

#[test]
fn off_is_written_and_confirmed() {
    let (s, outcome, took) = write_at_1000(
        "xm4_mock_off_derived.txt",
        Setting::Listening(NcAsmSetting {
            mode: ListeningMode::Off,
            focus_on_voice: true,
            ambient_level: 12,
        }),
    );
    assert_eq!(outcome, WriteOutcome::Confirmed);
    assert!((450..=500).contains(&took), "{took} ms");
    assert_eq!(
        shown(&s.device().listening).map(|l| l.mode),
        Some(ListeningMode::Off)
    );
}

#[test]
fn voice_switch_is_pending_for_2200_ms_after_ambient_is_confirmed() {
    let mut s = Session::start("xm4_mock_voice_pending_derived.txt");
    s.run_to(1000);
    let id = s.device().id;
    let first = s.manager().set(&id, ambient_12_with_voice());
    s.run_to(2000);
    assert_eq!(first.poll(), Some(Ok(WriteOutcome::Confirmed)));
    let voice_off = Setting::Listening(NcAsmSetting {
        mode: ListeningMode::Ambient,
        focus_on_voice: false,
        ambient_level: 12,
    });
    let second = s.manager().set(&id, voice_off);
    s.run_to(3000);
    let listening = s.device().listening;
    let Reading::Value {
        value:
            WriteState::Pending {
                requested,
                last_confirmed,
                ..
            },
        ..
    } = &listening
    else {
        panic!("{listening:?}");
    };
    assert!(!requested.focus_on_voice);
    assert!(last_confirmed.focus_on_voice);
    let (outcome, took) = s.answer(&second);
    assert_eq!(outcome, WriteOutcome::Confirmed);
    assert!((1200..=1300).contains(&took), "{took} ms after t = 3000");
    assert!(matches!(s.device().link, LinkState::Connected { .. }));
}

// derived-doc: design/mock/index.html:450, commit 2428585 (DSEE on, two connected hosts); every fixture's header
// says "DSEE on" and "two connected hosts", so every variant must show them, not only the base.
#[test]
fn every_variant_shows_dsee_on_and_two_connected_hosts() {
    for name in [
        "base",
        "snapshot",
        "batt_unknown",
        "batt_charging",
        "batt_low",
        "write_confirms",
        "write_slow",
        "write_never",
        "write_retry",
        "write_retry_soon",
        "off",
        "voice_pending",
    ] {
        let file = format!("xm4_mock_{name}_derived.txt");
        let header = text(&file);
        assert!(
            header.contains("DSEE on") && header.contains("two connected hosts"),
            "{file}: the header no longer says what the values are"
        );
        let mut s = Session::start(&file);
        // batt_unknown holds the init exchange for the session's 5 s reply wait.
        s.run_to(30_000);
        let d = s.device();
        assert_eq!(shown(&d.dsee), Some(true), "{file}: DSEE");
        let hosts = d.paired_hosts.value().unwrap();
        assert_eq!(hosts.len(), 2, "{file}: paired hosts");
        assert!(
            hosts.iter().all(|h| h.connected),
            "{file}: two connected hosts: {hosts:?}"
        );
    }
}
