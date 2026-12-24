//! `dcx music show|on|off`: whether a headset sounds in call quality now, and Keep music quality, as
//! the app's switch does it (`dc_api::desktop::mic`). It starts no Bluetooth: it talks to the sound
//! system only, and says a change took only when the sound system reads it back.
//!
//! Exit codes: 0 done, 1 nothing changed, 3 not confirmed, or on and still in call quality.

use clap::Subcommand;
use dc_api::desktop::DesktopError;
use dc_api::desktop::mic::{
    ENDS_CALL_QUALITY, HELD_BY_THE_APP, Keep, MicReading, Microphones, Quality,
};

use crate::{Failure, NOT_CONFIRMED, say};

/// What to do with music quality.
#[derive(Debug, Clone, Copy, Subcommand)]
pub(crate) enum MusicCommand {
    /// Whether a headset is in call quality now, and whether music quality is kept.
    Show,
    /// Keep music quality: apps use another microphone of this computer, not the headset's.
    On {
        /// Do it although this computer has no other microphone: apps and calls then hear nothing
        /// from you.
        #[arg(long)]
        without_microphone: bool,
    },
    /// Apps may use the headset's microphone again, in call quality.
    Off,
}

const NO_OTHER: &str = "This computer has no other microphone";
const WINDOWS: &str = "Windows does not let apps choose the microphone for other apps, so dcx cannot \
                       keep music quality. Your microphones are listed in Settings > System > Sound > \
                       Input.";

fn failure(error: &DesktopError) -> Failure {
    let why = match error {
        DesktopError::NoService => {
            "it needs WirePlumber 0.5 or later, which this computer does not run"
        }
        DesktopError::NotOnThisSystem => "it is not available on this system",
        DesktopError::NoBus(_)
        | DesktopError::Refused(_)
        | DesktopError::Blocked
        | DesktopError::Io(_) => "the sound system did not answer",
    };
    Failure::new(1, format!("Music quality: {why}."))
}

/// What `reading` says, a line each.
fn lines(reading: &MicReading) -> Vec<String> {
    let mut lines: Vec<String> = reading
        .headsets
        .iter()
        .filter(|(_, h)| h.quality == Quality::Call)
        .map(|(id, _)| {
            format!(
                "The headset {} is in call quality now: its microphone is in use.",
                id.short()
            )
        })
        .collect();
    if lines.is_empty() {
        lines.push("No headset is in call quality now.".to_owned());
    }
    lines.push(match reading.keep {
        Keep::On if HELD_BY_THE_APP => {
            "Music quality is kept, while Device Center is running.".to_owned()
        }
        Keep::On => "Music quality is kept: apps do not use the headset's microphone.".to_owned(),
        Keep::Off | Keep::NoOtherMic => {
            "Music quality is not kept: a headset switches to call quality when an app uses its \
             microphone."
                .to_owned()
        }
        Keep::NotOnThisSystem => WINDOWS.to_owned(),
    });
    match (reading.keep, reading.other_mic) {
        (Keep::On, false) => lines.push(format!("{NO_OTHER}: apps hear nothing from you.")),
        (Keep::Off | Keep::NoOtherMic, false) => lines.push(format!("{NO_OTHER}.")),
        (Keep::On | Keep::Off | Keep::NoOtherMic, true) | (Keep::NotOnThisSystem, _) => {}
    }
    lines
}

fn set(mics: &mut dyn Microphones, on: bool, silent: bool) -> Result<Vec<String>, Failure> {
    let before = mics.read().map_err(|e| failure(&e))?;
    let nothing = |why: &str| Err(Failure::new(1, format!("{why} Nothing changed.")));
    let in_call = |r: &MicReading| r.headsets.values().any(|h| h.quality == Quality::Call);
    match before.keep {
        Keep::NotOnThisSystem => return nothing(WINDOWS),
        Keep::NoOtherMic if on => {
            return nothing(&format!("{NO_OTHER} that could be used instead."));
        }
        Keep::Off if on && !before.other_mic && !silent => {
            return nothing(&format!(
                "{NO_OTHER}: apps and calls would hear nothing from you. To do it all the same, \
                 use `dcx music on --without-microphone`."
            ));
        }
        Keep::On | Keep::Off | Keep::NoOtherMic => {}
    }
    let after = mics.set_keep(on).map_err(|error| {
        let still = if before.keep == Keep::On {
            "still kept"
        } else {
            "still not kept"
        };
        tracing::warn!(%error, "music quality");
        Failure::new(
            NOT_CONFIRMED,
            format!("The sound system did not confirm the change. Music quality is {still}."),
        )
    })?;
    if on && in_call(&after) {
        let why = if ENDS_CALL_QUALITY {
            "but a headset is still in call quality."
        } else {
            "but an app still uses the headset's microphone: choose another one in that app."
        };
        return Err(Failure::new(
            NOT_CONFIRMED,
            format!("Music quality is kept now, {why}"),
        ));
    }
    Ok(lines(&after))
}

