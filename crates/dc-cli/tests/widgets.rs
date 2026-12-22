//! `dcx waybar` end to end: samples of `dcx batteries --watch --json` go in on stdin.
//!
//! The samples are under `tests/fixtures/batteries` (provenance there). Expected values are what
//! the widgets are specified to show (our rules A1 and A2; the 30% and 15% marks are the ones of
//! `design/mock/NOTES.md`), written here by hand.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::io::Write as _;
use std::process::{Command, Stdio};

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
    let v = waybar("producer");
    assert_eq!(v["text"], "Desk Keyboard low +6");
    assert_eq!(
        v["tooltip"],
        "Studio Buds: left 80%, right 75%, case —\n\
         Desk Mouse: 62%\n\
         Desk Keyboard: low\n\
         Sofa Controller: 35% charging\n\
         Drawing Pen: —\n\
         Travel Mouse: 48% (last known)\n\
         Game Headset: 90%"
    );
}
