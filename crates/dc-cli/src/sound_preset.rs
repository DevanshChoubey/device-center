//! `dcx sound-preset show|open|store|undo`: sound presets kept in the headphones' own equalizer
//! slot (`dc_api::sound_preset`). The same steps, checks and copy of the old values as the app's
//! page.
//!
//! Exit codes: 0 done, 1 nothing changed, 3 the headphones did not confirm the change.

use std::time::{Duration, Instant};

use clap::{Subcommand, ValueEnum};
use dc_api::sound_preset::{
    End, Job, Next, Offer, Original, Originals, OriginalsError, Refused, SoundPreset, current,
    describe, offer_of,
};
use dc_api::{ApiError, DeviceSnapshot, EqPreset, Equalizer, Setting, WriteOutcome};

use crate::app::App;
use crate::{Failure, NOT_CONFIRMED, api_error, render, say, select, settle, wait_for_write};

/// How long the changed value may take to arrive after its answer (the running app sends both).
const ARRIVES: Duration = Duration::from_secs(2);

/// One of our presets.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum PresetArg {
    /// Less bass and top end, so speech stands out.
    Voices,
    /// Only less bass.
    LessBoom,
    /// Softer bass and treble.
    Night,
}

impl PresetArg {
    const fn preset(self) -> SoundPreset {
        match self {
            Self::Voices => SoundPreset::Voices,
            Self::LessBoom => SoundPreset::LessBoom,
            Self::Night => SoundPreset::Night,
        }
    }
}

/// What to do with the presets in the headphones.
#[derive(Debug, Subcommand)]
pub(crate) enum SoundPresetCommand {
    /// The presets, and what is in the headphones' Manual slot. Changes nothing.
    Show {
        /// Id prefix (at least 4 hex characters, see `dcx list`) or exact name.
        device: String,
    },
    /// Choose Manual, so what is in it can be seen.
    Open {
        /// Id prefix or exact name.
        device: String,
    },
    /// Put a preset in Manual. What was there is kept on this computer.
    Store {
        /// Id prefix or exact name.
        device: String,
        /// Which preset.
        preset: PresetArg,
        /// Replace what is in Manual. Without it, it is only shown.
        #[arg(long)]
        replace: bool,
    },
    /// Put back what was in Manual before the first preset, and the preset that was in use.
    Undo {
        /// Id prefix or exact name.
        device: String,
    },
}

/// What a command works on.
struct Slot<'a> {
    app: &'a App,
    device: DeviceSnapshot,
    offer: &'static Offer,
    originals: Originals,
}

fn no_copy(error: OriginalsError) -> Failure {
    Failure::new(1, format!("Nothing was changed: {error}."))
}

