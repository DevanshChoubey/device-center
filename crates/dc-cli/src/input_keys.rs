//! `dcx input keys`, `key` and `depth`: what the keys of a mouse or keyboard do and how far they are pressed.

use std::io::Write as _;

use clap::Subcommand;
use dc_api::input_devices::{
    self, ByDepth, Counts, DeeperChange, DepthChange, DepthKey, DepthPoints, InputDevices,
    InputKeys, InputSnapshot, JobChange, KeyChange, KeyCopyChoice, KeyJob, KeyOffer, KeyPosition,
    KeySet, KeyStroke, KeyWrite, NOT_STORED, OlderCopy, PressDepth, RapidDistances,
};
use dc_api::{ApiError, WriteOutcome};

use crate::input::{failed, find, now};
use crate::render_input::{depth_limits, key_lines, keys_not_confirmed, line, zone_limit};
use crate::select::MIN_PREFIX;
use crate::{Failure, NOT_CONFIRMED, USAGE, say};

/// What to do with all keys of a device.
#[derive(Debug, Subcommand)]
pub(crate) enum KeysCommand {
    /// Restore each key's original settings, including which follow the profile. To restore a separate profile default use depth with all and original.
    Restore {
        /// First say that this older copy counts, as `use-copy` does.
        #[arg(long, value_name = "COPY")]
        copy: Option<String>,
    },
    /// Store how the keys react now in the keyboard, in the profile in use. For a keyboard that forgets it when it is unplugged; nothing else is
    /// stored. `restore` puts back what the profile had.
    Keep,
    /// Put another of the keyboard's own profiles in use, on a keyboard where that is offered. No key is changed by it.
    Profile {
        /// Its number, as `dcx input keys <device>` counts them.
        #[arg(value_parser = clap::value_parser!(u8).range(1..=4))]
        number: u8,
    },
    /// Say which copy the device goes back to, when `dcx input keys <device>` shows an older one: the device was at
    /// another USB port or connected in another way, or it is another one of the same model. Changes nothing on it.
    UseCopy {
        /// The start of the id of the older copy, or `new` for a copy of what the keys do now.
        copy: String,
    },
}

/// What is asked of one key.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Asked {
    /// What it does.
    Does(KeyChange),
    /// How far it is pressed.
    Depth(DepthChange),
    /// Its second press, or its guard against slips.
    Deeper(DeeperChange),
}

/// The guard of a key against slips.
#[derive(Debug, Clone, Subcommand)]
pub(crate) enum GuardCommand {
    /// Guard it.
    On,
    /// Guard it no more.
    Off,
    /// How much deeper it must go then, in millimetres: 0.1 to 4.0.
    Deeper {
        /// Millimetres such as 2.0.
        #[arg(value_parser = distance_of)]
        millimetres: PressDepth,
    },
    /// How long a guard lasts, in milliseconds: 1 to 1000. That is for every key.
    Lasts {
        /// Milliseconds such as 500.
        milliseconds: u32,
    },
}

impl GuardCommand {
    pub(crate) fn change(&self) -> DeeperChange {
        match self {
            Self::On => DeeperChange::Guard(true),
            Self::Off => DeeperChange::Guard(false),
            Self::Deeper { millimetres } => DeeperChange::By(*millimetres),
            Self::Lasts { milliseconds } => DeeperChange::Lasts(*milliseconds),
        }
    }
}

/// `bottom`, or millimetres with at most two decimals.
pub(crate) fn second_of(text: &str) -> Result<DeeperChange, String> {
    if text == "bottom" {
        return Ok(DeeperChange::Second(None));
    }
    hundredths(text)
        .map(|depth| DeeperChange::Second(Some(depth)))
        .ok_or_else(|| "give \"bottom\" or millimetres such as 3.0".to_owned())
}

