//! Lights that follow the screen, the sound or a sequence (`dc_api::live_lights`): what the person chose, reading the
//! source while it is on, and asking each light for the colour.
//!
//! It is off at each start. The screen and the sound are read only while one of them is chosen, and what was read is not
//! kept.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use dc_api::desktop::ambient::{self, NoSource, Quiet, Sound};
use dc_api::desktop::polled::{Polled, Said};
use dc_api::input_devices::{InputSnapshot, InputState};
use dc_api::live_lights::{Follower, Kept, NotKept, Pace, Sequence, Store, can_follow, loudness};
use dc_core::input::Colour;
use dc_core::{DeviceId, Timestamp};

use super::AppCore;
use crate::screens::live_lights::LiveIntent;

/// How often the lights are looked at while something is chosen.
const LOOK: Duration = Duration::from_millis(500);
/// How long quitting waits for the old lights.
const CLOSE_WITHIN: Duration = Duration::from_secs(3);
/// How often a light that follows is read again, to see what something else set, and how long a device that could not be
/// read is left alone before it is asked again.
const READ_AGAIN_MS: u64 = 10_000;
/// How long before the old lights are written again after that failed.
const WRITE_AGAIN_MS: u64 = 5000;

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
    /// When the settings of each device were last asked for.
    asked: BTreeMap<DeviceId, u64>,
    changed: Option<Arc<dyn Fn() + Send + Sync>>,
    disk: Option<Disk>,
    /// When quitting gives up on a light that does not come back.
    closing: Option<Instant>,
}

/// What could not be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unkept {
    /// The old light: nothing follows without it.
    Old,
    /// The colour to be sent next: the old light is kept.
    Colour,
}

/// The thread that keeps the old lights on the disk.
struct Disk {
    write: Sender<Vec<Kept>>,
    /// What an earlier run left, once it was read.
    left: Receiver<Vec<Kept>>,
    /// What was written, or what of it was not.
    written: Receiver<Result<Vec<Kept>, Unkept>>,
    /// What was last handed over.
    sent: Option<Vec<Kept>>,
    read: bool,
    /// When the last write failed, until one succeeds.
    failed_at: Option<u64>,
    unkept: Option<Unkept>,
}

impl Disk {
    fn start(mut store: Store, repaint: dc_api::Repaint) -> Self {
        let (write, rest) = channel::<Vec<Kept>>();
        let (loaded, left) = channel();
        let (done, written) = channel();
        let thread = std::thread::Builder::new()
            .name("dc-followed-lights".to_owned())
            .spawn(move || {
                let _ = loaded.send(store.load());
                repaint();
                while let Ok(next) = rest.recv() {
                    let saved = store.save(&next).map_err(|e| {
                        let (what, error) = match e {
                            NotKept::Old(e) => (Unkept::Old, e),
                            NotKept::Last(e) => (Unkept::Colour, e),
                        };
                        tracing::warn!(error = %error.kind(), "the lights that follow are not kept");
                        what
                    });
                    let _ = done.send(saved.map(|_| next));
                    repaint();
                }
            });
        if let Err(e) = thread {
            tracing::warn!(error = %e.kind(), "the old lights are not kept, so no light follows");
        }
        Self {
            write,
            left,
            written,
            sent: None,
            read: false,
            failed_at: None,
            unkept: None,
        }
    }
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
            asked: BTreeMap::new(),
            changed: None,
            disk: None,
            closing: None,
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

    /// What of the lights could not be written to the disk last.
    pub(crate) fn unkept(&self) -> Option<Unkept> {
        self.disk.as_ref().and_then(|d| d.unkept)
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
        self.follower.choose();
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
                let level = self.sound.as_ref()?.level().ok()?;
                Some(loudness(self.colour, level))
            }
        }
    }

    /// Why the chosen source gives no colour now, though it can be read here. It is tried again by itself.
    pub(crate) fn quiet(&self) -> Option<&'static str> {
        if let Some(screen) = &self.screen {
            return match screen.said() {
                Said::NotHere => Some("The screen could not be read just now."),
                Said::NotYet | Said::Is(_) => None,
            };
        }
        match self.sound.as_ref()?.level() {
            Ok(_) | Err(Quiet::NotYet) => None,
            Err(Quiet::NoMonitor) => Some(
                "There is no output whose sound can be listened to. A microphone is never used.",
            ),
            Err(Quiet::NotRunning) => Some("The program that listens to the sound stopped."),
        }
    }

    /// The person set the lights of this device themselves, or a scene did.
    pub(crate) fn leave(&mut self, id: DeviceId) {
        self.follower.leave(id);
    }

    /// The devices left alone since something else set their light.
    pub(crate) fn left(&self, id: DeviceId) -> bool {
        self.follower.left().contains(&id)
    }

    /// Keeps the old lights on the disk; a light gets a colour only once its old one is there.
    fn keep(&mut self, now_ms: u64) {
        let Some(disk) = &mut self.disk else {
            let kept = self.follower.to_keep();
            self.follower.saved(&kept);
            return;
        };
        if let Ok(left) = disk.left.try_recv() {
            // What is there is not written again; with nothing there and nothing to keep, no file is touched.
            disk.sent = Some(left.clone());
            self.follower.recover(left);
            disk.read = true;
        }
        while let Ok(written) = disk.written.try_recv() {
            disk.unkept = written.as_ref().err().copied();
            match written {
                Ok(written) => self.follower.saved(&written),
                Err(_) => disk.failed_at = Some(now_ms),
            }
        }
        if disk
            .failed_at
            .is_some_and(|at| now_ms.saturating_sub(at) >= WRITE_AGAIN_MS)
        {
            disk.failed_at = None;
            disk.sent = None;
        }
        // Nothing is written over before what an earlier run left was read.
        let now = self.follower.to_keep();
        if disk.read && disk.sent.as_ref() != Some(&now) {
            let _ = disk.write.send(now.clone());
            disk.sent = Some(now);
        }
    }
}

