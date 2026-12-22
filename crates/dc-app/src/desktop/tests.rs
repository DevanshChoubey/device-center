use std::time::{Duration, Instant};

use dc_api::desktop::fake;
use dc_api::desktop::tray::ActionId;

use super::*;
use crate::view::fixtures::studio_cans;

fn hub() -> (DesktopHub, fake::Remote, Instant) {
    let (desktop, remote) = fake::desktop();
    let now = Instant::now();
    (DesktopHub::new(desktop, now), remote, now)
}

fn quit_item() -> Vec<TrayItem> {
    vec![TrayItem::Action {
        label: "Quit".to_owned(),
        action: ActionId(0),
        enabled: true,
    }]
}

fn later(now: Instant, secs: u64) -> Instant {
    now.checked_add(Duration::from_secs(secs)).unwrap()
}

#[test]
fn with_no_desktop_every_row_is_not_on_this_system_and_nothing_is_sent() {
    let mut hub = DesktopHub::new(Desktop::none(), Instant::now());
    hub.sync_tray(true, quit_item(), Instant::now());
    hub.set_login(true);
    assert_eq!(hub.tray_row(true), TrayRow::NotOnThisSystem);
    assert_eq!(hub.login_row(), LoginRow::NotOnThisSystem);
    assert_eq!(hub.alerts_row(true), AlertsRow::NotOnThisSystem);
    assert!(!hub.keeps_running());
}

#[test]
fn the_tray_is_sent_once_then_only_its_changes() {
    let (mut hub, remote, now) = hub();
    hub.sync_tray(true, quit_item(), now);
    hub.sync_tray(true, quit_item(), now);
    assert_eq!(
        remote.commands().len(),
        1,
        "no second start while the first is unanswered"
    );
    remote.emit(Event::Tray(TrayStatus::Shown));
    hub.poll(now);
    assert!(hub.keeps_running());
    hub.sync_tray(true, quit_item(), now);
    assert_eq!(remote.commands(), [], "nothing changed");
    hub.sync_tray(true, Vec::new(), now);
    assert!(matches!(&remote.commands()[..], [Command::ShowTray(m)] if m.items.is_empty()));
    hub.sync_tray(false, Vec::new(), now);
    assert_eq!(remote.commands(), [Command::HideTray]);
    assert!(!hub.keeps_running());
}

#[test]
fn a_desktop_with_no_tray_is_looked_at_again_while_the_app_is_young_then_says_so() {
    let (mut hub, remote, now) = hub();
    hub.sync_tray(true, quit_item(), now);
    remote.commands();
    remote.emit(Event::Tray(TrayStatus::Failed(DesktopError::NoService)));
    hub.poll(now);
    // Still looking: the switch is drawn and the app does not need its window yet.
    assert_eq!(hub.tray_row(true), TrayRow::Switch(true));
    assert!(!hub.needs_window());
    assert_eq!(hub.wake_after(now), Some(TRAY_RETRY));
    hub.sync_tray(true, quit_item(), now);
    assert_eq!(remote.commands(), [], "not before the retry is due");
    let retry = later(now, 2);
    hub.sync_tray(true, quit_item(), retry);
    assert_eq!(remote.commands().len(), 1);
    // Past the patience, a failure is final.
    let old = later(now, 31);
    remote.emit(Event::Tray(TrayStatus::Failed(DesktopError::NoService)));
    hub.poll(old);
    assert_eq!(hub.tray_row(true), TrayRow::NoTray);
    assert!(hub.needs_window());
    assert_eq!(hub.wake_after(old), None);
}

#[test]
fn a_tray_that_starts_late_is_taken() {
    let (mut hub, remote, now) = hub();
    hub.sync_tray(true, quit_item(), now);
    remote.emit(Event::Tray(TrayStatus::Failed(DesktopError::NoService)));
    hub.poll(now);
    hub.sync_tray(true, quit_item(), later(now, 2));
    remote.emit(Event::Tray(TrayStatus::Shown));
    hub.poll(later(now, 2));
    assert!(hub.keeps_running());
    assert_eq!(hub.tray_row(true), TrayRow::Switch(true));
}

