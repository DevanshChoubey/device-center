//! Which step failed: the ten steps of a report and its first line.

use std::fmt;

use dc_core::ReadError;
use dc_core::steps::{LinkEnd, LinkStep, Permission, Radio, RadioHealth, SystemCall};
use dc_transport::TransportError;

use super::journal::LinkLog;
use super::report::{DeviceFacts, Facts};
use super::settings::{State, settings};
use super::wire::Family;
use super::words;

/// How a step went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Went {
    Ok,
    Failed,
    NotReached,
    /// It was reached, and nothing said how it went.
    NotKnown,
}

impl fmt::Display for Went {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ok => "ok",
            Self::Failed => "FAILED",
            Self::NotReached => "not reached",
            Self::NotKnown => "not known",
        })
    }
}

/// One step of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Step {
    pub(crate) number: u8,
    pub(crate) title: &'static str,
    pub(crate) went: Went,
    pub(crate) detail: String,
}

fn step(number: u8, title: &'static str, went: Went, detail: impl Into<String>) -> Step {
    Step {
        number,
        title,
        went,
        detail: detail.into(),
    }
}

/// What the report starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Verdict {
    pub(crate) well: bool,
    pub(crate) sentence: String,
}

fn failed(sentence: impl Into<String>) -> Verdict {
    Verdict {
        well: false,
        sentence: sentence.into(),
    }
}

/// Steps 1 and 2: whether this computer has Bluetooth this app may use.
pub(crate) fn of_computer(health: Option<RadioHealth>) -> [Step; 2] {
    let permission = health.map(|h| h.permission);
    let (went, detail) = match permission {
        Some(Permission::Allowed) => (Went::Ok, "allowed".to_owned()),
        Some(Permission::NotNeeded) => (Went::Ok, "this system does not ask for one".to_owned()),
        Some(Permission::NotAsked) => (
            Went::NotKnown,
            "the system has not asked, or was not answered".to_owned(),
        ),
        Some(Permission::Denied) => (Went::Failed, "not allowed".to_owned()),
        Some(Permission::NotKnown(code)) => {
            (Went::NotKnown, with_code("the system did not say", code))
        }
        None => (Went::NotKnown, "the system did not answer".to_owned()),
    };
    let first = step(1, "Bluetooth permission", went, detail);
    let (went, detail) = match health.map(|h| h.radio) {
        Some(Radio::On) => (Went::Ok, "on".to_owned()),
        Some(Radio::Off) => (Went::Failed, "switched off".to_owned()),
        Some(Radio::Missing) => (Went::Failed, "none found".to_owned()),
        Some(Radio::NoService) => (
            Went::Failed,
            "the Bluetooth service is not running".to_owned(),
        ),
        Some(Radio::NotKnown(_)) if permission == Some(Permission::Denied) => {
            (Went::NotReached, String::new())
        }
        Some(Radio::NotKnown(code)) => (Went::NotKnown, with_code("the system did not say", code)),
        None => (Went::NotKnown, "the system did not answer".to_owned()),
    };
    [first, step(2, "Bluetooth is on", went, detail)]
}

/// Steps 1 to 3: the computer's side, before any link.
pub(crate) fn before_the_link(facts: &Facts) -> Vec<Step> {
    let [first, second] = of_computer(facts.health);
    let stopped = [&first, &second].iter().any(|s| s.went == Went::Failed);
    let (went, detail) = match &facts.device {
        _ if stopped => (Went::NotReached, ""),
        None => (Went::Failed, "the system does not list it as paired"),
        Some(d) if !d.connected => (Went::Failed, "paired, not connected to this computer"),
        Some(_) => (Went::Ok, "paired and connected"),
    };
    vec![first, second, step(3, "Paired and connected", went, detail)]
}

fn with_code(text: &str, code: Option<dc_core::steps::SystemCode>) -> String {
    code.map_or_else(|| text.to_owned(), |code| format!("{text}, code {code}"))
}

/// The error codes the system gave for `calls` on this link.
fn codes(link: &LinkLog, calls: &[SystemCall]) -> String {
    link.steps
        .iter()
        .filter_map(|(_, s)| match s {
            LinkStep::Status { call, code } if calls.contains(call) => {
                Some(format!("; {} gave code {code}", words::call(*call)))
            }
            LinkStep::Status { .. }
            | LinkStep::DeviceReady
            | LinkStep::AskingDevice
            | LinkStep::ServiceFound { .. }
            | LinkStep::ServiceMissing
            | LinkStep::Opening
            | LinkStep::Opened
            | LinkStep::Ended(_) => None,
        })
        .collect()
}

