//! `dcx input lights-all`: one colour, or Off, on every connected mouse and keyboard whose lights can be set
//! (`dc_api::one_colour`), and what they showed before.
//!
//! Without `--yes` it reads the devices, says what each would do and sends nothing. What the lights showed is kept in the
//! same file as the app's, so either can put back what the other set, also while both run.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use dc_api::ApiError;
use dc_api::input_devices::{Colour, InputDevices, InputSetting, InputSnapshot};
use dc_api::one_colour::{
    Deed, Do, Edit, Kept, KeptError, MayBeSame, Plan, Run, Shows, State, Store, Wish,
    changed_elsewhere, changes_elsewhere, may_be_same, not_read, own_by_itself, plan, plan_back,
    what_is_kept,
};
use dc_core::{Clock, DeviceId, Timestamp};
use serde_json::{Value, json};

use crate::args::Cli;
use crate::{Failure, NOT_CONFIRMED, app, input, say};

/// How often it is looked whether a device has rested long enough.
const TICK: Duration = Duration::from_millis(50);

/// Of a device that is not here.
const GONE: &str = "Is not plugged in. What it showed is kept, so it can be put back later";

/// What the lights are to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    Wish(Wish),
    PutBack,
    /// Give up what is kept.
    Forget,
}

impl Asked {
    fn word(self) -> String {
        match self {
            Self::Wish(Wish::Off) => "off".to_owned(),
            Self::Wish(Wish::Colour(c)) => hex(c),
            Self::PutBack => "put-back".to_owned(),
            Self::Forget => "forget".to_owned(),
        }
    }
}

fn hex(c: Colour) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// `off`, `put-back`, `forget`, or a colour as `dcx input set` takes it.
pub(crate) fn asked(text: &str) -> Result<Asked, String> {
    match text {
        "off" => Ok(Asked::Wish(Wish::Off)),
        "put-back" => Ok(Asked::PutBack),
        "forget" => Ok(Asked::Forget),
        colour => crate::args_input::colour(colour)
            .map(|c| Asked::Wish(Wish::of(c)))
            .map_err(|e| format!("{e}, or `off`, `put-back` or `forget`")),
    }
}

/// The options of the command.
pub(crate) struct Options<'a> {
    pub(crate) yes: bool,
    pub(crate) no_way_back: &'a [String],
    pub(crate) changed_elsewhere: &'a [String],
    pub(crate) same_device: &'a [String],
}

/// What one device would do, and how it ended.
struct Row {
    id: DeviceId,
    name: String,
    plan: Plan,
    /// Something else changed its lights since they were kept, and to this.
    elsewhere: Option<String>,
    changes: Vec<InputSetting>,
    /// Whether what was kept under another id may be of it, and the person did not say so.
    may_be: bool,
    /// The person named it: it is changed though what it shows now is lost then.
    anyway: bool,
    /// How it ended, once it was sent.
    ended: Option<Ended>,
}

/// How one device ended: a word and a sentence, whether it has what was asked for, and whether it was only told: then it never says
/// whether it does it, which is no failure.
struct Ended {
    word: &'static str,
    sentence: String,
    well: bool,
    told: bool,
}

impl Row {
    /// Whether it is changed.
    fn goes(&self) -> bool {
        let lost = |d: &Deed| !d.loses.is_empty() || self.elsewhere.is_some();
        match &self.plan {
            Plan::Does(deed) => self.anyway || !lost(deed),
            Plan::Tells(_) => true,
            Plan::Nothing { .. } | Plan::LeftOut(_) | Plan::NotRead => false,
        }
    }

    /// Whether the run of a put back has it: not one that waits for the person to name it.
    fn is_asked(&self) -> bool {
        !self.may_be && (self.goes() || !matches!(self.plan, Plan::Does(_)))
    }