/// The second job of a magnetic key, beside what it does.
#[derive(Debug, Clone, Subcommand)]
pub(crate) enum JobCommand {
    /// Of this key and another one, only the last one pressed counts while both are held; also called Snap Tap or SOCD. Some games forbid
    /// it: check the rules of your game. Both keys get it.
    LastWins {
        /// The other key, as for `dcx input key`.
        other: String,
    },
    /// Of this key and another one, while both are held, only one counts, or none: where `dcx input keys <device>` lists "one-of". Some games
    /// forbid it: check the rules of your game. For the same two keys the way can be changed without taking it off first.
    OneOf {
        /// The other key, as for `dcx input key`.
        other: String,
        /// Which one counts: `this` key, the `other` one, the one that is further down, or `neither`.
        #[arg(value_enum)]
        counts: Wins,
    },
    /// Held, the key does what it does now; let go sooner, it types another key.
    TapHold {
        /// The key it types then, as for `dcx input key`.
        #[arg(value_parser = tap_of)]
        tap: KeyStroke,
        /// Until when it counts as a tap, in milliseconds: 10 to 1000, in steps of 10; 200 when left out. Not on a Wooting, which has
        /// its own time.
        #[arg(long, value_name = "MS")]
        within: Option<u16>,
    },
    /// One press turns the key on, the next one off.
    Stays {
        /// While it is on it is pressed again and again, and not held.
        #[arg(long)]
        repeat: bool,
    },
    /// Up to four things by how deep the key is; also called DKS: where `dcx input keys <device>` lists "by-depth". It goes past a first and a second point on the
    /// way down, and past the second and the first one on the way up. No key may stay pressed: what is pressed must be let go also when the
    /// key only goes past the first point.
    ByDepth {
        /// Where the first point is and where the second one is, further down, in millimetres, in steps of 0.1: `--at 0.8 3.0`.
        /// Leave this out on the Wooting 60HE+. Its first point is the depth of the key and the second is all the way down.
        #[arg(long, num_args = 2, value_names = ["FIRST", "SECOND"], value_parser = distance_of)]
        at: Option<Vec<PressDepth>>,
        /// Up to four keys, each with what happens to it at the first point down, the second down, the second up and the first up: `nothing`,
        /// `tap`, `press` or `let-go`. Such as `w=press,nothing,nothing,let-go` and `shift=nothing,press,let-go,let-go`.
        #[arg(required = true, num_args = 1..=4, value_parser = typed_of)]
        typed: Vec<DepthKey>,
    },
    /// Take its second job off. Of two keys of which the last wins, both lose it.
    Off,
}

/// Which key of a pair counts.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub(crate) enum Wins {
    /// This key.
    This,
    /// The other key.
    Other,
    /// The one that is further down.
    Deeper,
    /// None of them.
    Neither,
}

impl From<Wins> for Counts {
    fn from(wins: Wins) -> Self {
        match wins {
            Wins::This => Self::This,
            Wins::Other => Self::Other,
            Wins::Deeper => Self::Deeper,
            Wins::Neither => Self::Neither,
        }
    }
}

fn typed_of(text: &str) -> Result<DepthKey, String> {
    let wrong =
        "write it as `w=press,nothing,nothing,let-go`: a key, and what happens at the four points";
    input_devices::depth_key_of(text).ok_or_else(|| wrong.to_owned())
}

fn tap_of(text: &str) -> Result<KeyStroke, String> {
    match input_devices::key_change(text) {
        Some(KeyChange::Key(key)) => Ok(key),
        Some(
            KeyChange::Off
            | KeyChange::Media(_)
            | KeyChange::Mouse(_)
            | KeyChange::Function(_)
            | KeyChange::Original,
        )
        | None => Err("give a key as on a US keyboard, such as esc or enter".to_owned()),
    }
}

/// How long a tap is at most, as it is asked of a keyboard: 0 on one with its own time.
fn tap_time(own: bool, within: Option<u16>) -> Result<u16, Failure> {
    let text = match (own, within) {
        (true, None) => return Ok(0),
        (true, Some(_)) => "This keyboard has its own time for a tap. Leave out --within.",
        (false, within) => {
            let within = within.unwrap_or(200);
            if KeyJob::TAP_MS.contains(&within) && within.is_multiple_of(10) {
                return Ok(within);
            }
            "A tap is 10 to 1000 ms long, in steps of 10."
        }
    };
    Err(Failure::new(USAGE, text))
}

