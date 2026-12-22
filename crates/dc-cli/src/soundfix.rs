//! `dcx soundfix import|on|off|show`: sound correction of the headphones, done by this computer
//! (`dc_api::desktop::soundfix`). It starts no Bluetooth: it talks to the sound system only.
//!
//! Exit codes: 0 done, 1 nothing changed, 3 `PipeWire` did not confirm the change.

use std::path::PathBuf;

use clap::Subcommand;
use dc_api::desktop::soundfix::{
    Engine, SoundFixError, Status, Store, for_this_system, name_from_file,
};

use crate::{Failure, NOT_CONFIRMED, say};

const UNAVAILABLE: &str = "Sound correction is not available on this system yet.";
const BY_THE_COMPUTER: &str = "This computer does it; it is not a setting of the headphones.";

/// What to do with sound correction.
#[derive(Debug, Subcommand)]
pub(crate) enum SoundfixCommand {
    /// Keep a copy of a ParametricEQ.txt profile you downloaded (for example from `AutoEq`).
    Import {
        /// The file.
        file: PathBuf,
        /// The name to keep it under (default: from the file's name).
        #[arg(long = "as", value_name = "NAME")]
        name: Option<String>,
    },
    /// Correct what this computer plays to your headphones. It stays on until `off` or logout.
    On {
        /// Which imported profile (not needed when there is one).
        #[arg(long)]
        profile: Option<String>,
        /// Part of the headphones' name (not needed when one Bluetooth output is connected).
        #[arg(long)]
        device: Option<String>,
    },
    /// Stop correcting and remove the filter. The sound gets louder again.
    Off,
    /// Whether it is on, and the imported profiles.
    Show,
}

fn failure(error: &SoundFixError) -> Failure {
    let code = match error {
        SoundFixError::NotConfirmed | SoundFixError::StillThere => NOT_CONFIRMED,
        SoundFixError::Sound(_)
        | SoundFixError::Profile(_)
        | SoundFixError::NeedsWirePlumber
        | SoundFixError::EasyEffects
        | SoundFixError::AlreadyOn
        | SoundFixError::NotConnected
        | SoundFixError::Several(_)
        | SoundFixError::NoProfile
        | SoundFixError::BadName => 1,
    };
    Failure::new(code, format!("Sound correction: {error}."))
}

/// A preamp (0 or less, thousandths of a dB) as the decibels the level is lowered by.
fn lowered(preamp: i64) -> String {
    let tenths = preamp.unsigned_abs().div_ceil(100);
    format!("{}.{} dB", tenths / 10, tenths % 10)
}

fn import(store: &Store, file: &std::path::Path, name: Option<&str>) -> Result<(), Failure> {
    let name = name.map_or_else(|| name_from_file(file), str::to_owned);
    let profile = store.import(file, &name).map_err(|e| failure(&e))?;
    say(&format!(
        "Imported \"{name}\" ({} filters). Turn it on with `dcx soundfix on --profile \"{name}\"`.",
        profile.filters.len()
    ))
}

fn on(
    engine: &mut Engine,
    store: &Store,
    profile: Option<&str>,
    device: Option<&str>,
) -> Result<(), Failure> {
    let name = if let Some(name) = profile {
        name.to_owned()
    } else {
        let mut names = store.names().map_err(|e| failure(&e))?;
        match (names.len(), names.pop()) {
            (1, Some(one)) => one,
            (0, _) => {
                return Err(Failure::new(
                    1,
                    "No profile imported yet: `dcx soundfix import <ParametricEQ.txt>`.",
                ));
            }
            _ => {
                return Err(Failure::new(
                    1,
                    "Several profiles are imported: choose with `--profile` (see `dcx soundfix \
                     show`).",
                ));
            }
        }
    };
    let loaded = store.load(&name).map_err(|e| failure(&e))?;
    let on = engine
        .turn_on(&name, &loaded, device)
        .map_err(|e| failure(&e))?;
    say(&format!(
        "Sound correction is on for {} with \"{name}\". The level is lowered by {} so nothing can \
         clip; `dcx soundfix off` makes it louder again. {BY_THE_COMPUTER}",
        on.headphones.name,
        lowered(on.preamp)
    ))
}