    fn text(&self) -> String {
        if let Some(Ended { word, sentence, .. }) = &self.ended {
            return format!("{word}: {sentence}");
        }
        let text = match &self.plan {
            Plan::Does(deed) => match &deed.no_way_back {
                Some(why) if deed.loses.is_empty() => format!("{}. {why}", deed.line),
                Some(why) if !self.anyway => {
                    return format!("Left out: {why}. Name it with --no-way-back to change it");
                }
                Some(_) => format!("{}. What it shows now cannot be put back", deed.line),
                None => deed.line.clone(),
            },
            Plan::Tells(deed) => deed.line.clone(),
            Plan::Nothing { line, .. } => line.clone(),
            Plan::LeftOut(why) => format!("Left out: {why}"),
            Plan::NotRead => "Left out: its settings could not be read".to_owned(),
        };
        match (&self.elsewhere, &self.plan) {
            (Some(elsewhere), Plan::Does(_)) if !self.anyway => {
                format!("Left out: {elsewhere}. Name it with --changed-elsewhere to put it back")
            }
            (Some(elsewhere), _) => format!("{text}. {elsewhere}"),
            (None, _) => text,
        }
    }

    fn json(&self) -> Value {
        let (what, shows) = match &self.plan {
            Plan::Does(deed) if self.goes() => ("changes", Some(deed.shows)),
            Plan::Tells(deed) => ("tells", Some(deed.shows)),
            Plan::Nothing { shows, .. } => ("nothing-to-do", Some(*shows)),
            Plan::Does(_) | Plan::LeftOut(_) | Plan::NotRead => ("left-out", None),
        };
        let shows = shows.and_then(|s| match s {
            Shows::Colour(c) => Some(hex(c)),
            Shows::Off => Some("off".to_owned()),
            Shows::Same => None,
        });
        let back = match &self.plan {
            Plan::Does(deed) | Plan::Tells(deed) => Some(deed.no_way_back.is_none()),
            Plan::Nothing { .. } | Plan::LeftOut(_) | Plan::NotRead => None,
        };
        json!({
            "id": self.id.to_string(),
            "name": self.name,
            "plan": what,
            "shows": shows,
            "can_be_put_back": back,
            "changed_elsewhere": self.elsewhere.is_some(),
            "outcome": self.ended.as_ref().map(|e| e.word.to_lowercase().replace(' ', "-")),
            "text": self.text(),
        })
    }
}

/// Runs the command.
pub(crate) fn run(
    cli: &Cli,
    devices: &InputDevices,
    asked: Asked,
    options: &Options<'_>,
) -> Result<u8, Failure> {
    let dir = app::data_dir()?;
    let kept = Kept::load(&dir).map_err(|e| Failure::new(1, e.to_string()))?;
    if matches!(asked, Asked::PutBack | Asked::Forget) && kept.is_empty() {
        return Err(Failure::new(
            1,
            "There is nothing to put back: no light was changed with `lights-all`, or all are as before.",
        ));
    }
    if asked == Asked::Forget {
        return forget(cli, devices, kept, &dir, options.yes);
    }
    let named = match asked {
        Asked::PutBack => options.changed_elsewhere,
        Asked::Wish(_) | Asked::Forget => options.no_way_back,
    };
    let mut anyway = BTreeSet::new();
    for query in named {
        anyway.insert(input::find(devices, query)?.peripheral.id);
    }
    let mut said = BTreeSet::new();
    for query in options.same_device {
        said.insert(input::find(devices, query)?.peripheral.id);
    }
    let (mut rows, same) = rows(devices, asked, &kept, &anyway, &said);
    let any = rows.iter().any(Row::goes);
    let since = kept.read_at();
    // One that is as before already gets nothing, and is not kept any longer.
    let is_back = |r: &Row| asked == Asked::PutBack && matches!(r.plan, Plan::Nothing { .. });
    let mut error = None;
    if options.yes && (any || rows.iter().any(is_back)) {
        if any && !cli.json {
            say("Sending, one device after the other…")?;
        }
        error = send(devices, asked, &dir, kept, same, &mut rows);
    }
    let sent = rows.iter().any(|r| r.ended.is_some());
    if cli.json {
        let since = since.map(|(first, _)| first.as_millis());
        let all: Vec<Value> = rows.iter().map(Row::json).collect();
        let out = json!({
            "format": dc_api::json::FORMAT,
            "asked": asked.word(),
            "sent": sent,
            "kept_since": since,
            "error": error.map(|e| e.to_string()),
            "devices": all,
        });
        say(&out.to_string())?;
    } else {
        tell(&rows, asked, since, sent)?;
        if let Some(error) = error {
            say(&error.to_string())?;
        }
    }
    // One that was only left out because nobody named it is not put back, and a script is to know that.
    let waits = |r: &Row| sent && asked == Asked::PutBack && !r.is_asked();
    let failed = |r: &Row| waits(r) || r.ended.as_ref().is_some_and(|e| !e.well && !e.told);
    Ok(code(rows.iter().any(failed), error))
}