/// `dcx input job`.
pub(crate) fn job(
    devices: &InputDevices,
    device: &str,
    key: &str,
    command: &JobCommand,
    json: bool,
) -> Result<u8, Failure> {
    let device = find(devices, device)?;
    let has = read(devices, &device)?;
    let key = key_of(&has, key)?;
    let change = match command {
        JobCommand::LastWins { other } => JobChange::Use(KeyJob::LastWins {
            with: key_of(&has, other)?,
        }),
        JobCommand::OneOf { other, counts } => JobChange::Use(KeyJob::OneOf {
            with: key_of(&has, other)?,
            counts: (*counts).into(),
        }),
        JobCommand::TapHold { tap, within } => JobChange::Use(KeyJob::TapHold {
            tap: *tap,
            within: tap_time(has.jobs.own_tap_time, *within)?,
        }),
        JobCommand::Stays { repeat } => JobChange::Use(KeyJob::Stays { repeats: *repeat }),
        JobCommand::ByDepth { at, typed } => {
            let mut keys = [None; 4];
            for (place, typed) in keys.iter_mut().zip(typed) {
                *place = Some(*typed);
            }
            let points = at.as_deref().and_then(|at| {
                let [first, second] = *<&[PressDepth; 2]>::try_from(at).ok()?;
                Some(DepthPoints { first, second })
            });
            JobChange::Use(KeyJob::ByDepth(ByDepth { points, keys }))
        }
        JobCommand::Off => JobChange::Off,
    };
    if device.is_wired_60he_plus() {
        warn_about_jobs(&now(devices, device.clone()))?;
    }
    if let JobChange::Use(KeyJob::ByDepth(job)) = change
        && let Some(can) = has.jobs.by_depth
        && let Some(note) = input_devices::second_point_note(can, &job)
        && !json
    {
        say(&note)?;
    }
    let outcome = devices.set_job(device.peripheral.id, key, change).wait();
    let outcome = outcome.map_err(|e| failed(&e))?;
    let warns = matches!(
        command,
        JobCommand::LastWins { .. } | JobCommand::OneOf { .. }
    );
    let code = tell(devices, device, outcome, json)?;
    if warns && !json && outcome == WriteOutcome::Confirmed {
        say("Some games forbid this. Check the rules of your game before you use it there.")?;
    }
    Ok(code)
}

/// A job change or restore on this keyboard can replace the entire list, even when taking a job off.
fn warn_about_jobs(device: &InputSnapshot) -> Result<(), Failure> {
    if device
        .keys
        .as_ref()
        .is_some_and(|k| k.jobs.by_depth.is_some())
        && let Some(text) = device.jobs_not_tried()
    {
        writeln!(std::io::stderr().lock(), "{text}")?;
    }
    Ok(())
}

pub(crate) fn action_of(text: &str) -> Result<KeyChange, String> {
    input_devices::key_change(text)
        .ok_or_else(|| "not something a key can do; see `dcx input key --help`".to_owned())
}

/// `original`, or millimetres with at most two decimals.
pub(crate) fn depth_of(text: &str) -> Result<DepthChange, String> {
    if text == "original" {
        return Ok(DepthChange::Original);
    }
    hundredths(text)
        .map(DepthChange::To)
        .ok_or_else(|| "give \"original\" or millimetres such as 1.5".to_owned())
}

/// Millimetres with at most two decimals.
pub(crate) fn distance_of(text: &str) -> Result<PressDepth, String> {
    hundredths(text).ok_or_else(|| "give millimetres such as 0.2".to_owned())
}

fn hundredths(text: &str) -> Option<PressDepth> {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(part) || part.len() > 2 {
        return None;
    }
    let part: u16 = format!("{part:0<2}").parse().ok()?;
    let whole: u16 = whole.parse().ok()?;
    Some(PressDepth(whole.checked_mul(100)?.checked_add(part)?))
}