fn show(engine: &mut Engine, store: &Store) -> Result<(), Failure> {
    let status = engine.status().map_err(|e| failure(&e))?;
    let line = match status {
        Status::Off => "Sound correction is off.".to_owned(),
        Status::Stopped => "Sound correction is off (it had stopped on its own).".to_owned(),
        Status::On {
            profile,
            headphones,
            preamp,
            easy_effects,
        } => {
            let twice = if easy_effects {
                " EasyEffects is running too, so the sound is changed twice."
            } else {
                ""
            };
            format!(
                "Sound correction is on for {} with \"{profile}\", level lowered by {}. \
                 {BY_THE_COMPUTER}{twice}",
                headphones.name,
                lowered(preamp)
            )
        }
        Status::Waiting { profile } => format!(
            "Sound correction with \"{profile}\" is waiting: those headphones are not connected, \
             so nothing is changed now."
        ),
        Status::NotRunning { profile } => format!(
            "Sound correction with \"{profile}\" was started but PipeWire does not show it \
             running. Turn it off with `dcx soundfix off`."
        ),
    };
    say(&line)?;
    let names = store.names().map_err(|e| failure(&e))?;
    if names.is_empty() {
        say("No profiles imported.")
    } else {
        say(&format!("Imported profiles: {}", names.join(", ")))
    }
}

/// Said before turning off, when something plays through the filter: the level comes back up.
fn louder(status: &Status) -> Option<String> {
    match status {
        Status::On { preamp, .. } if *preamp < 0 => Some(format!(
            "The sound is about to get louder: the level comes back up by {} over about a second.",
            lowered(*preamp)
        )),
        Status::On { .. }
        | Status::Off
        | Status::Stopped
        | Status::Waiting { .. }
        | Status::NotRunning { .. } => None,
    }
}

/// Runs one `dcx soundfix` command. `replayed`: a test run, which never reaches this computer's
/// sound system.
pub(crate) fn run(command: &SoundfixCommand, replayed: bool) -> Result<u8, Failure> {
    let (Some(host), Some(store)) = (
        (!replayed).then(for_this_system).flatten(),
        Store::for_user(),
    ) else {
        return Err(Failure::new(1, UNAVAILABLE));
    };
    let mut engine = Engine::new(host);
    match command {
        SoundfixCommand::Import { file, name } => import(&store, file, name.as_deref())?,
        SoundfixCommand::On { profile, device } => {
            on(&mut engine, &store, profile.as_deref(), device.as_deref())?;
        }
        SoundfixCommand::Off => {
            // A status that cannot be read is not a reason to leave the filter running.
            if let Some(warning) = engine.status().ok().as_ref().and_then(louder) {
                say(&warning)?;
            }
            let was_on = engine.turn_off().map_err(|e| failure(&e))?;
            say(if was_on {
                "Sound correction is off. The level is back to what it was before."
            } else {
                "Sound correction was not on."
            })?;
        }
        SoundfixCommand::Show => show(&mut engine, &store)?,
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowering_is_never_understated() {
        assert_eq!(lowered(0), "0.0 dB");
        assert_eq!(lowered(-6100), "6.1 dB");
        assert_eq!(lowered(-8646), "8.7 dB");
    }

    #[test]
    fn off_warns_only_when_the_level_will_come_up() {
        let on = |preamp| Status::On {
            profile: "p".into(),
            headphones: dc_api::desktop::soundfix::Headphones { name: "h".into() },
            preamp,
            easy_effects: false,
        };
        assert!(
            louder(&on(-6100))
                .unwrap()
                .contains("louder: the level comes back up by 6.1 dB")
        );
        assert_eq!(louder(&on(0)), None);
        assert_eq!(louder(&Status::Off), None);
        assert_eq!(
            louder(&Status::Waiting {
                profile: "p".into()
            }),
            None
        );
    }

    #[test]
    fn a_replay_never_reaches_the_sound_system() {
        let got = run(&SoundfixCommand::Off, true).unwrap_err();
        assert_eq!((got.code, got.message.as_str()), (1, UNAVAILABLE));
    }
}
