//! `dcx input screen`: a picture on the small screen of a keyboard, for as long as this command runs and no longer than was asked for.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use clap::Subcommand;
use dc_api::input_devices::{InputDevices, InputScreen, SCREEN_MINUTES, ScreenStage, read_picture};
use dc_core::{DeviceId, Timestamp};

use crate::app::{Wake, on_interrupt};
use crate::input::{failed, find};
use crate::render::clock_time;
use crate::{Failure, NOT_CONFIRMED, USAGE, say};

/// How often the time is looked at while a picture is there.
const TICK: Duration = Duration::from_millis(200);
const NOT_BACK: &str = "The keyboard did not confirm that it has its own screen back. Unplugging it brings it back, too.";
const LEFT: &str = "A picture may still be on the screen: Device Center or dcx was not closed as usual while one was shown.";
const ANOTHER: &str = "Another program, Device Center or dcx, shows a picture on this keyboard now, and gives the screen back itself.";

/// What to do.
#[derive(Debug, Subcommand)]
pub(crate) enum ScreenCommand {
    /// Show a picture, and wait. The keyboard gets its own screen back when the time is over, and before that on Ctrl-C or when the terminal is closed.
    Show {
        /// A PNG file. It is made to fit: black and white, 128 by 40 dots. It is not kept.
        file: PathBuf,
        /// Swap light and dark.
        #[arg(long)]
        swap: bool,
        /// Minutes until its own screen comes back: 1, 10 or 60. A picture that stays for hours can leave a mark on such a screen.
        #[arg(long = "for", value_name = "MINUTES", default_value = "10", value_parser = minutes_of)]
        minutes: u16,
    },
    /// Give the keyboard its own screen back.
    Back,
}

/// One of the times that are offered.
fn minutes_of(text: &str) -> Result<u16, String> {
    let minutes = text.parse().ok().filter(|m| SCREEN_MINUTES.contains(m));
    minutes.ok_or_else(|| {
        let all: Vec<String> = SCREEN_MINUTES.iter().map(u16::to_string).collect();
        format!("give one of these: {}", all.join(", "))
    })
}

pub(crate) fn run(
    devices: &InputDevices,
    query: &str,
    command: Option<&ScreenCommand>,
) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let id = device.peripheral.id;
    let Some(screen) = device.screen else {
        let text = "Device Center knows no way to show a picture on this device.";
        return Err(Failure::new(1, text));
    };
    match command {
        None => {
            match screen.stage {
                ScreenStage::MayBeLeft => say(LEFT)?,
                ScreenStage::ShownByAnother => say(ANOTHER)?,
                ScreenStage::Back { .. } => {
                    say(
                        "A picture was left there by a program that was cut off. The screen was given back now.",
                    )?;
                }
                ScreenStage::Own | ScreenStage::Sent { .. } | ScreenStage::NotBack { .. } => {}
            }
            say(
                "Shows a picture of yours for a while. Nothing is stored in the keyboard, and as far as we know the picture is gone after unplugging.",
            )?;
            say(&format!("  dcx input screen \"{query}\" show <file.png>"))?;
            say(&format!("  dcx input screen \"{query}\" back"))?;
            say(screen.tried())?;
            Ok(0)
        }
        Some(ScreenCommand::Show {
            file,
            swap,
            minutes,
        }) => show(devices, (id, &screen), file, *swap, *minutes),
        Some(ScreenCommand::Back) => give_back(devices, id),
    }
}

fn stage(devices: &InputDevices, id: DeviceId) -> Option<ScreenStage> {
    let all = devices.snapshots();
    let device = all.into_iter().find(|s| s.peripheral.id == id)?;
    device.screen.map(|s| s.stage)
}

fn show(
    devices: &InputDevices,
    (id, screen): (DeviceId, &InputScreen),
    file: &Path,
    swap: bool,
    minutes: u16,
) -> Result<u8, Failure> {
    let picture = read_picture(file)
        .map_err(|e| Failure::new(USAGE, format!("Cannot use {}: {e}.", file.display())))?;
    let picture = if swap { picture.swapped() } else { picture };
    let wake = Arc::new(Wake::default());
    // Before anything is sent: from here on Ctrl-C gives the screen back.
    let interrupted = on_interrupt(Arc::clone(&wake))?;
    let at = devices
        .show_picture(id, picture, minutes)
        .wait()
        .map_err(|e| failed(&e))?;
    if let Some(ScreenStage::Sent { until, .. }) = stage(devices, id) {
        say(&sent(at, until))?;
        say(screen.tried())?;
    }
    loop {
        if interrupted.load(Ordering::SeqCst) {
            return give_back(devices, id);
        }
        match stage(devices, id) {
            Some(ScreenStage::Sent { .. }) => wake.wait(TICK),
            now => return ended(now),
        }
    }
}

fn sent(at: Timestamp, until: Timestamp) -> String {
    format!(
        "Sent at {}. The keyboard does not say whether it shows it. Its own screen comes back at {}, or when you press Ctrl-C. Leave this running.",
        clock_time(at),
        clock_time(until)
    )
}

fn give_back(devices: &InputDevices, id: DeviceId) -> Result<u8, Failure> {
    let end = devices.give_screen_back(id).wait();
    let now = stage(devices, id);
    if let Err(error) = end
        && !matches!(now, Some(ScreenStage::NotBack { .. }))
    {
        return Err(failed(&error));
    }
    ended(now)
}

/// Says how it ended.
fn ended(now: Option<ScreenStage>) -> Result<u8, Failure> {
    match now {
        Some(ScreenStage::Back {
            confirmed: true, ..
        }) => say("The keyboard confirmed that it has its own screen back.")?,
        Some(ScreenStage::Back { at, .. }) => say(&format!(
            "The screen was given back at {}. The keyboard does not say whether it took it.",
            clock_time(at)
        ))?,
        // Nothing of ours is known to be there: it was unplugged.
        Some(ScreenStage::Own) | None => {
            say("The keyboard was unplugged. As far as we know, it has its own screen back then.")?;
        }
        Some(
            ScreenStage::NotBack { .. }
            | ScreenStage::Sent { .. }
            | ScreenStage::MayBeLeft
            | ScreenStage::ShownByAnother,
        ) => {
            return Err(Failure::new(NOT_CONFIRMED, NOT_BACK));
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_offered_times_are_taken() {
        for minutes in SCREEN_MINUTES {
            assert_eq!(minutes_of(&minutes.to_string()), Ok(minutes));
        }
        for text in ["", "0", "2", "61", "never", "-1"] {
            assert_eq!(
                minutes_of(text),
                Err("give one of these: 1, 10, 60".to_owned())
            );
        }
    }

    #[test]
    fn a_screen_is_called_back_only_when_the_keyboard_said_so() {
        let at = Timestamp::from_millis(0);
        for confirmed in [true, false] {
            assert!(ended(Some(ScreenStage::Back { at, confirmed })).is_ok());
        }
        assert!(ended(Some(ScreenStage::NotBack { again: at })).is_err());
        assert!(ended(Some(ScreenStage::MayBeLeft)).is_err());
        let text = sent(at, at);
        assert!(text.contains("does not say whether it shows it"), "{text}");
    }
}
