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
fn programs(dir: &Path, on: &str, parec: &str) -> Programs {
    let pid = dir.join("pid");
    let moved = dir.join("moved");
    let pactl = format!(
        r#"case "$*" in
subscribe) while [ ! -e {moved} ]; do sleep 0.05; done; echo "Event 'change' on source-output #3"; exec sleep 100 ;;
get-default-sink) echo speakers ;;
"list short sources") printf '1\tspeakers.monitor\tx\n2\tmicrophone\tx\n' ;;
"list source-outputs") printf 'Source Output #3\n\tSource: %s\n\tProperties:\n\t\tapplication.process.id = "%s"\n' "{on}" "$(cat {pid})" ;;
esac"#,
        pid = pid.display(),
        moved = moved.display()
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
    let recording = started(programs(dir.path(), "1", "exec yes"));
    assert!(wait_for(&recording, |h| h.is_ok_and(|level| level > 0)));
}

#[test]
fn a_stream_that_is_on_a_microphone_is_never_listened_to() {
    let dir = tempfile::tempdir().unwrap();
    let recording = started(programs(dir.path(), "2", "exec yes"));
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
    let recording = started(programs(dir.path(), "1", &parec));
    assert!(wait_for(&recording, |h| h == Err(Quiet::NotRunning)));
    assert!(wait_for(&recording, |h| h.is_ok()));
}

#[test]
fn a_stream_moved_to_a_microphone_is_not_measured_any_more() {
    let dir = tempfile::tempdir().unwrap();
    let moved = dir.path().join("moved");
    // Silence from the monitor; loud once it is on the microphone.
    let parec = format!(
        "while [ ! -e {moved} ]; do head -c {PART} /dev/zero; sleep 0.1; done\nsleep 0.3\nexec yes",
        moved = moved.display()
    );
    let on = dir.path().join("on");
    std::fs::write(&on, "1").unwrap();
    let on_text = format!("$(cat {})", on.display());
    let recording = started(programs(dir.path(), &on_text, &parec));
    assert!(wait_for(&recording, |h| h == Ok(0)));
    std::fs::write(&on, "2").unwrap();
    std::fs::write(&moved, "").unwrap();
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        assert!(!recording.heard().is_ok_and(|level| level > 0));
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn dropped_within(recording: Recording, limit: Duration) -> bool {
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        drop(recording);
        let _ = done.send(());
    });
    ended.recv_timeout(limit).is_ok()
}

#[test]
fn stopping_while_it_begins_does_not_wait_for_the_programs() {
    let dir = tempfile::tempdir().unwrap();
    let mut slow = programs(dir.path(), "1", "exec yes");
    slow.pactl = script(dir.path(), "slow-pactl", "exec sleep 20");
    let recording = started(slow);
    std::thread::sleep(Duration::from_millis(100));
    assert!(dropped_within(recording, Duration::from_millis(500)));
}

#[test]
fn while_nothing_changes_pactl_is_hardly_run() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("asked");
    let mut counted = programs(
        dir.path(),
        "1",
        "while true; do head -c 1600 /dev/zero; sleep 0.1; done",
    );
    let inner = counted.pactl.clone();
    counted.pactl = script(
        dir.path(),
        "counting-pactl",
        &format!(
            "echo \"$*\" >> {}\nexec {} \"$@\"",
            log.display(),
            inner.display()
        ),
    );
    let recording = started(counted);
    assert!(wait_for(&recording, |h| h == Ok(0)));
    let lines = || std::fs::read_to_string(&log).unwrap().lines().count();
    let before = lines();
    std::thread::sleep(Duration::from_secs(2));
    assert!(lines() - before <= 1, "{} runs in 2 s", lines() - before);
}
