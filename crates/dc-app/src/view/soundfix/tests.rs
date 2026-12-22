//! Expected values: derived-doc, design/mock/index.html `pageSound` and `scSub`, scenes "Sound
//! correction (proposed)", approved 2026-12-22 by the coordinator under the owner's delegation
//! (design/mock/NOTES.md); one test per scene, named after it.

use dc_api::desktop::DesktopError;
use dc_api::desktop::soundfix::service::{Chosen, Reading, Running};
use dc_core::DeviceClass;

use super::*;
use crate::view::fixtures::studio_cans;

fn chosen() -> Chosen {
    Chosen {
        name: "Studio Cans".to_owned(),
        filters: 10,
    }
}

fn plain(running: Running) -> Reading {
    Reading {
        smart_filters: true,
        easy_effects: false,
        connected: true,
        chosen: Some(chosen()),
        profiles: vec!["Studio Cans".to_owned()],
        running,
    }
}

type Read = Result<Reading, DesktopError>;

fn reading(running: Running) -> Read {
    with(running, |_| {})
}

#[expect(clippy::unnecessary_wraps, reason = "what a `State` holds")]
fn with(running: Running, change: impl FnOnce(&mut Reading)) -> Read {
    let mut r = plain(running);
    change(&mut r);
    Ok(r)
}

fn state(r: &Result<Reading, DesktopError>) -> State<'_> {
    State {
        reading: Some(r),
        waiting: None,
        choosing: false,
        notice: None,
    }
}

fn draw(r: &Result<Reading, DesktopError>) -> Page {
    page(&studio_cans(72), state(r))
}

fn away() -> DeviceSnapshot {
    let mut s = studio_cans(72);
    s.link = LinkState::NotConnected { last_seen: None };
    s
}

fn switch(p: &Page) -> (&str, Ctl, Option<&Line>, Option<&str>) {
    match &p.head {
        Head::Switch {
            sub,
            ctl,
            line,
            level,
        } => (sub, *ctl, line.as_ref(), level.as_deref()),
        Head::Waiting(_) => panic!("expected the switch row, got {p:?}"),
    }
}

fn off() -> Ctl {
    Ctl::Switch {
        on: false,
        waiting: false,
    }
}

fn note() -> &'static str {
    "This computer changes what it plays to Studio Cans. It is not a setting of the headphones, so a phone or another computer does not get it. It stays on when you close Device Center, until you turn it off or log out."
}

#[test]
fn sound() {
    let r = reading(Running::Off);
    let p = draw(&r);
    assert_eq!(p.banners, []);
    assert_eq!(switch(&p), (OFF_SUB, off(), None, None));
    let profiles = p.profiles.unwrap();
    assert_eq!(
        profiles.chosen,
        Some(("Studio Cans".to_owned(), "10 filters".to_owned()))
    );
    assert_eq!(profiles.note, note());
    assert_eq!(row_sub(&studio_cans(72), state(&r)), "Off");
}

#[test]
fn sound_none() {
    let r = with(Running::Off, |r| {
        r.chosen = None;
        r.profiles.clear();
    });
    let p = draw(&r);
    assert_eq!(
        switch(&p),
        ("Import a profile first.", Ctl::Dash, None, None)
    );
    assert_eq!(p.profiles.unwrap().chosen, None);
}

#[test]
fn sound_imported() {
    let r = reading(Running::Off);
    let notice = Notice::Imported(chosen());
    let p = page(
        &studio_cans(72),
        State {
            notice: Some(&notice),
            ..state(&r)
        },
    );
    assert_eq!(p.banners.len(), 1);
    let b = &p.banners[0];
    assert!(!b.warn);
    assert_eq!(b.bold, "Imported \u{201c}Studio Cans\u{201d}.");
    assert_eq!(b.rest, "10 filters.");
}

#[test]
fn sound_badfile() {
    let r = reading(Running::Off);
    let notice = Notice::NotImported("line 4: a number is out of range".to_owned());
    let p = page(
        &studio_cans(72),
        State {
            notice: Some(&notice),
            ..state(&r)
        },
    );
    let b = &p.banners[0];
    assert!(b.warn);
    assert_eq!(b.bold, "Not imported.");
    assert_eq!(b.rest, "Line 4: a number is out of range.");
}

#[test]
fn sound_starting_and_stopping() {
    for (running, to, on, text) in [
        (Running::Off, true, false, TURNING_ON),
        (Running::On { preamp: -6_500 }, false, true, TURNING_OFF),
    ] {
        let r = reading(running);
        let s = State {
            waiting: Some(to),
            ..state(&r)
        };
        let p = page(&studio_cans(72), s);
        let (_, ctl, line, _) = switch(&p);
        assert_eq!(ctl, Ctl::Switch { on, waiting: true });
        assert_eq!(
            line,
            Some(&Line {
                text: text.to_owned(),
                again: None
            })
        );
        assert_eq!(
            row_sub(&studio_cans(72), s),
            if to {
                "Turning on\u{2026}"
            } else {
                "Turning off\u{2026}"
            }
        );
    }
}