impl Slot<'_> {
    fn now(&self) -> Option<Equalizer> {
        self.app.device(self.device.id).as_ref().and_then(current)
    }

    fn name(&self) -> String {
        render::name(&self.device)
    }

    fn load(&self) -> Result<Original, Failure> {
        self.originals.load(self.device.id).map_err(no_copy)
    }

    fn save(&self, original: &Original) -> Result<(), Failure> {
        self.originals
            .save(self.device.id, original)
            .map_err(no_copy)
    }

    /// What is in the slot, or how to see it.
    fn contents(&self) -> Result<[i8; 6], Failure> {
        match self.now() {
            Some(now) if now.preset == self.offer.slot => Ok(now.bands),
            Some(now) => Err(Failure::new(
                1,
                format!(
                    "{} is in use. {} shows what is in Manual only while it is in use: `dcx \
                     sound-preset open`.",
                    render::preset(now.preset),
                    self.name()
                ),
            )),
            None => Err(Failure::new(
                1,
                format!(
                    "{} has not said which preset is in use. Is it connected?",
                    self.name()
                ),
            )),
        }
    }

    fn send(&self, setting: Setting) -> Result<Result<WriteOutcome, ApiError>, Failure> {
        let ticket = self.app.manager.set(&self.device.id, setting);
        let answer = wait_for_write(self.app, &self.device, &ticket)?;
        if answer.is_ok() {
            let id = self.device.id;
            self.app.wait_for(ARRIVES, |d| {
                d.iter()
                    .find(|s| s.id == id)
                    .is_none_or(|s| current(s).is_some())
            });
        }
        Ok(answer)
    }

    /// Runs a change to its end.
    fn run(&self, (mut job, first): (Job, Setting)) -> Result<End, Failure> {
        let mut next = Next::Send(first);
        loop {
            next = match next {
                Next::Send(setting) => {
                    let answer = self.send(setting)?;
                    job.answered(answer, self.now())
                }
                Next::Wait(wait) => {
                    say(&format!("Checking that {} kept it…", self.name()))?;
                    self.pause(wait)?;
                    job.waited(self.now())
                }
                Next::Done(end) => return Ok(end),
            };
        }
    }

    fn pause(&self, wait: Duration) -> Result<(), Failure> {
        let until = Instant::now().checked_add(wait);
        while let Some(left) = until.and_then(|u| u.checked_duration_since(Instant::now())) {
            if left.is_zero() {
                break;
            }
            self.app.still_there()?;
            self.app.wake.wait(left);
        }
        Ok(())
    }

    /// Says that the change was not kept, and what the slot has as far as it is known.
    fn not_kept(&self) -> Result<u8, Failure> {
        let has = match self.now() {
            Some(now) if now.preset == self.offer.slot => {
                format!(" Manual has now: {}.", describe(now.bands))
            }
            Some(_) | None => String::new(),
        };
        say(&format!(
            "{} did not confirm that it kept it.{has}",
            self.name()
        ))?;
        Ok(NOT_CONFIRMED)
    }
}

fn refused(why: Refused) -> Failure {
    Failure::new(
        1,
        match why {
            Refused::SlotNotShown => "Manual is no longer in use, so nothing was changed.",
            Refused::Changed => "What is in Manual changed meanwhile, so nothing was changed.",
        },
    )
}

/// Runs the command.
pub(crate) fn run(
    app: &App,
    originals: Originals,
    command: &SoundPresetCommand,
) -> Result<u8, Failure> {
    let query = match command {
        SoundPresetCommand::Show { device }
        | SoundPresetCommand::Open { device }
        | SoundPresetCommand::Store { device, .. }
        | SoundPresetCommand::Undo { device } => device,
    };
    let device = settle(app, query)?;
    if select::busy(&device) {
        return Err(Failure::new(1, render::busy(&device)));
    }
    let Some(offer) = offer_of(&device) else {
        return Err(Failure::new(
            1,
            "Sound presets kept in the headphones are offered on the Sony WH-1000XM4 only.",
        ));
    };
    let slot = Slot {
        app,
        device,
        offer,
        originals,
    };
    match command {
        SoundPresetCommand::Show { .. } => show(&slot),
        SoundPresetCommand::Open { .. } => open(&slot),
        SoundPresetCommand::Store {
            preset, replace, ..
        } => store(&slot, preset.preset(), *replace),
        SoundPresetCommand::Undo { .. } => undo(&slot),
    }
}

fn show(slot: &Slot<'_>) -> Result<u8, Failure> {
    for (preset, bands) in slot.offer.presets {
        say(&format!("{}: {}", preset.name(), preset.about()))?;
        say(&format!("  {}", describe(*bands)))?;
    }
    say(
        "They are our own choice and only lower, never raise. The numbers are the headphones' own \
         steps, not decibels.",
    )?;
    if let Some(replaced) = &slot.load()?.replaced {
        let old = describe(replaced.bands);
        say(&format!("`dcx sound-preset undo` puts back: {old}"))?;
    }
    let bands = slot.contents()?;
    say(&format!("In Manual now: {}", describe(bands)))?;
    Ok(0)
}

