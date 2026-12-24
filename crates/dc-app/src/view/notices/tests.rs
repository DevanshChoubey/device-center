//! Tests of the notices: the rows, and what a cleared one does.

use dc_api::ListeningMode;
use dc_api::peripherals::SystemStatus;
use dc_core::{DeviceId, Freshness, LinkState, Percent, Reading, WriteState};

use super::*;
use crate::view::batteries::batteries_page;
use crate::view::fixtures::{
    at, commute_buds, live_at, lost, now, percent, read_at, setting, studio_cans,
};

fn reconnecting(mut s: DeviceSnapshot) -> DeviceSnapshot {
    s = lost(s);
    s.link = LinkState::Reconnecting {
        lost_at: at("2026-11-25T14:29:00Z"),
    };
    s
}

#[test]
fn low_battery_alert() {
    // derived-doc: design/mock/index.html:593, commit 2428585 (title and the live sub line).
    let h = attention(&[studio_cans(12)], &now()).rows();
    let a = &h[0];
    assert_eq!(a.kind, AlertKind::BatteryLow);
    assert_eq!(a.title, "Studio Cans battery is low (12%)");
    assert_eq!(a.sub.text(), Some("Reported live at 14:32"));
    assert_eq!(a.target, Some(Route::Device(DeviceId::from_bytes([2; 16]))));

    // derived-doc: docs/m2-mock-gaps.md G11: a polled value reads "Read at 14:32".
    let mut polled = studio_cans(12);
    polled.battery[0].reading = Reading::Value {
        value: percent(12, Some(false)),
        freshness: read_at("2026-11-25T14:32:00Z"),
    };
    assert_eq!(
        attention(&[polled], &now()).rows()[0].sub.text(),
        Some("Read at 14:32")
    );
}

#[test]
fn low_battery_threshold_is_15_and_current_only() {
    // derived-doc: design/mock/index.html:593, commit 2428585 `<= 15`; plan call 9 (live or snapshot only).
    assert_eq!(attention(&[studio_cans(15)], &now()).rows().len(), 1);
    assert_eq!(attention(&[studio_cans(16)], &now()).rows().len(), 0);
    // A low value from before the link dropped is not a low battery now.
    let mut dropped = lost(studio_cans(12));
    dropped.battery[0].reading = Reading::Value {
        value: percent(12, Some(false)),
        freshness: Freshness::Stale {
            since: at("2026-11-25T14:29:00Z"),
        },
    };
    let kinds: Vec<AlertKind> = attention(&[dropped], &now())
        .rows()
        .iter()
        .map(|a| a.kind)
        .collect();
    assert_eq!(kinds, [AlertKind::LinkLost]);
}

#[test]
fn link_lost_alert() {
    // derived-doc: design/mock/index.html:594, commit 2428585 for `reconnecting`: the full sub line.
    let h = attention(&[reconnecting(studio_cans(72))], &now()).rows();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].kind, AlertKind::LinkLost);
    assert_eq!(h[0].title, "Studio Cans lost connection at 14:29");
    assert_eq!(
        h[0].sub.text(),
        Some("Values are from before then. Reconnecting automatically.")
    );
    assert_eq!(
        h[0].target,
        Some(Route::Device(DeviceId::from_bytes([2; 16])))
    );
}

#[test]
fn lost_alert_does_not_claim_reconnecting() {
    // The title is the mock's (:594). The sub is only the mock's first sentence
    // (derived-doc: design/mock/index.html:594, commit 2428585): dc-core link.rs:20 says `Lost` means "no
    // reconnect is running", so "Reconnecting automatically." is dropped (owner decision
    // 2026-11-30, gap G16).
    // derived-doc: design/mock/index.html:881 `FX()` (New features, approved 2026-12-05):
    // Connect is on the card, so the row drops "Connect it in your Bluetooth settings.".
    let h = attention(&[lost(studio_cans(72))], &now()).rows();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].title, "Studio Cans lost connection at 14:29");
    assert_eq!(h[0].sub.text(), Some("Values are from before then."));
}

