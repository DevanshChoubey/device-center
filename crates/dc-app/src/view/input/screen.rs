//! The page "Picture on the screen" of a keyboard (design/mock/ready.js, scenes `scr-*`), as plain data.

use std::path::PathBuf;

use dc_api::ApiError;
use dc_api::input_devices::{
    InputScreen, InputState, Picture, PictureError, SCREEN_MINUTES, ScreenStage,
};
use dc_core::Timestamp;

use super::page::refusal;
use super::{InputGroup, InputRow, Shown, banner as state_banner, name};
use crate::route::InputSub;
use crate::view::headset::Banner;
use crate::view::time::{Now, day_time};

/// The title of the page and of the row that leads to it.
pub const SCREEN: &str = "Picture on the screen";
/// Under the title.
pub const LEAD: &str = "Shows a picture of yours on the small screen of the keyboard for a while.";
/// The row that swaps.
pub const SWAP: &str = "Swap light and dark";
/// The row of the time.
pub const COMES_BACK: &str = "The keyboard's own screen comes back after";
/// Under it.
pub const MARK: &str = "A picture that stays for hours can leave a mark on such a screen";
/// Where the path is written, where the system has no window for it.
pub const PATH: &str = "The full path of the file";

/// What is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// A picture goes to the screen.
    Show,
    /// The screen goes back.
    Back,
}

/// What a click on the page asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenIntent {
    /// Have the system ask for a file.
    Choose,
    /// Read this file.
    File(PathBuf),
    /// The path that is written now. Nothing is read yet.
    Write(String),
    /// Swap light and dark.
    Swap,
    /// Show it for so many minutes, once it is shown.
    For(u16),
    /// Send the picture.
    Show,
    /// Give the keyboard its own screen back.
    Back,
}

/// What the hub knows beside the keyboard.
#[derive(Debug, Clone, Copy)]
pub struct ScreenState<'a> {
    /// A file is being chosen or read.
    pub picking: bool,
    /// The chosen picture: the name of its file, how it will look, and whether light and dark are swapped.
    pub picture: Option<(&'a str, &'a Picture, bool)>,
    /// Why the last file was not used.
    pub wrong: Option<PictureError>,
    /// The path that is written.
    pub path: &'a str,
    /// The chosen time.
    pub minutes: u16,
    /// What is on its way.
    pub waits: Option<Doing>,
    /// What failed last, and why.
    pub failed: Option<(Doing, &'a ApiError)>,
}

/// The line under the settings of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenLine {
    /// It waits.
    Waits(&'static str),
    /// What happened.
    Said(String),
    /// What failed, and whether it can be tried again.
    Failed(String, bool),
}