/// `dcx input keys`.
pub(crate) fn keys(
    devices: &InputDevices,
    device: &str,
    command: Option<&KeysCommand>,
    json: bool,
) -> Result<u8, Failure> {
    match command {
        None => show(devices, device, json),
        Some(KeysCommand::UseCopy { copy }) => {
            choose_copy(devices, device, copy)?;
            show(devices, device, json)
        }
        Some(KeysCommand::Keep) => {
            let device = find(devices, device)?;
            // What is said of it is known once its keys were read. When that fails, so does the rest, and that says why.
            let _ = devices.read_keys(device.peripheral.id).wait();
            let device = now(devices, device);
            if let Some(text) = device.keep_not_tried() {
                writeln!(std::io::stderr().lock(), "{text}")?;
            }
            let outcome = devices.keep_keys(device.peripheral.id).wait();
            tell(devices, device, outcome.map_err(|e| failed(&e))?, json)
        }
        Some(KeysCommand::Profile { number }) => {
            let device = find(devices, device)?;
            let has = read(devices, &device)?;
            if has.more.profiles.is_some_and(|p| p.not_tried) {
                writeln!(
                    std::io::stderr().lock(),
                    "As far as we know, nobody has tried to change the profile of this model yet."
                )?;
            }
            let outcome = devices.use_key_profile(device.peripheral.id, number.saturating_sub(1));
            tell(
                devices,
                device,
                outcome.wait().map_err(|e| failed(&e))?,
                json,
            )
        }
        Some(KeysCommand::Restore { copy }) => {
            if let Some(copy) = copy {
                choose_copy(devices, device, copy)?;
            }
            let device = find(devices, device)?;
            if device.is_wired_60he_plus() {
                read(devices, &device)?;
                warn_about_jobs(&now(devices, device.clone()))?;
            }
            let outcome = devices.restore_keys(device.peripheral.id).wait();
            tell(devices, device, outcome.map_err(|e| failed(&e))?, json)
        }
    }
}

fn show(devices: &InputDevices, query: &str, json: bool) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let read = devices.read_keys(device.peripheral.id).wait();
    let device = now(devices, device);
    if json {
        say(&input_devices::json_device(&device))?;
    } else {
        say(&line(&device))?;
        if let Some(profiles) = device.keys.as_ref().and_then(|k| k.more.profiles) {
            let (number, count) = (u16::from(profiles.in_use).saturating_add(1), profiles.count);
            say(&format!("Profile {number} of {count} is in use."))?;
        }
        for text in device.keys.iter().flat_map(key_lines) {
            say(&text)?;
        }
        let change = device.keys.as_ref().and_then(|k| k.change.as_ref());
        if matches!(change, Some(KeyWrite::NotStored { .. })) {
            say(NOT_STORED)?;
        }
        let not_tried = [
            device.may_be_wrong(),
            device.keys_not_tried(),
            device.layer_not_tried(),
            device.layer_unsure().map(str::to_owned),
            device.media_not_tried(),
            device.depths_not_tried(),
            device.rapid_not_tried(),
            device.bottoms_not_tried(),
            device.deeper_not_tried(),
            device.keep_not_tried(),
            device.jobs_not_tried(),
        ];
        for text in not_tried.iter().flatten() {
            say(text)?;
        }
    }
    read.map_err(|e| failed(&e))?;
    Ok(0)
}

/// The key `query` names, of a device that has these.
pub(crate) fn key_of(has: &InputKeys, query: &str) -> Result<KeyPosition, Failure> {
    let plain = |text: &str| text.trim().to_lowercase().replace(' ', "-");
    let number = query.strip_prefix('#').and_then(|n| n.parse().ok());
    let mut found = has.offers.iter().filter(|o| match number {
        Some(number) => o.position == KeyPosition(number),
        None => plain(&o.name) == plain(query),
    });
    match (found.next(), found.next()) {
        (Some(one), None) => Ok(one.position),
        (Some(one), Some(other)) => Err(Failure::new(
            USAGE,
            format!(
                "\"{query}\" is the name of several keys. Give the number: \"#{}\" or \"#{}\".",
                one.position.0, other.position.0
            ),
        )),
        (None, _) if let Some(key) = typing(has, &plain(query), plain) => Ok(key),
        (None, _) => {
            let names: Vec<&str> = has.offers.iter().map(|o| o.name.as_str()).collect();
            Err(Failure::new(
                USAGE,
                format!(
                    "This device has no key \"{query}\". It has: {}.",
                    names.join("; ")
                ),
            ))
        }
    }
}

/// The key that is named by its place, and in its first layer types what `query` says. `None` when there is not exactly one.
fn typing(has: &InputKeys, query: &str, plain: impl Fn(&str) -> String) -> Option<KeyPosition> {
    let mut found = has.physical().filter(|o| {
        let types = o.name.split_once(": ").map(|(_, types)| plain(types));
        types.is_some_and(|types| types == query)
    });
    let one = found.next()?;
    found.next().is_none().then_some(one.position)
}

