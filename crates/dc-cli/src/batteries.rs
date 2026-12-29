//! `dcx batteries`: the battery of every wireless device, ours first, then the ones the system
//! knows (mouse, keyboard, game controller, headset on a dongle).

use std::cell::RefCell;
use std::io::Write as _;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use dc_api::headsets::{self, HeadsetSnapshot, Headsets};
use dc_api::input_devices::{self, InputDevices, InputSnapshot};
use dc_api::passive::Passive;
use dc_api::peripherals::{
    Charge, Kind, Level, Peripheral, PeripheralBattery, SystemBatteries, SystemStatus, SystemView,
};
use dc_api::{DeviceSnapshot, Ticket, json};
use dc_core::{DeviceClass, Freshness, Part, PartReading, ReadError, Reading};

use crate::app::{App, Wake, on_interrupt};
use crate::{Failure, LIST_LIMIT, render, say, select, setting_up};

/// How often to look while waiting for the first answers.
pub(crate) const TICK: Duration = Duration::from_millis(500);
/// How often `--watch` looks when nothing wakes it. Every change does, so a program that runs all day
/// sleeps (rule D9); this is only in case one is lost.
const WATCH_TICK: Duration = Duration::from_mins(1);
/// How long to wait for the system's list.
pub(crate) const SYSTEM_LIMIT: Duration = Duration::from_secs(6);

/// Where our own devices are read.
pub(crate) enum Own {
    /// From the devices, or the running app; or why Bluetooth cannot be used: a computer without it
    /// still has a mouse.
    App(Result<App, Failure>),
    /// `--passive`: from the running app when there is one, and never from the devices.
    Passive(Passive),
}

/// The headsets with a USB dongle, and whether their dongles may be opened: always, or with `--passive`
/// only while the app runs.
pub(crate) struct Dongles {
    headsets: Headsets,
    /// Whether they may be opened now, and the answer to the last look.
    state: RefCell<(bool, Ticket<()>)>,
}

impl Dongles {
    /// `open`: whether they may be opened now.
    pub(crate) fn new(headsets: Headsets, open: bool) -> Self {
        let state = RefCell::new((open, headsets.listed()));
        Self { headsets, state }
    }

    /// Allows opening them, or not.
    fn open(&self, open: bool) {
        let mut state = self.state.borrow_mut();
        if state.0 != open {
            self.headsets.open_dongles(open);
            *state = (open, self.headsets.listed());
        }
    }

    /// Whether every one has been looked at as it may be now.
    fn ready(&self) -> bool {
        self.state.borrow().1.poll().is_some()
    }
}

/// The mice and keyboards on USB, and whether they may be opened, as [`Dongles`].
pub(crate) struct Inputs {
    devices: InputDevices,
    /// Whether they may be opened now, and the answer to the last look.
    state: RefCell<(bool, Ticket<()>)>,
}

impl Inputs {
    /// `open`: whether they may be opened now.
    pub(crate) fn new(devices: InputDevices, open: bool) -> Self {
        let state = RefCell::new((open, devices.listed()));
        Self { devices, state }
    }

    /// Allows opening them, or not.
    fn open(&self, open: bool) {
        let mut state = self.state.borrow_mut();
        if state.0 != open {
            self.devices.open_devices(open);
            *state = (open, self.devices.listed());
        }
    }

    /// Whether every one has been looked at as it may be now.
    fn ready(&self) -> bool {
        self.state.borrow().1.poll().is_some()
    }
}

/// Where the batteries are read.
pub(crate) struct Sources {
    /// Our own devices.
    pub(crate) own: Own,
    /// The system's devices.
    pub(crate) system: SystemBatteries,
    /// The headsets with a USB dongle; `None` where there are none to look for.
    pub(crate) headsets: Option<Dongles>,
    /// The mice and keyboards on USB; `None` where there are none to look for.
    pub(crate) inputs: Option<Inputs>,
    /// Whether the devices are replayed: then no system is asked, and nothing is said about it.
    pub(crate) replayed: bool,
    /// Woken by both.
    pub(crate) wake: Arc<Wake>,
}

