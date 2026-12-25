//! `dcx waybar` end to end: samples of `dcx batteries --watch --passive --json` go in on stdin.
//!
//! The samples are under `tests/fixtures/batteries` (provenance there). Expected values are what
//! the widgets are specified to show (our rules A1 and A2; the 30% and 15% marks are the ones of
//! `design/mock/NOTES.md`), written here by hand.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::io::Write as _;
#[cfg(all(unix, feature = "replay"))]
use std::io::{BufRead as _, BufReader};
use std::process::{Command, Stdio};
#[cfg(all(unix, feature = "replay"))]
use std::time::{Duration, Instant};

use serde_json::Value;

fn sample(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/batteries/{name}.jsonl",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).unwrap()
}

/// What `dcx <args>` prints for `input` on stdin.
fn run(args: &[&str], input: &str) -> Vec<String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{:?}", out.status);
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The line for one sample. The line after it (the source ended) is checked on its own.
fn waybar(name: &str) -> Value {
    serde_json::from_str(&run(&["waybar"], &sample(name))[0]).unwrap()
}

fn classes(v: &Value) -> Vec<&str> {
    v["class"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect()
}

#[test]
fn the_bar_shows_the_lowest_device_and_the_tooltip_all_of_them() {
    let v = waybar("mixed");
    // The mouse says only "low" (counted as under 30%), less than the buds' 72%.
    assert_eq!(v["text"], "Desk Mouse low +2");
    assert_eq!(classes(&v), ["low"]);
    // A level word is never turned into a number (rule A1).
    assert!(v.get("percentage").is_none(), "{v}");
    assert_eq!(
        v["tooltip"],
        "Studio Buds: left 80%, right 72%, case 45% charging · Noise cancelling\n\
         Desk Mouse: low\n\
         Old Keyboard: —"
    );
}

#[test]
fn a_name_cannot_add_markup_or_lines() {
    let v = waybar("markup");
    let text = v["text"].as_str().unwrap();
    assert!(text.starts_with("Pad &lt;b&gt;&amp;amp; &quot;"), "{text}");
    let tooltip = v["tooltip"].as_str().unwrap();
    assert!(
        !tooltip.contains('<') && !tooltip.contains('\n'),
        "{tooltip}"
    );
    assert_eq!(v["percentage"], 12);
    assert_eq!(classes(&v), ["critical"]);
}

#[test]
fn polybar_text_cannot_carry_a_format_tag() {
    let line = &run(&["waybar", "--plain"], &sample("markup"))[0];
    assert!(!line.contains("%{"), "{line}");
    assert!(line.ends_with("12%"), "{line}");
    let line = &run(&["waybar", "--plain"], &sample("charging"))[0];
    assert_eq!(line, "Studio Cans 55% ⚡ · Noise control off");
}

#[test]
fn stale_values_are_never_current() {
    let v = waybar("stale");
    assert_eq!(v["text"], "Studio Buds —");
    assert!(v.get("percentage").is_none(), "{v}");
    assert_eq!(classes(&v), ["stale"]);
    assert_eq!(
        v["tooltip"],
        "Studio Buds: left 80% (last known), right 72% (last known), case —"
    );
}

#[test]
fn unknown_is_a_dash_never_zero() {
    let v = waybar("unknown");
    assert_eq!(v["text"], "Old Keyboard —");
    assert!(v.get("percentage").is_none(), "{v}");
    assert!(!v.to_string().contains("0%"), "{v}");
    assert_eq!(classes(&v), ["unknown"]);
}

#[test]
fn coarse_levels_stay_words() {
    let v = waybar("coarse");
    assert_eq!(v["text"], "Desk Mouse low +1");
    assert_eq!(v["tooltip"], "Desk Mouse: low\nCouch Pad: full");
}

#[test]
fn critical_and_charging_are_classes() {
    assert_eq!(classes(&waybar("critical")), ["critical"]);
    assert_eq!(waybar("critical")["percentage"], 9);
    assert_eq!(classes(&waybar("charging")), ["charging"]);
}

#[test]
fn many_devices_are_cut_off_with_a_count() {
    let v = waybar("many");
    assert_eq!(v["text"], "Device number 00 wi… 40% +14");
    let tooltip = v["tooltip"].as_str().unwrap();
    assert_eq!(tooltip.lines().count(), 13);
    assert_eq!(tooltip.lines().last(), Some("and 3 more"));
}

#[test]
fn no_devices_hides_the_module() {
    let v = waybar("none");
    assert_eq!(v["text"], "");
    assert_eq!(classes(&v), ["empty"]);
}

#[test]
fn when_the_source_ends_no_old_value_stays() {
    let lines = run(&["waybar"], &sample("mixed"));
    assert_eq!(lines.len(), 2);
    let last: Value = serde_json::from_str(&lines[1]).unwrap();
    assert_eq!(last["text"], "batteries —");
    assert_eq!(classes(&last), ["unavailable"]);
    // Nothing at all from the source (dcx failed, or could not start) says the same.
    assert_eq!(run(&["waybar"], ""), [lines[1].clone()]);
}

#[test]
fn a_line_that_cannot_be_read_is_not_an_old_value() {
    let input = format!(
        "{}{{\"format\":2,\"devices\":[]}}\nnot json\n",
        sample("mixed")
    );
    let lines = run(&["waybar"], &input);
    let second: Value = serde_json::from_str(&lines[1]).unwrap();
    assert_eq!(classes(&second), ["unavailable"]);
    assert_eq!(
        lines.len(),
        2,
        "the same line is not printed twice: {lines:?}"
    );
}

#[test]
fn an_unchanged_view_is_printed_once() {
    let one = sample("charging");
    let lines = run(&["waybar"], &format!("{one}{one}"));
    assert_eq!(lines.len(), 2, "{lines:?}");
}

// The producer's own sample: the keyboard says only "low", the travel mouse is gone.
#[test]
fn the_producers_sample_is_read() {
    let path = format!(
        "{}/../dc-api/tests/fixtures/batteries_sample.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let sample: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let v: Value = serde_json::from_str(&run(&["waybar"], &format!("{sample}\n"))[0]).unwrap();
    assert_eq!(v["text"], "Desk Keyboard low +6");
    assert_eq!(
        v["tooltip"],
        "Studio Buds: left 80%, right 75%, case — · Noise cancelling\n\
         Desk Mouse: 62%\n\
         Desk Keyboard: low\n\
         Sofa Controller: 35% charging\n\
         Drawing Pen: —\n\
         Travel Mouse: 48% (last known)\n\
         Game Headset: 90%"
    );
}

// docs/json.md, "--passive": without the app, what only it can read is `app-not-running`, which is
// no fault, and the system's own figure is the part `single`.
#[test]
fn without_the_app_the_systems_figure_is_shown_and_nothing_else() {
    let v = waybar("passive");
    assert_eq!(v["text"], "Studio Buds 60% +1");
    assert_eq!(v["percentage"], 60);
    assert_eq!(classes(&v), Vec::<&str>::new());
    assert_eq!(v["tooltip"], "Studio Buds: 60%\nStudio Cans: —");
}

// docs/json.md: `lost` means it is not known whether the device is there.
#[test]
fn a_lost_device_is_never_current() {
    let v = waybar("lost");
    assert_eq!(v["text"], "Desk Mouse —");
    assert_eq!(classes(&v), ["stale", "incomplete"]);
    assert!(v.get("percentage").is_none(), "{v}");
    assert_eq!(
        v["tooltip"],
        "Desk Mouse: 10% (last known)\nThe system&apos;s battery service (UPower) did not answer, so \
         the batteries of other wireless devices are not current."
    );
}

const NO_SERVICE: &str = "The batteries of other wireless devices cannot be read: the system&apos;s \
                          battery service (UPower) is not installed or not running.";

// docs/json.md, "system": anything but `listed` means devices may be missing.
#[test]
fn an_incomplete_list_says_so() {
    let v = waybar("no-service");
    assert_eq!(v["text"], waybar("charging")["text"]);
    assert_eq!(classes(&v), ["charging", "incomplete"]);
    let tooltip = v["tooltip"].as_str().unwrap();
    assert_eq!(tooltip.lines().last(), Some(NO_SERVICE), "{tooltip}");
    // A state of a later version, with no message.
    let later = sample("charging").replace("\"listed\"", "\"half-listed\"");
    let v: Value = serde_json::from_str(&run(&["waybar"], &later)[0]).unwrap();
    assert_eq!(classes(&v), ["charging", "incomplete"]);
}

// Nothing listed because nothing could be read is not "no devices".
#[test]
fn an_empty_list_that_could_not_be_read_stays_in_sight() {
    let v = waybar("no-service-none");
    assert_eq!(v["text"], "batteries —");
    assert_eq!(v["tooltip"], NO_SERVICE);
    assert_eq!(classes(&v), ["incomplete"]);
}

#[test]
fn an_unknown_noise_word_is_left_out() {
    assert_eq!(waybar("odd-noise")["text"], "Studio Cans 55% ⚡");
}

// The command line a bar starts, in the shipped Waybar config and in the documented lines.
#[test]
fn every_documented_bar_command_is_passive() {
    for file in [
        "widgets/waybar/config.jsonc",
        "docs/widgets.md",
        "docs/command-line.md",
    ] {
        let text = std::fs::read_to_string(format!("{}/../../{file}", env!("CARGO_MANIFEST_DIR")))
            .unwrap();
        let lines: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("| dcx waybar"))
            .collect();
        assert!(!lines.is_empty(), "{file}");
        for line in lines {
            assert!(
                line.contains("dcx batteries --watch --passive --json |"),
                "{file}: {line}"
            );
        }
    }
}

// `dcx widget` ends its source by closing the source's input, so this holds however it ends.
#[cfg(all(unix, feature = "replay"))]
#[test]
fn a_source_ends_when_its_input_closes() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = format!(
        "{}/../dc-api/tests/fixtures/xm4_init_derived.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .args([
            "--replay",
            &fixture,
            "batteries",
            "--watch",
            "--passive",
            "--json",
        ])
        .env("DCX_END_WITH_INPUT", "1")
        .env("XDG_DATA_HOME", dir.path())
        .env("HOME", dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.as_mut().unwrap())
        .read_line(&mut first)
        .unwrap();
    assert!(first.contains("format"), "{first}");
    assert!(
        child.try_wait().unwrap().is_none(),
        "ended with its input open"
    );
    drop(child.stdin.take());
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(30) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("still running after its input closed");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
