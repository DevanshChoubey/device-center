//! What this page decides; the lines of the kit's states are the kit's own tests. Expected texts
//! are the mock's (design/mock/brands/cambridge.js). A change that waits needs a ticket, so it is
//! in `tests/cambridge.rs`.

use dc_api::ApiError;
use dc_api::cambridge::CambridgeReadings;
use dc_core::{DeviceClass, DeviceId};

use super::*;
use crate::view::fixtures::{at, live_at, now};
use crate::view::kit::{Group, ModeStrip, Switch};

fn buds(mono: Reading<WriteState<bool>>) -> DeviceSnapshot {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not on A100".to_owned(),
        }
    }
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        Some("Listening Buds".to_owned()),
        Some(dc_api::cambridge::MODEL),
        Some(DeviceClass::Earbuds),
    );
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    s.cambridge = Some(CambridgeReadings {
        noise_control: no(),
        mono,
        ambient_mode: no(),
        game_mode: no(),
        wear_detect: no(),
        sleep_mode: no(),
        loudness: no(),
        side_tone: no(),
        auto_power_off: no(),
    });
    s
}

fn mono(value: WriteState<bool>) -> Reading<WriteState<bool>> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn off() -> Reading<WriteState<bool>> {
    mono(WriteState::Confirmed(false))
}

fn set(mode: NoiseControl) -> Setting {
    Setting::Cambridge(CambridgeSetting::NoiseControl(mode))
}

fn groups(s: &DeviceSnapshot, writes: &Writes) -> (Vec<Group>, Option<String>) {
    match page(s, writes, &now()) {
        Some(Page::Groups { groups, footnote }) => (groups, footnote),
        other => panic!("not groups: {other:?}"),
    }
}

fn strip(s: &DeviceSnapshot, writes: &Writes) -> ModeStrip {
    let rows = groups(s, writes).0.into_iter().flat_map(|g| g.rows);
    rows.into_iter()
        .find_map(|r| match r {
            Row::ModeStrip(m) => Some(m),
            Row::Choice(_) | Row::Switch(_) | Row::Slider(_) | Row::Value(_) | Row::Reason(_) => {
                None
            }
        })
        .expect("a strip")
}