/// What both said at one moment.
struct Seen {
    own: Vec<DeviceSnapshot>,
    others: Vec<Peripheral>,
    headsets: Vec<HeadsetSnapshot>,
    inputs: Vec<InputSnapshot>,
    view: SystemView,
    /// Whether anything reads our devices: this command or the app.
    read: bool,
    /// What keeps our devices from being listed.
    problem: Option<String>,
    /// Whether the system's list could be read; `None` for replayed devices.
    system: Option<SystemStatus>,
}

impl Seen {
    fn json(&self, others: &[Peripheral]) -> String {
        if self.read {
            json::batteries(&self.own, others, self.system)
        } else {
            json::batteries_without_app(&self.own, others, self.system)
        }
    }

    fn blocks(&self) -> Vec<Block> {
        let own = self.own.iter().map(|s| own_block(s, self.read));
        own.chain(self.others.iter().map(other_block)).collect()
    }
}

impl Sources {
    fn see(&self) -> Result<Seen, Failure> {
        let view = self.system.view();
        let (own, read, problem) = match &self.own {
            Own::App(Ok(app)) => {
                let own = app.devices();
                app.still_there()?;
                (own, true, None)
            }
            Own::App(Err(e)) => (Vec::new(), true, Some(e.message.clone())),
            Own::Passive(passive) => {
                let now = passive.devices();
                (now.devices, now.from_app, now.problem)
            }
        };
        let (own, others) = if read {
            view.beside(&own)
        } else {
            view.beside_unread(&own)
        };
        let headsets = self.headsets.as_ref().map_or_else(Vec::new, |dongles| {
            dongles.open(read);
            dongles.headsets.snapshots()
        });
        let inputs = self.inputs.as_ref().map_or_else(Vec::new, |inputs| {
            inputs.open(read);
            inputs.devices.snapshots()
        });
        let others = input_devices::beside(&inputs, headsets::beside(&headsets, others));
        Ok(Seen {
            system: (!self.replayed).then(|| view.status()),
            own,
            others,
            headsets,
            inputs,
            view,
            read,
            problem,
        })
    }

    /// Whether our devices are listed and `ready` holds for each one that is being read.
    fn own_ready(&self, ready: impl Fn(&DeviceSnapshot) -> bool) -> Result<bool, Failure> {
        match &self.own {
            Own::App(Ok(app)) => {
                let all = app.devices().iter().all(ready);
                app.still_there()?;
                Ok(all)
            }
            Own::App(Err(_)) => Ok(true),
            Own::Passive(passive) => {
                let now = passive.devices();
                Ok(passive.ready() && (!now.from_app || now.devices.iter().all(ready)))
            }
        }
    }

    /// Whether the headsets, mice and keyboards were looked at, once it is known whether the app runs.
    fn usb_ready(&self) -> bool {
        if let Own::Passive(passive) = &self.own {
            let open = passive.devices().from_app;
            if let Some(dongles) = &self.headsets {
                dongles.open(open);
            }
            if let Some(inputs) = &self.inputs {
                inputs.open(open);
            }
        }
        self.headsets.as_ref().is_none_or(Dongles::ready)
            && self.inputs.as_ref().is_none_or(Inputs::ready)
    }

    /// Waits until the system has answered and `ready` holds for our devices, or a limit.
    fn wait_until(&self, ready: impl Fn(&DeviceSnapshot) -> bool) -> Result<(), Failure> {
        let start = Instant::now();
        loop {
            let waited = start.elapsed();
            let system = self.system.view().status() == SystemStatus::NotReadYet;
            let own = !self.own_ready(&ready)?;
            let usb = !own && !self.usb_ready();
            if !((system || usb) && waited < SYSTEM_LIMIT || own && waited < LIST_LIMIT) {
                return Ok(());
            }
            self.wake.wait(TICK);
        }
    }

    /// Tells what cannot be read, on stderr. Our devices' part only when `told` does not have it.
    fn tell(&self, seen: &Seen, told: Option<&Told>) -> Result<(), Failure> {
        let mut err = std::io::stderr().lock();
        let status = seen.view.status();
        if let Some(problem) = &seen.problem
            && told.is_none_or(|t| t.problem.as_ref() != Some(problem))
        {
            writeln!(
                err,
                "The devices Device Center runs over Bluetooth are not listed. {problem}"
            )?;
        }
        if let Some(message) = status.message()
            && !self.replayed
            && told.is_none_or(|t| t.status != status)
        {
            writeln!(err, "{message}")?;
        }
        Ok(())
    }
}