fn open(slot: &Slot<'_>) -> Result<u8, Failure> {
    let Some(now) = slot.now() else {
        return slot.contents().map(|_| 0);
    };
    if now.preset != slot.offer.slot {
        let mut original = slot.load()?;
        if original.replaced.is_none() {
            original.before = Some(now.preset).filter(|p| !matches!(p, EqPreset::Unknown(_)));
            slot.save(&original)?;
        }
        match slot.send(Setting::EqPreset(slot.offer.slot))? {
            Ok(WriteOutcome::Confirmed) => {}
            Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed) => {
                say(&format!(
                    "{} did not confirm the switch to Manual.",
                    slot.name()
                ))?;
                return Ok(NOT_CONFIRMED);
            }
            Err(e) => return Err(Failure::new(1, api_error(&slot.device, &e))),
        }
    }
    let bands = slot.contents()?;
    say(&format!("In Manual now: {}", describe(bands)))?;
    Ok(0)
}

fn store(slot: &Slot<'_>, preset: SoundPreset, replace: bool) -> Result<u8, Failure> {
    let shown = slot.contents()?;
    let Some(new) = slot.offer.bands(preset) else {
        return Err(Failure::new(1, "This model does not have that preset."));
    };
    say(&format!("In Manual now: {}", describe(shown)))?;
    if shown == new {
        say(&format!("That is {} already.", preset.name()))?;
        return Ok(0);
    }
    say(&format!("{}: {}", preset.name(), describe(new)))?;
    if !replace {
        return Err(Failure::new(
            1,
            "Nothing was changed. Add `--replace` to put it in Manual; what is there now is kept \
             on this computer, and `dcx sound-preset undo` puts it back.",
        ));
    }
    let change = Job::begin(slot.offer, slot.now(), shown, new, None).map_err(refused)?;
    let mut original = slot.load()?;
    original.replace(shown, new);
    slot.save(&original)?;
    match slot.run(change)? {
        End::Kept | End::KeptNotSelected => {
            say(&format!(
                "{} kept {}. `dcx sound-preset undo` puts back what was there.",
                slot.name(),
                preset.name()
            ))?;
            Ok(0)
        }
        End::NotKept => slot.not_kept(),
        End::Refused(e) => Err(Failure::new(1, api_error(&slot.device, &e))),
    }
}

fn undo(slot: &Slot<'_>) -> Result<u8, Failure> {
    let original = slot.load()?;
    let Some(replaced) = &original.replaced else {
        return Err(Failure::new(
            1,
            "There is nothing to put back: no preset was stored from this computer.",
        ));
    };
    let shown = slot.contents()?;
    say(&format!("In Manual now: {}", describe(shown)))?;
    say(&format!("Putting back: {}", describe(replaced.bands)))?;
    let now = slot.now();
    let change = Job::begin(slot.offer, now, shown, replaced.bands, original.before);
    let end = slot.run(change.map_err(refused)?)?;
    match &end {
        End::Kept | End::KeptNotSelected => {}
        End::NotKept => return slot.not_kept(),
        End::Refused(e) => return Err(Failure::new(1, api_error(&slot.device, e))),
    }
    slot.originals
        .forget(slot.device.id)
        .map_err(|e| Failure::new(1, format!("The original is back, but {e}.")))?;
    let before = original.before.filter(|b| *b != slot.offer.slot);
    match before.map(render::preset) {
        Some(before) if end == End::KeptNotSelected => {
            say(&format!(
                "The original is back in Manual. {} did not confirm the switch to {before}.",
                slot.name()
            ))?;
            Ok(NOT_CONFIRMED)
        }
        Some(before) => {
            say(&format!(
                "The original is back in Manual, and {before} is in use again."
            ))?;
            Ok(0)
        }
        None => {
            say("The original is back in Manual.")?;
            Ok(0)
        }
    }
}
