//! Connect and Disconnect from the app (design/mock/index.html `fView`, `cBtn`, `fBanner`,
//! `discRow`; NOTES.md "New features", approved 2026-12-05): the button sends the request, the
//! page waits for the operating system, and what it answered stays on screen until the link
//! changes (rule A5: the snapshot follows the OS, never the click).
//!
//! The OS's answer comes from the replay transport ([`LinkAnswer`]); nothing here reaches a real
//! Bluetooth stack. Each scene of the mock that a replay can build has one test and one snapshot
//! (`connect_<scene>_dark.png`). `connect` (a device never lost, not connected, with a last-seen
//! time) and `connect-unread` (a Galaxy device never read) have no replay that builds them; the
//! view tests cover their copy (`view::headphones` and `galaxy_device.rs`).

mod rig;

use dc_api::testing::LinkAnswer;
use dc_app::link_requests::LinkRequest;
use dc_core::LinkState;
use rig::Rig;

/// The device page after the link was lost at 14:29 (`connect-lost`).
fn lost_page() -> Rig {
    Rig::state_probed("headphones.dark.stale")
}

/// Home with that device's card (`connect-home`).
fn lost_home() -> Rig {
    Rig::state_probed("home.dark.stale")
}

/// The live device page scrolled to its end, where the Disconnect row is (`disconnect`).
fn live_page_end() -> Rig {
    let mut rig = Rig::state_probed("headphones.dark");
    rig.scroll(500.0);
    rig
}

const CONNECT: &str = "Connect";
const CONNECT_CARD: &str = "Connect Studio Cans to this computer";
const DISCONNECT_BUTTON: &str = "Disconnect Studio Cans from this computer";
const SETTINGS: &str = "Open Bluetooth settings";

fn request(rig: &Rig) -> Option<LinkRequest> {
    rig.core().link_request(rig.device().id)
}

/// Clicks `label` with the OS answering `answer`, then gives the answer time to come.
fn click_answered(rig: &mut Rig, label: &str, answer: LinkAnswer) {
    rig.answer_links(answer);
    rig.click(label);
    rig.advance_ms(500);
}

// derived-doc: design/mock/index.html `fBanner` (stale) and `cBtn`.
#[test]
fn connect_lost_offers_connect() {
    let mut rig = lost_page();
    rig.with_panel("dc-no-such-panel");
    assert!(rig.has("Connection lost at 14:29."));
    assert!(rig.has(
        "Values below are from then. Turn Studio Cans on or bring them closer, then connect."
    ));
    assert_eq!(rig.count(CONNECT), 1);
    assert_eq!(rig.count(SETTINGS), 0, "Connect replaces the hand-off");
}

// derived-doc: design/mock/index.html `fBanner` case "connecting".
#[test]
fn connect_wait_says_reconnecting_until_the_os_answers() {
    let mut rig = lost_page();
    click_answered(&mut rig, CONNECT, LinkAnswer::Hang);
    assert_eq!(request(&rig), Some(LinkRequest::Connecting));
    assert!(rig.has("Reconnecting…"));
    assert!(rig.has("Waiting for Studio Cans to answer. Values below are from 14:29."));
    // An attempt is running: no button, and the device is not shown as connected.
    assert_eq!(rig.count(CONNECT), 0);
    assert!(!matches!(rig.device().link, LinkState::Connected { .. }));
}

// derived-doc: design/mock/index.html `fBanner` case "failed".
#[test]
fn connect_failed_offers_try_again_and_the_settings() {
    let mut rig = lost_page();
    rig.with_panel("dc-no-such-panel");
    click_answered(&mut rig, CONNECT, LinkAnswer::Fail);
    assert_eq!(request(&rig), Some(LinkRequest::ConnectFailed));
    assert!(rig.has("Could not connect to Studio Cans."));
    assert!(rig.has(
        "It may be switched off, out of range or busy with another device. Device Center cannot tell which."
    ));
    assert_eq!(rig.count("Try again"), 1);
    assert_eq!(rig.count(SETTINGS), 1);
    // Try again sends a second connect, which waits like the first.
    click_answered(&mut rig, "Try again", LinkAnswer::Hang);
    assert_eq!(request(&rig), Some(LinkRequest::Connecting));
}

// derived-doc: design/mock/index.html `fBanner` case "btoff"; the way back to Connect is the
// settings (gap G111).
#[test]
fn connect_btoff_points_to_the_settings() {
    let mut rig = lost_page();
    rig.with_panel("dc-no-such-panel");
    click_answered(&mut rig, CONNECT, LinkAnswer::BluetoothOff);
    assert_eq!(request(&rig), Some(LinkRequest::BluetoothOff));
    assert!(rig.has("Bluetooth is off."));
    assert!(rig.has("Nothing was connected. Turn Bluetooth on, then connect."));
    assert_eq!(rig.count(CONNECT), 0);
    rig.click(SETTINGS);
    rig.wait_until_shown("Bluetooth settings did not open");
    assert_eq!(request(&rig), None, "G111: opening the settings ends it");
    assert_eq!(rig.count(CONNECT), 1);
}