/// Whether the device does not have the service, as far as the link says.
fn service_missing(link: &LinkLog) -> bool {
    link.steps
        .iter()
        .any(|(_, s)| *s == LinkStep::ServiceMissing)
        || matches!(link.failed, Some((_, TransportError::ServiceNotFound)))
}

fn found(link: &LinkLog) -> Option<String> {
    // The last one: a kept number that did not work can be asked for again.
    link.steps.iter().rev().find_map(|(_, s)| match s {
        LinkStep::ServiceFound { channel, from } => {
            let channel = channel.map_or_else(
                || "channel number not told by the system".to_owned(),
                |n| format!("channel {n}"),
            );
            Some(format!("{channel}; {}", words::record_from(*from)))
        }
        LinkStep::Status { .. }
        | LinkStep::DeviceReady
        | LinkStep::AskingDevice
        | LinkStep::ServiceMissing
        | LinkStep::Opening
        | LinkStep::Opened
        | LinkStep::Ended(_) => None,
    })
}

/// Whether the open got as far as opening the channel.
fn tried_channel(link: &LinkLog) -> bool {
    link.opened.is_some() || link.steps.iter().any(|(_, s)| *s == LinkStep::Opening)
}

/// Steps 4 to 9 of one link. `model` is the model's name, if it is known by now.
pub(crate) fn of_link(link: &LinkLog, model: Option<&str>) -> Vec<Step> {
    let service = words::service(link.profile);
    let (went, detail) = if service_missing(link) {
        let why = "the device does not have it";
        (Went::Failed, format!("{why}{}", codes(link, &ASKING)))
    } else if let Some(found) = found(link) {
        (Went::Ok, format!("{found}{}", codes(link, &ASKING)))
    } else if link.opened.is_some() {
        (
            Went::Ok,
            "the system did not say how it was found".to_owned(),
        )
    } else if tried_channel(link) || link.steps.is_empty() {
        let why = "the system finds the service and opens the channel in one go";
        (Went::NotKnown, why.to_owned())
    } else if link.failed.is_some() {
        let why = link.failed.as_ref().map_or("", |(_, e)| words::failure(e));
        (Went::Failed, format!("{why}{}", codes(link, &ASKING)))
    } else {
        (Went::NotKnown, "no answer yet".to_owned())
    };
    let four = step(4, "Service found", went, format!("{service}: {detail}"));
    let blocked = four.went == Went::Failed;
    let (went, detail) = match (&link.failed, link.opened) {
        _ if blocked => (Went::NotReached, String::new()),
        (_, Some(at)) => (Went::Ok, format!("after {}", words::seconds(at))),
        (Some((at, error)), None) => {
            let (why, at) = (words::failure(error), words::seconds(*at));
            (
                Went::Failed,
                format!("{why}, after {at}{}", codes(link, &[SystemCall::Open])),
            )
        }
        (None, None) if link.given_up => (Went::NotKnown, "given up before an answer".to_owned()),
        (None, None) => {
            let at = words::seconds(link.started.elapsed());
            (Went::Failed, format!("still no answer after {at}"))
        }
    };
    let mut steps = vec![four, step(5, "Channel opened", went, detail)];
    let Some(opened) = link.opened else {
        for (number, title) in [
            (6, "First byte from the device"),
            (7, "Questions answered"),
            (8, "Model named"),
            (9, "How the connection ended"),
        ] {
            steps.push(step(number, title, Went::NotReached, ""));
        }
        return steps;
    };
    steps.push(match link.first_byte {
        Some(at) => {
            let after = words::seconds(at.saturating_sub(opened));
            let detail = format!(
                "{after} after opening; {}",
                words::count(link.received, "byte")
            );
            step(6, "First byte from the device", Went::Ok, detail)
        }
        None => step(
            6,
            "First byte from the device",
            Went::Failed,
            "nothing came",
        ),
    });
    steps.push(questions(link));
    steps.push(named(link, model));
    steps.push(ending(link));
    steps
}

/// What is asked of the device before the channel is opened.
const ASKING: [SystemCall; 2] = [SystemCall::ReadRecord, SystemCall::AskDevice];

fn questions(link: &LinkLog) -> Step {
    let title = "Questions answered";
    let asked = link.questions.len();
    let answered = link
        .questions
        .iter()
        .filter(|q| q.answered.is_some())
        .count();
    if asked == 0 {
        let why = if link.family == Family::Pixel || link.family == Family::Unknown {
            "this app cannot tell the messages of this family apart in a report"
        } else {
            "none was asked"
        };
        return step(7, title, Went::NotKnown, why);
    }
    // Some devices never answer a certain one and work all the same, so one without an answer is
    // no failure by itself: whether a setting is missing decides that.
    let went = if answered == 0 {
        Went::Failed
    } else {
        Went::Ok
    };
    step(7, title, went, format!("{answered} of {asked}"))
}