// The level: a preamp of -6.5 dB is "6.5 dB quieter" (the mock), and -6.41 dB is not less than
// what was taken off.
#[test]
fn sound_on() {
    let r = reading(Running::On { preamp: -6_500 });
    let p = draw(&r);
    assert_eq!(
        switch(&p),
        (
            ON_SUB,
            Ctl::Switch {
                on: true,
                waiting: false
            },
            None,
            Some("6.5 dB quieter")
        )
    );
    assert!(LEVEL_SUB.contains("makes the sound louder"), "{LEVEL_SUB}");
    assert_eq!(
        row_sub(&studio_cans(72), state(&r)),
        "On \u{b7} done by this computer"
    );
    let r = reading(Running::On { preamp: -6_410 });
    assert_eq!(switch(&draw(&r)).3, Some("6.5 dB quieter"));
}

#[test]
fn sound_failed_and_offfailed() {
    for (running, notice, text, again) in [
        (Running::Off, Notice::NotConfirmed, NOT_CONFIRMED, true),
        (
            Running::On { preamp: -6_500 },
            Notice::NotDone(false),
            NOT_REMOVED,
            false,
        ),
    ] {
        let r = reading(running);
        let p = page(
            &studio_cans(72),
            State {
                notice: Some(&notice),
                ..state(&r)
            },
        );
        assert_eq!(
            switch(&p).2,
            Some(&Line {
                text: text.to_owned(),
                again: Some(again)
            })
        );
    }
}

#[test]
fn sound_waiting() {
    let r = with(Running::Waiting, |r| r.connected = false);
    for device in [studio_cans(72), away()] {
        let p = page(&device, state(&r));
        assert_eq!(
            p.head,
            Head::Waiting(
                "Studio Cans is not connected to this computer's sound. Nothing is changed now. It applies again when they return."
                    .to_owned()
            )
        );
        assert!(p.profiles.is_some());
        assert_eq!(row_sub(&device, state(&r)), "Waiting for the headphones");
    }
}

#[test]
fn sound_notrunning_stopped_and_twice() {
    for (r, bold, turn_off, row) in [
        (
            reading(Running::NotRunning),
            "Started, but PipeWire does not show it running.",
            true,
            "Started, but not running",
        ),
        (
            reading(Running::Stopped),
            "It stopped on its own.",
            false,
            "Off",
        ),
        (
            with(Running::On { preamp: -6_500 }, |r| r.easy_effects = true),
            "EasyEffects is running too,",
            false,
            "On \u{b7} done by this computer",
        ),
    ] {
        let p = draw(&r);
        assert_eq!(p.banners.len(), 1, "{bold}");
        assert_eq!(
            (p.banners[0].bold.as_str(), p.banners[0].turn_off),
            (bold, turn_off)
        );
        assert_eq!(row_sub(&studio_cans(72), state(&r)), row);
    }
}

#[test]
fn sound_elsewhere() {
    let r = reading(Running::Elsewhere(Some("Commute Buds".to_owned())));
    assert_eq!(
        switch(&draw(&r)).0,
        "On for Commute Buds. Turn it off there first."
    );
}

#[test]
fn sound_easyeffects() {
    let r = with(Running::Off, |r| r.easy_effects = true);
    assert_eq!(switch(&draw(&r)).0, EASY_EFFECTS);
    assert_eq!(switch(&draw(&r)).1, Ctl::Dash);
}

#[test]
fn sound_wireplumber() {
    let r = with(Running::Off, |r| {
        r.smart_filters = false;
        r.connected = false;
    });
    let p = draw(&r);
    assert_eq!(
        switch(&p).0,
        "Needs PipeWire with WirePlumber 0.5 or newer."
    );
    assert_eq!(
        row_sub(&studio_cans(72), state(&r)),
        "Not available on this computer"
    );
}

#[test]
fn sound_os_reading_and_noanswer() {
    let os = Err(DesktopError::NotOnThisSystem);
    let silent = Err(DesktopError::Refused("x".to_owned()));
    let reading = State {
        reading: None,
        waiting: None,
        choosing: false,
        notice: None,
    };
    for (s, sub, row) in [
        (
            state(&os),
            "Not available on this system yet.",
            "Not available on this computer",
        ),
        (
            reading,
            "Reading the sound system\u{2026}",
            "Reading the sound system\u{2026}",
        ),
        (
            state(&silent),
            "The sound system did not answer.",
            "The sound system did not answer.",
        ),
    ] {
        let p = page(&studio_cans(72), s);
        assert_eq!(switch(&p), (sub, Ctl::Dash, None, None));
        assert_eq!(p.profiles, None);
        assert_eq!(row_sub(&studio_cans(72), s), row);
    }
}

#[test]
fn sound_nc() {
    let r = with(Running::Off, |r| r.connected = false);
    let p = page(&away(), state(&r));
    assert_eq!(switch(&p), ("Not connected", Ctl::Dash, None, None));
    assert_eq!(row_sub(&away(), state(&r)), "Not connected");
}

// G153: headphones and earbuds of any maker have the row; a watch or a device of no known kind
// has none.
#[test]
fn the_row_is_for_headphones_and_earbuds() {
    let mut device = studio_cans(72);
    assert!(has_row(&device));
    device.class = Some(DeviceClass::Earbuds);
    assert!(has_row(&device));
    device.class = Some(DeviceClass::Watch);
    assert!(!has_row(&device));
    device.class = None;
    device.parts = &[];
    assert!(!has_row(&device));
}
