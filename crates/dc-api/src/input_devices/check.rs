//! "Check my device" for a mouse or keyboard on USB (see [`crate::check`]): is it plugged in, may it be opened,
//! does it answer, what does it say of each setting, and what came of the last change.
//!
//! The device is asked what its page asks it, and nothing is changed. The report holds the names of our own tables
//! only: not what the device calls itself, no serial number, and not what a key was changed to.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use dc_core::{DeviceId, ReadError, Reading, WriteState};
use dc_protocol::input::guard::Purpose;
use dc_protocol::input::settings::LightBytes;
use dc_protocol::input::{Exchange, Model, Plug};
use dc_transport::input::Layout;

use super::macros::Counted;
use super::settings::NO_ANSWER;
use super::{InputField, InputSetting, InputSnapshot, InputState, Light, NEVER_FREED, Worker};
use super::{
    KEYS_NOT_KNOWN, colour_word, curve_word, effect_word, field_word, key_light_words, lamp_word,
    lift_word, lit_word, lock_word, rotation_words, sensor_word, systems_words, timer_word,
    wheel_word, zone_word,
};
use crate::check::personal::Personal;
use crate::check::words::{count, seconds};
use crate::check::{FOOT, Report, System, head};
use crate::works::{Connection, Group, Subject, model_of_input};
use crate::{ApiError, WriteOutcome};

/// The last change that was asked of a device.
#[derive(Debug)]
pub(super) struct ChangeNote {
    at: Instant,
    /// What was asked for, in words.
    asked: String,
    /// How many reports that change something were given to the system; `None` when it never came so far.
    pub(super) sent: Option<usize>,
    /// What the device said afterwards that it has.
    said: Option<String>,
    outcome: Option<Result<WriteOutcome, ApiError>>,
    /// The device does not tell which DPI stage is in use, so none is named.
    stage_unknown: bool,
}

impl ChangeNote {
    pub(super) fn of(setting: &InputSetting) -> Self {
        Self::asking(value(setting))
    }

    /// Of a key only that it was one: what it was changed to is the person's own.
    pub(super) fn of_keys() -> Self {
        Self::asking("what a key does".to_owned())
    }

    /// The same of a macro.
    pub(super) fn of_macros() -> Self {
        Self::asking("a macro in the mouse".to_owned())
    }

    fn asking(asked: String) -> Self {
        Self {
            at: Instant::now(),
            asked,
            sent: None,
            said: None,
            outcome: None,
            stage_unknown: false,
        }
    }

    /// The device of the change to `setting` does not tell which stage is in use.
    pub(super) fn leave_out_the_stage(&mut self, setting: &InputSetting) {
        self.stage_unknown = true;
        self.asked = words(setting, true);
    }

    pub(super) fn said(&mut self, now: Option<&InputSetting>) {
        self.said = now.map(|now| words(now, self.stage_unknown));
    }

    pub(super) fn ended(&mut self, outcome: &Result<WriteOutcome, ApiError>) {
        self.outcome = Some(outcome.clone());
    }

    /// Whether nothing that changes the device ever went out.
    fn never_sent(&self) -> bool {
        self.sent.is_none_or(|n| n == 0)
    }
}

/// Whether this exchange sends a report that changes something on the device.
pub(super) fn changes_something(next: &Exchange) -> bool {
    next.frame
        .as_ref()
        .is_some_and(|f| matches!(f.command().purpose, Purpose::Change { .. }))
}

/// A setting with its value, in words.
pub(super) fn value(setting: &InputSetting) -> String {
    words(setting, false)
}