fn named(link: &LinkLog, model: Option<&str>) -> Step {
    let title = "Model named";
    let known = link.session.map_or(model.is_some(), |s| s.named);
    match (known, model) {
        (true, Some(model)) => step(8, title, Went::Ok, model),
        (true, None) => step(8, title, Went::Ok, "known then"),
        (false, _) if matches!(link.family, Family::Gfps | Family::Edifier) => {
            let why = "devices of this family are not asked for it";
            step(8, title, Went::Ok, why)
        }
        (false, _) => {
            let said = link.questions.iter().find_map(|q| {
                let note = q.note.as_deref()?;
                note.starts_with("product").then_some(note)
            });
            let detail = said.map_or_else(
                || "the device did not say it".to_owned(),
                |said| format!("the device said {said}, which this app does not know"),
            );
            step(8, title, Went::Failed, detail)
        }
    }
}

fn ending(link: &LinkLog) -> Step {
    let title = "How the connection ended";
    let Some((at, _)) = link.ended else {
        return step(9, title, Went::Ok, "it is still open");
    };
    let end = link.end().unwrap_or(LinkEnd::ByDevice);
    let went = if end == LinkEnd::ByApp {
        Went::Ok
    } else {
        Went::Failed
    };
    let quiet = link.last_byte.map_or_else(
        || " with nothing heard from the device".to_owned(),
        |last| {
            format!(
                ", {} after the last byte",
                words::seconds(at.saturating_sub(last))
            )
        },
    );
    let codes = codes(link, &[SystemCall::Read, SystemCall::Write]);
    let (end, at) = (words::end(end), words::seconds(at));
    step(9, title, went, format!("{end} after {at}{quiet}{codes}"))
}

/// The first line when this computer's Bluetooth cannot be used.
fn no_bluetooth(health: Option<RadioHealth>) -> Option<Verdict> {
    let (permission, radio) = health.map(|h| (h.permission, h.radio))?;
    if permission == Permission::Denied {
        return Some(failed(
            "This app is not allowed to use Bluetooth. Allow it in the system's privacy settings, \
             then check again.",
        ));
    }
    match radio {
        Radio::Off => Some(failed(
            "Bluetooth is switched off on this computer. Turn it on, then check again.",
        )),
        Radio::Missing => Some(failed(
            "This computer has no Bluetooth that the system can see.",
        )),
        Radio::NoService => Some(failed(crate::SERVICE_GONE)),
        Radio::On | Radio::NotKnown(_) => None,
    }
}

const NOT_SHOWN: &str = "The system did not let this app see the paired devices. Look for a question \
                         about Bluetooth on the screen, or in the system's privacy settings.";

/// The first line of a check of this computer alone. `listed` as in [`Facts`].
pub(crate) fn computer_verdict(health: Option<RadioHealth>, listed: Option<bool>) -> Verdict {
    if let Some(verdict) = no_bluetooth(health) {
        return verdict;
    }
    let Some(health) = health else {
        return failed("The computer's Bluetooth did not answer.");
    };
    if health.permission == Permission::NotAsked || listed != Some(true) {
        return failed(NOT_SHOWN);
    }
    Verdict {
        well: true,
        sentence: "Bluetooth works on this computer.".to_owned(),
    }
}

/// The first line: the first step that failed on the newest link, in words.
pub(crate) fn verdict(facts: &Facts) -> Verdict {
    if let Some(verdict) = no_bluetooth(facts.health) {
        return verdict;
    }
    let not_asked = facts
        .health
        .is_some_and(|h| h.permission == Permission::NotAsked);
    let Some(device) = &facts.device else {
        if not_asked || facts.listed == Some(false) {
            return failed(NOT_SHOWN);
        }
        return failed("The device is not paired with this computer.");
    };
    if !device.connected {
        return failed(
            "The device is paired but not connected to this computer. Connect it, then check again.",
        );
    }
    if !device.has_session {
        return failed(if device.snapshot.identified {
            "The device is connected, but this app does not know how to talk to it."
        } else {
            "The device is connected, but the system has not told this app what kind of device it is."
        });
    }
    let Some(link) = facts.log.links.last() else {
        return failed("The device is connected, but this app has not tried to talk to it yet.");
    };
    link_verdict(facts, device, link)
}

