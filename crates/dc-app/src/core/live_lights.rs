//! Lights that follow the screen, the sound or a sequence (`dc_api::live_lights`): what the person chose, reading the
//! source while it is on, and asking each light for the colour.
//!
//! It is off at each start. The screen and the sound are read only while one of them is chosen, and what was read is not
//! kept.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use dc_api::desktop::ambient::{self, NoSource, Sound};
use dc_api::desktop::polled::{Polled, Said};
use dc_api::live_lights::{Follower, Pace, Sequence, can_follow, loudness};
use dc_core::input::Colour;
use dc_core::{DeviceId, Timestamp};

use super::AppCore;
use crate::screens::live_lights::LiveIntent;

/// How often the lights are looked at while something is chosen.
const LOOK: Duration = Duration::from_millis(500);

/// What is followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Follow {
    /// Nothing.
    #[default]
    Off,
    /// The screen's colour.
    Screen,
    /// How loud the computer plays, in [`LiveLights::colour`].
    Sound,
    /// The person's own colours.
    Own,
}

/// The colour white, which the sound starts with.
const WHITE: Colour = Colour {
    r: 255,
    g: 255,
    b: 255,
};

/// The part of the state for them.
pub struct LiveLights {
    follow: Follow,
    /// The colour that gets louder and quieter.
    pub(crate) colour: Colour,
    /// The person's own colours.
    pub(crate) sequence: Sequence,
    follower: Follower,
    screen: Option<Polled<[u8; 3]>>,
    sound: Option<Sound>,
    since: Option<Timestamp>,
    /// Why the chosen source cannot be read.
    pub(crate) no: Option<NoSource>,
    /// The devices whose settings were asked for while something is chosen.
    asked: BTreeSet<DeviceId>,
    changed: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Default for LiveLights {
    fn default() -> Self {
        Self {
            follow: Follow::Off,
            colour: WHITE,
            sequence: Sequence {
                colours: Vec::new(),
                pace: Pace::Medium,
                fade: true,
            },
            follower: Follower::default(),
            screen: None,
            sound: None,
            since: None,
            no: None,
            asked: BTreeSet::new(),
            changed: None,
        }
    }
}

impl LiveLights {
    /// What is chosen.
    pub(crate) fn follow(&self) -> Follow {
        self.follow
    }

    /// The devices whose light did not take a colour.
    pub(crate) fn failed(&self) -> Vec<DeviceId> {
        self.follower.failed()
    }

    fn stop_sources(&mut self) {
        self.screen = None;
        self.sound = None;
        self.no = None;
    }

    fn choose(&mut self, follow: Follow, now: Timestamp) {
        self.stop_sources();
        self.follow = follow;
        self.asked.clear();
        self.follower.try_again();
        self.since = Some(now);
        let repaint = self.changed.clone().unwrap_or_else(|| Arc::new(|| {}));
        match follow {
            Follow::Off | Follow::Own => {}
            Follow::Screen => match ambient::can_read_screen() {
                Ok(()) => self.screen = Some(ambient::screen_colour(repaint)),
                Err(no) => self.no = Some(no),
            },
            Follow::Sound => match Sound::start(repaint) {
                Ok(sound) => self.sound = Some(sound),
                Err(no) => self.no = Some(no),
            },
        }
    }

    /// The colour of this moment; `None` while there is none to show.
    fn colour_now(&self, now: Timestamp) -> Option<Colour> {
        let since = self.since?;
        let ms = u64::try_from(now.as_millis().saturating_sub(since.as_millis())).unwrap_or(0);
        match self.follow {
            Follow::Off => None,
            Follow::Own => self.sequence.at(ms),
            Follow::Screen => match self.screen.as_ref()?.said() {
                Said::Is([r, g, b]) => Some(Colour { r, g, b }),
                Said::NotYet | Said::NotHere => None,
            },
            Follow::Sound => {
                let level = self.sound.as_ref()?.level()?;
                Some(loudness(self.colour, level))
            }
        }
    }

    /// The person chose something else for the lights, such as a scene: nothing more is sent, and nothing goes back.
    pub(crate) fn cut(&mut self) {
        self.stop_sources();
        self.follow = Follow::Off;
        self.follower = Follower::default();
    }

    /// The person set the lights of this device themselves.
    pub(crate) fn leave(&mut self, id: DeviceId) {
        self.follower.forget(id);
    }
}

impl AppCore {
    /// Lets the sources wake the window.
    pub fn watch_lights_with(&mut self, changed: Arc<dyn Fn() + Send + Sync>) {
        self.live_lights.changed = Some(changed);
    }

    /// The part of a tick for them. Whether there is anything new to draw.
    pub(super) fn tick_live_lights(&mut self) -> bool {
        let now = self.clock.now();
        if self.closing.is_some() {
            self.live_lights.stop_sources();
            return false;
        }
        let list = self.input_devices.list().to_vec();
        let follow = self.live_lights.follow;
        // The page is drawn again when a device answers, not when it is asked.
        if follow == Follow::Off {
            for (id, setting) in self.live_lights.follower.restore(&list) {
                self.input_devices.request_for_now(id, setting);
            }
            return false;
        }
        // Lights are known only once a device was read.
        for s in &list {
            let id = s.peripheral.id;
            if s.known_lit && s.settings.is_none() && self.live_lights.asked.insert(id) {
                self.input_devices.read_aside(id, false);
            }
        }
        let Some(colour) = self.live_lights.colour_now(now) else {
            return false;
        };
        let millis = u64::try_from(now.as_millis()).unwrap_or(0);
        for (id, setting) in self.live_lights.follower.step(&list, colour, millis) {
            self.input_devices.request_for_now(id, setting);
        }
        false
    }

    /// How long until the lights are looked at again.
    pub(super) fn live_lights_due(&self) -> Option<Duration> {
        let busy = self.live_lights.follow != Follow::Off || !self.live_lights.follower.is_empty();
        busy.then_some(LOOK)
    }

    /// The devices whose lights can follow.
    #[must_use]
    pub fn followers(&self) -> Vec<(DeviceId, String)> {
        let able = self.input_devices.list().iter().filter(|s| can_follow(s));
        able.map(|s| (s.peripheral.id, crate::view::input::name(s)))
            .collect()
    }

    /// Does what the page asked for.
    pub(crate) fn apply_live_lights(&mut self, intent: LiveIntent) {
        let now = self.clock.now();
        match intent {
            LiveIntent::Follow(follow) => self.live_lights.choose(follow, now),
            LiveIntent::Colour(colour) => self.live_lights.colour = colour,
            LiveIntent::Toggle(colour) => {
                let colours = &mut self.live_lights.sequence.colours;
                if colours.contains(&colour) {
                    colours.retain(|c| *c != colour);
                } else if colours.len() < dc_api::live_lights::MAX_COLOURS {
                    colours.push(colour);
                }
            }
            LiveIntent::Pace(pace) => self.live_lights.sequence.pace = pace,
            LiveIntent::Fade(on) => self.live_lights.sequence.fade = on,
        }
    }
}