/// The keys `query` names, for one change of all of them: one key, several with a comma between them, or `all` for every key
/// that can take `change`. With the names of those that `all` leaves out.
pub(crate) fn keys_of(
    has: &InputKeys,
    query: &str,
    change: DepthChange,
) -> Result<(KeySet, Vec<String>), Failure> {
    let set = |keys: Vec<KeyPosition>| {
        KeySet::of(keys).ok_or_else(|| Failure::new(USAGE, "These keys have no depth."))
    };
    if query.trim().eq_ignore_ascii_case("all") {
        let can = |o: &&KeyOffer| has.can_react(o.position, change).is_ok();
        let (can, cannot): (Vec<_>, Vec<_>) = has.physical().partition(can);
        let left = cannot.iter().map(|o| o.name.clone()).collect();
        return Ok((set(can.iter().map(|o| o.position).collect())?, left));
    }
    // The key that is called "," is one key.
    let one = has.offers.iter().any(|o| o.name == query.trim());
    let names: Vec<&str> = if one {
        vec![query]
    } else {
        query.split(',').collect()
    };
    let keys = names.iter().map(|name| key_of(has, name));
    Ok((set(keys.collect::<Result<_, _>>()?)?, Vec::new()))
}

/// The keys of a device, read now.
pub(crate) fn read(devices: &InputDevices, device: &InputSnapshot) -> Result<InputKeys, Failure> {
    let read = devices.read_keys(device.peripheral.id).wait();
    read.map_err(|e| failed(&e))?;
    now(devices, device.clone())
        .keys
        .ok_or_else(|| Failure::new(1, "The device is not there any more."))
}

/// Makes the older copy `query` names, or a new one, the copy the device goes back to.
fn choose_copy(devices: &InputDevices, device: &str, query: &str) -> Result<(), Failure> {
    let device = find(devices, device)?;
    let start = query.to_ascii_lowercase();
    let choice = if start == "new" {
        KeyCopyChoice::New
    } else {
        let has = read(devices, &device)?;
        let named =
            |o: &&OlderCopy| start.len() >= MIN_PREFIX && o.id.to_string().starts_with(&start);
        let mut found = has.older.iter().filter(named);
        let (Some(one), None) = (found.next(), found.next()) else {
            return Err(Failure::new(
                USAGE,
                format!(
                    "\"{query}\" is not one of the older copies. Give at least {MIN_PREFIX} characters of the id; \
                     `dcx input keys <device>` shows the older copies there are."
                ),
            ));
        };
        KeyCopyChoice::Older(one.id)
    };
    let chosen = devices.choose_key_copy(device.peripheral.id, choice);
    chosen.wait().map_err(|e| failed(&e))
}

/// A dead zone at one end.
pub(crate) fn zone(zone: PressDepth, top: bool) -> DepthChange {
    if top {
        DepthChange::Top(zone)
    } else {
        DepthChange::Bottom(zone)
    }
}

/// Both distances for rapid trigger.
pub(crate) fn distances(press: PressDepth, release: PressDepth) -> DepthChange {
    let (press, release) = (Some(press), Some(release));
    DepthChange::Distances(RapidDistances { press, release })
}

/// Only the literal `all` selects the separate profile default. Never change a group of overrides by accident.
fn profile_default(
    devices: &InputDevices,
    device: InputSnapshot,
    has: &InputKeys,
    depth: DepthChange,
    json: bool,
) -> Result<u8, Failure> {
    if !matches!(depth, DepthChange::To(_) | DepthChange::Original) {
        return Err(Failure::new(
            USAGE,
            "Only the profile depth can be changed with all. Name the magnetic keys to change.",
        ));
    }
    let all = has
        .profile_depth_keys()
        .ok_or_else(|| Failure::new(1, "The profile default is unavailable."))?;
    let outcome = devices.set_depths(device.peripheral.id, all, depth).wait();
    let outcome = outcome.map_err(|e| match (&e, depth, has.profile_depth) {
        (ApiError::InvalidValue { .. }, DepthChange::To(_), Some((_, limits))) => Failure::new(
            USAGE,
            format!("The profile default accepts {}.", depth_limits(limits)),
        ),
        _ => failed(&e),
    })?;
    let code = tell(devices, device, outcome, json)?;
    if !json && code == 0 {
        say("Profile default read back. Reselect the profile to apply it to live keys.")?;
    }
    Ok(code)
}