fn link_verdict(facts: &Facts, device: &DeviceFacts, link: &LinkLog) -> Verdict {
    let model = words::named_model(&device.snapshot);
    let steps = of_link(link, model);
    let first = steps
        .iter()
        // A lack of answers shows best in what follows from it: no model, or no settings.
        .find(|s| s.went == Went::Failed && s.number != 7);
    match first.map(|s| s.number) {
        Some(4) if service_missing(link) => {
            failed("The device is connected, but it does not offer the service this app talks to.")
        }
        Some(4) => {
            failed("The device is connected, but this app could not find out which channel to use.")
        }
        Some(5) => failed(not_opened(link)),
        Some(6) => failed("The connection opened, but the device never sent anything."),
        Some(8) if said_a_product(&steps) => {
            failed("The device answers, but it is a model this app does not know.")
        }
        Some(8) => failed("The device answers, but it never said which model it is."),
        Some(9) => failed(format!(
            "The connection worked and then ended: {}.",
            words::end(link.end().unwrap_or(LinkEnd::ByDevice))
        )),
        Some(_) | None => answers(facts, device, link),
    }
}

fn said_a_product(steps: &[Step]) -> bool {
    steps
        .iter()
        .any(|s| s.number == 8 && s.detail.contains("the device said"))
}

fn not_opened(link: &LinkLog) -> &'static str {
    match link.failed.as_ref().map(|(_, error)| error) {
        Some(TransportError::Timeout) | None => {
            "The device is connected, but its channel did not open: it did not answer in time."
        }
        Some(TransportError::ConnectionRefused) => {
            "The device is connected, but its channel did not open: the device refused."
        }
        Some(TransportError::ProfileBusy) => {
            "The device is connected, but its channel did not open: another app, or the system, is \
             using it."
        }
        Some(TransportError::HeldBySystem) => {
            "The device is connected, but its channel did not open: the computer's own Bluetooth \
             service is using it."
        }
        Some(TransportError::Unsupported { .. } | TransportError::NotOnThisPlatform) => {
            "The device is connected, but this app cannot open its kind of channel on this system yet."
        }
        Some(TransportError::NotConnected | TransportError::NotPaired) => {
            "The channel did not open: the device went away while this app tried."
        }
        Some(TransportError::PermissionDenied) => {
            "The device is connected, but its channel did not open: the system did not allow it."
        }
        Some(
            TransportError::AdapterMissing
            | TransportError::ServiceGone
            | TransportError::AdapterOff
            | TransportError::ServiceNotFound
            | TransportError::Os(_),
        ) => "The device is connected, but its channel did not open: the system reported an error.",
    }
}

/// The link is up and the model is known: are there settings that should have a value and do not?
fn answers(facts: &Facts, device: &DeviceFacts, link: &LinkLog) -> Verdict {
    let missing = settings(&device.snapshot)
        .into_iter()
        .filter(|s| match &s.state {
            State::Missing(error) => match error {
                ReadError::NoReply
                | ReadError::NotReadYet
                | ReadError::LinkDropped
                | ReadError::NotConnected
                | ReadError::InvalidValue { .. } => true,
                // The device answered, without this part.
                ReadError::NotReported
                | ReadError::FeatureNotOnModel
                | ReadError::ModelNotRecognised
                | ReadError::ControlChannelBusy
                | ReadError::HeldBySystem
                | ReadError::ConnectionRefused => false,
            },
            State::Shown | State::Old | State::NotHere(_) => false,
        })
        .count();
    if missing > 0 {
        let (is, it) = if missing == 1 {
            ("is", "It has")
        } else {
            ("are", "They have")
        };
        return failed(format!(
            "The device answers, but {} {is} missing. {it} no value because a question was not \
             answered, or not in a way this app can read.",
            words::count(missing, "setting")
        ));
    }
    if link.ended.is_some() {
        return failed(
            "This app closed the connection to the device and has not opened it again yet.",
        );
    }
    let earlier = facts
        .log
        .links
        .iter()
        .filter(|l| l.number != link.number)
        .filter(|l| l.failed.is_some() || l.ended.is_some_and(|(_, end)| end != LinkEnd::ByApp))
        .count();
    let sentence = if earlier == 0 {
        "All is well: the device answered and its settings could be read.".to_owned()
    } else {
        format!(
            "All is well now: the device answered and its settings could be read. Before that, {} \
             did not work.",
            words::count(earlier, "connection")
        )
    };
    Verdict {
        well: true,
        sentence,
    }
}