/// What was told last.
struct Told {
    status: SystemStatus,
    problem: Option<String>,
}

/// Fails when nothing can be read, now or later.
fn something_to_read(seen: &Seen) -> Result<(), Failure> {
    let system = match seen.view.status() {
        SystemStatus::ServiceMissing
        | SystemStatus::NotAnswering
        | SystemStatus::NotOnThisSystem => false,
        SystemStatus::NotReadYet | SystemStatus::Listed | SystemStatus::WithoutService => true,
    };
    let usb = !seen.headsets.is_empty() || !seen.inputs.is_empty();
    if system || seen.problem.is_none() || usb || !seen.others.is_empty() {
        Ok(())
    } else {
        Err(Failure::new(1, "No battery can be read."))
    }
}

/// `dcx batteries`, once or (`watch`) until Ctrl-C.
pub(crate) fn run(sources: &Sources, watch: bool, json: bool) -> Result<u8, Failure> {
    if watch {
        return follow(sources, json);
    }
    sources.wait_until(battery_settled)?;
    let seen = sources.see()?;
    sources.tell(&seen, None)?;
    something_to_read(&seen)?;
    if json {
        say(&seen.json(&seen.others))?;
        return Ok(0);
    }
    if seen.own.is_empty() && seen.others.is_empty() {
        say("No wireless devices with a battery.")?;
    }
    for block in seen.blocks() {
        say(&block.header)?;
        for line in block.lines {
            say(&line.text)?;
        }
    }
    Ok(0)
}

/// The battery has its answer: nothing more is coming that this command shows.
fn battery_settled(s: &DeviceSnapshot) -> bool {
    let answered = |part: &Part| {
        s.battery.iter().any(|b| {
            b.part == *part
                && match &b.reading {
                    Reading::Error(e) => *e != ReadError::NotReadYet,
                    Reading::Value { .. } | Reading::Unsupported { .. } => true,
                }
        })
    };
    select::settled(s)
        || (!setting_up(s.link) && !s.parts.is_empty() && s.parts.iter().all(answered))
}

fn follow(sources: &Sources, json: bool) -> Result<u8, Failure> {
    let interrupted = on_interrupt(Arc::clone(&sources.wake))?;
    sources.wait_until(|s| !setting_up(s.link))?;
    let mut last: Option<(Seen, String, Vec<Block>)> = None;
    let mut told: Option<Told> = None;
    while !interrupted.load(Ordering::SeqCst) {
        let seen = sources.see()?;
        sources.tell(&seen, told.as_ref())?;
        // A widget waits for the app; without `--passive` nothing more can come.
        if matches!(sources.own, Own::App(_)) {
            something_to_read(&seen)?;
        }
        told = Some(Told {
            status: seen.view.status(),
            problem: seen.problem.clone(),
        });
        // Our devices without the system's: those change only in when they were read.
        let own_line = seen.json(&[]);
        let same = last.as_ref().is_some_and(|(was, own, _)| {
            *own == own_line
                && was.view.shows_the_same(&seen.view)
                && headsets::shows_the_same(&was.headsets, &seen.headsets)
                && input_devices::shows_the_same(&was.inputs, &seen.inputs)
        });
        if !same {
            let now = seen.blocks();
            if json {
                say(&seen.json(&seen.others))?;
            } else {
                let was = last.as_ref().map(|(_, _, blocks)| blocks.as_slice());
                for line in changed(was, &now) {
                    say(&line)?;
                }
            }
            last = Some((seen, own_line, now));
        }
        sources.wake.wait(WATCH_TICK);
    }
    Ok(0)
}

/// One device as it is printed.
struct Block {
    id: dc_core::DeviceId,
    name: String,
    header: String,
    lines: Vec<Line>,
}

/// One battery as it is printed.
struct Line {
    part: Part,
    text: String,
    /// The line without when a value that is current was read.
    undated: String,
}

