//! Expected values: derived-doc, design/mock/index.html `pageMicrophone` (:1587-1600), its
//! scenes (:1756) and the "More" row (:1665), approved 2026-12-05; `mic-keep-os` approved by the
//! coordinator 2026-12-05. The lines marked G117 are not in the mock (docs/gaps.md G117).

use std::collections::BTreeMap;

use dc_api::desktop::mic::Headset;

use super::*;
use crate::view::fixtures::{at, studio_cans};

fn reading(headset: Option<Headset>, keep: Keep, other_mic: bool) -> MicReading {
    let mut headsets = BTreeMap::new();
    if let Some(h) = headset {
        headsets.insert(studio_cans(72).id, h);
    }
    MicReading {
        headsets,
        keep,
        other_mic,
    }
}

fn music() -> Headset {
    Headset {
        muted: false,
        quality: Quality::Music,
    }
}

fn call(muted: bool) -> Headset {
    Headset {
        muted,
        quality: Quality::Call,
    }
}

fn state(r: &Result<MicReading, DesktopError>) -> MicState<'_> {
    MicState {
        reading: Some(r),
        waiting: None,
        not_confirmed: None,
    }
}

fn rows(page: MicPage) -> MicRows {
    match page {
        MicPage::Rows(rows) => *rows,
        MicPage::Dashes { .. } => panic!("expected rows, got {page:?}"),
    }
}

fn switch(on: bool) -> Ctl {
    Ctl::Switch { on, waiting: false }
}

#[test]
fn mic_not_in_use() {
    let r = Ok(reading(Some(music()), Keep::Off, true));
    let p = rows(mic_page(&studio_cans(72), state(&r)));
    assert_eq!(
        p.sound,
        ("Music quality", "No app is using the headset microphone.")
    );
    assert_eq!(
        p.mute,
        Row {
            title: MUTE_TITLE,
            sub: MUTE_SUB,
            ctl: switch(false),
        }
    );
    assert_eq!(p.mute_line, None);
    assert_eq!(
        p.keep,
        Row {
            title: KEEP_TITLE,
            sub: KEEP_SUB,
            ctl: switch(false),
        }
    );
    assert_eq!(p.keep_line, None);
    assert!(!p.no_other_mic);
}

#[test]
fn mic_call_and_muted() {
    let r = Ok(reading(Some(call(false)), Keep::Off, true));
    let p = rows(mic_page(&studio_cans(72), state(&r)));
    assert_eq!(
        p.sound,
        (
            "Call quality",
            "An app is using the headset microphone, so music sounds worse."
        )
    );
    let r = Ok(reading(Some(call(true)), Keep::Off, true));
    let p = rows(mic_page(&studio_cans(72), state(&r)));
    assert_eq!(p.mute.ctl, switch(true));
}

#[test]
fn a_mute_waiting_keeps_the_old_value_and_says_so() {
    let r = Ok(reading(Some(call(false)), Keep::Off, true));
    let s = MicState {
        waiting: Some(Waiting {
            control: Control::Mute,
            to: true,
        }),
        ..state(&r)
    };
    let p = rows(mic_page(&studio_cans(72), s));
    assert_eq!(
        p.mute.ctl,
        Ctl::Switch {
            on: false,
            waiting: true
        }
    );
    assert_eq!(
        p.mute_line,
        Some(Line {
            text: "Waiting for the sound system to confirm\u{2026}",
            again: None,
        })
    );
    assert_eq!(p.keep.ctl, switch(false), "the other switch is not waiting");
    assert_eq!(p.keep_line, None);
}

#[test]
fn a_mute_or_unmute_not_confirmed_says_what_it_still_is() {
    let r = Ok(reading(Some(call(false)), Keep::Off, true));
    let failed = |still| MicState {
        not_confirmed: Some(NotConfirmed {
            control: Control::Mute,
            still,
        }),
        ..state(&r)
    };
    let p = rows(mic_page(&studio_cans(72), failed(false)));
    assert_eq!(
        p.mute_line,
        Some(Line {
            text: "The sound system did not mute the microphone. It is still on.",
            again: Some(true),
        })
    );
    let p = rows(mic_page(&studio_cans(72), failed(true)));
    assert_eq!(
        p.mute_line,
        Some(Line {
            text: "The sound system did not unmute the microphone. It is still muted.",
            again: Some(false),
        })
    );
}

#[test]
fn mic_keep_turns_the_mute_row_into_a_dash() {
    let r = Ok(reading(Some(music()), Keep::On, true));
    let p = rows(mic_page(&studio_cans(72), state(&r)));
    assert_eq!(p.sound, ("Music quality", "The headset microphone is off."));
    assert_eq!(
        p.mute,
        Row {
            title: MUTE_TITLE,
            sub: "The headset microphone is off while music quality is kept.",
            ctl: Ctl::Dash,
        }
    );
    assert_eq!(p.keep.ctl, switch(true));
    assert!(!p.no_other_mic);
}