/// The page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenPage {
    /// Over the picture.
    pub banners: Vec<Banner>,
    /// The picture as it will look.
    pub picture: Option<Picture>,
    /// The row of the file: its title and the line under it.
    pub file: (String, String),
    /// What its button says, and whether it can be pressed.
    pub choose: (&'static str, bool),
    /// The switch, once there is a picture: on, and whether it can be used.
    pub swap: Option<(bool, bool)>,
    /// The times: label, minutes, and whether it is the chosen one.
    pub times: Vec<(String, u16, bool)>,
    /// Whether another one can be chosen.
    pub times_enabled: bool,
    /// What happened.
    pub line: Option<ScreenLine>,
    /// The button: its label, what it asks for, and whether it can be pressed.
    pub action: (&'static str, ScreenIntent, bool),
    /// Under it.
    pub footnote: String,
}

fn time_label(minutes: u16) -> String {
    match minutes {
        1 => "1 minute".to_owned(),
        60 => "1 hour".to_owned(),
        _ => format!("{minutes} minutes"),
    }
}

/// The group on the page of the keyboard that leads here.
pub(super) fn group(s: &dc_api::input_devices::InputSnapshot) -> Option<InputGroup> {
    s.screen?;
    Some(InputGroup {
        title: "Screen",
        rows: vec![InputRow::Open {
            title: SCREEN.to_owned(),
            sub: "Shows one of your pictures for a while. Nothing is stored".to_owned(),
            page: InputSub::Screen,
        }],
        note: None,
    })
}

fn told(
    (device, screen): (&Shown, &InputScreen),
    state: ScreenState<'_>,
    now: &Now,
) -> Option<ScreenLine> {
    match state.waits {
        Some(Doing::Show) => return Some(ScreenLine::Waits("Sending the picture\u{2026}")),
        Some(Doing::Back) => {
            return Some(ScreenLine::Waits("Giving the screen back\u{2026}"));
        }
        None => {}
    }
    let not_back = || {
        let text = format!(
            "{} did not confirm that it has its own screen back. Unplugging it brings it back, too.",
            name(device)
        );
        Some(ScreenLine::Failed(text, true))
    };
    match state.failed {
        Some((Doing::Show, ApiError::NotConnected)) => {
            let text = "Could not be sent: the keyboard was unplugged. Its own screen is back once it is plugged in.";
            return Some(ScreenLine::Failed(text.to_owned(), false));
        }
        Some((Doing::Show, why)) => return Some(ScreenLine::Failed(refusal(why), false)),
        // Where it stands says it, in the words of the page.
        Some((Doing::Back, _)) if matches!(screen.stage, ScreenStage::NotBack { .. }) => {
            return not_back();
        }
        Some((Doing::Back, why)) => return Some(ScreenLine::Failed(refusal(why), true)),
        None => {}
    }
    let time = |at: Timestamp| day_time(at, now);
    match screen.stage {
        ScreenStage::Own | ScreenStage::MayBeLeft | ScreenStage::ShownByAnother => None,
        ScreenStage::Sent { at, until } => Some(ScreenLine::Said(format!(
            "Sent at {}. The keyboard does not say whether it shows it. Its own screen comes back at {}.",
            time(at),
            time(until)
        ))),
        ScreenStage::Back {
            confirmed: true, ..
        } => Some(ScreenLine::Said(
            "The keyboard confirmed that it has its own screen back.".to_owned(),
        )),
        ScreenStage::Back { at, .. } => Some(ScreenLine::Said(format!(
            "The screen was given back at {}. The keyboard does not say whether it took it.",
            time(at)
        ))),
        ScreenStage::NotBack { .. } => not_back(),
    }
}

fn footnote(screen: &InputScreen) -> String {
    let tried = screen.tried();
    format!(
        "Nothing is stored: the picture that is stored in the keyboard stays there, and as far as we know yours is gone after unplugging. Your file \
         stays on this computer, and Device Center does not keep a copy. The screen is also given back when Device Center is closed. {tried}"
    )
}

/// The page of `device`; `None` for one without such a screen.
#[must_use]
pub fn screen_page(device: &Shown, state: ScreenState<'_>, now: &Now) -> Option<ScreenPage> {
    let screen = device.screen.as_ref()?;
    let on = device.state == InputState::On;
    let busy = state.waits.is_some();
    let up = on && screen.stage.may_show_ours();
    let mut banners: Vec<Banner> = state_banner(device, now).into_iter().collect();
    if on && screen.stage == ScreenStage::MayBeLeft {
        banners.push(Banner {
            warn: true,
            title: "A picture may still be on the screen.".to_owned(),
            text: "Device Center was not closed as usual while one was shown. Give the screen back, or unplug the keyboard."
                .to_owned(),
        });
    }
    let another = on && screen.stage == ScreenStage::ShownByAnother;
    if another {
        banners.push(Banner {
            warn: false,
            title: "Another program shows a picture on this screen now.".to_owned(),
            text: "It is dcx, or Device Center once more, and gives the screen back itself."
                .to_owned(),
        });
    }
    if let Some(why) = state.wrong {
        banners.push(Banner {
            warn: true,
            title: "This picture could not be opened.".to_owned(),
            text: match why {
                PictureError::NotPng => "This is not a PNG. Save it as PNG first.".to_owned(),
                PictureError::NoPicture => "The PNG file is damaged.".to_owned(),
                PictureError::NotRead => "The file could not be read.".to_owned(),
                PictureError::TooBig => {
                    "It is too big: at most 8192 dots on a side, 24 million in all, and 20 MB."
                        .to_owned()
                }
            },
        });
    }
    let has = state.picture.is_some();
    let file = match state.picture {
        Some((name, ..)) => (
            name.to_owned(),
            "Made to fit: black and white, 128 by 40 dots".to_owned(),
        ),
        None => (
            "Choose a picture".to_owned(),
            "PNG. It is made to fit: black and white, 128 by 40 dots".to_owned(),
        ),
    };
    let choose = if has {
        "Another one\u{2026}"
    } else {
        "Choose\u{2026}"
    };
    let times = SCREEN_MINUTES
        .iter()
        .map(|m| (time_label(*m), *m, *m == state.minutes));
    Some(ScreenPage {
        banners,
        picture: state.picture.map(|(_, picture, _)| picture.clone()),
        file,
        choose: (choose, !busy && !state.picking),
        swap: state.picture.map(|(.., swapped)| (swapped, !busy)),
        times: times.collect(),
        times_enabled: has && !busy && !up,
        line: told((device, screen), state, now).filter(|_| on || state.failed.is_some()),
        action: if up {
            ("Give the screen back", ScreenIntent::Back, !busy)
        } else {
            (
                "Show it",
                ScreenIntent::Show,
                on && has && !busy && !another,
            )
        },
        footnote: footnote(screen),
    })
}