#[test]
fn a_system_with_no_tray_backend_says_so_at_once() {
    let (mut hub, remote, now) = hub();
    hub.sync_tray(true, quit_item(), now);
    remote.emit(Event::Tray(TrayStatus::Failed(
        DesktopError::NotOnThisSystem,
    )));
    hub.poll(now);
    assert_eq!(hub.tray_row(true), TrayRow::NotOnThisSystem);
    assert!(hub.needs_window());
}

#[test]
fn the_tray_going_away_means_the_window_is_needed_and_closing_quits() {
    let (mut hub, remote, now) = hub();
    hub.sync_tray(true, quit_item(), now);
    remote.emit(Event::Tray(TrayStatus::Shown));
    remote.emit(Event::TrayEvent(TrayEvent::HostGone));
    hub.poll(now);
    assert!(!hub.keeps_running());
    assert!(hub.needs_window());
    remote.emit(Event::TrayEvent(TrayEvent::HostBack));
    hub.poll(now);
    assert!(hub.keeps_running());
    assert!(!hub.needs_window());
}

#[test]
fn clicks_are_handed_on_once() {
    let (mut hub, remote, now) = hub();
    remote.emit(Event::TrayEvent(TrayEvent::Activate));
    remote.emit(Event::TrayEvent(TrayEvent::Choose(ActionId(3), 1)));
    hub.poll(now);
    assert_eq!(
        hub.take_clicks(),
        [TrayEvent::Activate, TrayEvent::Choose(ActionId(3), 1)]
    );
    assert_eq!(hub.take_clicks(), []);
}

#[test]
fn login_shows_what_the_system_reads_back() {
    let (mut hub, remote, now) = hub();
    assert_eq!(
        hub.login_row(),
        LoginRow::Unknown,
        "nothing guessed before the read"
    );
    remote.emit(Event::Login {
        asked: None,
        change: Ok(()),
        read: Ok(LoginState::Off),
    });
    hub.poll(now);
    assert_eq!(
        hub.login_row(),
        LoginRow::Switch {
            on: false,
            waiting: false,
            refused: false
        }
    );
    hub.set_login(true);
    hub.set_login(false);
    assert_eq!(
        remote.commands(),
        [Command::SetLogin(true)],
        "one change at a time"
    );
    // `login-wait`: the old value stays until the system answers.
    assert_eq!(
        hub.login_row(),
        LoginRow::Switch {
            on: false,
            waiting: true,
            refused: false
        }
    );
    remote.emit(Event::Login {
        asked: Some(true),
        change: Ok(()),
        read: Ok(LoginState::On),
    });
    hub.poll(now);
    assert_eq!(
        hub.login_row(),
        LoginRow::Switch {
            on: true,
            waiting: false,
            refused: false
        }
    );
}

#[test]
fn a_login_change_the_system_did_not_take_is_refused_at_the_old_value() {
    let (mut hub, remote, now) = hub();
    remote.emit(Event::Login {
        asked: None,
        change: Ok(()),
        read: Ok(LoginState::On),
    });
    hub.poll(now);
    hub.set_login(false);
    // The call went through and the file is still there.
    remote.emit(Event::Login {
        asked: Some(false),
        change: Ok(()),
        read: Ok(LoginState::On),
    });
    hub.poll(now);
    assert_eq!(
        hub.login_row(),
        LoginRow::Switch {
            on: true,
            waiting: false,
            refused: true
        }
    );
    // An error of the change itself is refused too.
    hub.set_login(false);
    remote.emit(Event::Login {
        asked: Some(false),
        change: Err(DesktopError::Io("permission denied".into())),
        read: Ok(LoginState::On),
    });
    hub.poll(now);
    assert!(matches!(
        hub.login_row(),
        LoginRow::Switch { refused: true, .. }
    ));
}