/// `read`: whether anything reads our devices.
fn own_block(s: &DeviceSnapshot, read: bool) -> Block {
    let kind = s.class.map_or("device", class);
    let readings: Vec<PartReading<PeripheralBattery>> = json::battery_readings(s)
        .into_iter()
        .map(|(part, reading)| PartReading {
            part,
            reading: match reading {
                failed if !read && json::needs_app(s, &failed) => Reading::Unsupported {
                    reason: json::APP_NOT_RUNNING.to_owned(),
                },
                Reading::Value { value, freshness } => Reading::Value {
                    value: PeripheralBattery {
                        charge: Charge::Percent(value.percent),
                        charging: value.charging,
                    },
                    freshness,
                },
                Reading::Unsupported { reason } => Reading::Unsupported { reason },
                Reading::Error(e) => Reading::Error(e),
            },
        })
        .collect();
    block(s.id, render::name(s), kind, &render::link_of(s), &readings)
}

fn other_block(p: &Peripheral) -> Block {
    let name = p.name.as_deref().map_or_else(
        || format!("{} {}", kind(p.kind), p.id.short()),
        render::printable,
    );
    let link = render::link(p.link);
    let link = if p.may_be_off() && matches!(p.link, dc_core::LinkState::Connected { .. }) {
        format!("{link} \u{b7} may be off")
    } else {
        link
    };
    block(p.id, name, kind(p.kind), &link, &p.batteries)
}

fn block(
    id: dc_core::DeviceId,
    name: String,
    kind: &str,
    link: &str,
    readings: &[PartReading<PeripheralBattery>],
) -> Block {
    Block {
        id,
        header: format!("{name}  {kind}  {link}"),
        name,
        lines: readings
            .iter()
            .map(|r| {
                let text = render::reading(&r.reading, |b| battery(*b));
                Line {
                    part: r.part,
                    undated: match &r.reading {
                        Reading::Value {
                            value,
                            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                        } => battery(*value),
                        Reading::Value {
                            freshness: Freshness::Stale { .. },
                            ..
                        }
                        | Reading::Unsupported { .. }
                        | Reading::Error(_) => text.clone(),
                    },
                    text: render::value_line(render::part(r.part), &text),
                }
            })
            .collect(),
    }
}

/// What to print after a change: everything at first, then the devices and batteries that differ.
fn changed(was: Option<&[Block]>, now: &[Block]) -> Vec<String> {
    let mut out = Vec::new();
    for block in now {
        let before = was.and_then(|was| was.iter().find(|b| b.id == block.id));
        if before.is_none_or(|b| b.header != block.header) {
            out.push(block.header.clone());
        }
        for line in &block.lines {
            let same = before.is_some_and(|b| {
                b.lines
                    .iter()
                    .any(|l| l.part == line.part && l.undated == line.undated)
            });
            match before {
                None => out.push(line.text.clone()),
                Some(_) if same => {}
                Some(_) => out.push(format!("{}:{}", block.name, line.text)),
            }
        }
    }
    let gone = was
        .into_iter()
        .flatten()
        .filter(|b| !now.iter().any(|n| n.id == b.id));
    out.extend(gone.map(|b| format!("{} is no longer listed.", b.name)));
    if was.is_none() && now.is_empty() {
        out.push("No wireless devices with a battery yet.".to_owned());
    }
    out
}

fn battery(b: PeripheralBattery) -> String {
    let charge = match b.charge {
        Charge::Percent(percent) => format!("{}%", percent.get()),
        // The word the device gives; no percentage is made up from it.
        Charge::Level(level) => match level {
            Level::Critical => "critical",
            Level::Low => "low",
            Level::Normal => "normal",
            Level::High => "high",
            Level::Full => "full",
        }
        .to_owned(),
    };
    match b.charging {
        Some(true) => format!("{charge} (charging)"),
        Some(false) | None => charge,
    }
}

fn kind(k: Kind) -> &'static str {
    match k {
        Kind::Mouse => "mouse",
        Kind::Keyboard => "keyboard",
        Kind::Headset => "headset",
        Kind::GameController => "game controller",
        Kind::Tablet => "tablet",
        Kind::Stylus => "stylus",
        Kind::Speaker => "speaker",
        Kind::Phone => "phone",
        Kind::Other => "device",
    }
}

fn class(c: DeviceClass) -> &'static str {
    match c {
        DeviceClass::Headphones => "headphones",
        DeviceClass::Earbuds => "earbuds",
        DeviceClass::Watch => "watch",
        DeviceClass::Band => "band",
        DeviceClass::Ring => "ring",
        DeviceClass::Mic => "microphone",
        DeviceClass::Other => "device",
    }
}

