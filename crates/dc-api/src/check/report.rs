//! Writes a report: what is known (`Facts`), as lines of plain text.

use std::fmt::Write as _;
use std::time::Duration;

use dc_core::Reading;
use dc_core::steps::RadioHealth;
use tokio::time::Instant;

use super::journal::{Content, DeviceLog, Line, LinkLog, Question};
use super::personal::Personal;
use super::settings::{State, settings};
use super::verdict::{
    Step, Went, before_the_link, computer_verdict, of_computer, of_link, verdict,
};
use super::{Report, System, wire, words};
use crate::frames::FrameDirection;
use crate::works::Subject;
use crate::{ApiError, DeviceSnapshot};

/// The longest a report gets. It has to fit one message to `dcx` and one mail or chat message; the
/// messages of the oldest connections make room first.
const LONGEST: usize = 40_000;

/// How long the part about the connections may get before the older ones are told in a line each.
const CONNECTIONS: usize = 24_000;

/// A device as a check found it.
#[derive(Debug, Clone)]
pub(crate) struct DeviceFacts {
    pub(crate) maker: &'static str,
    /// Whether this app talks to such a device.
    pub(crate) has_session: bool,
    /// Whether the system lists it connected.
    pub(crate) connected: bool,
    pub(crate) snapshot: DeviceSnapshot,
    /// The numbers of its maker and its product, if the system has them.
    pub(crate) ids: Option<(u16, u16)>,
}

/// Everything a report is written from. Its lines do not depend on a font with letters of one width:
/// the app has none, and neither has the mail or chat a report ends up in.
#[derive(Debug)]
pub(crate) struct Facts {
    pub(crate) system: System,
    /// `None` when the system did not answer in time.
    pub(crate) health: Option<RadioHealth>,
    /// Whether the system listed the paired devices when it was last asked.
    pub(crate) listed: Option<bool>,
    /// `None` when the device is not listed.
    pub(crate) device: Option<DeviceFacts>,
    pub(crate) log: DeviceLog,
    pub(crate) now: Instant,
    pub(crate) began: Instant,
    pub(crate) personal: Personal,
}

pub(crate) fn head(first_line: &str, system: &System) -> String {
    format!(
        "{first_line}\n\nDevice Center {}, {} ({})\n",
        env!("CARGO_PKG_VERSION"),
        system.name,
        system.processor
    )
}

/// How every report ends.
pub(crate) const FOOT: &str = "\nThis report holds no names, addresses or serial numbers. It is only on this \
                    computer until you send it to somebody.\n";

pub(crate) fn without_bluetooth(why: &str, system: &System, personal: &Personal) -> Report {
    let denied = why.contains(&ApiError::PermissionDenied.to_string())
        || why.contains(dc_transport::PERMISSION_DENIED);
    let first_line = if denied {
        "This app is not allowed to use Bluetooth. Allow it in the system's privacy settings, then \
         start the app again."
    } else {
        "This app could not reach the computer's Bluetooth at all."
    };
    let mut text = head(first_line, system);
    let _ = writeln!(text, "\nThe system said: {}.", personal.clean(why));
    text.push_str("No device could be asked anything.\n");
    text.push_str(FOOT);
    Report {
        first_line: first_line.to_owned(),
        well: false,
        text,
        subject: None,
    }
}

/// The report about this computer alone. `devices` is how many devices the system lists as paired, and how many
/// of those are connected; the rest as in [`Facts`].
pub(crate) fn of_this_computer(
    system: &System,
    health: Option<RadioHealth>,
    listed: Option<bool>,
    devices: (usize, usize),
    took: Duration,
) -> Report {
    let verdict = computer_verdict(health, listed);
    let mut text = head(&verdict.sentence, system);
    let _ = writeln!(text, "The check took {}", words::seconds(took));
    text.push_str("\nSTEPS\n");
    let steps = of_computer(health);
    let stopped = steps.iter().any(|s| s.went == Went::Failed);
    for step in &steps {
        line(&mut text, step);
    }
    let (paired, connected) = devices;
    let _ = match listed {
        _ if stopped => writeln!(text, "3. Paired devices: not reached"),
        Some(true) => writeln!(text, "3. Paired devices: {paired}, connected: {connected}"),
        Some(false) => writeln!(
            text,
            "3. Paired devices: FAILED, the system did not list them"
        ),
        None => writeln!(
            text,
            "3. Paired devices: not known, the system has not listed them yet"
        ),
    };
    text.push_str(FOOT);
    Report {
        first_line: verdict.sentence,
        well: verdict.well,
        text,
        subject: None,
    }
}