// derived-doc: design/mock/index.html `fBanner` case "noservice" (approved 2026-12-27 by the coordinator, for the owner). It says no
// more than is true: once the service runs again the line is gone (rule A1).
#[test]
fn without_the_bluetooth_service_the_reason_is_said_until_it_runs_again() {
    let mut rig = lost_page();
    rig.with_panel("dc-no-such-panel");
    rig.service_runs(false);
    rig.click(CONNECT);
    rig.advance_ms(500);
    assert_eq!(request(&rig), Some(LinkRequest::ServiceGone));
    assert!(rig.has("The Bluetooth service of this computer is not running."));
    assert!(rig.has("Devices show up again when it is."));
    assert_eq!((rig.count(CONNECT), rig.count(SETTINGS)), (0, 0));
    rig.service_runs(true);
    rig.advance_ms(500);
    assert_eq!(request(&rig), None);
    assert_eq!(rig.count(CONNECT), 1);
}

// derived-doc: design/mock/index.html `fBanner` case "nobackend".
#[test]
fn connect_os_says_this_system_cannot_connect() {
    let mut rig = lost_page();
    rig.with_panel("dc-no-such-panel");
    click_answered(&mut rig, CONNECT, LinkAnswer::NotHere);
    assert_eq!(request(&rig), Some(LinkRequest::NotOnSystem));
    assert!(rig.has("Not connected."));
    assert!(rig.has(
        "Device Center cannot connect devices on this system. Connect Studio Cans in your Bluetooth settings."
    ));
    assert_eq!(rig.count(SETTINGS), 1);
    assert_eq!(rig.count(CONNECT), 0);
}

// derived-doc: design/mock/index.html `fBanner` case "audioonly" (G119, copy approved by the
// coordinator 2026-12-06). The mock shows it on a watch; the app has no page for a device that is not an audio
// device yet, so the headphones page stands in, with the same banner.
#[test]
fn connect_os_audio_says_windows_connects_only_audio_devices() {
    let mut rig = lost_page();
    rig.with_panel("dc-no-such-panel");
    click_answered(&mut rig, CONNECT, LinkAnswer::AudioOnly);
    assert_eq!(request(&rig), Some(LinkRequest::AudioOnly));
    assert!(rig.has("Not connected."));
    assert!(rig.has(
        "Windows lets apps connect only Bluetooth audio devices. Connect Studio Cans in your Bluetooth settings."
    ));
    assert_eq!(rig.count(SETTINGS), 1);
    assert_eq!(rig.count(CONNECT), 0);
}

// derived-doc: design/mock/index.html `fBanner` case "disaudioonly" (G119): no "Try again",
// which could never work.
#[test]
fn disconnect_os_audio_says_it_is_still_connected_and_points_to_the_settings() {
    let mut rig = live_page_end();
    rig.with_panel("dc-no-such-panel");
    click_answered(&mut rig, DISCONNECT_BUTTON, LinkAnswer::AudioOnly);
    assert_eq!(request(&rig), Some(LinkRequest::AudioOnly));
    rig.scroll(-500.0);
    assert!(rig.has("Studio Cans is still connected."));
    assert!(rig.has(
        "Windows lets apps disconnect only Bluetooth audio devices. Disconnect it in your Bluetooth settings."
    ));
    assert_eq!(rig.count(SETTINGS), 1);
    assert_eq!(rig.count("Try again"), 0);
}

// derived-doc: design/mock/index.html `fBanner` case "denied" (G119; the coordinator's words).
#[test]
fn connect_denied_says_bluetooth_is_not_allowed_and_offers_try_again() {
    let mut rig = lost_page();
    click_answered(&mut rig, CONNECT, LinkAnswer::NotAllowed);
    assert_eq!(request(&rig), Some(LinkRequest::NotAllowed));
    assert!(rig.has("Device Center is not allowed to use Bluetooth."));
    assert!(rig.has("Allow it in the system's privacy settings, then try again."));
    click_answered(&mut rig, "Try again", LinkAnswer::Hang);
    assert_eq!(request(&rig), Some(LinkRequest::Connecting));
}

