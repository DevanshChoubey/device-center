//! A trial for the owner of a `MonsGeek` M1 V5 TMR on its cable (USB 38EE:0040), run by hand:
//!
//! ```text
//! cargo run -p dc-transport --example rongyuan_trial                the trial
//! cargo run -p dc-transport --example rongyuan_trial restore FILE   puts saved settings back
//! ```
//!
//! It answers what one source alone says of this keyboard: whether its sleep timers can be changed, and which
//! light byte means one fixed colour. It is in no release. Every part asks first and shows the bytes. The order is
//! always: save what is there, write the same back, change one thing, put the old back. It stops at the first
//! surprise and then writes nothing more, but for a key, which gets its saved value back. It touches the light, the
//! sleep timers and, in the part of [`keys`], two keys; every report goes through the guard of
//! `dc_protocol::input::guard`. Its report has no serial number and no USB port.
#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line tool's messages"
)]

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use dc_protocol::input::{Family, Frame};
use dc_transport::input::{InputBus, InputLink, system_input};

mod keys;

const IDS: (u16, u16) = (0x38EE, 0x0040);
/// `MonsGeek` M1 V5 TMR, ISO and ANSI.
const MODELS: [u32; 2] = [4211, 4212];
const REPORT: usize = 64;
const TRIES: usize = 4;

const INFO: u8 = 0x8F;
const LIGHT: u8 = 0x87;
const OPTIONS: u8 = 0x89;
const SLEEP: u8 = 0x91;
/// What is saved: profile, debounce, light, options, sleep timers, report rate.
const SAVED: [u8; 6] = [0x84, 0x86, LIGHT, OPTIONS, SLEEP, 0x83];
const FILE: &str = "rongyuan-saved.txt";

/// Why it stopped.
type Stop = String;

/// The person at the keyboard, and the clock. Made up in the tests.
trait Desk {
    fn say(&mut self, text: &str);
    /// The answer to a question, in lower case.
    fn ask(&mut self, question: &str) -> String;
    fn rest(&mut self, time: Duration);
}

struct Terminal;

impl Desk for Terminal {
    fn say(&mut self, text: &str) {
        println!("{text}");
    }

    fn ask(&mut self, question: &str) -> String {
        print!("{question} ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        // A closed input answers nothing, which is never a yes.
        let _ = std::io::stdin().read_line(&mut line);
        line.trim().to_lowercase()
    }

    fn rest(&mut self, time: Duration) {
        std::thread::sleep(time);
    }
}

/// `bytes` without the zeros at the end.
fn hex(bytes: &[u8]) -> String {
    let last = bytes.iter().rposition(|b| *b != 0).unwrap_or_default();
    let mut out = String::new();
    for byte in bytes.get(..=last).unwrap_or_default() {
        let _ = write!(out, "{byte:02x} ");
    }
    out.trim_end().to_owned()
}

/// `start`, with the check at `at`, filled up with zeros.
fn report(start: &[u8], at: usize) -> Vec<u8> {
    let mut report = start.to_vec();
    report.resize(REPORT, 0);
    let checked = report.iter().take(at);
    let sum = checked.fold(0_u8, |sum, b| sum.wrapping_add(*b));
    if let Some(check) = report.get_mut(at) {
        *check = !sum;
    }
    report
}

fn question(command: u8) -> Vec<u8> {
    report(&[command], 7)
}

/// `answer` with these bytes in place of its own.
fn with(answer: &[u8], changes: &[(usize, u8)]) -> Vec<u8> {
    let mut answer = answer.to_vec();
    for (at, to) in changes {
        if let Some(byte) = answer.get_mut(*at) {
            *byte = *to;
        }
    }
    answer
}

/// The report that writes what `answer` holds: the light, or the sleep timers.
fn write_of(answer: &[u8]) -> Option<Vec<u8>> {
    match *answer.first()? {
        LIGHT => Some(report(&with(answer.get(..8)?, &[(0, 0x07)]), 8)),
        SLEEP => Some(report(&with(answer.get(..16)?, &[(0, 0x11)]), 7)),
        _ => None,
    }
}

/// The part of an answer that is the setting.
fn value(answer: &[u8]) -> &[u8] {
    let part = match answer.first() {
        Some(&SLEEP) => answer.get(8..16),
        _ => answer.get(1..8),
    };
    part.unwrap_or_default()
}

fn shown(answer: &[u8]) -> String {
    write_of(answer).map_or_else(String::new, |bytes| hex(&bytes))
}

fn model_id(answer: &[u8]) -> Option<u32> {
    match answer.first_chunk::<5>()? {
        &[INFO, a, b, c, d] if answer.len() == REPORT => {
            Some(u32::from_le_bytes([a, b, c, d])).filter(|id| *id != 0)
        }
        _ => None,
    }
}

struct Trial<'a> {
    link: Box<dyn InputLink>,
    desk: &'a mut dyn Desk,
    log: Vec<String>,
}

