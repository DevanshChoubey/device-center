//! Music quality in the app's state (NOTES.md "Music quality"): how often the sound system is read
//! for it, the question before apps are left without a microphone, the tray's line, and the
//! notification when the other microphone goes away. The words are `view::music`'s.

use std::time::{Duration, Instant};

use dc_api::DeviceSnapshot;
use dc_api::desktop::mic::{Keep, MicReading};
use dc_api::desktop::tray::TrayItem;
use dc_core::DeviceId;

use super::{AppCore, OnScreen, WindowAsk};
use crate::desktop::menu;
use crate::desktop::mic::TRAY_READ_EVERY;
use crate::route::Route;
use crate::view::microphone::Control;
use crate::view::music::{self, Call, Fix, Switch, THIS_SYSTEM};

/// The other microphone must be away this long before anybody is told: a sound system that starts
/// again lists its devices one by one.
const AWAY_FOR: Duration = Duration::from_secs(5);

/// What the app keeps of music quality.
#[derive(Debug, Default)]
pub(super) struct Music {
    /// The headset the open question is about.
    asks: Option<DeviceId>,
    others: Others,
}

impl Music {
    /// Closes the question; nothing is sent.
    pub(super) fn cancel(&mut self) {
        self.asks = None;
    }
}

/// Whether apps had another microphone while music quality is kept.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Others {
    /// Not kept, or there was none from the start: the person was asked.
    #[default]
    Unknown,
    /// There is one.
    Here,
    /// It went away then, and nobody was told yet.
    Away(Instant),
}

impl Others {
    /// Takes in a reading. Returns whether to tell now that apps have no microphone.
    fn take(&mut self, reading: &MicReading, now: Instant) -> bool {
        let (next, tell) = match (reading.keep, reading.other_mic, *self) {
            (Keep::Off | Keep::NoOtherMic | Keep::NotOnThisSystem, _, _)
            | (Keep::On, false, Self::Unknown) => (Self::Unknown, false),
            (Keep::On, true, _) => (Self::Here, false),
            (Keep::On, false, Self::Here) => (Self::Away(now), false),
            (Keep::On, false, Self::Away(since)) => {
                if now.saturating_duration_since(since) >= AWAY_FOR {
                    (Self::Unknown, true)
                } else {
                    (Self::Away(since), false)
                }
            }
        };
        *self = next;
        tell
    }
}

impl AppCore {
    /// How often the sound system is read now: as [`AppCore::mic_read_every`] says for the
    /// microphone's page and the tray, and, with headphones connected, while a page of theirs or
    /// Home is shown, which say when they are in call quality, and while this app holds Keep music
    /// quality (a Mac).
    pub fn sound_read_every(&self) -> Option<Duration> {
        self.mic_read_every().or_else(|| {
            let page = match self.route {
                Route::Home | Route::Device(_) => self.window != OnScreen::Away,
                Route::Sub(..)
                | Route::Input(..)
                | Route::Check(_)
                | Route::Batteries
                | Route::Settings
                | Route::AddDevice
                | Route::OneColour
                | Route::Scenes(_)
                | Route::Actions(_) => false,
            };
            let seen = page || self.desktop.keeps_running() || self.desktop.holds_music();
            (seen && self.closing.is_none() && self.devices.iter().any(music::connected))
                .then_some(TRAY_READ_EVERY)
        })
    }

    /// What is said while the sound of `device` is in call quality now.
    pub fn call_now(&self, device: &DeviceSnapshot) -> Option<Call> {
        self.call_at(device, Instant::now())
    }

    fn call_at(&self, device: &DeviceSnapshot, now: Instant) -> Option<Call> {
        music::call(device, self.desktop.mic_state(device.id, now), THIS_SYSTEM)
    }

    /// The Keep music quality switch of `device`'s page.
    pub fn music_switch(&self, device: &DeviceSnapshot) -> Option<Switch> {
        let state = self.desktop.mic_state(device.id, Instant::now());
        music::switch(device, state, THIS_SYSTEM)
    }

