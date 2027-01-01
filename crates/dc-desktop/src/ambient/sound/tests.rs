//! Made-up `pactl` and `parec`, as shell scripts. The lists are in the form of PulseAudio's `pactl` (made up here).

#![expect(clippy::arithmetic_side_effects, reason = "the deadlines of a test")]

use std::os::unix::fs::PermissionsExt as _;
use std::time::Instant;

use super::*;

#[test]
fn silence_is_zero_and_loud_is_a_hundred() {
    assert_eq!(level_of(&[0; PART]), 0);
    let all = |value: i16| -> Vec<u8> {
        std::iter::repeat_n(value.to_le_bytes(), 100)
            .flatten()
            .collect()
    };
    assert_eq!(level_of(&all(8000)), 100);
    assert_eq!(level_of(&all(i16::MIN)), 100);
    assert_eq!(level_of(&all(80)), 10);
}

#[test]
fn the_stream_of_our_program_is_found_by_its_number() {
    let list = "Source Output #7\n\tSource: 2\n\tProperties:\n\t\tapplication.process.id = \"11\"\n\
                Source Output #8\n\tSource: 5\n\tProperties:\n\t\tapplication.process.id = \"12\"\n";
    assert_eq!(source_of(list, 12), Some("5"));
    assert_eq!(source_of(list, 11), Some("2"));
    assert_eq!(source_of(list, 1), None);
}

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// A `pactl` on whose list the stream of `parec` is on the source `on`: 1 the monitor, 2 a microphone.
fn programs(dir: &Path, on: u8, parec: &str) -> Programs {
    let pid = dir.join("pid");
    let pactl = format!(
        r#"case "$*" in
get-default-sink) echo speakers ;;
"list short sources") printf '1\tspeakers.monitor\tx\n2\tmicrophone\tx\n' ;;
"list source-outputs") printf 'Source Output #3\n\tSource: {on}\n\tProperties:\n\t\tapplication.process.id = "%s"\n' "$(cat {pid})" ;;
esac"#,
        pid = pid.display()
    );
    let parec = format!("echo $$ > {}\n{parec}", pid.display());
    Programs {
        pactl: script(dir, "pactl", &pactl),
        parec: script(dir, "parec", &parec),
        again: Duration::from_millis(100),
    }
}

fn wait_for(recording: &Recording, wanted: impl Fn(Result<u8, Quiet>) -> bool) -> bool {
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        if wanted(recording.heard()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

fn started(programs: Programs) -> Recording {
    Recording::start_with(programs, Arc::new(|| {})).unwrap()
}

#[test]
fn the_monitor_is_heard() {
    let dir = tempfile::tempdir().unwrap();
    let recording = started(programs(dir.path(), 1, "exec yes"));
    assert!(wait_for(&recording, |h| h.is_ok_and(|level| level > 0)));
}

#[test]
fn a_stream_that_is_on_a_microphone_is_never_listened_to() {
    let dir = tempfile::tempdir().unwrap();
    let recording = started(programs(dir.path(), 2, "exec yes"));
    assert!(wait_for(&recording, |h| h == Err(Quiet::NoMonitor)));
    let until = Instant::now() + Duration::from_millis(600);
    while Instant::now() < until {
        assert!(recording.heard().is_err());
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_parec_that_cannot_connect_is_tried_again() {
    let dir = tempfile::tempdir().unwrap();
    let once = dir.path().join("once");
    // It fails the first time.
    let parec = format!(
        "if [ -e {once} ]; then exec yes; fi\n: > {once}\nsleep 0.3\nexit 1",
        once = once.display()
    );
    let recording = started(programs(dir.path(), 1, &parec));
    assert!(wait_for(&recording, |h| h == Err(Quiet::NotRunning)));
    assert!(wait_for(&recording, |h| h.is_ok()));
}