/// How the program ends. An `error` alone: the lights are as asked, and the file still has what is not so any more.
fn code(failed: bool, error: Option<KeptError>) -> u8 {
    if failed {
        NOT_CONFIRMED
    } else {
        u8::from(error.is_some())
    }
}

/// What is kept under another id and may be of a device that is here and was not named, and the edits for those that were.
fn pairs(
    here: &[InputSnapshot],
    asked: Asked,
    kept: &Kept,
    said: &BTreeSet<DeviceId>,
) -> (Vec<MayBeSame>, Vec<Edit>) {
    if asked != Asked::PutBack {
        return (Vec::new(), Vec::new());
    }
    let mut pairs = may_be_same(here, kept);
    // What is kept of one goes to one.
    let (mut same, mut taken) = (Vec::new(), BTreeSet::new());
    pairs.retain(|p| {
        let yes = said.contains(&p.is) && !taken.contains(&p.was) && !taken.contains(&p.is);
        if yes {
            same.push(p.edit.clone());
            taken.extend([p.was, p.is]);
        }
        !yes && !taken.contains(&p.is)
    });
    (pairs, same)
}

/// A line for each device, and what the person said of which device is which.
fn rows(
    devices: &InputDevices,
    asked: Asked,
    kept: &Kept,
    anyway: &BTreeSet<DeviceId>,
    said: &BTreeSet<DeviceId>,
) -> (Vec<Row>, Vec<Edit>) {
    let read = |device: &InputSnapshot| {
        let read = devices.read_settings(device.peripheral.id).wait();
        (input::now(devices, device.clone()), read)
    };
    let here: Vec<_> = input::shown(devices).iter().map(read).collect();
    let now: Vec<InputSnapshot> = here.iter().map(|(now, _)| now.clone()).collect();
    let (pairs, same) = pairs(&now, asked, kept, said);
    let kept = &kept.clone().with(&same);
    let row = |(now, read): &(InputSnapshot, Result<(), ApiError>)| {
        let id = now.peripheral.id;
        let mut plan = match asked {
            Asked::Wish(wish) => plan(now, wish, kept),
            Asked::PutBack | Asked::Forget => plan_back(now, kept),
        };
        if let (Plan::NotRead, Err(error)) = (&plan, read) {
            plan = Plan::LeftOut(not_read(error));
        }
        Row {
            id,
            name: now.peripheral.name.clone().unwrap_or_default(),
            plan,
            elsewhere: (asked == Asked::PutBack)
                .then(|| changed_elsewhere(now, kept))
                .flatten(),
            changes: changes_elsewhere(now, kept),
            may_be: false,
            anyway: anyway.contains(&id),
            ended: None,
        }
    };
    if asked != Asked::PutBack {
        return (here.iter().map(row).collect(), same);
    }
    let of = |(id, model): (DeviceId, &str)| {
        here.iter()
            .find(|(d, _)| d.peripheral.id == id)
            .map_or_else(
                || Row {
                    id,
                    name: model.to_owned(),
                    plan: Plan::LeftOut(own_by_itself(kept, id).unwrap_or(GONE).to_owned()),
                    elsewhere: None,
                    changes: Vec::new(),
                    may_be: false,
                    anyway: false,
                    ended: None,
                },
                row,
            )
    };
    let own = kept.devices().into_iter();
    let own = own.filter(|(id, _)| pairs.iter().all(|p| p.is != *id));
    let mut all: Vec<Row> = own.map(of).collect();
    for pair in &pairs {
        let found = here.iter().find(|(d, _)| d.peripheral.id == pair.is);
        if let Some(found) = found {
            let text = format!(
                "{}. If it is the same, name it with --same-device to put that back",
                pair.text
            );
            all.push(Row {
                plan: Plan::LeftOut(text),
                may_be: true,
                elsewhere: None,
                ..row(found)
            });
        }
    }
    (all, same)
}