pub(crate) fn write(facts: &Facts) -> Report {
    let verdict = verdict(facts);
    let mut text = head(&verdict.sentence, &facts.system);
    if let Some(device) = &facts.device {
        about(&mut text, facts, device);
    }
    let took = facts.now.saturating_duration_since(facts.began);
    let _ = writeln!(text, "The check took {}", words::seconds(took));
    text.push_str("\nSTEPS\n");
    for step in before_the_link(facts) {
        line(&mut text, &step);
    }
    let model = facts
        .device
        .as_ref()
        .and_then(|d| words::named_model(&d.snapshot));
    match facts.log.links.last() {
        Some(link) => {
            for step in of_link(link, model) {
                line(&mut text, &step);
            }
        }
        None => text.push_str("4. to 9.: not reached, no connection was tried\n"),
    }
    tries(&mut text, &facts.log);
    if let Some(device) = &facts.device {
        readings(&mut text, facts, device);
    }
    for link in facts.log.links.iter().rev() {
        let mut part = String::new();
        connection(&mut part, facts, link, model);
        if text.len().saturating_add(part.len()) > CONNECTIONS {
            // Still every connection, each in a line.
            short(&mut text, facts, link, model);
        } else {
            text.push_str(&part);
        }
    }
    messages(&mut text, &facts.log);
    text.push_str(FOOT);
    Report {
        first_line: verdict.sentence,
        well: verdict.well,
        text,
        subject: facts.device.as_ref().map(|device| {
            Subject::of_device(&device.snapshot, device.ids, &facts.system, &facts.personal)
        }),
    }
}

fn about(text: &mut String, facts: &Facts, device: &DeviceFacts) {
    let snapshot = &device.snapshot;
    let _ = writeln!(text, "Family: {}", device.maker);
    let _ = writeln!(
        text,
        "Model: {}",
        words::named_model(snapshot).unwrap_or("not known")
    );
    let firmware = match &snapshot.firmware {
        Reading::Value { value, .. } => facts.personal.clean_version(value),
        Reading::Unsupported { .. } | Reading::Error(_) => "not said".to_owned(),
    };
    let _ = writeln!(text, "Firmware: {firmware}");
}

fn line(text: &mut String, step: &Step) {
    let Step {
        number,
        title,
        went,
        detail,
    } = step;
    let sign = if detail.is_empty() { "" } else { ", " };
    let _ = writeln!(text, "{number}. {title}: {went}{sign}{detail}");
}

/// Step 10: how many connections there were, and what comes next.
fn tries(text: &mut String, log: &DeviceLog) {
    let tried = log
        .links
        .len()
        .saturating_add(usize::try_from(log.gone).unwrap_or(0));
    let worked = log.links.iter().filter(|l| l.first_byte.is_some()).count();
    let _ = write!(
        text,
        "10. Connections tried: {tried}, the device answered on {worked}"
    );
    if log.gone > 0 {
        let _ = write!(text, "; {} in between are not kept", log.gone);
    }
    if let Some(why) = log.stopped {
        let _ = write!(text, "; no other is tried now: {why}");
    } else if let Some(wait) = log
        .links
        .last()
        .filter(|l| l.is_over())
        .and_then(|l| l.next_try)
    {
        let _ = write!(
            text,
            "; the next one follows {} later",
            words::seconds(wait)
        );
    }
    text.push('\n');
}

/// For each reading, whether the page shows a value, and why not; the same reasons together.
fn readings(text: &mut String, facts: &Facts, device: &DeviceFacts) {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for setting in settings(&device.snapshot) {
        let why = match setting.state {
            State::Shown => "shown".to_owned(),
            State::Old => "shown as old: read before the connection ended".to_owned(),
            State::NotHere(reason) => {
                format!("no value: {}", facts.personal.clean(&reason))
            }
            State::Missing(error) => format!("no value: {error}"),
        };
        match groups.iter_mut().find(|(w, _)| *w == why) {
            Some((_, names)) => names.push(setting.name),
            None => groups.push((why, vec![setting.name])),
        }
    }
    text.push_str("\nWHAT THE PAGE SHOWS\n");
    for (why, names) in groups {
        let _ = writeln!(text, " {}: {why}", names.join(", "));
    }
    // A mode this app does not know. It is also among the messages, but those are cut in the middle.
    let unread = device.snapshot.oppo.as_ref().map(|o| &o.noise_unread);
    if let Some(bytes) = unread.filter(|b| !b.is_empty()) {
        let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let _ = writeln!(
            text,
            " The last noise control report, as the device sent it: {}",
            hex.join(" ")
        );
    }
}

