//! What the desktop widgets run. `dcx waybar` turns the lines of `dcx batteries --watch --passive --json`
//! (stdin) into Waybar lines, or plain text for Polybar and other bars. `dcx widget` waits for
//! the next change that can be seen, for the KDE Plasma widget, whose QML can read a program's
//! output only once the program has ended. Neither starts the Bluetooth stack itself.
//!
//! A value is shown as current only when its reading says so and its device is connected (rules
//! A1, A2): a stale one is marked "last known", an unknown one is a dash, never 0%, and a level
//! word is never turned into a number. When the source ends, nothing old stays.

use std::io::{self, BufRead, BufReader, IsTerminal as _, Read as _, Write};
use std::process::{Command, Stdio};

use serde_json::{Map, Value, json};

use crate::{Failure, USAGE};

/// At or under these a level is marked (the battery ring of `design/mock/NOTES.md`).
const LOW: u8 = 30;
const CRITICAL: u8 = 15;
/// Devices named in the tooltip before "and N more".
const TOOLTIP_DEVICES: usize = 12;
/// Characters of a name in the bar and in the tooltip.
const BAR_NAME: usize = 20;
const TOOLTIP_NAME: usize = 40;

/// A battery level as far as it is known.
#[derive(Clone, Copy)]
enum Level {
    Percent(u8),
    /// A coarse level, and the figure it sorts and is marked by. The figure is never shown.
    Word(&'static str, u8),
}

#[derive(Clone, Copy)]
struct Charge {
    level: Level,
    charging: bool,
}

#[derive(Clone, Copy)]
enum PartState {
    Current(Charge),
    Stale(Charge),
    Unknown,
}

struct Device {
    name: String,
    parts: Vec<(&'static str, PartState)>,
    /// The noise mode of our own headphones, when it is current.
    noise: Option<&'static str>,
}

/// The devices of one line, or `None` when it is not one this version can read.
fn devices(line: &str) -> Option<Vec<Device>> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v.get("format")?.as_u64()? != 1 {
        return None;
    }
    Some(v.get("devices")?.as_array()?.iter().map(device).collect())
}

/// What to say when the list of the other devices is not complete (docs/json.md, `system`): the
/// reason dcx gives. Any state but `listed` counts, one this version does not know included. A line
/// without `system` is a replay's.
fn incomplete(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    let system = v.get("system")?;
    if text(system, "state") == Some("listed") {
        return None;
    }
    let message = text(system, "message").map(clean).filter(|m| !m.is_empty());
    Some(message.unwrap_or_else(|| "The other devices are not all read yet.".to_owned()))
}

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str()
}

fn device(v: &Value) -> Device {
    // Anything but a connected link makes every value old.
    let link = v.get("link");
    let link = link.and_then(|l| l.as_str().or_else(|| text(l, "state")));
    let connected = link.is_none_or(|state| state == "connected");
    let name = text(v, "name").map(clean).filter(|n| !n.is_empty());
    let parts = v.get("parts").and_then(Value::as_array);
    Device {
        name: name.unwrap_or_else(|| kind(text(v, "kind")).to_owned()),
        parts: parts
            .into_iter()
            .flatten()
            .filter_map(|p| part(p, connected))
            .collect(),
        noise: v.get("noise").filter(|_| connected).and_then(noise),
    }
}

/// One part, or `None` for one there is nothing to say about: the device does not have it, or
/// only the app could read it and the app is not running (no fault).
fn part(v: &Value, connected: bool) -> Option<(&'static str, PartState)> {
    let label = match text(v, "part") {
        Some("left") => "left",
        Some("right") => "right",
        Some("case") => "case",
        Some(_) | None => "",
    };
    let reading = v.get("reading")?;
    let charge = reading.get("value").and_then(charge);
    if text(reading, "error") == Some("app-not-running") {
        return None;
    }
    let state = match (text(reading, "state"), charge) {
        (Some("unsupported"), _) => return None,
        (Some("live" | "read"), Some(c)) if connected => PartState::Current(c),
        (Some("live" | "read" | "stale"), Some(c)) => PartState::Stale(c),
        _ => PartState::Unknown,
    };
    Some((label, state))
}