impl Trial<'_> {
    fn note(&mut self, line: String) {
        self.desk.say(&line);
        self.log.push(line);
    }

    fn send(&mut self, bytes: Vec<u8>) -> Result<(), Stop> {
        let shown = hex(&bytes);
        let frame = Frame::new(Family::RongYuan, bytes)
            .map_err(|_| format!("the guard does not let this through: {shown}"))?;
        self.link.send(&frame).map_err(|e| e.to_string())
    }

    fn once(&mut self, command: u8) -> Result<Vec<u8>, Stop> {
        self.send(question(command))?;
        self.desk.rest(Duration::from_millis(40));
        self.link.fetch().map_err(|e| e.to_string())
    }

    /// The answer to `command`. A busy keyboard sends the question back, so that counts only when it came twice and
    /// the model id came right after each.
    fn read(&mut self, command: u8) -> Result<Vec<u8>, Stop> {
        let mut before = false;
        for _ in 0..TRIES {
            let answer = self.once(command)?;
            let ours = answer.len() == REPORT && answer.first() == Some(&command);
            if ours && answer != question(command) {
                return Ok(answer);
            }
            let calm = ours && model_id(&self.once(INFO)?).is_some();
            if calm && before {
                return Ok(answer);
            }
            before = calm;
            self.desk.rest(Duration::from_millis(200));
        }
        Err(format!("no usable answer to {command:02x}"))
    }

    /// Writes the setting in `answer` and reads it: only the same value is a success.
    fn put(&mut self, what: &str, answer: &[u8]) -> Result<(), Stop> {
        let command = *answer.first().ok_or("nothing to write")?;
        let bytes = write_of(answer).ok_or("this is not written")?;
        self.note(format!("{what}: sending {}", hex(&bytes)));
        self.desk.rest(Duration::from_millis(500));
        self.send(bytes)?;
        self.desk.rest(Duration::from_millis(1500));
        let now = self.read(command)?;
        if value(&now) == value(answer) {
            self.note(format!("{what}: the keyboard has it: {}", hex(&now)));
            return Ok(());
        }
        Err(format!("{what}: it says {} instead", hex(&now)))
    }

    /// Asks before a part. Only the whole word counts.
    fn agreed(&mut self, plan: &str) -> bool {
        self.desk.say(plan);
        let question = "Type yes to do this, anything else to skip it:";
        let yes = self.desk.ask(question) == "yes";
        if !yes {
            self.note("Skipped.".to_owned());
        }
        yes
    }

    /// Asks what the person sees, for the report.
    fn see(&mut self, question: &str) {
        let answer: String = self.desk.ask(question).chars().take(40).collect();
        self.log.push(format!("{question} {answer}"));
    }

    /// Checks the model, and that it answers as the newer command set does.
    fn identify(&mut self) -> Result<(u32, u16), Stop> {
        let mut info = Vec::new();
        for _ in 0..TRIES {
            info = self.once(INFO)?;
            if model_id(&info).is_some() {
                break;
            }
            self.desk.rest(Duration::from_millis(200));
        }
        let id = model_id(&info).ok_or("the keyboard did not say which model it is")?;
        let firmware = info.get(7..9).and_then(|f| f.try_into().ok());
        let firmware = u16::from_le_bytes(firmware.unwrap_or_default());
        self.note(format!("Model {id}, firmware {firmware:x}"));
        if !MODELS.contains(&id) {
            return Err("this trial is only for models 4211 and 4212".to_owned());
        }
        self.read(OPTIONS)?;
        Ok((id, firmware))
    }

    fn brightness(&mut self, light: &[u8]) -> Result<(), Stop> {
        let old = light.get(3).copied().unwrap_or_default();
        let new = old.checked_sub(1).unwrap_or(1);
        let changed = with(light, &[(3, new)]);
        if !self.agreed(&format!(
            "\nPart 1, brightness. It writes the present light back, then brightness {new} in place of {old}, \
             then the old light again.\n  same:   {}\n  change: {}",
            shown(light),
            shown(&changed)
        )) {
            return Ok(());
        }
        self.put("Same light", light)?;
        self.put("Brightness changed", &changed)?;
        self.see("Did the light change a little? (yes/no)");
        self.put("Old light", light)
    }

    fn colour(&mut self, light: &[u8]) -> Result<(), Stop> {
        // Red and still, as bright as it is.
        let red = |kind| with(light, &[(1, 1), (4, kind), (5, 0xFF), (6, 0), (7, 0)]);
        let (eight, seven) = (red(8), red(7));
        if !self.agreed(&format!(
            "\nPart 2, colour. One of these two should be plain red, the other all colours. Then the old light \
             comes back.\n  first:  {}\n  second: {}",
            shown(&eight),
            shown(&seven)
        )) {
            return Ok(());
        }
        self.put("Same light", light)?;
        self.put("Light byte 8", &eight)?;
        self.see("With 8: is it red, or many colours? (red/many/dark)");
        self.put("Light byte 7", &seven)?;
        self.see("With 7: is it red, or many colours? (red/many/dark)");
        self.put("Old light", light)
    }

    fn sleep(&mut self, sleep: &[u8]) -> Result<(), Stop> {
        // The lights-off time by the receiver: 2 minutes, or 3 when it is 2 already.
        let two = sleep.get(10..12) == Some(&[120, 0]);
        let new: u8 = if two { 180 } else { 120 };
        let changed = with(sleep, &[(10, new), (11, 0)]);
        if !self.agreed(&format!(
            "\nPart 3, sleep timers. It writes the present ones back, then {new} seconds until the lights go off \
             by the receiver, then the old ones again.\n  same:   {}\n  change: {}",
            shown(sleep),
            shown(&changed)
        )) {
            return Ok(());
        }
        self.put("Same timers", sleep)?;
        self.put("Timer changed", &changed)?;
        self.put("Old timers", sleep)
    }
}