#[test]
fn mic_keep_with_the_headset_source_gone_is_still_the_page() {
    // Linux: with the switch to call quality off, WirePlumber may drop the headset's source.
    let r = Ok(reading(None, Keep::On, true));
    let p = rows(mic_page(&studio_cans(72), state(&r)));
    assert_eq!(p.mute.ctl, Ctl::Dash);
    assert_eq!(p.keep.ctl, switch(true));
}

#[test]
fn mic_keep_nomic_shows_the_banner() {
    let r = Ok(reading(Some(music()), Keep::On, false));
    let p = rows(mic_page(&studio_cans(72), state(&r)));
    assert!(p.no_other_mic);
    assert_eq!(NO_OTHER_MIC, "This computer has no other microphone.");
    assert_eq!(
        NO_OTHER_MIC_REST,
        "Apps hear nothing from you while music quality is kept."
    );
    // No other microphone matters only while music quality is kept.
    let r = Ok(reading(Some(music()), Keep::Off, false));
    assert!(!rows(mic_page(&studio_cans(72), state(&r))).no_other_mic);
}

#[test]
fn keep_waiting_and_not_confirmed() {
    let r = Ok(reading(Some(music()), Keep::Off, true));
    let s = MicState {
        waiting: Some(Waiting {
            control: Control::Keep,
            to: true,
        }),
        ..state(&r)
    };
    let p = rows(mic_page(&studio_cans(72), s));
    assert_eq!(
        p.keep.ctl,
        Ctl::Switch {
            on: false,
            waiting: true
        }
    );
    assert_eq!(p.keep_line.map(|l| l.text), Some(WAITING));
    assert_eq!(p.mute_line, None);
    let failed = |still| MicState {
        not_confirmed: Some(NotConfirmed {
            control: Control::Keep,
            still,
        }),
        ..state(&r)
    };
    assert_eq!(
        rows(mic_page(&studio_cans(72), failed(false))).keep_line,
        Some(Line {
            text: "The sound system did not accept the change. The headset still switches to call quality.",
            again: Some(true),
        })
    );
    assert_eq!(
        rows(mic_page(&studio_cans(72), failed(true))).keep_line,
        Some(Line {
            text: "The sound system did not accept the change. Music quality is still kept.",
            again: Some(false),
        })
    );
}

#[test]
fn mic_keep_os_is_a_dash_with_the_windows_line() {
    let r = Ok(reading(Some(music()), Keep::NotOnThisSystem, true));
    let p = rows(mic_page(&studio_cans(72), state(&r)));
    assert_eq!(
        p.keep,
        Row {
            title: KEEP_TITLE,
            sub: "Windows does not let apps choose the microphone for other apps.",
            ctl: Ctl::Dash,
        }
    );
    assert_eq!(p.mute.ctl, switch(false), "mute still works");
}

#[test]
fn mic_os_without_wireplumber() {
    let r = Err(DesktopError::NoService);
    assert_eq!(
        mic_page(&studio_cans(72), state(&r)),
        MicPage::Dashes {
            mute: "This computer's sound system does not let Device Center change it.",
            keep: "Needs WirePlumber. This computer uses PulseAudio.",
            note: None,
        }
    );
}

#[test]
fn with_no_backend_both_rows_say_not_on_this_system() {
    // G117: a replay, or a system the app does not ship for.
    let r = Err(DesktopError::NotOnThisSystem);
    assert_eq!(
        mic_page(&studio_cans(72), state(&r)),
        MicPage::Dashes {
            mute: NOT_ON_THIS_SYSTEM,
            keep: NOT_ON_THIS_SYSTEM,
            note: None,
        }
    );
}

#[test]
fn mic_off_while_not_connected() {
    let mut d = studio_cans(72);
    d.link = dc_core::LinkState::Lost {
        at: at("2026-11-25T14:29:00Z"),
    };
    let r = Ok(reading(Some(call(true)), Keep::Off, true));
    let expected = MicPage::Dashes {
        mute: "Not connected",
        keep: "Not connected",
        note: Some("The microphone can be changed while the device is connected."),
    };
    // A disconnected device never shows the last reading (rule A1).
    assert_eq!(mic_page(&d, state(&r)), expected);
    assert_eq!(row_sub(&d, state(&r)), "Not connected");
}