/// Runs one `dcx music` command. `mics`: this computer's, or none (a replay, which never reaches
/// this computer's sound system).
pub(crate) fn run(
    command: MusicCommand,
    mics: Option<Box<dyn Microphones>>,
) -> Result<u8, Failure> {
    let mut mics = mics.ok_or_else(|| failure(&DesktopError::NotOnThisSystem))?;
    let said = match command {
        MusicCommand::Show => lines(&mics.read().map_err(|e| failure(&e))?),
        MusicCommand::On { without_microphone } => set(mics.as_mut(), true, without_microphone)?,
        MusicCommand::Off => set(mics.as_mut(), false, false)?,
    };
    said.iter().try_for_each(|line| say(line))?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use dc_api::desktop::mic::Headset;
    use dc_core::DeviceId;

    use super::*;

    /// A sound system: what it reads, and whether a change reads back.
    struct Fake {
        reading: MicReading,
        confirms: bool,
        asked: Vec<bool>,
    }

    impl Microphones for Fake {
        fn read(&mut self) -> Result<MicReading, DesktopError> {
            Ok(self.reading.clone())
        }
        fn set_mute(&mut self, _: DeviceId, _: bool) -> Result<MicReading, DesktopError> {
            Err(DesktopError::NotOnThisSystem)
        }
        fn set_keep(&mut self, keep: bool) -> Result<MicReading, DesktopError> {
            self.asked.push(keep);
            if !self.confirms {
                return Err(DesktopError::Refused("no".to_owned()));
            }
            self.reading.keep = if keep { Keep::On } else { Keep::Off };
            self.read()
        }
    }

    fn fake(quality: Quality, keep: Keep, other_mic: bool) -> Fake {
        let headset = Headset {
            muted: false,
            quality,
        };
        Fake {
            reading: MicReading {
                headsets: BTreeMap::from([(DeviceId::from_bytes([1; 16]), headset)]),
                keep,
                other_mic,
            },
            confirms: true,
            asked: Vec::new(),
        }
    }

    #[test]
    fn show_says_what_the_sound_system_reads() {
        let call = lines(&fake(Quality::Call, Keep::Off, true).reading);
        assert!(call[0].contains("is in call quality now"), "{call:?}");
        assert!(call[1].starts_with("Music quality is not kept"));
        let music = lines(&fake(Quality::Music, Keep::On, false).reading);
        assert_eq!(music[0], "No headset is in call quality now.");
        assert!(music[2].contains("apps hear nothing from you"));
    }

    #[test]
    fn on_asks_the_sound_system_and_says_what_it_reads_then() {
        let mut mics = fake(Quality::Music, Keep::Off, true);
        let said = set(&mut mics, true, false).unwrap();
        assert_eq!(mics.asked, [true]);
        assert!(said[1].starts_with("Music quality is kept"));
    }

    #[test]
    fn nobody_is_left_without_a_microphone_unless_they_say_so() {
        let mut mics = fake(Quality::Call, Keep::Off, false);
        let refused = set(&mut mics, true, false).unwrap_err();
        assert_eq!(refused.code, 1);
        assert!(refused.message.contains("--without-microphone"));
        assert!(mics.asked.is_empty());
        mics.reading.headsets.clear();
        set(&mut mics, true, true).unwrap();
        assert_eq!(mics.asked, [true]);
    }

    #[test]
    fn a_change_that_does_not_help_or_is_not_confirmed_says_so() {
        let mut mics = fake(Quality::Call, Keep::Off, true);
        let still = set(&mut mics, true, false).unwrap_err();
        assert_eq!(still.code, NOT_CONFIRMED);
        assert!(still.message.starts_with("Music quality is kept now, but"));
        mics.confirms = false;
        let failed = set(&mut mics, false, false).unwrap_err();
        assert!(failed.message.ends_with("Music quality is still kept."));
    }

    #[test]
    fn windows_changes_nothing_and_says_why() {
        let mut mics = fake(Quality::Call, Keep::NotOnThisSystem, true);
        let refused = set(&mut mics, true, false).unwrap_err();
        assert!(refused.message.starts_with("Windows does not let"));
        assert!(mics.asked.is_empty());
        assert!(run(MusicCommand::Show, None).is_err());
    }
}