impl AppCore {
    /// Keeps the old lights of what follows in `dir` and the colours sent last in `last_dir`, and puts back what an
    /// earlier run left followed.
    pub fn keep_lights_in(&mut self, dir: PathBuf, last_dir: PathBuf, repaint: dc_api::Repaint) {
        self.live_lights.disk = Some(Disk::start(Store::new(dir, last_dir), repaint));
    }

    /// Before the app ends: following ends, and the old lights are waited for, for a short while. Whether to wait.
    pub(super) fn close_lights(&mut self) -> bool {
        let now = self.clock.now();
        if self.live_lights.follow != Follow::Off {
            self.live_lights.choose(Follow::Off, now);
        }
        let millis = u64::try_from(now.as_millis()).unwrap_or(0);
        self.live_lights.keep(millis);
        let list = self.input_devices.list().to_vec();
        if !self.live_lights.follower.restoring(&list) {
            return false;
        }
        let until = *self.live_lights.closing.get_or_insert_with(|| {
            let now = Instant::now();
            now.checked_add(CLOSE_WITHIN).unwrap_or(now)
        });
        self.put_lights_as_before(&list, millis);
        Instant::now() < until
    }

    /// Asks for what is to go back to its old light.
    fn put_lights_as_before(&mut self, list: &[InputSnapshot], millis: u64) {
        for (id, setting) in self.live_lights.follower.restore(list, millis) {
            if self.input_devices.request_for_now(id, setting) {
                self.live_lights.follower.sent_back(id, millis);
            }
        }
    }

    /// Reads the devices whose lights follow or have to go back, now and then: something else can have set them, and one
    /// that could not be read is asked again.
    fn read_followers(&mut self, list: &[InputSnapshot], millis: u64) {
        let follow = self.live_lights.follow;
        // Once nothing follows and nothing waits to go back, nothing is read any more.
        let busy = follow != Follow::Off || self.live_lights.follower.restoring(list);
        let kept = self.live_lights.follower.devices();
        let old: BTreeSet<DeviceId> = kept.filter(|_| busy).collect();
        for s in list {
            let id = s.peripheral.id;
            let unknown = follow != Follow::Off && s.known_lit && s.settings.is_none();
            if s.state != InputState::On || !(unknown || old.contains(&id)) {
                continue;
            }
            let recently = self.live_lights.asked.get(&id).copied();
            // What is known of one that starts to follow is taken as it is; it is read again later.
            if recently.is_none() && s.settings.is_some() {
                self.live_lights.asked.insert(id, millis);
            } else if recently.is_none_or(|at| millis.saturating_sub(at) >= READ_AGAIN_MS) {
                self.live_lights.asked.insert(id, millis);
                self.input_devices.read_aside(id, false);
            }
        }
    }

    /// Whether a game, a scene or the dark screen has the lights now.
    pub(crate) fn lights_paused(&self) -> bool {
        self.games.is_on() || self.dark.is_on() || self.scenes.run.is_some()
    }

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
        let millis = u64::try_from(now.as_millis()).unwrap_or(0);
        self.live_lights.keep(millis);
        let list = self.input_devices.list().to_vec();
        let follow = self.live_lights.follow;
        self.read_followers(&list, millis);
        if self.lights_paused() {
            return false;
        }
        // The page is drawn again when a device answers, not when it is asked.
        if follow == Follow::Off {
            self.put_lights_as_before(&list, millis);
            return false;
        }
        let Some(colour) = self.live_lights.colour_now(now) else {
            return false;
        };
        // A device that is being read gets nothing until it said what it shows.
        let read: Vec<InputSnapshot> = list
            .into_iter()
            .filter(|s| !self.input_devices.reads_aside(s.peripheral.id))
            .collect();
        for (id, setting) in self.live_lights.follower.step(&read, colour, millis) {
            if self.input_devices.request_for_now(id, setting.clone()) {
                self.live_lights.follower.sent(id, &setting, millis);
            }
        }
        // What is to be sent next is written down now, and goes out once it is there.
        self.live_lights.keep(millis);
        false
    }

    /// How long until the lights are looked at again.
    pub(super) fn live_lights_due(&self) -> Option<Duration> {
        let busy = self.live_lights.follow != Follow::Off
            || self
                .live_lights
                .follower
                .restoring(self.input_devices.list());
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