#[test]
fn g117_reading_no_answer_and_not_listed() {
    let d = studio_cans(72);
    let none = MicState {
        reading: None,
        waiting: None,
        not_confirmed: None,
    };
    assert_eq!(
        mic_page(&d, none),
        dashes("Reading the sound system\u{2026}")
    );
    assert_eq!(row_sub(&d, none), READING);
    let r = Err(DesktopError::Refused(
        "pw-dump did not answer in time".to_owned(),
    ));
    assert_eq!(
        mic_page(&d, state(&r)),
        dashes("The sound system did not answer.")
    );
    assert_eq!(row_sub(&d, state(&r)), NO_ANSWER);
    let r = Ok(reading(None, Keep::Off, true));
    assert_eq!(
        mic_page(&d, state(&r)),
        dashes("The sound system does not list a microphone for this headset.")
    );
    assert_eq!(row_sub(&d, state(&r)), NOT_LISTED);
}

#[test]
fn the_more_row_line_follows_the_mock() {
    let d = studio_cans(72);
    let sub = |r: Result<MicReading, DesktopError>| row_sub(&d, state(&r));
    assert_eq!(
        sub(Ok(reading(Some(music()), Keep::Off, true))),
        "Not in use"
    );
    assert_eq!(
        sub(Ok(reading(Some(call(false)), Keep::Off, true))),
        "In use \u{b7} call quality"
    );
    assert_eq!(sub(Ok(reading(Some(call(true)), Keep::Off, true))), "Muted");
    assert_eq!(
        sub(Ok(reading(Some(call(true)), Keep::On, true))),
        "Off \u{b7} keeps music quality"
    );
    assert_eq!(
        sub(Err(DesktopError::NoService)),
        "Not available on this computer"
    );
    assert_eq!(
        sub(Err(DesktopError::NotOnThisSystem)),
        "Not available on this computer"
    );
}

#[test]
fn another_headsets_reading_is_not_this_ones() {
    let mut other = studio_cans(72);
    other.id = dc_core::DeviceId::from_bytes([9; 16]);
    let r = Ok(reading(Some(call(true)), Keep::Off, true));
    assert_eq!(mic_page(&other, state(&r)), dashes(NOT_LISTED));
}

#[test]
fn the_page_is_on_devices_whose_settings_are_drawn() {
    let mut d = studio_cans(72);
    assert!(has_page(&d));
    d.settings = dc_api::SettingsSupport::ReadingsOnly;
    assert!(!has_page(&d));
}

// derived-doc: design/mock/index.html `fMenuMic` (tray-menu, tray-menu-muted,
// tray-menu-mic-wait, tray-menu-nomic; proposed 2026-12-06, G118) and `fTrayBtns` (when the
// popover leaves out its button).
#[test]
fn the_tray_line_follows_the_mock() {
    let d = studio_cans(72);
    let line = |r: &Result<MicReading, DesktopError>, waiting: Option<Waiting>| {
        tray_line(
            &d,
            MicState {
                reading: Some(r),
                waiting,
                not_confirmed: None,
            },
        )
    };
    let on = |muted| {
        Some(TrayMic {
            muted,
            enabled: true,
        })
    };
    assert_eq!(
        line(&Ok(reading(Some(call(false)), Keep::Off, true)), None),
        on(false)
    );
    assert_eq!(
        line(&Ok(reading(Some(call(true)), Keep::Off, true)), None),
        on(true)
    );
    // A change waits: greyed out, with the confirmed value.
    let mute = Some(Waiting {
        control: Control::Mute,
        to: true,
    });
    assert_eq!(
        line(&Ok(reading(Some(call(false)), Keep::Off, true)), mute),
        Some(TrayMic {
            muted: false,
            enabled: false
        })
    );
    // Left out: kept, not listed, a sound system that cannot.
    assert_eq!(
        line(&Ok(reading(Some(music()), Keep::On, true)), None),
        None
    );
    assert_eq!(line(&Ok(reading(None, Keep::Off, true)), None), None);
    assert_eq!(line(&Err(DesktopError::NoService), None), None);
    assert_eq!(line(&Err(DesktopError::NotOnThisSystem), None), None);
    // Not read, or no answer: greyed out, and never claims muted.
    let grey = Some(TrayMic {
        muted: false,
        enabled: false,
    });
    assert_eq!(
        line(&Err(DesktopError::Refused("late".to_owned())), None),
        grey
    );
    let none = MicState {
        reading: None,
        waiting: None,
        not_confirmed: None,
    };
    assert_eq!(tray_line(&d, none), grey);
    // Not connected, or no Microphone page: no line.
    let mut lost = studio_cans(72);
    lost.link = dc_core::LinkState::Lost {
        at: at("2026-11-25T14:29:00Z"),
    };
    assert_eq!(tray_line(&lost, none), None);
    let mut other = studio_cans(72);
    other.settings = dc_api::SettingsSupport::ReadingsOnly;
    assert_eq!(tray_line(&other, none), None);
}