#[test]
fn unconfirmed_alert() {
    // derived-doc: design/mock/index.html:595, commit 2428585 (`did not confirm a change`, `Still on` and
    // the label of the mode the device last confirmed).
    let mut s = studio_cans(72);
    s.listening = Reading::Value {
        value: WriteState::NotConfirmed {
            requested: setting(ListeningMode::Off),
            last_confirmed: setting(ListeningMode::NoiseCancelling),
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let h = attention(&[s], &now()).rows();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].kind, AlertKind::NotConfirmed);
    assert_eq!(h[0].title, "Studio Cans did not confirm a change");
    assert_eq!(h[0].sub.text(), Some("Still on Noise Cancelling"));
}

#[test]
fn unconfirmed_setting_with_no_label_is_a_typed_gap_not_made_up_copy() {
    // G8: "Switch ... not confirmed: the Home 'did not confirm a change' row"; no mock copy
    // names the value (gap G18), so the sub line is a typed placeholder that says which
    // setting failed, and two failures are not the same row.
    let unconfirmed = || Reading::Value {
        value: WriteState::NotConfirmed {
            requested: true,
            last_confirmed: false,
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let mut s = studio_cans(72);
    s.dsee = unconfirmed();
    s.speak_to_chat = unconfirmed();
    let h = attention(&[s], &now()).rows();
    assert_eq!(h.len(), 2);
    assert_eq!(h[0].title, "Studio Cans did not confirm a change");
    assert_eq!(h[0].sub, AlertSub::Unworded(Setting::SpeakToChat));
    assert_eq!(h[1].sub, AlertSub::Unworded(Setting::Dsee));
    assert_eq!(h[0].sub.text(), None);
    assert_ne!(h[0], h[1]);
}

#[test]
fn case_not_reported_alert() {
    // derived-doc: design/mock/index.html:596, commit 2428585; the row is not a link.
    let h = attention(&[commute_buds()], &now()).rows();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].kind, AlertKind::PartNotReported);
    assert_eq!(h[0].title, "Commute Buds case: battery not reported");
    assert_eq!(
        h[0].sub.text(),
        Some("Open the case near the buds to read it")
    );
    assert_eq!(h[0].target, None);

    // Only the case: a bud that does not report is not this row.
    let mut bud = commute_buds();
    bud.battery[0].reading = Reading::Error(dc_core::ReadError::NotReported);
    bud.battery[2].reading = Reading::Value {
        value: percent(90, Some(false)),
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    assert_eq!(attention(&[bud], &now()).rows().len(), 0);
}

#[test]
fn alert_order_follows_the_mock() {
    // derived-doc: design/mock/index.html:593-596, commit 2428585: battery, link, unconfirmed, case.
    let mut unconfirmed = studio_cans(72);
    unconfirmed.id = DeviceId::from_bytes([7; 16]);
    unconfirmed.listening = Reading::Value {
        value: WriteState::NotConfirmed {
            requested: setting(ListeningMode::Off),
            last_confirmed: setting(ListeningMode::Ambient),
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let mut gone = lost(studio_cans(72));
    gone.id = DeviceId::from_bytes([8; 16]);
    let devices = vec![commute_buds(), unconfirmed, gone, studio_cans(12)].into_boxed_slice();
    let kinds: Vec<AlertKind> = attention(&devices, &now())
        .rows()
        .iter()
        .map(|a| a.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            AlertKind::BatteryLow,
            AlertKind::LinkLost,
            AlertKind::NotConfirmed,
            AlertKind::PartNotReported
        ]
    );
}

#[test]
fn a_stale_not_confirmed_is_not_current() {
    // G8 / rule A2: a reconnected link still holds a pre-drop NotConfirmed (Stale). The
    // device has not said anything on this link, so no "did not confirm" row and no
    // "Still on ..." (the mode_line refuses the same stale mode).
    let since = at("2026-11-25T14:20:00Z");
    let mut s = studio_cans(72);
    s.listening = Reading::Value {
        value: WriteState::NotConfirmed {
            requested: setting(ListeningMode::Off),
            last_confirmed: setting(ListeningMode::NoiseCancelling),
        },
        freshness: Freshness::Stale { since },
    };
    s.dsee = Reading::Value {
        value: WriteState::NotConfirmed {
            requested: true,
            last_confirmed: false,
        },
        freshness: Freshness::Stale { since },
    };
    let h = attention(&[s], &now()).rows();
    assert_eq!(h.len(), 0);
}

// ---- Clearing ----
//
// derived-doc: design/mock/NOTES.md "Notifications button": a cleared notice stays hidden while the same
// condition lasts and comes back when it ended and began again, or for another event.

/// The app as the bell sees it: the devices it was last given, and what was cleared.
#[derive(Default)]
struct App {
    cleared: Cleared,
    now: Attention,
}

impl App {
    fn with(devices: &[DeviceSnapshot]) -> Self {
        let mut app = Self::default();
        app.see(devices);
        app
    }

    /// The devices change; the titles of the notices shown after it.
    fn see(&mut self, devices: &[DeviceSnapshot]) -> Vec<String> {
        self.follow(attention(devices, &now()))
    }

    fn follow(&mut self, now: Attention) -> Vec<String> {
        self.now = now;
        self.cleared.follow(&self.now, Some);
        self.titles()
    }

    fn titles(&self) -> Vec<String> {
        let rows = self.cleared.rows(&self.now);
        rows.into_iter().map(|a| a.title).collect()
    }

    /// Clears the first notice.
    fn clear(&mut self) {
        let key = self.cleared.rows(&self.now)[0].notice.key.clone();
        self.cleared.clear(&self.now, &key);
    }
}

/// A battery that is not known now: read before the link dropped.
fn stale_battery(level: u8) -> DeviceSnapshot {
    let mut s = studio_cans(level);
    s.battery[0].reading = Reading::Value {
        value: percent(level, Some(false)),
        freshness: Freshness::Stale {
            since: at("2026-11-25T14:29:00Z"),
        },
    };
    s
}

fn unconfirmed(requested: ListeningMode) -> DeviceSnapshot {
    let mut s = studio_cans(72);
    s.listening = Reading::Value {
        value: WriteState::NotConfirmed {
            requested: setting(requested),
            last_confirmed: setting(ListeningMode::NoiseCancelling),
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    s
}

const LOW: &str = "Studio Cans battery is low (12%)";

#[test]
fn a_cleared_notice_stays_hidden_while_the_battery_stays_low() {
    let mut app = App::with(&[studio_cans(12)]);
    assert_eq!(app.titles(), [LOW]);
    app.clear();
    assert_eq!(app.titles(), [""; 0]);
    for level in [12, 11, 13, 15, 12] {
        assert_eq!(app.see(&[studio_cans(level)]), [""; 0], "{level}%");
    }
}

#[test]
fn it_comes_back_when_the_battery_recovered_and_is_low_again() {
    let mut app = App::with(&[studio_cans(12)]);
    app.clear();
    assert_eq!(app.see(&[studio_cans(60)]), [""; 0]);
    assert_eq!(app.see(&[studio_cans(12)]), [LOW]);
}

#[test]
fn a_battery_that_goes_up_and_down_around_15_has_not_recovered() {
    let mut app = App::with(&[studio_cans(15)]);
    app.clear();
    for level in [16, 15, 20, 15] {
        assert_eq!(app.see(&[studio_cans(level)]), [""; 0], "{level}%");
    }
    // Above the first step of the low-battery alerts it has.
    assert_eq!(app.see(&[studio_cans(21)]), [""; 0]);
    let title = "Studio Cans battery is low (15%)";
    assert_eq!(app.see(&[studio_cans(15)]), [title]);
}

#[test]
fn a_battery_at_the_next_step_of_the_low_battery_alerts_is_new() {
    // derived-code: crates/dc-api/src/alerts.rs `THRESHOLDS`, 20, 10 and 5.
    let mut app = App::with(&[studio_cans(12)]);
    app.clear();
    assert_eq!(app.see(&[studio_cans(11)]), [""; 0]);
    let title = |level| format!("Studio Cans battery is low ({level}%)");
    for level in [10, 5] {
        assert_eq!(app.see(&[studio_cans(level)]), [title(level)]);
        app.clear();
        assert_eq!(app.titles(), [""; 0]);
    }
    // A little up and down again within the step is no news.
    for level in [11, 4, 1] {
        assert_eq!(app.see(&[studio_cans(level)]), [""; 0], "{level}%");
    }
}

#[test]
fn an_unknown_battery_or_a_device_that_is_away_is_not_a_recovered_one() {
    let mut unknown = studio_cans(12);
    unknown.battery[0].reading = Reading::Error(ReadError::NotReadYet);
    let mut off = stale_battery(12);
    off.link = LinkState::NotConnected { last_seen: None };
    let mut connecting = stale_battery(12);
    connecting.link = LinkState::Connecting;
    // High, but from before the link dropped: it says nothing about now.
    let old = stale_battery(80);
    for (why, between) in [
        ("unknown", vec![unknown]),
        ("away", vec![off]),
        ("connecting", vec![connecting]),
        ("an old value", vec![old]),
        ("not listed", vec![]),
    ] {
        let mut app = App::with(&[studio_cans(12)]);
        app.clear();
        app.see(&between);
        assert_eq!(app.see(&[studio_cans(12)]), [""; 0], "{why}");
    }
}

#[test]
fn a_link_lost_again_is_a_new_notice() {
    let gone = |time: &str| {
        let mut s = lost(studio_cans(72));
        s.link = LinkState::Lost { at: at(time) };
        s
    };
    let first = gone("2026-11-25T14:29:00Z");
    let mut app = App::with(std::slice::from_ref(&first));
    app.clear();
    // The same loss, while it tries to reconnect and after it gave up.
    assert_eq!(app.see(&[reconnecting(studio_cans(72))]), [""; 0]);
    assert_eq!(app.see(&[first]), [""; 0]);
    // Lost again, whether the app saw it connected in between or not.
    let again = "Studio Cans lost connection at 14:31";
    assert_eq!(app.see(&[gone("2026-11-25T14:31:00Z")]), [again]);
    app.clear();
    app.see(&[studio_cans(72)]);
    assert_eq!(app.see(&[gone("2026-11-25T14:32:00Z")]).len(), 1);
}

#[test]
fn another_unconfirmed_change_is_a_new_notice() {
    let title = "Studio Cans did not confirm a change";
    let mut app = App::with(&[unconfirmed(ListeningMode::Off)]);
    app.clear();
    assert_eq!(app.see(&[unconfirmed(ListeningMode::Off)]), [""; 0]);
    assert_eq!(app.see(&[unconfirmed(ListeningMode::Ambient)]), [title]);
    app.clear();
    // The same change asked for once more: it was on its way in between.
    let mut pending = studio_cans(72);
    pending.listening = Reading::Value {
        value: WriteState::Pending {
            requested: setting(ListeningMode::Ambient),
            last_confirmed: setting(ListeningMode::NoiseCancelling),
            since: at("2026-11-25T14:32:00Z"),
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    assert_eq!(app.see(&[pending]), [""; 0]);
    assert_eq!(app.see(&[unconfirmed(ListeningMode::Ambient)]), [title]);
}

#[test]
fn a_cleared_change_is_not_told_of_again_after_a_reconnect() {
    let failed = unconfirmed(ListeningMode::Off);
    let mut old = failed.clone();
    let Reading::Value { freshness, .. } = &mut old.listening else {
        panic!("the mode was read");
    };
    *freshness = Freshness::Stale {
        since: at("2026-11-25T14:30:00Z"),
    };
    let mut app = App::with(std::slice::from_ref(&failed));
    app.clear();
    assert_eq!(app.see(&[old]), [""; 0]);
    assert_eq!(app.see(&[failed]), [""; 0]);
}

#[test]
fn clearing_hides_the_notice_and_nothing_else() {
    let devices = [studio_cans(12)];
    let mut app = App::with(&devices);
    app.clear();
    // The list itself is untouched, and so is the page's own view of the battery.
    assert_eq!(app.now.rows().len(), 1);
    let card = &crate::view::home::home(&devices, &now()).connected[0];
    assert_eq!(card.batteries[0].level, Level::Low);
    assert_eq!(
        batteries_page(&devices, &[], SystemStatus::Listed, true, &now()).low,
        1
    );
}

#[test]
fn each_notice_is_cleared_alone_and_clear_all_clears_them_all() {
    let mut other = studio_cans(9);
    other.id = DeviceId::from_bytes([7; 16]);
    let devices = vec![commute_buds(), studio_cans(12), other];
    let mut app = App::with(&devices);
    assert_eq!(app.titles().len(), 3);
    app.clear();
    assert_eq!(
        app.titles(),
        [
            "Studio Cans battery is low (9%)",
            "Commute Buds case: battery not reported"
        ]
    );
    app.cleared.clear_all(&app.now);
    assert_eq!(app.titles(), [""; 0]);
    // The case reported once and fell silent again.
    let mut told = commute_buds();
    told.battery[2].reading = Reading::Value {
        value: percent(90, Some(false)),
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    assert_eq!(app.see(&[told]), [""; 0]);
    assert_eq!(app.see(&[commute_buds()]).len(), 1);
}

#[test]
fn a_second_part_that_gets_low_later_is_told_of() {
    let buds = |left: u8, right: u8| {
        let mut s = commute_buds();
        for (part, level) in [(0, left), (1, right), (2, 90)] {
            s.battery[part].reading = Reading::Value {
                value: percent(level, Some(false)),
                freshness: live_at("2026-11-25T14:32:00Z"),
            };
        }
        s
    };
    let title = |level| format!("Commute Buds battery is low ({level}%)");
    // Both low: one row, for the lower one, and clearing it clears both.
    let mut app = App::with(&[buds(12, 14)]);
    assert_eq!(app.titles(), [title(12)]);
    app.clear();
    assert_eq!(app.titles(), [""; 0]);
    assert_eq!(app.see(&[buds(12, 13)]), [""; 0]);
    // The right one was charged and gets low again, while the left one stays low.
    assert_eq!(app.see(&[buds(12, 60)]), [""; 0]);
    assert_eq!(app.see(&[buds(12, 14)]), [title(14)]);
}

#[test]
fn a_mouse_on_its_cable_keeps_what_was_cleared() {
    let (wireless, cable) = (DeviceId::from_bytes([2; 16]), DeviceId::from_bytes([3; 16]));
    let mut app = App::with(&[studio_cans(12)]);
    app.clear();
    let mut other = studio_cans(12);
    other.id = cable;
    app.now = attention(&[other], &now());
    let shown_by = |by: DeviceId| move |id| [wireless, cable].contains(&id).then_some(by);
    app.cleared.follow(&app.now, shown_by(cable));
    assert_eq!(app.titles(), [""; 0]);
    // And back again.
    app.now = attention(&[studio_cans(12)], &now());
    app.cleared.follow(&app.now, shown_by(wireless));
    assert_eq!(app.titles(), [""; 0]);
}

#[test]
fn a_word_says_two_steps_and_a_percentage_three() {
    let percent = |p| severity(Charge::Percent(Percent::new(p).unwrap()));
    assert_eq!(
        [100, 21, 20, 11, 10, 6, 5, 0].map(percent),
        [0, 0, 1, 1, 2, 2, 3, 3]
    );
    let word = |w| severity(Charge::Level(w));
    assert_eq!(
        [
            Word::Full,
            Word::High,
            Word::Normal,
            Word::Low,
            Word::Critical
        ]
        .map(word),
        [0, 0, 0, 1, 2]
    );
}