fn charge(v: &Value) -> Option<Charge> {
    let level = if let Some(percent) = v.get("percent") {
        let percent = u8::try_from(percent.as_u64()?).ok().filter(|p| *p <= 100)?;
        Level::Percent(percent)
    } else {
        match text(v, "level")? {
            "critical" => Level::Word("critical", 5),
            "low" => Level::Word("low", 20),
            "normal" => Level::Word("normal", 55),
            "high" => Level::Word("high", 80),
            "full" => Level::Word("full", 100),
            _ => return None,
        }
    };
    let charging = v.get("charging").and_then(Value::as_bool) == Some(true);
    Some(Charge { level, charging })
}

fn noise(reading: &Value) -> Option<&'static str> {
    if !matches!(text(reading, "state"), Some("live" | "read")) {
        return None;
    }
    match text(reading, "value")? {
        "noise-cancelling" => Some("Noise cancelling"),
        "ambient" => Some("Ambient"),
        "transparency" => Some("Transparency"),
        "adaptive" => Some("Adaptive"),
        "wind" => Some("Wind"),
        "off" => Some("Noise control off"),
        _ => None,
    }
}

fn kind(kind: Option<&str>) -> &'static str {
    match kind {
        Some("mouse") => "Mouse",
        Some("keyboard") => "Keyboard",
        Some("headset") => "Headset",
        Some("game-controller") => "Game controller",
        Some("tablet") => "Tablet",
        Some("stylus") => "Stylus",
        Some("speaker") => "Speaker",
        Some("phone") => "Phone",
        Some("headphones") => "Headphones",
        Some("earbuds") => "Earbuds",
        Some(_) | None => "Device",
    }
}