/// How long before the check a moment was, or how long after it began.
fn when(facts: &Facts, at: Instant) -> String {
    if at >= facts.began {
        let after = at.saturating_duration_since(facts.began);
        return format!("began {} into the check", words::seconds(after));
    }
    let before = facts.began.saturating_duration_since(at);
    format!("began {} before the check", words::seconds(before))
}

fn connection(text: &mut String, facts: &Facts, link: &LinkLog, model: Option<&str>) {
    let _ = writeln!(
        text,
        "\nCONNECTION {}, {}",
        link.number,
        when(facts, link.started)
    );
    if facts
        .log
        .links
        .last()
        .is_some_and(|l| l.number == link.number)
    {
        text.push_str(" Its steps are the ones above.\n");
    } else {
        for step in of_link(link, model) {
            line(text, &step);
        }
    }
    if !link.questions.is_empty() {
        text.push_str(" Questions and changes, with the time since the connection was tried:\n");
    }
    for question in &link.questions {
        let _ = writeln!(text, "  {}", asked(link, question));
    }
    if link.more_questions > 0 {
        let _ = writeln!(text, "  and {} more, not kept", link.more_questions);
    }
}

/// A connection in a line: the first step that failed, or that none did.
fn short(text: &mut String, facts: &Facts, link: &LinkLog, model: Option<&str>) {
    let steps = of_link(link, model);
    let what = steps.iter().find(|s| s.went == Went::Failed).map_or_else(
        || "all steps ok".to_owned(),
        |s| format!("step {}, {}: FAILED, {}", s.number, s.title, s.detail),
    );
    let (number, when) = (link.number, when(facts, link.started));
    let _ = writeln!(text, "\nCONNECTION {number}, {when}: {what}");
}

fn asked(link: &LinkLog, q: &Question) -> String {
    let what = q.what.as_deref().unwrap_or("a message");
    let answer = match (q.answered, wire::pairs(link.family)) {
        (Some(at), true) => {
            let after = words::seconds(at.saturating_sub(q.at));
            let note = q.note.as_ref().map_or_default(|n| format!(" ({n})"));
            format!("answered after {after}{note}")
        }
        (Some(at), false) => {
            let after = words::seconds(at.saturating_sub(q.at));
            format!("the next message came after {after}")
        }
        (None, _) => "NO ANSWER".to_owned(),
    };
    format!("{:>7} {what} [{}]: {answer}", words::seconds(q.at), q.code)
}

/// The messages of the newest links, and of as many before them as there is room for.
fn messages(text: &mut String, log: &DeviceLog) {
    let mut left_out = Vec::new();
    for link in log.links.iter().rev() {
        if link.first_lines.is_empty() {
            continue;
        }
        let mut part = format!(
            "\nMESSAGES OF CONNECTION {} (> to the device, < from it; personal parts are masked)\n",
            link.number
        );
        for line in &link.first_lines {
            message(&mut part, line);
        }
        if link.lines_between > 0 {
            let _ = writeln!(part, "  … {} in between are not kept", link.lines_between);
        }
        for line in &link.last_lines {
            message(&mut part, line);
        }
        if text.len().saturating_add(part.len()) > LONGEST {
            left_out.push(link.number.to_string());
        } else {
            text.push_str(&part);
        }
    }
    if !left_out.is_empty() {
        let _ = writeln!(
            text,
            "\nThe messages of connection {} are left out, to keep this report short.",
            left_out.join(", ")
        );
    }
}

fn message(text: &mut String, line: &Line) {
    let arrow = match line.direction {
        FrameDirection::ToDevice => '>',
        FrameDirection::FromDevice => '<',
    };
    let _ = write!(text, "{:>9} {arrow} ", at(line.at));
    match &line.content {
        Content::Shown { bytes, more } => {
            let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
            text.push_str(&hex.join(" "));
            if *more > 0 {
                let _ = write!(text, " and {} more", words::count(*more, "byte"));
            }
        }
        Content::LeftOut { code, what } => {
            let _ = write!(text, "[{code}] left out: such a message can hold {what}");
        }
        Content::Unread(count) => {
            let _ = write!(
                text,
                "{} that are no whole message",
                words::count(*count, "byte")
            );
        }
    }
    text.push('\n');
}

/// Seconds with three decimals: messages follow each other fast.
fn at(time: Duration) -> String {
    format!("{}.{:03}", time.as_secs(), time.subsec_millis())
}