// derived-doc: design/mock/index.html `fBanner` case "disdenied" (G119).
#[test]
fn disconnect_denied_says_bluetooth_is_not_allowed_and_it_is_still_connected() {
    let mut rig = live_page_end();
    click_answered(&mut rig, DISCONNECT_BUTTON, LinkAnswer::NotAllowed);
    assert_eq!(request(&rig), Some(LinkRequest::NotAllowed));
    rig.scroll(-500.0);
    assert!(rig.has("Device Center is not allowed to use Bluetooth."));
    assert!(rig.has(
        "Allow it in the system's privacy settings, then try again. Studio Cans is still connected."
    ));
    click_answered(&mut rig, "Try again", LinkAnswer::Hang);
    assert_eq!(request(&rig), Some(LinkRequest::Disconnecting));
}

// derived-doc: design/mock/index.html:870 (`cBtn` on a `stale` card).
#[test]
fn connect_home_card_connects_without_opening_the_device() {
    let mut rig = lost_home();
    assert_eq!(rig.count(CONNECT_CARD), 1);
    click_answered(&mut rig, CONNECT_CARD, LinkAnswer::Hang);
    assert_eq!(request(&rig), Some(LinkRequest::Connecting));
    assert_eq!(rig.count("Your devices"), 1, "the card's button keeps Home");
}

// derived-doc: design/mock/index.html `freshness` ("Reconnecting…" short), `mini` (no
// batteries while connecting) and :881 (the reconnecting row).
#[test]
fn connect_home_wait_hides_the_old_batteries() {
    let mut rig = lost_home();
    assert!(
        rig.has("Battery"),
        "the lost card keeps its dated batteries"
    );
    click_answered(&mut rig, CONNECT_CARD, LinkAnswer::Hang);
    assert_eq!(rig.count("Reconnecting…"), 1);
    assert_eq!(rig.count(CONNECT_CARD), 0);
    assert!(!rig.has("Battery"), "no old batteries while connecting");
    // `fView` draws the lost link `reconnecting`: the notifications say so (:881).
    rig.open_notices();
    assert_eq!(
        rig.description_of("Studio Cans lost connection at 14:29")
            .as_deref(),
        Some("Values are from before then. Reconnecting automatically.")
    );
}

// derived-doc: design/mock/index.html `freshness` ("Could not connect") and `cBtn` ("Try again").
#[test]
fn connect_home_failed_says_could_not_connect() {
    let mut rig = lost_home();
    click_answered(&mut rig, CONNECT_CARD, LinkAnswer::Fail);
    assert_eq!(rig.count("Could not connect"), 1);
    // `fView` draws it `off`: no batteries, so no value is left without its date.
    assert!(
        !rig.has("Battery"),
        "no undated batteries after a failed connect"
    );
    assert_eq!(
        rig.count("Try again to connect Studio Cans to this computer"),
        1
    );
}

// derived-doc: design/mock/index.html `discRow`.
#[test]
fn disconnect_row_is_above_forget_while_connected() {
    let rig = live_page_end();
    assert_eq!(
        rig.description_of("Disconnect").as_deref(),
        Some("Stops using it on this computer. It stays paired.")
    );
    assert!(rig.top_of(DISCONNECT_BUTTON) < rig.top_of("Forget This Device…"));
    // A lost device has no Disconnect row.
    let mut lost = lost_page();
    lost.scroll(500.0);
    assert_eq!(lost.count(DISCONNECT_BUTTON), 0);
}

// derived-doc: design/mock/index.html `discRow` (`fbusy`) and `fBanner` case "disconnecting".
#[test]
fn disconnect_wait_turns_until_bluetooth_confirms() {
    let mut rig = live_page_end();
    click_answered(&mut rig, DISCONNECT_BUTTON, LinkAnswer::Hang);
    assert_eq!(request(&rig), Some(LinkRequest::Disconnecting));
    assert_eq!(rig.count("Disconnecting…"), 1, "the row's busy line");
    assert_eq!(rig.count(DISCONNECT_BUTTON), 0);
    assert!(matches!(rig.device().link, LinkState::Connected { .. }));
    rig.scroll(-500.0);
    assert!(rig.has("Waiting for Bluetooth to confirm."));
}

// derived-doc: design/mock/index.html `fBanner` case "disfailed".
#[test]
fn disconnect_failed_says_it_is_still_connected() {
    let mut rig = live_page_end();
    click_answered(&mut rig, DISCONNECT_BUTTON, LinkAnswer::Fail);
    assert_eq!(request(&rig), Some(LinkRequest::DisconnectFailed));
    rig.scroll(-500.0);
    assert!(rig.has("Studio Cans did not disconnect."));
    assert!(rig.has("It is still connected."));
    click_answered(&mut rig, "Try again", LinkAnswer::Hang);
    assert_eq!(request(&rig), Some(LinkRequest::Disconnecting));
}

