//! "Picture on the screen" as the hub holds it: the picture that was chosen, what is on its way, and how it ended. The picture is only in the memory
//! of the app; its file is read once and not kept.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use dc_api::ApiError;
use dc_api::input_devices::{Picture, PictureError, read_picture};
use dc_core::{DeviceId, Timestamp};

use super::{Answer, InputHub};
use crate::view::input::screen::{Doing, ScreenIntent, ScreenState};

/// The time that is chosen at first, in minutes.
const MINUTES: u16 = 10;

/// A file that was chosen, by its name, or why it could not be used. `None`: none was chosen.
type Picked = Option<(String, Result<Picture, PictureError>)>;

/// A picture for a keyboard.
struct Chosen {
    id: DeviceId,
    name: String,
    /// As it will look, swapped or not.
    picture: Picture,
    swapped: bool,
}

pub(super) struct ScreenDesk {
    picking: Option<(DeviceId, Receiver<Picked>)>,
    chosen: Option<Chosen>,
    /// The keyboard for which the last file was no picture.
    wrong: Option<(DeviceId, PictureError)>,
    /// The path that is written where there is no window to choose a file.
    path: String,
    minutes: u16,
    asked: Option<(DeviceId, Doing, Answer<Timestamp>)>,
    failed: Option<(DeviceId, Doing, ApiError)>,
}

impl Default for ScreenDesk {
    fn default() -> Self {
        Self {
            picking: None,
            chosen: None,
            wrong: None,
            path: String::new(),
            minutes: MINUTES,
            asked: None,
            failed: None,
        }
    }
}

fn read(path: &Path) -> Picked {
    let name = path.file_name()?.to_string_lossy().into_owned();
    Some((name, read_picture(path)))
}

impl InputHub {
    /// What the page about the screen of `id` needs beside the keyboard itself.
    #[must_use]
    pub fn screen_state(&self, id: DeviceId) -> ScreenState<'_> {
        let desk = &self.screens;
        let chosen = desk.chosen.as_ref().filter(|c| c.id == id);
        ScreenState {
            picking: desk.picking.is_some(),
            picture: chosen.map(|c| (c.name.as_str(), &c.picture, c.swapped)),
            wrong: desk.wrong.filter(|(of, _)| *of == id).map(|(_, why)| why),
            path: &desk.path,
            minutes: desk.minutes,
            waits: desk.asked.as_ref().filter(|a| a.0 == id).map(|a| a.1),
            failed: (desk.failed.as_ref())
                .filter(|f| f.0 == id)
                .map(|(_, what, why)| (*what, why)),
        }
    }

    pub(crate) fn screen(&mut self, id: DeviceId, step: ScreenIntent, wake: &egui::Context) {
        match step {
            ScreenIntent::Choose => {
                self.pick(id, wake, || dc_api::actions::choose_file().ok().flatten());
            }
            ScreenIntent::File(path) => self.pick(id, wake, move || Some(path)),
            ScreenIntent::Write(path) => self.screens.path = path,
            ScreenIntent::Swap => {
                if let Some(chosen) = &mut self.screens.chosen {
                    chosen.picture = chosen.picture.swapped();
                    chosen.swapped = !chosen.swapped;
                }
            }
            ScreenIntent::For(minutes) => self.screens.minutes = minutes,
            ScreenIntent::Show => {
                let chosen = self.screens.chosen.as_ref().filter(|c| c.id == id);
                if let Some(picture) = chosen.map(|c| c.picture.clone()) {
                    let minutes = self.screens.minutes;
                    let ask = self.service.as_ref();
                    let ask = ask.map(|s| s.show_picture(id, picture, minutes));
                    self.screen_asks(id, Doing::Show, ask);
                }
            }
            ScreenIntent::Back => {
                let ask = self.service.as_ref().map(|s| s.give_screen_back(id));
                self.screen_asks(id, Doing::Back, ask);
            }
        }
    }

    fn screen_asks(&mut self, id: DeviceId, what: Doing, ask: Option<Answer<Timestamp>>) {
        self.screens.failed = None;
        match ask {
            Some(answer) => self.screens.asked = Some((id, what, answer)),
            None => self.screens.failed = Some((id, what, ApiError::NotConnected)),
        }
    }

    /// Has a file chosen and read on a thread of its own: both can take as long as they like.
    fn pick(
        &mut self,
        id: DeviceId,
        wake: &egui::Context,
        path: impl FnOnce() -> Option<PathBuf> + Send + 'static,
    ) {
        if self.screens.picking.is_some() {
            return;
        }
        let (tx, answer) = channel();
        let wake = wake.clone();
        let thread = std::thread::Builder::new().name("dc-picture".to_owned());
        let spawned = thread.spawn(move || {
            let _ = tx.send(path().as_deref().and_then(read));
            wake.request_repaint();
        });
        self.screens.picking = spawned.is_ok().then_some((id, answer));
    }

    /// Takes in what came. Whether anything did.
    pub(super) fn poll_screens(&mut self) -> bool {
        let mut changed = false;
        let picked = self.screens.picking.as_ref();
        match picked.map(|(id, answer)| (*id, answer.try_recv())) {
            None | Some((_, Err(TryRecvError::Empty))) => {}
            Some((id, answer)) => {
                changed = true;
                self.screens.picking = None;
                match answer.ok().flatten() {
                    // It was closed without one: what was chosen before stays.
                    None => {}
                    Some((name, Ok(picture))) => {
                        self.screens.wrong = None;
                        self.screens.failed = None;
                        self.screens.chosen = Some(Chosen {
                            id,
                            name,
                            picture,
                            swapped: false,
                        });
                    }
                    Some((_, Err(why))) => self.screens.wrong = Some((id, why)),
                }
            }
        }
        if let Some((id, what, answer)) = &self.screens.asked
            && let Some(end) = answer()
        {
            changed = true;
            self.screens.failed = end.err().map(|why| (*id, *what, why));
            self.screens.asked = None;
        }
        changed
    }

    /// Whether something about a screen is on its way that turns a spinner.
    pub(super) fn screen_waits(&self) -> bool {
        self.screens.asked.is_some()
    }
}