fn words(setting: &InputSetting, stage_unknown: bool) -> String {
    let field = name(setting.field());
    let on = |on: &bool| if *on { "on" } else { "off" }.to_owned();
    let value = match setting {
        InputSetting::Dpi(d) if d.x == d.y => d.x.to_string(),
        InputSetting::Dpi(d) => format!("{} by {}", d.x, d.y),
        InputSetting::DpiStages(s) => {
            let stages: Vec<String> = s.stages.iter().map(|d| d.x.to_string()).collect();
            if stage_unknown {
                stages.join(" ")
            } else {
                format!("{}, number {} in use", stages.join(" "), s.active)
            }
        }
        InputSetting::PollingRate(hertz) => format!("{hertz} Hz"),
        InputSetting::SleepAfter(s) | InputSetting::Sleep(_, s) | InputSetting::LitFor(_, s) => {
            format!("{s} s")
        }
        InputSetting::KeySystem(systems) => systems_words(*systems),
        InputSetting::Debounce(ms) => format!("{ms} ms"),
        InputSetting::WheelRelease(NEVER_FREED) => "never".to_owned(),
        InputSetting::PointerSpeed(percent) => format!("{percent}%"),
        InputSetting::Rotation(degrees) => rotation_words(*degrees),
        InputSetting::SensitivityCurve(curve) => curve_word(*curve).to_owned(),
        InputSetting::ReceiverLamp(shows) => lamp_word(*shows).to_owned(),
        InputSetting::ReceiverLamps(all) => all.map(lamp_word).join(" "),
        InputSetting::More(more, v) => more.value_word(*v),
        InputSetting::Wheel(mode) => wheel_word(*mode).to_owned(),
        InputSetting::WheelAcceleration(v)
        | InputSetting::SmartReel(v)
        | InputSetting::StraightLines(v)
        | InputSetting::MotionSync(v)
        | InputSetting::RippleControl(v)
        | InputSetting::DynamicSensitivity(v)
        | InputSetting::CrownSmooth(v)
        | InputSetting::ScrollReversed(v)
        | InputSetting::KeysLit(v)
        | InputSetting::KeyOff(_, v)
        | InputSetting::PerformanceMode(v)
        | InputSetting::ThumbWheelReversed(v)
        | InputSetting::RapidAllTheWay(v)
        | InputSetting::FnKeysFirst(v)
        | InputSetting::ArrowSwap(v)
        | InputSetting::OnboardProfiles(v) => on(v),
        InputSetting::WheelRelease(n)
        | InputSetting::WheelStage(n)
        | InputSetting::Profile(n)
        | InputSetting::Layers(n)
        | InputSetting::DpiShift(n)
        | InputSetting::DpiStart(n) => n.to_string(),
        InputSetting::DpiActive(n) => u16::from(*n).saturating_add(1).to_string(),
        InputSetting::LiftOff(height) => lift_word(*height),
        InputSetting::SensorMode(mode) => sensor_word(*mode).to_owned(),
        InputSetting::StageColours(all) => {
            let all: Vec<String> = all.iter().map(|c| colour_word(*c)).collect();
            all.join(" ")
        }
        InputSetting::Light(_, light) => light_words(*light),
        InputSetting::KeyLight(light) => key_light_words(*light),
        InputSetting::Brightness(_, percent)
        | InputSetting::WheelForce(percent)
        | InputSetting::ScreenBrightness(percent)
        | InputSetting::Haptics(percent) => {
            format!("{percent}%")
        }
        InputSetting::LayoutOptions(n) => format!("{n:#x}"),
    };
    format!("{field} {value}")
}