#[cfg(all(test, feature = "replay"))]
mod tests {
    use super::*;
    use dc_api::peripherals::{Source, peripheral_id};
    use dc_core::{DeviceId, LinkState, Percent, Timestamp};

    fn peripheral(n: u8, name: &str, reading: Reading<PeripheralBattery>) -> Peripheral {
        Peripheral {
            presence: dc_api::peripherals::Presence::Told,
            id: DeviceId::from_bytes([n; 16]),
            name: (!name.is_empty()).then(|| name.to_owned()),
            kind: Kind::Mouse,
            source: Source::System,
            link: LinkState::Connected {
                since: Timestamp::from_millis(0),
            },
            batteries: vec![PartReading {
                part: Part::Single,
                reading,
            }],
        }
    }

    fn at(charge: Charge, charging: Option<bool>, ms: i64) -> Reading<PeripheralBattery> {
        Reading::Value {
            value: PeripheralBattery { charge, charging },
            freshness: Freshness::Snapshot {
                read_at: Timestamp::from_millis(ms),
            },
        }
    }

    #[allow(
        clippy::unwrap_used,
        reason = "test helper: a bad number must stop the test"
    )]
    fn percent(n: u8) -> Charge {
        Charge::Percent(Percent::new(n).unwrap())
    }

    fn text(p: &Peripheral) -> String {
        other_block(p).lines.remove(0).text
    }

    #[test]
    fn a_coarse_level_is_its_word_and_an_unknown_one_no_number() {
        let low = text(&peripheral(1, "M", at(Charge::Level(Level::Low), None, 0)));
        assert!(low.contains(" low  read ") && !low.contains('%'), "{low}");
        let charging = text(&peripheral(1, "M", at(percent(35), Some(true), 0)));
        assert!(charging.contains("35% (charging)"), "{charging}");
        let unknown = text(&peripheral(1, "M", Reading::Error(ReadError::NotReported)));
        assert!(unknown.contains('—') && !unknown.contains('0'), "{unknown}");
    }

    #[test]
    fn a_device_without_a_name_is_named_by_its_kind() {
        let blocks = [other_block(&peripheral(0xab, "", at(percent(5), None, 0)))];
        assert!(blocks[0].header.starts_with("mouse abababab  mouse  "));
    }

    #[test]
    fn watch_prints_only_what_changed() {
        let first = [other_block(&peripheral(
            1,
            "Desk Mouse",
            at(percent(62), None, 0),
        ))];
        let printed = changed(None, &first);
        assert_eq!(printed.len(), 2, "{printed:?}");
        // Read again, the same level: nothing to say.
        let again = [other_block(&peripheral(
            1,
            "Desk Mouse",
            at(percent(62), None, 30_000),
        ))];
        assert_eq!(changed(Some(&first), &again), Vec::<String>::new());
        let next = [other_block(&peripheral(
            1,
            "Desk Mouse",
            at(percent(61), None, 60_000),
        ))];
        let printed = changed(Some(&again), &next);
        assert_eq!(printed.len(), 1, "{printed:?}");
        assert!(printed[0].starts_with("Desk Mouse:") && printed[0].contains("61%"));
        let gone = peripheral(1, "Desk Mouse", at(percent(61), None, 60_000))
            .gone(Timestamp::from_millis(90_000));
        let printed = changed(Some(&next), &[other_block(&gone)]);
        assert!(printed[0].contains("not connected"), "{printed:?}");
        assert!(printed[1].contains("61%  stale since"), "{printed:?}");
        assert_eq!(
            changed(Some(&next), &[]),
            ["Desk Mouse is no longer listed."]
        );
    }
    // The kernel's entry of a dongle and the headset itself are one device, whether or not the dongle
    // may be opened. derived-upstream: the frames of docs/headset-id-audit.md, "Frames": 80 %.
    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "a recording that does not start must stop the test"
    )]
    fn a_headset_dongle_is_listed_once() {
        let headsets = Headsets::replay(
            "dongle 1038 227e\nentry x 4087-00\nout 00 b0\nin b0 03 50 03 64 3c 00 00 00 00\n\
             out 00 20\nin 20 07 01 00\nout 00 a0\nin a0 1e 03 00\n\
                     out 00 32 00\nout 00 32 01\nout 00 32 02\n",
            [0; 32],
            dc_core::Clock::fixed(Timestamp::from_millis(0)),
            Arc::new(|| {}),
        )
        .unwrap();
        let mut entry = peripheral(1, "Arctis Nova 7", at(percent(79), None, 0));
        entry.id = dc_api::peripherals::peripheral_id(
            &[0; 32],
            dc_api::peripherals::Source::System,
            b"serial 4087-00",
        );
        let mouse = peripheral(2, "Desk Mouse", at(percent(62), None, 0));
        let devices = vec![(None, entry), (None, mouse)];
        let system = SystemBatteries::showing(SystemView::made_up(SystemStatus::Listed, devices));
        let sources = Sources {
            own: Own::App(Err(Failure::new(1, "no Bluetooth"))),
            system,
            headsets: Some(Dongles::new(headsets, true)),
            inputs: None,
            replayed: false,
            wake: Arc::default(),
        };
        sources.wait_until(|_| true).unwrap();
        let seen = sources.see().unwrap();
        let blocks = seen.blocks();
        let names: Vec<&str> = blocks.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Desk Mouse", "SteelSeries Arctis Nova 7 Gen 2"]);
        assert!(
            blocks[1].lines[0].text.contains("80%"),
            "{}",
            blocks[1].lines[0].text
        );
    }

    // Mice and keyboards on USB. The requests are derived-doc (docs/input-id-audit.md); the
    // answers are made up in that layout: `0x1a` of 255 is 10 %.
    const LEVEL: &str = "out 00 1f 00 00 00 02 07 80 00*80 85 00\n";
    const AT_10: &str = "in 02 1f 00 00 00 02 07 80 00 1a 00*78 9f 00\n\
                         out 00 1f 00 00 00 02 07 84 00*80 81 00\n\
                         in 02 1f 00 00 00 02 07 84 00 00 00*78 81 00\n";
    const ASLEEP: &str = "in 04 1f 00 00 00 02 07 80 00*80 85 00\n";

    /// What `dcx batteries` sees of this recording, with the system's list having the mouse too.
    #[allow(
        clippy::unwrap_used,
        reason = "a recording that does not start must stop the test"
    )]
    fn with_mouse(recording: &str, passive: bool) -> (Sources, Seen) {
        let start = if passive {
            InputDevices::replay_passive
        } else {
            InputDevices::replay
        };
        let clock = dc_core::Clock::fixed(Timestamp::from_millis(0));
        let devices = start(recording, [0; 32], clock, Arc::new(|| {})).unwrap();
        let entry = peripheral(1, "Razer Basilisk V3 Pro", at(percent(40), None, 0));
        let view = SystemView::made_up(SystemStatus::Listed, vec![(None, entry)]);
        let sources = Sources {
            own: Own::App(Err(Failure::new(1, "no Bluetooth"))),
            system: SystemBatteries::showing(view),
            headsets: None,
            inputs: Some(Inputs::new(devices, !passive)),
            replayed: false,
            wake: Arc::default(),
        };
        sources.wait_until(|_| true).unwrap();
        let seen = sources.see().unwrap();
        (sources, seen)
    }

    fn lines(seen: &Seen) -> Vec<String> {
        let blocks = seen.blocks().into_iter();
        blocks
            .flat_map(|b| std::iter::once(b.header).chain(b.lines.into_iter().map(|l| l.text)))
            .collect()
    }

    #[test]
    fn a_usb_mouse_that_is_on_is_listed_once() {
        let (_, seen) = with_mouse(&format!("device 1532 00ab\n{LEVEL}{AT_10}"), false);
        let shown = lines(&seen);
        assert_eq!(shown.len(), 2, "{shown:?}");
        assert!(shown[1].contains("10%"), "{shown:?}");
        let json = seen.json(&seen.others);
        assert!(json.contains(r#""source":"input-device""#), "{json}");
        assert!(!json.contains(r#""source":"system""#), "{json}");
    }

    #[test]
    fn a_usb_mouse_that_sleeps_shows_no_level() {
        let recording = format!("device 1532 00ab\n{LEVEL}{ASLEEP}{LEVEL}{ASLEEP}");
        let (_, seen) = with_mouse(&recording, false);
        let shown = lines(&seen);
        assert_eq!(shown.len(), 2, "{shown:?}");
        assert!(shown[0].contains("not connected"), "{shown:?}");
        assert!(!shown[1].contains('%'), "{shown:?}");
    }

    #[test]
    fn a_usb_mouse_that_may_not_be_opened_says_why() {
        let (mut sources, _) = with_mouse("device 1532 00ab\ndenied", false);
        sources.system = SystemBatteries::none();
        let seen = sources.see().unwrap();
        let shown = lines(&seen).join("\n");
        assert!(shown.contains(input_devices::NO_ACCESS), "{shown}");
        let json = seen.json(&seen.others);
        assert!(json.contains(input_devices::NO_ACCESS), "{json}");
        if cfg!(target_os = "macos") {
            assert!(json.contains("Input Monitoring"));
        } else if cfg!(not(windows)) {
            assert!(json.contains("60-device-center-input.rules"));
        }
    }

    #[test]
    fn an_unplugged_usb_mouse_is_news_and_keeps_only_an_old_level() {
        let recording = format!("device 1532 00ab\n{LEVEL}{AT_10}{LEVEL}unplug\n");
        let (mut sources, before) = with_mouse(&recording, false);
        sources.system = SystemBatteries::none();
        let inputs = sources.inputs.as_ref().map(|i| &i.devices);
        let listed = inputs.map(|devices| {
            devices.refresh();
            devices.listed()
        });
        assert!(listed.is_some_and(|l| l.wait().is_ok()));
        let seen = sources.see().unwrap();
        assert!(!input_devices::shows_the_same(&before.inputs, &seen.inputs));
        let shown = lines(&seen);
        assert!(shown[0].contains("not connected"), "{shown:?}");
        assert!(shown[1].contains("10%  stale since"), "{shown:?}");
    }

    // The system has another name and kind for it. The reports are synthetic: one mouse in slot 1.
    #[test]
    fn a_mouse_whose_battery_the_system_reads_is_listed_once_with_it() {
        let ping = |slot: u8| format!("out 10 {slot:02x} 00 1c 00 00 {:02x}\n", 0x50 + slot);
        let mut recording = format!(
            "device 046d c547\nsystem\nbehind 1 aa-01 hidpp_battery_0\n{}\
             in 11 01 00 1c 04 05 51 00*13\n\
             out 10 01 00 0c 00 05 00\nin 11 01 00 0c 03 00*15\n\
             out 10 01 03 0c 00 00 00\nin 11 01 03 0c 0a 00*15\n\
             out 10 01 03 1c 00 00 00\nin 11 01 03 1c 47 35 30 32 20 58 20 4c 53 32 00*6\n\
             out 10 01 03 2c 00 00 00\nin 11 01 03 2c 03 00*15\n",
            ping(1)
        );
        let empty = |slot| format!("{}in 10 {slot:02x} 8f 00 1c 08 00\n", ping(slot));
        recording.push_str(&(2..=6).map(empty).collect::<Vec<_>>().concat());
        let (mut sources, _) = with_mouse(&recording, false);
        let mut entry = peripheral(1, "Logitech Another", at(percent(74), None, 0));
        entry.kind = Kind::Keyboard;
        entry.id = peripheral_id(&[0; 32], Source::System, b"serial aa-01");
        let view = SystemView::made_up(SystemStatus::Listed, vec![(None, entry)]);
        sources.system = SystemBatteries::showing(view);
        let shown = lines(&sources.see().unwrap());
        assert_eq!(shown.len(), 2, "{shown:?}");
        assert!(shown[0].contains("G502 X LS2") && shown[1].contains("74%"));
    }

    // `--passive` while the app does not run: nothing is opened, and the system's level is shown.
    #[test]
    fn a_passive_run_opens_no_mouse() {
        let (mut sources, seen) = with_mouse(&format!("device 1532 00ab\n{LEVEL}{AT_10}"), true);
        assert!(lines(&seen)[1].contains("40%"), "{:?}", lines(&seen));
        sources.system = SystemBatteries::none();
        let inputs = sources.inputs.as_ref().map(|i| i.devices.snapshots());
        let others = input_devices::beside(&inputs.unwrap_or_default(), Vec::new());
        assert!(
            dc_api::json::batteries_without_app(&[], &others, None).contains("app-not-running")
        );
    }
}