/// Gives up what is kept, once with `--yes`; before that it names the devices and what each had.
fn forget(
    cli: &Cli,
    devices: &InputDevices,
    kept: Kept,
    dir: &Path,
    yes: bool,
) -> Result<u8, Failure> {
    let here = input::shown(devices);
    let of = |(id, model): (DeviceId, &str)| {
        let shown = here.iter().find(|d| d.peripheral.id == id);
        let name = shown.and_then(|d| d.peripheral.name.clone());
        let name = name.unwrap_or_else(|| model.to_owned());
        (id, name, what_is_kept(&kept, id))
    };
    let all: Vec<_> = kept.devices().into_iter().map(of).collect();
    if yes {
        let mut store = Store::new(dir.to_owned());
        store
            .edit(&[Edit::forget(kept)])
            .map_err(|e| Failure::new(1, e.to_string()))?;
    }
    if cli.json {
        let one = |(id, name, had): &(DeviceId, String, String)| json!({"id": id.to_string(), "name": name, "had": had});
        let out = json!({
            "format": dc_api::json::FORMAT,
            "asked": Asked::Forget.word(),
            "forgotten": yes,
            "devices": all.iter().map(one).collect::<Vec<_>>(),
        });
        say(&out.to_string())?;
        return Ok(0);
    }
    for (_, name, had) in &all {
        say(&format!("{name}: {had}."))?;
    }
    say(if yes {
        "Forgotten. The lights stay as they are now, and this can never be put back."
    } else {
        "Nothing was forgotten. Add --yes to forget this: it can never be put back then."
    })?;
    Ok(0)
}

/// Sends what the rows say, and writes down how each ended. Why the file could not be read or written, if so.
fn send(
    devices: &InputDevices,
    asked: Asked,
    dir: &Path,
    kept: Kept,
    same: Vec<Edit>,
    rows: &mut [Row],
) -> Option<KeptError> {
    let going = || rows.iter().filter(|r| r.goes());
    let mut run = match asked {
        Asked::Wish(wish) => {
            let list: Vec<_> = going().map(|r| (r.id, r.name.clone())).collect();
            let agreed = going().filter(|r| r.anyway).filter_map(|r| match &r.plan {
                Plan::Does(deed) => Some((r.id, deed.loses.clone())),
                Plan::Tells(_) | Plan::Nothing { .. } | Plan::LeftOut(_) | Plan::NotRead => None,
            });
            Run::new(wish, &list, &agreed.collect(), kept)
        }
        Asked::PutBack | Asked::Forget => {
            let asked = || rows.iter().filter(|r| r.is_asked());
            let list: Vec<_> = asked().map(|r| (r.id, r.name.clone())).collect();
            // What was said of it a moment ago is what the person agreed to by naming it.
            let seen: BTreeMap<_, _> = asked()
                .filter(|r| r.anyway)
                .map(|r| (r.id, r.changes.clone()))
                .collect();
            Run::back(kept.with(&same), &list, &seen).after(same)
        }
    };
    let mut store = Store::new(dir.to_owned());
    let clock = Clock::system();
    while !run.done() {
        match run.due(&devices.snapshots(), clock.now()) {
            Some(Do::Read(id)) => {
                let read = devices.read_settings(id).wait();
                run.was_read(id, &read, &devices.snapshots());
            }
            Some(Do::Tell(id, lights)) => {
                let end = devices.tell_lights(id, lights).wait();
                run.was_told(id, &end, &devices.snapshots());
            }
            Some(Do::Keep(edits)) => run.was_kept(store.edit(&edits)),
            Some(Do::Set(id, setting)) => {
                let answer = devices.set(id, setting).wait();
                run.answered(id, &answer, &devices.snapshots(), clock.now());
            }
            // The memory of the device rests.
            None => std::thread::sleep(TICK),
        }
    }
    for line in run.lines() {
        let row = rows.iter_mut().find(|r| r.id == line.id);
        if let (Some(row), State::Ended(end)) = (row, &line.state) {
            let sentence = line.outcome_at(run.goal(), crate::render::day_time);
            row.ended = Some(Ended {
                word: end.word(),
                sentence: sentence.unwrap_or_default(),
                well: end.is_well(),
                told: line.sent_at().is_some(),
            });
        }
    }
    run.kept_error()
}