fn light_words(light: Light) -> String {
    let mut out = effect_word(light.effect).to_owned();
    if let Some(c) = light.colour {
        let _ = write!(out, " #{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    }
    if let Some(c) = light.second {
        let _ = write!(out, " and #{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    }
    if let Some(speed) = light.speed {
        let _ = write!(out, " speed {speed}");
    }
    out
}

fn name(field: InputField) -> String {
    let word = field_word(field).replace('-', " ");
    match field {
        InputField::Sleep(timer) => format!("{word} {}", timer_word(timer).replace('-', " ")),
        InputField::KeyOff(key) => format!("{word} {}", lock_word(key).replace('-', " ")),
        InputField::LitFor(state) => format!("{word} {}", lit_word(state).replace('-', " ")),
        InputField::Light(zone) | InputField::Brightness(zone) => {
            format!("{word} {}", zone_word(zone))
        }
        InputField::Dpi
        | InputField::DpiStages
        | InputField::StageColours
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::DpiActive
        | InputField::LiftOff
        | InputField::PollingRate
        | InputField::SleepAfter
        | InputField::Debounce
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::SmartReel
        | InputField::Haptics
        | InputField::WheelForce
        | InputField::WheelRelease
        | InputField::WheelStage
        | InputField::KeyLight
        | InputField::ScrollReversed
        | InputField::KeysLit
        | InputField::PerformanceMode
        | InputField::ThumbWheelReversed
        | InputField::Rotation
        | InputField::DynamicSensitivity
        | InputField::SensitivityCurve
        | InputField::ReceiverLamp
        | InputField::ReceiverLamps
        | InputField::ScreenBrightness
        | InputField::More(_)
        | InputField::CrownSmooth
        | InputField::PointerSpeed
        | InputField::RapidAllTheWay
        | InputField::FnKeysFirst
        | InputField::Profile
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::SensorMode
        | InputField::ArrowSwap
        | InputField::OnboardProfiles
        | InputField::Layers
        | InputField::KeySystem
        | InputField::LayoutOptions => word,
    }
}

/// What the check found of the device before its settings.
struct Reached {
    /// The model of our table, how it is plugged in, and its USB ids and interface.
    model: String,
    /// What the interface says of itself, where the system shows it.
    layout: Option<Layout>,
    subject: Subject,
    snapshot: InputSnapshot,
}

/// A report in the making.
struct Page {
    text: String,
    /// The first step that failed, in words.
    failed: Option<String>,
}

impl Page {
    fn step(&mut self, number: u8, title: &str, went: Result<String, String>) {
        let (went, detail) = match went {
            Ok(detail) => ("ok", detail),
            Err(detail) => ("FAILED", detail),
        };
        let _ = writeln!(self.text, "{number}. {title}: {went}, {detail}");
    }

    fn not_reached(&mut self, steps: &[(u8, &str)]) {
        for (number, title) in steps {
            let _ = writeln!(self.text, "{number}. {title}: not reached");
        }
    }

    fn fail(&mut self, sentence: impl Into<String>) {
        if self.failed.is_none() {
            self.failed = Some(sentence.into());
        }
    }
}

impl Worker {
    /// Checks the device `id`; see the module documentation.
    pub(super) fn check(&mut self, id: DeviceId) -> Report {
        let began = Instant::now();
        self.rescan();
        let read = self.read_settings(id);
        let counted = self.count_macros(id);
        let personal = Personal::new([]);
        let system = System::read();
        let reached = self.known.iter().find_map(|k| {
            let (_, snapshot) = k.find(id)?;
            let model = k.interface.model;
            let (vendor, product) = k.interface.ids;
            let layout = k.interface.layout.as_ref();
            let number = layout.map_or(model.interface, |l| l.number);
            let plug = match model.plug {
                Plug::Cable => "by its cable, USB",
                Plug::Receiver => "by its receiver, USB",
                Plug::Bluetooth => "by Bluetooth,",
            };
            let connection = match model.plug {
                Plug::Cable => Connection::UsbCable,
                Plug::Receiver => Connection::UsbReceiver,
                Plug::Bluetooth => Connection::Bluetooth,
            };
            // Of a receiver many models share only the device knows the model: the maker's name for it, which
            // nobody can change (`docs/input-id-audit.md`).
            let subject = Subject::new(
                model_of_input(snapshot).map(|n| personal.clean(n)),
                &system,
                connection,
                groups(k.interface.ids, model, snapshot),
            );
            Some(Reached {
                subject: subject.with_ids(k.interface.ids),
                model: format!(
                    "{} {}, {plug} {vendor:04x}:{product:04x}, interface {number}",
                    model.maker, model.name
                ),
                layout: layout.cloned(),
                snapshot: snapshot.clone(),
            })
        });
        let light = self.known.iter().find_map(|k| {
            let (slot, _) = k.find(id)?;
            k.read.get(&slot)?.light.clone()
        });
        let mut page = Page {
            text: "\nSTEPS\n".to_owned(),
            failed: None,
        };
        if let Some(reached) = &reached {
            steps(&mut page, reached, &read, &personal);
            if let Some(light) = &light {
                light_bytes(&mut page, light);
            }
            stored_macros(&mut page, counted);
        } else {
            let why = "not a device this app can control yet, or not plugged in now";
            page.step(1, "Plugged in and known", Err(why.to_owned()));
            page.fail("This app cannot control this device yet, or it is not plugged in any more.");
        }
        if reached.is_some()
            && let Some(rapid) = self.rapid_report(id)
        {
            // Only for who reads the report: nothing of it is wrong by itself.
            let lines = rapid.map(|lines| lines.join("\n   "));
            let failed = |_| "the keys could not be read".to_owned();
            page.step(RAPID.0, RAPID.1, lines.map_err(failed));
        }
        let change = self.changes.get(&id);
        last_change(&mut page, change, &personal);
        let well = page.failed.is_none();
        let first_line = page.failed.unwrap_or_else(|| {
            "All is well: the device answered and its settings could be read.".to_owned()
        });
        let mut text = head(&first_line, &system);
        let _ = writeln!(text, "The check took {}", seconds(began.elapsed()));
        text.push_str(&page.text);
        text.push_str(FOOT);
        Report {
            first_line,
            well,
            text,
            subject: reached.map(|r| r.subject),
        }
    }
}

/// What a person can speak for: what the device offers, and its keys where this app can read them.
fn groups(ids: (u16, u16), model: &'static Model, snapshot: &InputSnapshot) -> Vec<Group> {
    let mut out = vec![Group::Connecting];
    if !snapshot.peripheral.batteries.is_empty() {
        out.push(Group::Battery);
    }
    let offers = snapshot.settings.iter().flat_map(|s| &s.offers);
    out.extend(offers.map(|o| Group::of_field(o.field)));
    if dc_protocol::input::keys::read(model, snapshot.slot, ids).is_some() {
        out.push(Group::Keys);
    }
    out.sort_unstable();
    out.dedup();
    out
}

const OPENED: (u8, &str) = (2, "May be opened");
const ANSWERS: (u8, &str) = (3, "Answers");
const SETTINGS: (u8, &str) = (4, "Settings read");
const RAPID: (u8, &str) = (5, "Rapid trigger read");

fn steps(page: &mut Page, reached: &Reached, read: &Result<(), ApiError>, personal: &Personal) {
    let snapshot = &reached.snapshot;
    let plugged = (1, "Plugged in and known");
    if snapshot.state == InputState::Unplugged {
        page.step(
            plugged.0,
            plugged.1,
            Err(format!("{}: unplugged", reached.model)),
        );
        page.not_reached(&[OPENED, ANSWERS, SETTINGS]);
        page.fail(if snapshot.by_bluetooth {
            "The device is not connected by Bluetooth."
        } else {
            "The device, or its receiver, is not plugged in."
        });
        return;
    }
    page.step(plugged.0, plugged.1, Ok(reached.model.clone()));
    let refused = |page: &mut Page, why: String| {
        page.step(OPENED.0, OPENED.1, Err(why));
        page.not_reached(&[ANSWERS, SETTINGS]);
    };
    match &snapshot.state {
        InputState::Unplugged => {}
        InputState::NoAccess if let Some(why) = snapshot.left_alone() => {
            let what = if cfg!(target_os = "linux") && why != KEYS_NOT_KNOWN {
                "the helper program is not installed, or was not allowed to start"
            } else {
                "this app leaves it alone"
            };
            refused(page, what.to_owned());
            if let Some(layout) = &reached.layout {
                what_is_on(page, layout);
            }
            page.fail(format!("{why}."));
        }
        InputState::NoAccess => {
            refused(page, "the system does not let this app open it".to_owned());
            page.fail("The device is plugged in, but the system does not let this app open it.");
        }
        InputState::Failed(why) => {
            refused(page, personal.clean(why));
            // The helper program refuses an interface with something nobody can name, and here is what that is.
            if let (true, Some(layout)) = (snapshot.is_shared(), &reached.layout) {
                what_is_on(page, layout);
            }
            page.fail(
                "The device is plugged in, but the system reported an error when this app opened or \
                 read it.",
            );
        }
        InputState::NotReadYet => {
            refused(page, "it was not opened".to_owned());
            page.fail("The device is plugged in, but this app has not opened it.");
        }
        InputState::Off => {
            page.step(OPENED.0, OPENED.1, Ok("opened".to_owned()));
            let why = "its receiver says that it is asleep, switched off or out of reach";
            page.step(ANSWERS.0, ANSWERS.1, Err(why.to_owned()));
            page.not_reached(&[SETTINGS]);
            page.fail(
                "The receiver answers, but the device itself is asleep, switched off or out of \
                 reach. Move it or press a key, then check again.",
            );
        }
        InputState::NoAnswer => {
            page.step(OPENED.0, OPENED.1, Ok("opened".to_owned()));
            page.step(
                ANSWERS.0,
                ANSWERS.1,
                Err("no answer this app can use".to_owned()),
            );
            page.not_reached(&[SETTINGS]);
            page.fail("The device could be opened, but it gave no answer this app can use.");
        }
        InputState::On => {
            page.step(OPENED.0, OPENED.1, Ok("opened".to_owned()));
            page.step(ANSWERS.0, ANSWERS.1, Ok("it answered".to_owned()));
            settings(page, snapshot, read, personal);
        }
    }
}

/// Below step 2: what the interface with the settings of a device we leave alone holds beside them. One without keys could
/// be opened, or get its rule (`docs/input-id-audit.md`, "ATK, VXE and VGN" and "MCHOSE").
fn what_is_on(page: &mut Page, layout: &Layout) {
    let all = layout.collections.iter();
    let all: Vec<String> = all.map(|(p, u)| format!("{p:04x}:{u:04x}")).collect();
    let _ = writeln!(
        page.text,
        "   interface {} has {}",
        layout.number,
        all.join(", ")
    );
}

/// Below step 4: what a keyboard with one of the chips of `MonsGeek` and Akko said of its light. Which byte is one
/// colour differs from board to board, and one report with a light of one colour shows it.
fn light_bytes(page: &mut Page, light: &LightBytes) {
    let known = light.bytes.iter().map(|b| format!("{b:02x}"));
    let known: Vec<String> = known.collect();
    let _ = writeln!(
        page.text,
        "   light bytes, model {}: {} (effect, speed, brightness, colours, red, green, blue)",
        light.model,
        known.join(" ")
    );
    if !light.settled {
        let _ = writeln!(page.text, "   {ONE_COLOUR}");
    }
}

/// How a person can show which byte is one colour, without this app sending anything new.
const ONE_COLOUR: &str = "Which colours byte means one colour is not known for this model. Set the light to one still \
     colour with the keyboard's own keys, then press Check again.";

/// Step 4: each setting, with its value or why there is none.
fn settings(
    page: &mut Page,
    snapshot: &InputSnapshot,
    read: &Result<(), ApiError>,
    personal: &Personal,
) {
    let (number, title) = SETTINGS;
    if let Err(error) = read {
        let silent = matches!(error, ApiError::Refused { reason } if *reason == NO_ANSWER);
        let why = if silent {
            "no answer".to_owned()
        } else {
            personal.clean(&error.to_string())
        };
        page.step(number, title, Err(why));
        page.fail(if matches!(error, ApiError::NotSupported { .. }) {
            "The device answers, but this app knows no settings of this model yet."
        } else {
            "The device answers, but its settings could not be read."
        });
        return;
    }
    let Some(settings) = snapshot.settings.as_ref().filter(|s| !s.offers.is_empty()) else {
        page.step(
            number,
            title,
            Ok("it says that it has none this app knows".to_owned()),
        );
        return;
    };
    let missing = |r: &Reading<WriteState<InputSetting>>| r.value().is_none();
    let failed = settings.values.values().filter(|r| missing(r)).count();
    let all = settings.values.len();
    let read = format!("{} of {all}", all.saturating_sub(failed));
    page.step(
        number,
        title,
        if failed == 0 { Ok(read) } else { Err(read) },
    );
    if failed > 0 {
        let some = count(failed, "setting");
        page.fail(format!("The device answers, but {some} could not be read."));
    }
    for offer in &settings.offers {
        let said = match settings.values.get(&offer.field) {
            Some(Reading::Value { value: now, .. }) => words(now.shown(), settings.stage_unknown),
            Some(Reading::Unsupported { reason }) => {
                format!(
                    "{}: no value, {}",
                    name(offer.field),
                    personal.clean(reason)
                )
            }
            Some(Reading::Error(error)) => format!("{}: no value, {error}", name(offer.field)),
            None => format!(
                "{}: no value, {}",
                name(offer.field),
                ReadError::NotReported
            ),
        };
        let only = offer.read_only.as_ref();
        let only = only.map_or_default(|why| format!(" (shown only: {})", personal.clean(why)));
        let _ = writeln!(page.text, "   {said}{only}");
    }
}

/// How many macros the mouse has. What is in them is not said, nor what they are called. A failure here is not one of the
/// device: most mice have no memory for them.
fn stored_macros(page: &mut Page, counted: Option<Result<Counted, String>>) {
    let said = match counted {
        None => return,
        Some(Err(why)) => format!("none, {why}"),
        Some(Ok(Counted {
            most,
            free,
            others,
            ours,
        })) => {
            format!("room for {most}, {free} free; {ours} of this app, {others} of other programs")
        }
    };
    let _ = writeln!(page.text, "Macros in the mouse: {said}");
}

/// The last change: what was asked, whether anything was sent at all, and what was read back.
fn last_change(page: &mut Page, change: Option<&ChangeNote>, personal: &Personal) {
    page.text.push_str("\nTHE LAST CHANGE\n");
    let Some(note) = change else {
        page.text
            .push_str("None was asked for since this program started.\n");
        return;
    };
    let ago = seconds(Duration::from_secs(note.at.elapsed().as_secs()));
    let _ = writeln!(
        page.text,
        "Asked for, {ago} before this report: {}",
        note.asked
    );
    let sent = match note.sent {
        Some(n) if n > 0 => format!(
            "yes, {} that {} it",
            count(n, "message"),
            if n == 1 { "changes" } else { "change" }
        ),
        Some(_) | None => "NO, nothing that changes the device was sent".to_owned(),
    };
    let _ = writeln!(page.text, "Sent to the device: {sent}");
    let said = note.said.as_deref().unwrap_or("nothing");
    let _ = writeln!(page.text, "The device said afterwards: {said}");
    let outcome = match &note.outcome {
        Some(Ok(WriteOutcome::Confirmed)) => "confirmed by the device".to_owned(),
        Some(Ok(WriteOutcome::NotStored)) => "done, and not stored".to_owned(),
        Some(Ok(WriteOutcome::NotConfirmed)) => "not confirmed".to_owned(),
        Some(Err(error)) => format!("refused: {}", personal.clean(&error.to_string())),
        None => "not over yet".to_owned(),
    };
    let _ = writeln!(page.text, "It ended: {outcome}");
    if matches!(note.outcome, Some(Ok(WriteOutcome::Confirmed)) | None) {
        return;
    }
    page.fail(if note.outcome == Some(Ok(WriteOutcome::NotStored)) {
        "The device does what was asked, and did not say that it stored it."
    } else if note.never_sent() {
        "The device answers, but the last change was never sent to it, so it had nothing to confirm."
    } else {
        "The device answers, and the last change was sent, but the device did not say that it took it."
    });
}