/// Opens the one keyboard with these ids.
fn open(bus: &dyn InputBus) -> Result<Box<dyn InputLink>, Stop> {
    let all = bus.interfaces().map_err(|e| e.to_string())?;
    let mut ours = all.iter().filter(|i| i.ids == IDS);
    match (ours.next(), ours.next()) {
        (Some(one), None) => bus.open(one).map_err(|e| e.to_string()),
        (None, _) => Err("no keyboard with USB id 38EE:0040 is on its cable".to_owned()),
        (Some(_), Some(_)) => {
            Err("more than one such keyboard: leave only one plugged in".to_owned())
        }
    }
}

/// Writes `text` to a file that must not exist yet.
fn keep(path: &Path, text: &str) -> Result<(), Stop> {
    let mut options = std::fs::OpenOptions::new();
    let file = options.write(true).create_new(true).open(path);
    file.and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The whole trial. The settings go to [`FILE`] in `folder`; what was learned is returned.
fn trial(
    bus: &dyn InputBus,
    desk: &mut dyn Desk,
    folder: &Path,
) -> (Vec<String>, Result<(), Stop>) {
    let link = match open(bus) {
        Ok(link) => link,
        Err(stop) => return (Vec::new(), Err(stop)),
    };
    let mut trial = Trial {
        link,
        desk,
        log: Vec::new(),
    };
    let done = parts(&mut trial, bus, folder);
    (trial.log, done)
}

fn parts(trial: &mut Trial<'_>, bus: &dyn InputBus, folder: &Path) -> Result<(), Stop> {
    trial.desk.say(
        "This trial changes the light, the sleep timers and two keys of this keyboard for a moment and puts them \
         back. Each part is asked for.\n\
         Close the maker's app and every page of it first. Leave the cable in until the end.\n\
         First it only reads, and saves what it read.",
    );
    if trial.desk.ask("Type yes to read:") != "yes" {
        return Err("nothing was sent".to_owned());
    }
    let (id, firmware) = trial.identify()?;
    let mut saved = format!("model {id}\n");
    let (mut light, mut sleep) = (Vec::new(), Vec::new());
    for command in SAVED {
        let answer = trial.read(command)?;
        let _ = writeln!(saved, "{}", hex(&answer));
        trial.note(format!("Read {}", hex(&answer)));
        match command {
            LIGHT => light = answer,
            SLEEP => sleep = answer,
            _ => {}
        }
    }
    let path = folder.join(FILE);
    keep(&path, &saved)?;
    trial.desk.say(&format!("Saved to {}", path.display()));
    // What could not be put back is not changed.
    let can = |answer: &[u8]| {
        write_of(answer).is_some_and(|bytes| Frame::new(Family::RongYuan, bytes).is_ok())
    };
    if can(&light) {
        trial.brightness(&light)?;
        trial.colour(&light)?;
    } else {
        let why = "The light is off or has an effect that is not written back: no parts 1 and 2.";
        trial.note(why.to_owned());
    }
    if can(&sleep) {
        trial.sleep(&sleep)?;
    } else {
        trial.note("The timers are out of range: no part 3.".to_owned());
    }
    if id == keys::MODEL {
        trial.keys(bus, firmware, folder)
    } else {
        trial.note("Part 4, keys, is only for model 4211: left out.".to_owned());
        Ok(())
    }
}

/// Puts the settings, or the keys, of a saved file back.
fn restore(bus: &dyn InputBus, desk: &mut dyn Desk, saved: &str) -> Result<(), Stop> {
    let parse = |line: &str| -> Option<Vec<u8>> {
        let bytes = line.split_whitespace().map(|b| u8::from_str_radix(b, 16));
        let mut bytes: Vec<u8> = bytes.collect::<Result<_, _>>().ok()?;
        (bytes.len() <= REPORT).then(|| bytes.resize(REPORT, 0))?;
        Some(bytes)
    };
    let mut lines = saved.lines();
    let model: u32 = lines
        .next()
        .and_then(|line| line.strip_prefix("model ")?.parse().ok())
        .ok_or("this is not a file of the trial")?;
    let saved_keys = keys::Keys::from_text(saved);
    let of_keys = saved.lines().any(|line| line.starts_with("keys "));
    if of_keys && saved_keys.is_none() {
        return Err("the file of the keys is not whole".to_owned());
    }
    let mut trial = Trial {
        link: open(bus)?,
        desk,
        log: Vec::new(),
    };
    let (id, firmware) = trial.identify()?;
    if id != model {
        return Err("the file is of another model".to_owned());
    }
    if let Some(saved) = saved_keys {
        return trial.restore_keys(firmware, &saved);
    }
    for answer in lines.filter_map(parse) {
        if matches!(answer.first(), Some(&(LIGHT | SLEEP)))
            && trial.agreed(&format!("\nPut this back?\n  {}", shown(&answer)))
        {
            trial.put("Saved setting", &answer)?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let bus = match system_input() {
        Ok(bus) => bus,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let done = match args[..] {
        [] => {
            let (log, done) = trial(&*bus, &mut Terminal, Path::new("."));
            println!("\n--- Report ---\n{}", log.join("\n"));
            done
        }
        ["restore", file] => std::fs::read_to_string(file)
            .map_err(|e| format!("{file}: {e}"))
            .and_then(|saved| restore(&*bus, &mut Terminal, &saved)),
        _ => Err("usage: rongyuan_trial [restore FILE]".to_owned()),
    };
    match done {
        Ok(()) => {
            println!("Done.");
            ExitCode::SUCCESS
        }
        Err(stop) => {
            println!(
                "Stopped: {stop}\nNothing more was sent. If the light or a timer is not as before, run this \
                 again with: restore {FILE}\nFor a key: restore {}",
                keys::FILE
            );
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use dc_transport::input::{HidError, Interface};

    use super::*;

    /// A keyboard made up here (synthetic).
    #[derive(Clone)]
    struct Fake(Arc<Mutex<State>>);

    struct State {
        id: u32,
        kept: Vec<Vec<u8>>,
        last: Vec<u8>,
        writes: Vec<Vec<u8>>,
        /// How many writes it takes as asked; the ones after them go wrong.
        good: usize,
        keys: Vec<u8>,
        depths: Vec<u8>,
    }

    impl State {
        /// The answer to a question about keys, and what a write of one does.
        fn page(&self) -> Option<Vec<u8>> {
            let part = |table: &[u8], page: u8| {
                let from = usize::from(page).checked_mul(REPORT).unwrap();
                table.iter().skip(from).take(REPORT).copied().collect()
            };
            match self.last[..5] {
                [0x84, 0xEE, ..] => Some(full(&[0x84, 1])),
                [0x8A, 1, 0xFF, page, 0] => Some(part(&self.keys, page)),
                [0xE5, 7, 1, _, 0] => Some(full(&[])),
                [0xE5, 0, 1, page, 0] => Some(part(&self.depths, page)),
                _ => None,
            }
        }

        fn write_key(&mut self, bytes: &[u8]) -> bool {
            let off = u8::from(self.writes.len() > self.good);
            let (table, place, size) = match bytes[0] {
                0x0A => (&mut self.keys, bytes[2], 4_usize),
                0x65 => (&mut self.depths, bytes[3], 2),
                _ => return false,
            };
            let from = usize::from(place).checked_mul(size).unwrap();
            for (to, value) in table.iter_mut().skip(from).take(size).zip(&bytes[8..]) {
                *to = *value ^ off;
            }
            true
        }
    }

    fn full(start: &[u8]) -> Vec<u8> {
        let mut bytes = start.to_vec();
        bytes.resize(REPORT, 0);
        bytes
    }

    impl Fake {
        fn new(id: u32) -> Self {
            let sleep = [SLEEP, 5, 6, 0, 0, 0, 0, 0, 120, 0, 120, 0, 0x90, 6, 0x90, 6];
            let kept = vec![
                full(&[0x84, 1]),
                full(&[LIGHT, 4, 1, 3, 0x27, 9, 8, 7]),
                full(&[OPTIONS, 1]),
                full(&sleep),
            ];
            Self(Arc::new(Mutex::new(State {
                id,
                kept,
                last: Vec::new(),
                writes: Vec::new(),
                good: usize::MAX,
                keys: (0..=127)
                    .flat_map(|place| {
                        // Caps Lock, Delete, and anything that differs from its neighbour.
                        let usage = match place {
                            3 => 0x39,
                            78 => 0x4C,
                            other => other,
                        };
                        [0, 0, usage, 0]
                    })
                    .collect(),
                depths: [0x90, 1].repeat(128),
            })))
        }

        fn writes(&self) -> Vec<Vec<u8>> {
            self.0.lock().unwrap().writes.clone()
        }

        fn settings(&self) -> Vec<(u8, Vec<u8>)> {
            let state = self.0.lock().unwrap();
            let mut all: Vec<_> = state
                .kept
                .iter()
                .map(|k| (k[0], value(k).to_vec()))
                .collect();
            all.push((0x8A, state.keys.clone()));
            all.push((0xE5, state.depths.clone()));
            all.sort();
            all
        }
    }

    impl InputBus for Fake {
        fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
            Ok(vec![Interface {
                model: dc_protocol::input::find(IDS.0, IDS.1).unwrap(),
                ids: IDS,
                name: None,
                identity: b"a port".to_vec(),
                node: String::new(),
                layout: None,
            }])
        }

        fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
            Ok(Box::new(self.clone()))
        }
    }

    impl InputLink for Fake {
        fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
            let mut state = self.0.lock().unwrap();
            let bytes = frame.bytes().to_vec();
            if bytes[0] & 0x80 != 0 {
                state.last = bytes;
                return Ok(());
            }
            state.writes.push(bytes.clone());
            if state.write_key(&bytes) {
                return Ok(());
            }
            let mut answer = bytes;
            answer[0] |= 0x80;
            if state.writes.len() > state.good {
                answer[3] ^= 1;
                answer[10] ^= 1;
            }
            state.kept.retain(|k| k[0] != answer[0]);
            state.kept.push(answer);
            Ok(())
        }

        fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
            let state = self.0.lock().unwrap();
            if state.last[0] == INFO {
                let mut info = vec![INFO];
                info.extend(state.id.to_le_bytes());
                info.extend([0, 0, 1, 5]);
                return Ok(full(&info));
            }
            if let Some(page) = state.page() {
                return Ok(page);
            }
            let kept = state.kept.iter().find(|k| k[0] == state.last[0]);
            Ok(kept.unwrap_or(&state.last).clone())
        }
    }

    /// Says yes this many times, then no.
    struct Person(usize);

    impl Desk for Person {
        fn say(&mut self, _: &str) {}

        fn ask(&mut self, question: &str) -> String {
            if question.starts_with("Unplug") {
                return "done".to_owned();
            }
            let yes = self.0 > 0;
            self.0 = self.0.saturating_sub(1);
            if yes { "yes" } else { "no" }.to_owned()
        }

        fn rest(&mut self, _: Duration) {}
    }

    fn run(fake: &Fake, yes: usize) -> (Vec<String>, Result<(), Stop>, String) {
        let folder = tempfile::tempdir().unwrap();
        let (log, done) = trial(fake, &mut Person(yes), folder.path());
        let saved = std::fs::read_to_string(folder.path().join(FILE));
        (log, done, saved.unwrap_or_default())
    }

    #[test]
    fn it_writes_the_same_first_and_leaves_everything_as_it_was() {
        for id in MODELS {
            let fake = Fake::new(id);
            let before = fake.settings();
            let (log, done, saved) = run(&fake, 100);
            assert_eq!(done, Ok(()));
            assert_eq!(fake.settings(), before);
            let writes = fake.writes();
            let commands: Vec<u8> = writes.iter().map(|w| w[0]).collect();
            assert_eq!(commands[..10], [7, 7, 7, 7, 7, 7, 7, 0x11, 0x11, 0x11]);
            let of_keys: &[u8] = if id == 4211 {
                &[0x0A, 0x0A, 0x0A, 0x65, 0x65, 0x65]
            } else {
                &[]
            };
            assert_eq!(commands[10..], *of_keys);
            for (same, old) in [(0, 2), (3, 6), (7, 9)] {
                assert_eq!(writes[same], writes[old]);
            }
            assert_eq!(writes[1][1..8], [4, 1, 2, 0x27, 9, 8, 7]);
            // The two bytes no source knows stay.
            assert_eq!(writes[8][1..7], [5, 6, 0, 0, 0, 0]);
            assert_eq!(writes[8][8..16], [120, 0, 180, 0, 0x90, 6, 0x90, 6]);
            assert!(saved.starts_with(&format!("model {id}\n84 01\n")));
            assert!(!format!("{log:?}{saved}").contains("a port"));
        }
    }

    #[test]
    fn nothing_is_written_without_a_yes_or_on_another_model() {
        let fake = Fake::new(4211);
        assert!(run(&fake, 0).1.is_err());
        assert_eq!(run(&fake, 1).1, Ok(()));
        assert_eq!(fake.writes().len(), 0);
        for id in [4208, 2307, 1967, 0] {
            let fake = Fake::new(id);
            assert!(run(&fake, 100).1.is_err());
            assert_eq!(fake.writes().len(), 0);
        }
    }

    #[test]
    fn it_stops_at_the_first_surprise_and_the_file_puts_things_back() {
        for good in 0..10_usize {
            let fake = Fake::new(4212);
            let before = fake.settings();
            fake.0.lock().unwrap().good = good;
            let (_, done, saved) = run(&fake, 100);
            assert!(done.is_err());
            assert_eq!(fake.writes().len(), good.saturating_add(1));
            fake.0.lock().unwrap().good = usize::MAX;
            assert_eq!(restore(&fake, &mut Person(100), &saved), Ok(()));
            assert_eq!(fake.settings(), before);
        }
    }

    #[test]
    fn a_light_that_could_not_be_put_back_is_not_touched() {
        let fake = Fake::new(4211);
        fake.0.lock().unwrap().kept[1][1] = 21;
        assert_eq!(run(&fake, 100).1, Ok(()));
        assert!(fake.writes().iter().all(|w| w[0] != 0x07));
    }

    #[test]
    fn saved_settings_are_not_written_over_and_only_go_to_their_model() {
        let fake = Fake::new(4211);
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(FILE), "mine").unwrap();
        assert!(trial(&fake, &mut Person(100), folder.path()).1.is_err());
        let other = "model 4212\n87 01 01 01 08\n";
        assert!(restore(&fake, &mut Person(100), other).is_err());
        assert!(restore(&fake, &mut Person(100), "mine").is_err());
        assert_eq!(fake.writes().len(), 0);
    }

    /// The trial with only part 4 agreed to, and the file it saved.
    fn run_keys(fake: &Fake) -> (Result<(), Stop>, String) {
        struct OnlyKeys;
        impl Desk for OnlyKeys {
            fn say(&mut self, text: &str) {
                PART.with(|p| {
                    if text.starts_with("\nPart") {
                        p.set(text.starts_with("\nPart 4"));
                    }
                });
            }
            fn ask(&mut self, question: &str) -> String {
                let done = question.starts_with("Unplug");
                let yes = question == "Type yes to read:" || PART.with(std::cell::Cell::get);
                if done {
                    "done"
                } else if yes {
                    "yes"
                } else {
                    "no"
                }
                .to_owned()
            }
            fn rest(&mut self, _: Duration) {}
        }
        thread_local!(static PART: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
        let folder = tempfile::tempdir().unwrap();
        let done = trial(fake, &mut OnlyKeys, folder.path()).1;
        let saved = std::fs::read_to_string(folder.path().join(keys::FILE));
        (done, saved.unwrap_or_default())
    }

    #[test]
    fn the_keys_get_their_own_bytes_first_and_are_put_back() {
        let fake = Fake::new(4211);
        let before = fake.settings();
        let (done, saved) = run_keys(&fake);
        assert_eq!(done, Ok(()));
        assert_eq!(fake.settings(), before);
        assert!(keys::Keys::from_text(&saved).is_some());
        let sent: Vec<_> = fake.writes().iter().map(|w| w[..12].to_vec()).collect();
        // derived-doc: docs/research/input/remapping.md, "The smallest trial", for profile 1.
        let expected = [
            [0x0A, 1, 3, 0, 0, 1, 0, 0xF0, 0, 0, 0x39, 0],
            [0x0A, 1, 78, 0, 0, 1, 0, 0xA5, 0, 0, 0x73, 0],
            [0x0A, 1, 78, 0, 0, 1, 0, 0xA5, 0, 0, 0x4C, 0],
            [0x65, 0, 0, 78, 1, 0, 0, 0x4B, 0x90, 1, 0, 0],
            [0x65, 0, 0, 78, 1, 0, 0, 0x4B, 0x2C, 1, 0, 0],
            [0x65, 0, 0, 78, 1, 0, 0, 0x4B, 0x90, 1, 0, 0],
        ];
        assert_eq!(sent, expected);
    }

    #[test]
    fn a_key_that_goes_wrong_is_put_back_once_and_nothing_follows() {
        for good in 0..6_usize {
            let fake = Fake::new(4211);
            let before = fake.settings();
            fake.0.lock().unwrap().good = good;
            let (done, saved) = run_keys(&fake);
            assert!(done.unwrap_err().contains("NOT"));
            assert_eq!(fake.writes().len(), good.saturating_add(2));
            fake.0.lock().unwrap().good = usize::MAX;
            assert_eq!(restore(&fake, &mut Person(100), &saved), Ok(()));
            assert_eq!(fake.settings(), before);
        }
    }

    #[test]
    fn keys_that_could_not_be_put_back_are_only_read() {
        // Delete types something else already.
        let fake = Fake::new(4211);
        fake.0.lock().unwrap().keys[78 * 4 + 2] = 4;
        let (done, saved) = run_keys(&fake);
        assert_eq!(done, Ok(()));
        assert!(saved.starts_with("model 4211\n"));
        assert_eq!(fake.writes().len(), 0);
        // A file that lost a line, and one of a 4212.
        let (_, whole) = run_keys(&Fake::new(4211));
        let short: Vec<&str> = whole.lines().take(9).collect();
        for wrong in [short.join("\n"), whole.replace("4211", "4212")] {
            assert!(restore(&fake, &mut Person(100), &wrong).is_err());
        }
        assert_eq!(fake.writes().len(), 0);
    }
}