/// A device name on one line: no control or text-direction characters, and no `%{`, which Polybar
/// would read as a format tag (one can run a command on a click). A name comes from the device.
fn clean(name: &str) -> String {
    let visible: String = name
        .chars()
        .map(|c| match c {
            '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    visible.trim().replace("%{", "% {")
}

fn cut(name: &str, limit: usize) -> String {
    if name.chars().count() <= limit {
        return name.to_owned();
    }
    let mut short: String = name.chars().take(limit.saturating_sub(1)).collect();
    short.push('…');
    short
}

fn level_text(c: Charge) -> String {
    match c.level {
        Level::Percent(p) => format!("{p}%"),
        Level::Word(w, _) => w.to_owned(),
    }
}

fn figure(c: Charge) -> u8 {
    match c.level {
        Level::Percent(p) | Level::Word(_, p) => p,
    }
}

impl Device {
    /// The lowest current level: of the earbuds or the device itself, of the case only when
    /// there is nothing else.
    fn lowest(&self) -> Option<Charge> {
        let lowest = |case: bool| {
            self.parts
                .iter()
                .filter(|(label, _)| (*label == "case") == case)
                .filter_map(|(_, state)| match state {
                    PartState::Current(c) => Some(*c),
                    PartState::Stale(_) | PartState::Unknown => None,
                })
                .min_by_key(|c| figure(*c))
        };
        lowest(false).or_else(|| lowest(true))
    }

    fn has_stale(&self) -> bool {
        self.parts
            .iter()
            .any(|(_, s)| matches!(s, PartState::Stale(_)))
    }

    fn summary(&self) -> String {
        let parts: Vec<String> = self
            .parts
            .iter()
            .map(|(label, state)| {
                let value = match state {
                    PartState::Current(c) if c.charging => format!("{} charging", level_text(*c)),
                    PartState::Current(c) => level_text(*c),
                    PartState::Stale(c) => format!("{} (last known)", level_text(*c)),
                    PartState::Unknown => "—".to_owned(),
                };
                if label.is_empty() {
                    value
                } else {
                    format!("{label} {value}")
                }
            })
            .collect();
        let mut line = format!("{}: ", cut(&self.name, TOOLTIP_NAME));
        if parts.is_empty() {
            line.push('—');
        } else {
            line.push_str(&parts.join(", "));
        }
        if let Some(noise) = self.noise {
            line.push_str(" · ");
            line.push_str(noise);
        }
        line
    }
}

/// The device the bar names: the lowest current one, else one with old values, else the first.
fn shown(devices: &[Device]) -> Option<&Device> {
    devices
        .iter()
        .filter_map(|d| Some((figure(d.lowest()?), d)))
        .min_by_key(|(f, _)| *f)
        .map(|(_, d)| d)
        .or_else(|| devices.iter().find(|d| d.has_stale()))
        .or_else(|| devices.first())
}

/// What one line of the source looks like in a bar.
struct Bar {
    text: String,
    tooltip: String,
    class: Vec<&'static str>,
    percentage: Option<u8>,
}

impl Bar {
    fn unavailable() -> Self {
        Self {
            text: "batteries —".to_owned(),
            tooltip: "No battery readings. `dcx batteries` shows why.".to_owned(),
            class: vec!["unavailable"],
            percentage: None,
        }
    }

    fn of(line: &str) -> Self {
        let Some(why) = incomplete(line) else {
            return Self::of_devices(line);
        };
        let mut bar = Self::of_devices(line);
        if bar.class == ["empty"] {
            // Not "no devices": nobody knows. The module stays in sight.
            "batteries —".clone_into(&mut bar.text);
            bar.tooltip = why;
            bar.class.clear();
        } else {
            bar.tooltip = format!("{}\n{why}", bar.tooltip);
        }
        bar.class.push("incomplete");
        bar
    }

    fn of_devices(line: &str) -> Self {
        let Some(devices) = devices(line) else {
            return Self::unavailable();
        };
        let Some(first) = shown(&devices) else {
            return Self {
                text: String::new(),
                tooltip: "No devices with a battery".to_owned(),
                class: vec!["empty"],
                percentage: None,
            };
        };
        let lowest = first.lowest();
        let mut text = format!(
            "{} {}",
            cut(&first.name, BAR_NAME),
            lowest.map_or_else(|| "—".to_owned(), level_text)
        );
        let mut class = Vec::new();
        match lowest {
            Some(c) => {
                if figure(c) <= CRITICAL {
                    class.push("critical");
                } else if figure(c) <= LOW {
                    class.push("low");
                }
                if c.charging {
                    class.push("charging");
                    text.push_str(" ⚡");
                }
            }
            None if first.has_stale() => class.push("stale"),
            None => class.push("unknown"),
        }
        if let Some(noise) = first.noise {
            text.push_str(" · ");
            text.push_str(noise);
        }
        let others = devices.len().saturating_sub(1);
        if others > 0 {
            text = format!("{text} +{others}");
        }
        let mut tooltip: Vec<String> = devices
            .iter()
            .take(TOOLTIP_DEVICES)
            .map(Device::summary)
            .collect();
        if devices.len() > TOOLTIP_DEVICES {
            let more = devices.len().saturating_sub(TOOLTIP_DEVICES);
            tooltip.push(format!("and {more} more"));
        }
        Self {
            text,
            tooltip: tooltip.join("\n"),
            class,
            percentage: lowest.and_then(|c| match c.level {
                Level::Percent(p) => Some(p),
                Level::Word(..) => None,
            }),
        }
    }

    /// Waybar's JSON. Waybar reads `text` and `tooltip` as Pango markup, so both are escaped.
    fn waybar(&self) -> String {
        let mut o = Map::new();
        o.insert("text".to_owned(), json!(escape(&self.text)));
        o.insert("tooltip".to_owned(), json!(escape(&self.tooltip)));
        o.insert("class".to_owned(), json!(self.class));
        if let Some(percentage) = self.percentage {
            o.insert("percentage".to_owned(), json!(percentage));
        }
        Value::Object(o).to_string()
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Prints a line for every change of what a bar shows, until the source ends; then one that says
/// there are no readings.
fn filter(source: impl BufRead, out: &mut impl Write, plain: bool) -> io::Result<()> {
    let render = |bar: Bar| if plain { bar.text } else { bar.waybar() };
    let mut last = None;
    let mut print = |line: String, out: &mut dyn Write| -> io::Result<()> {
        if last.as_ref() != Some(&line) {
            writeln!(out, "{line}")?;
            out.flush()?;
            last = Some(line);
        }
        Ok(())
    };
    for line in source.lines() {
        // A line that is not UTF-8 ends the stream like any other read error.
        let Ok(line) = line else { break };
        print(render(Bar::of(&line)), out)?;
    }
    print(render(Bar::unavailable()), out)
}

/// `dcx waybar`: [`filter`] from stdin to stdout.
pub(crate) fn waybar(plain: bool) -> Result<u8, Failure> {
    let source = io::stdin().lock();
    if source.is_terminal() {
        return Err(Failure::new(
            USAGE,
            "Pipe the readings in: dcx batteries --watch --passive --json | dcx waybar",
        ));
    }
    match filter(source, &mut io::stdout().lock(), plain) {
        // The bar went away: nothing is left to tell.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(0),
        other => Ok(other.map(|()| 0)?),
    }
}

/// A short mark of everything in a line but the times, which change without anything to see.
fn revision(line: &str) -> Option<String> {
    fn without_times(v: &mut Value) {
        match v {
            Value::Object(o) => {
                o.remove("at_ms");
                o.values_mut().for_each(without_times);
            }
            Value::Array(a) => a.iter_mut().for_each(without_times),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    let mut v: Value = serde_json::from_str(line).ok()?;
    without_times(&mut v);
    // FNV-1a, 64 bit.
    let hash = v
        .to_string()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    Some(format!("{hash:016x}"))
}

/// The first line of the source that differs from the one marked `after`, as
/// `{"rev":…,"batteries":…}`.
fn next_change(source: impl BufRead, after: &str) -> Option<String> {
    source.lines().map_while(Result::ok).find_map(|line| {
        let rev = revision(&line)?;
        let batteries: Value = serde_json::from_str(&line).ok()?;
        (rev != after).then(|| json!({ "rev": rev, "batteries": batteries }).to_string())
    })
}

/// Set on the source `dcx widget` starts: it ends once its input, a pipe from `dcx widget`,
/// closes.
pub(crate) const END_WITH_INPUT: &str = "DCX_END_WITH_INPUT";

/// Ends this process when its standard input closes, if `dcx widget` asked for that. The system
/// closes the pipe however the parent ends, a kill included, so no source is left behind.
pub(crate) fn end_with_input() {
    if std::env::var_os(END_WITH_INPUT).is_some() {
        std::thread::spawn(|| {
            // An error means the pipe is gone too.
            let _ = io::copy(&mut io::stdin().lock(), &mut io::sink());
            std::process::exit(0);
        });
    }
}

/// The source of `dcx widget`. `--passive`: a widget never opens a Bluetooth link.
fn source(dcx: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut source = Command::new(dcx);
    source
        .args(["batteries", "--watch", "--passive", "--json"])
        .env(END_WITH_INPUT, "1");
    source
}

/// Runs `source` until it has something new, then stops it.
fn watch_for_change(mut source: Command, after: &str) -> Result<String, Failure> {
    let failed = |e: io::Error| Failure::new(1, format!("Cannot read the batteries: {e}"));
    let mut child = source
        // Held open by `child` until it is stopped or this process ends.
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    let found = child
        .stdout
        .take()
        .and_then(|out| next_change(BufReader::new(out), after));
    if found.is_some() {
        child.kill().map_err(failed)?;
        child.wait().map_err(failed)?;
    }
    if let Some(line) = found {
        return Ok(line);
    }
    let mut why = String::new();
    if let Some(mut err) = child.stderr.take() {
        err.read_to_string(&mut why).map_err(failed)?;
    }
    child.wait().map_err(failed)?;
    // The last line: a note that some devices could not be read can come before it.
    let why = why
        .trim_end()
        .lines()
        .last()
        .unwrap_or("`dcx batteries` ended");
    Err(Failure::new(1, why))
}

/// `dcx widget --after <rev>`: waits for the next change of `dcx batteries --watch --passive --json`,
/// prints it and ends. `--after 0` prints what there is now.
pub(crate) fn widget(after: &str) -> Result<u8, Failure> {
    let dcx = std::env::current_exe()
        .map_err(|e| Failure::new(1, format!("Cannot find the dcx program: {e}")))?;
    crate::say(&watch_for_change(source(dcx), after)?)?;
    Ok(0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]
mod tests {
    use super::*;

    const EARLIER: &str = r#"{"format":1,"devices":[{"id":"a","parts":[{"part":"single","reading":{"state":"live","at_ms":1,"value":{"percent":50}}}]}]}"#;

    #[test]
    fn a_new_time_alone_is_not_a_change() {
        let later = EARLIER.replace("\"at_ms\":1", "\"at_ms\":2");
        let lower = EARLIER.replace("50", "49");
        assert_eq!(revision(EARLIER), revision(&later));
        assert_ne!(revision(EARLIER), revision(&lower));

        let after = revision(EARLIER).unwrap();
        let source = format!("{later}\n{lower}\n");
        let next: Value =
            serde_json::from_str(&next_change(source.as_bytes(), &after).unwrap()).unwrap();
        assert_eq!(
            next["batteries"]["devices"][0]["parts"][0]["reading"]["value"]["percent"],
            49
        );
        assert_eq!(next_change(later.as_bytes(), &after), None);
    }

    // Polybar's formatting tags are `%{…}` (polybar wiki, "Formatting", read 2026-12-22).
    #[test]
    fn a_name_keeps_no_polybar_tag_control_or_direction_character() {
        assert_eq!(
            clean("%{A1:x:}%%{F#f00}\u{202e}\ty"),
            "% {A1:x:}%% {F#f00}  y"
        );
        assert!(!clean("%%{%{").contains("%{"));
    }

    // Owner's decision 2026-12-22: a widget never opens a Bluetooth link.
    #[test]
    fn the_source_a_widget_starts_is_passive_and_ends_with_it() {
        let source = source("dcx");
        let args: Vec<_> = source.get_args().collect();
        assert_eq!(args, ["batteries", "--watch", "--passive", "--json"]);
        assert!(
            source
                .get_envs()
                .any(|(name, v)| name == END_WITH_INPUT && v.is_some())
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_source_that_fails_says_why() {
        let mut source = Command::new("sh");
        source.args([
            "-c",
            "echo 'Device Center was closed. Try again.' >&2; exit 1",
        ]);
        let failure = watch_for_change(source, "0").unwrap_err();
        assert_eq!(failure.message, "Device Center was closed. Try again.");
    }

    #[cfg(unix)]
    #[test]
    fn a_source_that_keeps_running_is_stopped_at_the_first_change() {
        let mut source = Command::new("sh");
        source.args(["-c", &format!("echo '{EARLIER}'; exec sleep 60")]);
        let started = std::time::Instant::now();
        assert!(watch_for_change(source, "0").unwrap().contains("\"rev\""));
        assert!(started.elapsed() < std::time::Duration::from_secs(30));
    }
}