fn switch(s: &DeviceSnapshot, writes: &Writes) -> Switch {
    let rows = groups(s, writes).0.into_iter().flat_map(|g| g.rows);
    rows.into_iter()
        .find_map(|r| match r {
            Row::Switch(m) => Some(m),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("a switch")
}

fn line(m: &ModeStrip) -> String {
    m.block.status_text("Listening Buds")
}

fn none_on(m: &ModeStrip) -> bool {
    m.block.buttons.iter().all(|b| !b.on && !b.pending)
}

#[test]
fn a_device_without_cambridge_readings_has_no_page() {
    let mut s = buds(off());
    s.cambridge = None;
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}

#[test]
fn no_segment_is_selected_and_each_sets_its_mode() {
    let s = buds(off());
    let m = strip(&s, &Writes::new());
    assert!(none_on(&m));
    assert_eq!(
        line(&m),
        "Noise control: the earbuds do not say which mode is on. No option is selected."
    );
    assert_eq!(
        [m.write(0), m.write(1), m.write(2)],
        [
            Some(set(NoiseControl::Off)),
            Some(set(NoiseControl::Transparency)),
            Some(set(NoiseControl::NoiseCancelling)),
        ]
    );
    assert_eq!(
        switch(&s, &Writes::new()).write(),
        Some(Setting::Cambridge(CambridgeSetting::Mono(true)))
    );
    // The kit's footnote would say it of noise control too.
    assert_eq!(groups(&s, &Writes::new()).1.as_deref(), Some(NOTE));
}

#[test]
fn a_confirmed_change_is_said_and_still_selects_nothing() {
    let s = buds(off());
    let transparency = set(NoiseControl::Transparency);
    let writes = Writes::answered(s.id, transparency, WriteOutcome::Confirmed);
    let m = strip(&s, &writes);
    assert!(none_on(&m));
    assert!(!m.block.status_is_error());
    assert_eq!(
        line(&m),
        "Noise control: the earbuds confirmed Transparency, and a touch on an earbud can change it. No option is selected."
    );
    assert_eq!(m.write(1), Some(transparency), "it can be asked for again");
}

#[test]
fn a_change_not_confirmed_offers_try_again_and_names_no_current_mode() {
    let s = buds(off());
    let transparency = set(NoiseControl::Transparency);
    let writes = Writes::answered(s.id, transparency, WriteOutcome::NotConfirmed);
    let m = strip(&s, &writes);
    assert!(none_on(&m));
    assert!(m.block.status_is_error() && m.block.retry_enabled);
    assert_eq!(
        line(&m),
        "Listening Buds did not confirm Transparency. No option is selected."
    );
    assert_eq!(m.retry, Some(transparency));
}

#[test]
fn the_end_of_a_mono_change_is_not_noise_controls() {
    let s = buds(off());
    let changed = Setting::Cambridge(CambridgeSetting::Mono(true));
    let writes = Writes::answered(s.id, changed, WriteOutcome::NotConfirmed);
    assert!(!strip(&s, &writes).block.status_is_error());
}

#[test]
fn a_refusal_is_said_on_the_strip() {
    let s = buds(off());
    let mut writes = Writes::new();
    writes.refuse(s.id, set(NoiseControl::Off), ApiError::NotConnected);
    let m = strip(&s, &writes);
    assert_eq!(
        line(&m),
        "The device is not connected; connect it and try again."
    );
}

#[test]
fn a_waiting_mono_change_turns_the_strip_off() {
    let s = buds(mono(WriteState::Pending {
        requested: true,
        last_confirmed: false,
        since: at("2026-11-25T14:32:00Z"),
    }));
    let m = strip(&s, &Writes::new());
    assert_eq!([m.write(0), m.write(1), m.write(2)], [None, None, None]);
}

// dc-api sends a noise control change whether or not mono was read (`session/cambridge/write.rs`).
#[test]
fn noise_control_is_offered_when_only_mono_had_no_answer() {
    let s = buds(Reading::Error(ReadError::NoReply));
    assert!(strip(&s, &Writes::new()).write(2).is_some());
}

#[test]
fn a_link_that_is_not_up_offers_nothing() {
    let mut s = buds(Reading::Value {
        value: WriteState::Confirmed(false),
        freshness: Freshness::Stale {
            since: at("2026-11-25T14:29:00Z"),
        },
    });
    s.link = LinkState::Lost {
        at: at("2026-11-25T14:29:00Z"),
    };
    let m = strip(&s, &Writes::new());
    assert!(none_on(&m));
    assert_eq!([m.write(0), m.write(1), m.write(2)], [None, None, None]);
    assert_eq!(switch(&s, &Writes::new()).write(), None);
}

#[test]
fn nothing_read_has_no_strip_and_says_why() {
    let refused = Reading::Unsupported {
        reason: "the system said no".to_owned(),
    };
    let mut away = buds(Reading::Error(ReadError::NotConnected));
    away.link = LinkState::NotConnected { last_seen: None };
    for (s, why) in [
        (buds(refused), "The system said no.".to_owned()),
        (away, "Not connected".to_owned()),
    ] {
        let rows: Vec<Row> = groups(&s, &Writes::new())
            .0
            .into_iter()
            .flat_map(|g| g.rows)
            .collect();
        assert_eq!(rows.len(), 2);
        for row in rows {
            let Row::Value(v) = row else {
                panic!("not a value: {row:?}");
            };
            assert_eq!((v.value, v.sub), (None, Some(why.clone())));
        }
    }
}

#[test]
fn another_melomania_has_the_notice_and_no_page() {
    let mut s = buds(Reading::Unsupported {
        reason: "recognised, not supported yet".to_owned(),
    });
    s.settings = SettingsSupport::NotSupported;
    assert_eq!(page(&s, &Writes::new(), &now()), None);
    assert_eq!(
        crate::view::device::settings_notice(&s),
        Some(crate::view::device::NOT_SUPPORTED_YET)
    );
}

#[test]
fn connect_noise_strength_uses_reported_value_and_offers_readback_targets() {
    let mut s = buds(off());
    let r = s.cambridge.as_mut().unwrap();
    r.ambient_mode = Reading::Value {
        value: WriteState::Confirmed(1),
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let (groups, note) = groups(&s, &Writes::default());
    let choice = groups
        .iter()
        .flat_map(|g| &g.rows)
        .find_map(|r| match r {
            Row::Choice(c) => (c.title == NOISE).then_some(c),
            Row::ModeStrip(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        })
        .expect("noise choice");
    assert!(choice.options[1].on);
    assert_eq!(
        choice.write(5),
        Some(Setting::Cambridge(CambridgeSetting::AmbientMode(5)))
    );
    assert!(note.unwrap().contains("not been tested"));
}