#[test]
fn login_turned_off_by_the_system_is_blocked_and_an_unreadable_one_is_unknown() {
    let (mut hub, remote, now) = hub();
    remote.emit(Event::Login {
        asked: None,
        change: Ok(()),
        read: Ok(LoginState::Blocked),
    });
    hub.poll(now);
    assert_eq!(hub.login_row(), LoginRow::Blocked);
    remote.emit(Event::Login {
        asked: None,
        change: Ok(()),
        read: Err(DesktopError::Io("x".into())),
    });
    hub.poll(now);
    assert_eq!(hub.login_row(), LoginRow::Unknown);
}

#[test]
fn alerts_row_follows_the_notification_service() {
    let (mut hub, remote, now) = hub();
    assert_eq!(hub.alerts_row(true), AlertsRow::Switch(true));
    remote.emit(Event::Notifier(Err(DesktopError::NoService)));
    hub.poll(now);
    assert_eq!(hub.alerts_row(true), AlertsRow::NoService);
    remote.emit(Event::Notifier(Err(DesktopError::NotOnThisSystem)));
    hub.poll(now);
    assert_eq!(hub.alerts_row(false), AlertsRow::NotOnThisSystem);
    remote.emit(Event::Notifier(Ok(())));
    hub.poll(now);
    assert_eq!(hub.alerts_row(false), AlertsRow::Switch(false));
}

#[test]
fn a_low_battery_is_notified_once_and_not_at_all_with_the_switch_off() {
    let (mut hub, remote, _) = hub();
    hub.check_alerts(&[studio_cans(10)], &[], &TimeZone::UTC, true);
    hub.check_alerts(&[studio_cans(10)], &[], &TimeZone::UTC, true);
    assert_eq!(
        remote.commands(),
        [Command::Notify(Notice {
            summary: "Studio Cans battery is low".into(),
            body: "10% left, reported at 14:32.".into(),
        })]
    );
    // Off: the 5% threshold is used up silently, so turning the switch on later does not warn
    // about it.
    hub.check_alerts(&[studio_cans(5)], &[], &TimeZone::UTC, false);
    hub.check_alerts(&[studio_cans(5)], &[], &TimeZone::UTC, true);
    assert_eq!(remote.commands(), []);
}

#[test]
fn a_codec_switch_not_answered_is_given_up_when_the_hub_polls() {
    use dc_api::desktop::codec::{Codec, Offer};
    let (mut hub, remote, _) = hub();
    let device = dc_core::DeviceId::from_bytes([2; 16]);
    hub.switch_codec(device, Offer::Named(Codec::Sbc));
    assert_eq!(remote.commands().len(), 1);
    assert!(hub.codec_write_pending());
    let wake = hub
        .wake_after(Instant::now())
        .expect("the hub wakes for the deadline");
    assert!(wake <= codec::GIVE_UP);
    let late = Instant::now()
        .checked_add(codec::GIVE_UP.checked_add(Duration::from_secs(1)).unwrap())
        .unwrap();
    assert!(hub.poll(late), "the page changes at the deadline");
    assert!(!hub.codec_write_pending(), "the chips no longer wait");
    assert_eq!(
        hub.codec_state(device, late).not_confirmed,
        Some(&Offer::Named(Codec::Sbc))
    );
    assert_eq!(hub.wake_after(late), None);
}

#[test]
fn a_microphone_change_not_answered_is_given_up_when_the_hub_polls() {
    use crate::view::microphone::{Control, NotConfirmed};
    let (mut hub, remote, _) = hub();
    let device = dc_core::DeviceId::from_bytes([2; 16]);
    hub.set_mic(device, Control::Mute, true);
    assert_eq!(remote.commands().len(), 1);
    assert!(hub.mic_write_pending());
    let wake = hub
        .wake_after(Instant::now())
        .expect("the hub wakes for the deadline");
    assert!(wake <= mic::GIVE_UP);
    let late = Instant::now()
        .checked_add(mic::GIVE_UP.checked_add(Duration::from_secs(1)).unwrap())
        .unwrap();
    assert!(hub.poll(late), "the page changes at the deadline");
    assert!(!hub.mic_write_pending(), "the switch no longer waits");
    assert_eq!(
        hub.mic_state(device, late).not_confirmed,
        Some(NotConfirmed {
            control: Control::Mute,
            still: false,
        })
    );
    assert_eq!(hub.wake_after(late), None);
}