fn tell(
    rows: &[Row],
    asked: Asked,
    since: Option<(Timestamp, Timestamp)>,
    sent: bool,
) -> Result<(), Failure> {
    if rows.is_empty() {
        return say("No supported mouse or keyboard is plugged in.");
    }
    if let (Asked::PutBack, Some((first, _))) = (asked, since) {
        say(&format!(
            "What they showed before, read {}:",
            crate::render::day_time(first)
        ))?;
    }
    for row in rows {
        say(&format!("{}: {}.", row.name, row.text()))?;
    }
    if sent {
        let ended = || rows.iter().filter_map(|r| r.ended.as_ref());
        let well = ended().filter(|e| e.well).count();
        say(&format!("{well} of {} confirmed.", ended().count()))?;
        if ended().any(|e| e.told) {
            say(match asked {
                Asked::PutBack | Asked::Forget => {
                    "A keyboard that was only sent its lights can't say what they show. If it does not show its own, unplug it and plug it in again."
                }
                Asked::Wish(_) => {
                    "A keyboard that was only sent the colour can't say whether it has it. `put-back` or unplugging it gives it its own lights again."
                }
            })?;
        }
        return if rows
            .iter()
            .any(|r| r.ended.is_none() && r.elsewhere.is_some())
        {
            say("What was changed elsewhere stays as it is until you name its device.")
        } else {
            Ok(())
        };
    }
    if rows.iter().any(Row::goes) {
        say("Nothing was sent. Add --yes to send this.")
    } else {
        say("Nothing was sent: there is nothing to change.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_could_not_be_written_is_no_success() {
        assert_eq!(code(false, None), 0);
        assert_eq!(code(false, Some(KeptError::NotOurs)), 1);
        assert_eq!(code(true, Some(KeptError::NotOurs)), NOT_CONFIRMED);
    }

    #[test]
    fn a_colour_off_and_put_back_are_told_apart() {
        let blue = Colour {
            r: 0x2F,
            g: 0x6B,
            b: 0xFF,
        };
        assert_eq!(asked("#2f6bff"), Ok(Asked::Wish(Wish::Colour(blue))));
        assert_eq!(asked("off"), Ok(Asked::Wish(Wish::Off)));
        assert_eq!(asked("#000000"), Ok(Asked::Wish(Wish::Off)));
        assert_eq!(asked("put-back"), Ok(Asked::PutBack));
        assert_eq!(asked("forget"), Ok(Asked::Forget));
        assert!(asked("dark").unwrap_err().contains("put-back"));
        assert_eq!(asked("#2F6BFF").unwrap().word(), "#2f6bff");
    }
}