    /// Asks first when turning it on would leave apps with no microphone. Returns whether it asks.
    pub(super) fn ask_keep(&mut self, device: DeviceId, control: Control, to: bool) -> bool {
        let state = self.desktop.mic_state(device, Instant::now());
        let asks = control == Control::Keep && to && music::must_ask(state.reading);
        if asks && !self.dialog_open() {
            self.music.asks = Some(device);
        }
        asks
    }

    /// The headset the open question is about; `None` once it is not connected any more.
    pub fn keep_dialog(&self) -> Option<&DeviceSnapshot> {
        let id = self.music.asks?;
        self.devices
            .iter()
            .find(|d| d.id == id)
            .filter(|d| music::connected(d))
    }

    /// "Keep music quality" in the question.
    pub(crate) fn confirm_keep(&mut self) {
        let device = self.keep_dialog().map(|d| d.id);
        self.music.cancel();
        if let Some(id) = device {
            self.desktop.set_mic(id, Control::Keep, true);
        }
    }

    /// The tray's line was clicked: asked of the sound system, or, when apps would have no
    /// microphone, of the person in the window.
    pub(super) fn keep_from_tray(&mut self, id: DeviceId) {
        let fix = self
            .devices
            .iter()
            .find(|d| d.id == id)
            .and_then(|d| self.call_now(d))
            .and_then(|call| call.fix);
        match fix {
            None => {}
            Some(Fix::Keep | Fix::Back | Fix::Again) if !self.asks_first(id) => {
                self.set_mic(id, Control::Keep, true);
            }
            Some(Fix::Keep | Fix::Back | Fix::Again | Fix::Ask) => {
                self.go(Route::Device(id));
                self.set_mic(id, Control::Keep, true);
                self.asks.pending.push(WindowAsk::Open);
            }
        }
    }

    fn asks_first(&self, id: DeviceId) -> bool {
        music::must_ask(self.desktop.mic_state(id, Instant::now()).reading)
    }

    /// Adds the line of each headset in call quality to the tray's menu.
    pub(super) fn add_calls_to_tray(&mut self, items: &mut Vec<TrayItem>, now: Instant) {
        let calls: Vec<(DeviceId, Call)> = self
            .devices
            .iter()
            .filter_map(|d| Some((d.id, self.call_at(d, now)?)))
            .collect();
        for (id, call) in calls {
            menu::add_call(items, id, &call, &mut self.desktop.actions);
        }
    }

    /// Tells once when the other microphone went away while music quality is kept: apps hear
    /// nothing from then on. Closes a question about a headset that went away.
    pub(super) fn tell_silent(&mut self, now: Instant) {
        if self.keep_dialog().is_none() {
            // The headset went away: the question does not come back with it.
            self.music.cancel();
        }
        let connected = self.devices.iter().any(music::connected);
        let Some(reading) = self.desktop.mic_reading(now) else {
            return;
        };
        if self.music.others.take(reading, now) && connected {
            self.desktop.notify(music::silent_notice());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn reading(keep: Keep, other_mic: bool) -> MicReading {
        MicReading {
            headsets: BTreeMap::new(),
            keep,
            other_mic,
        }
    }

    #[test]
    fn losing_the_other_microphone_is_told_once_and_only_when_it_stays_away() {
        let start = Instant::now();
        let at = |s| start.checked_add(Duration::from_secs(s)).unwrap();
        let mut others = Others::default();
        let (on, silent) = (reading(Keep::On, true), reading(Keep::On, false));
        // From the start there was none: the person was asked, nothing is told.
        assert!(!others.take(&silent, at(0)));
        assert!(!others.take(&silent, at(60)));
        assert!(!others.take(&on, at(61)));
        // The sound system starts again: away for a moment.
        assert!(!others.take(&silent, at(62)));
        assert!(!others.take(&silent, at(66)));
        assert!(!others.take(&on, at(67)));
        // Unplugged.
        assert!(!others.take(&silent, at(70)));
        assert!(others.take(&silent, at(75)));
        assert!(!others.take(&silent, at(80)), "once");
        // Not kept: apps use the headset.
        others.take(&on, at(81));
        assert!(!others.take(&reading(Keep::Off, false), at(82)));
        assert!(!others.take(&silent, at(90)));
    }
}