// derived-doc: design/mock/index.html `fBanner` case "down"; the time is the snapshot's last
// seen, the moment the replay's link closed.
#[test]
fn disconnected_says_when_and_offers_connect_again() {
    let mut rig = live_page_end();
    click_answered(&mut rig, DISCONNECT_BUTTON, LinkAnswer::Os);
    assert_eq!(request(&rig), Some(LinkRequest::Disconnected));
    assert!(matches!(rig.device().link, LinkState::NotConnected { .. }));
    rig.scroll(-500.0);
    assert!(rig.has("You disconnected it at 14:32."));
    assert!(rig.has("Device Center does not reconnect it by itself. Values below are from then."));
    // Connect brings it back, and the banner gives way once the OS reports it connected.
    click_answered(&mut rig, CONNECT, LinkAnswer::Os);
    rig.advance_ms(2_000);
    assert!(matches!(rig.device().link, LinkState::Connected { .. }));
    assert_eq!(request(&rig), None);
    assert!(!rig.has("You disconnected it"));
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// One picture per scene, `connect_<scene>_dark.png`.
    fn scene(name: &str, build: impl FnOnce() -> Rig) {
        let mut results = egui_kittest::SnapshotResults::new();
        let mut rig = build();
        rig.snapshot(&format!("connect_{name}_dark"));
        results.extend(rig.take_snapshot_results());
    }

    /// `rig` with a settings panel to open, after `label` was clicked and the OS answered.
    fn answered(mut rig: Rig, label: &str, answer: LinkAnswer) -> Rig {
        rig.with_panel("dc-no-such-panel");
        click_answered(&mut rig, label, answer);
        rig
    }

    #[test]
    fn connect_lost() {
        scene("lost", || {
            let mut rig = lost_page();
            rig.with_panel("dc-no-such-panel");
            rig
        });
    }

    #[test]
    fn connect_wait() {
        scene("wait", || answered(lost_page(), CONNECT, LinkAnswer::Hang));
    }

    #[test]
    fn connect_failed() {
        scene("failed", || {
            answered(lost_page(), CONNECT, LinkAnswer::Fail)
        });
    }

    #[test]
    fn connect_btoff() {
        scene("btoff", || {
            answered(lost_page(), CONNECT, LinkAnswer::BluetoothOff)
        });
    }

    #[test]
    fn connect_noservice() {
        scene("noservice", || {
            let rig = lost_page();
            rig.service_runs(false);
            answered(rig, CONNECT, LinkAnswer::Os)
        });
    }

    #[test]
    fn connect_os() {
        scene("os", || answered(lost_page(), CONNECT, LinkAnswer::NotHere));
    }

    #[test]
    fn connect_os_audio() {
        scene("os_audio", || {
            answered(lost_page(), CONNECT, LinkAnswer::AudioOnly)
        });
    }

    #[test]
    fn connect_denied() {
        scene("denied", || {
            answered(lost_page(), CONNECT, LinkAnswer::NotAllowed)
        });
    }

    #[test]
    fn disconnect_os_audio() {
        scene("disconnect_os_audio", || {
            let mut rig = answered(live_page_end(), DISCONNECT_BUTTON, LinkAnswer::AudioOnly);
            rig.scroll(-500.0);
            rig
        });
    }

    #[test]
    fn disconnect_denied() {
        scene("disconnect_denied", || {
            let mut rig = answered(live_page_end(), DISCONNECT_BUTTON, LinkAnswer::NotAllowed);
            rig.scroll(-500.0);
            rig
        });
    }

    #[test]
    fn connect_home() {
        scene("home", lost_home);
    }

    #[test]
    fn connect_home_wait() {
        scene("home_wait", || {
            answered(lost_home(), CONNECT_CARD, LinkAnswer::Hang)
        });
    }

    #[test]
    fn connect_home_failed() {
        scene("home_failed", || {
            answered(lost_home(), CONNECT_CARD, LinkAnswer::Fail)
        });
    }

    #[test]
    fn disconnect() {
        scene("disconnect", live_page_end);
    }

    #[test]
    fn disconnect_wait() {
        scene("disconnect_wait", || {
            answered(live_page_end(), DISCONNECT_BUTTON, LinkAnswer::Hang)
        });
    }

    #[test]
    fn disconnect_failed() {
        scene("disconnect_failed", || {
            let mut rig = answered(live_page_end(), DISCONNECT_BUTTON, LinkAnswer::Fail);
            rig.scroll(-500.0);
            rig
        });
    }

    #[test]
    fn disconnected() {
        scene("disconnected", || {
            let mut rig = answered(live_page_end(), DISCONNECT_BUTTON, LinkAnswer::Os);
            rig.scroll(-500.0);
            rig
        });
    }
}