/// `dcx input key` and `dcx input depth`.
pub(crate) fn change(
    devices: &InputDevices,
    device: &str,
    key: &str,
    asked: Asked,
    json: bool,
) -> Result<u8, Failure> {
    let device = find(devices, device)?;
    let id = device.peripheral.id;
    let has = read(devices, &device)?;
    let outcome = match asked {
        Asked::Does(action) => devices.set_key(id, key_of(&has, key)?, action).wait(),
        Asked::Deeper(change) => {
            let key = key_of(&has, key)?;
            devices.set_deeper(id, key, change).wait()
        }
        Asked::Depth(depth) => {
            if has.uses_profile_defaults() {
                let fresh = now(devices, device.clone());
                if let Some(text) = fresh.depth_page_not_tried() {
                    writeln!(std::io::stderr().lock(), "{text}")?;
                }
                if key.trim().eq_ignore_ascii_case("all") {
                    return profile_default(devices, device, &has, depth, json);
                }
            }
            let (keys, left) = keys_of(&has, key, depth)?;
            // Never turn a list of names (even a complete list) into a profile write.
            if has.uses_profile_defaults()
                && (has.profile_depth_keys() == Some(keys)
                    || keys.iter().any(|k| has.inherited(k).is_none()))
            {
                return Err(Failure::new(USAGE, "Name only editable magnetic keys."));
            }
            if keys.is_empty() {
                return Err(Failure::new(1, "No key of this device can take that."));
            }
            if !left.is_empty() && !json {
                say(&format!("These stay as they are: {}.", left.join("; ")))?;
            }
            let one = keys.iter().next().filter(|_| keys.len() == 1);
            match one {
                Some(key) => devices.set_depth(id, key, depth).wait(),
                None => devices.set_depths(id, keys, depth).wait(),
            }
        }
    };
    let outcome = outcome.map_err(|e| match (&e, asked, has.limits) {
        (ApiError::InvalidValue { .. }, Asked::Depth(DepthChange::To(_)), Some(limits)) => {
            Failure::new(
                USAGE,
                format!("This device takes a depth of {}.", depth_limits(limits)),
            )
        }
        (ApiError::InvalidValue { .. }, Asked::Depth(DepthChange::Bottom(_)), _) => {
            let keys = keys_of(&has, key, DepthChange::Original).map(|(keys, _)| keys);
            let most = keys.ok().and_then(|keys| has.most_at_the_bottom(keys));
            most.map_or_else(|| failed(&e), |most| Failure::new(USAGE, zone_limit(most)))
        }
        _ => failed(&e),
    })?;
    let code = tell(devices, device, outcome, json)?;
    if code == 0 && !json && has.uses_profile_defaults() && matches!(asked, Asked::Depth(_)) {
        say("Individual key settings read back from the profile.")?;
    }
    Ok(code)
}

/// Says how a change ended.
fn tell(
    devices: &InputDevices,
    device: InputSnapshot,
    outcome: WriteOutcome,
    json: bool,
) -> Result<u8, Failure> {
    let device = now(devices, device);
    let (text, code) = match outcome {
        WriteOutcome::Confirmed => ("Confirmed".to_owned(), 0),
        WriteOutcome::NotStored => (NOT_STORED.to_owned(), NOT_CONFIRMED),
        WriteOutcome::NotConfirmed => (keys_not_confirmed(&device), NOT_CONFIRMED),
    };
    if json {
        say(&input_devices::json_outcome(&device, outcome))?;
    } else {
        say(&text)?;
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_depth_is_read_exactly() {
        for (text, depth) in [
            ("1.5", 150),
            ("0.10", 10),
            ("2", 200),
            ("3.05", 305),
            ("0.1", 10),
        ] {
            assert_eq!(
                depth_of(text),
                Ok(DepthChange::To(PressDepth(depth))),
                "{text}"
            );
        }
        assert_eq!(depth_of("original"), Ok(DepthChange::Original));
        assert_eq!(second_of("bottom"), Ok(DeeperChange::Second(None)));
        let three = DeeperChange::Second(Some(PressDepth(300)));
        assert_eq!(second_of("3.0"), Ok(three));
        assert!(second_of("original").is_err());
        for wrong in [
            "", ".", "1.", ".5", "1.505", "-1", "+1", "1,5", "700", "1.5mm",
        ] {
            assert!(depth_of(wrong).is_err(), "{wrong}");
        }
    }
}
