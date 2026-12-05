use super::*;

fn token(n: u64) -> PlayerToken {
    PlayerToken::from_number(n)
}

fn seen(observations: &[Observation]) -> Observations {
    Observations {
        seen: observations.to_vec(),
        lost: false,
    }
}

use Observation::{Gone, Status};
use PlayStatus::{Other, Paused, Playing, Stopped};

#[test]
fn the_echo_of_our_own_pause_is_not_a_touch() {
    let mut touched = Touched::default();
    touched.paused(&[token(1)]);
    assert_eq!(touched.observe(&seen(&[Status(token(1), Paused)])), []);
    assert!(touched.watching());
}

#[test]
fn played_then_paused_again_is_touched_and_not_resumed() {
    let mut touched = Touched::default();
    touched.paused(&[token(1)]);
    // Both reports come in one look: the player ends paused, as we left it, but someone played it
    // in between, so it is not ours to resume.
    let used = touched.observe(&seen(&[
        Status(token(1), Playing),
        Status(token(1), Paused),
    ]));
    assert_eq!(used, [token(1)]);
    assert!(!touched.watching());
}

#[test]
fn stopped_changed_or_gone_is_touched() {
    for report in [
        Status(token(1), Stopped),
        Status(token(1), Other),
        Gone(token(1)),
    ] {
        let mut touched = Touched::default();
        touched.paused(&[token(1)]);
        assert_eq!(touched.observe(&seen(&[report])), [token(1)], "{report:?}");
    }
}

#[test]
fn a_player_we_did_not_pause_is_nobody_s_business() {
    let mut touched = Touched::default();
    touched.paused(&[token(1)]);
    assert_eq!(touched.observe(&seen(&[Status(token(2), Playing)])), []);
    assert!(touched.watching());
}

#[test]
fn a_player_is_reported_touched_once() {
    let mut touched = Touched::default();
    touched.paused(&[token(1), token(2)]);
    let used = touched.observe(&seen(&[
        Status(token(2), Playing),
        Status(token(2), Stopped),
        Gone(token(2)),
    ]));
    assert_eq!(used, [token(2)]);
    assert_eq!(touched.observe(&seen(&[Gone(token(2))])), []);
    assert!(touched.watching(), "token 1 is still watched");
}

#[test]
fn lost_reports_count_every_watched_player_as_touched() {
    let mut touched = Touched::default();
    touched.paused(&[token(3), token(1)]);
    let lost = Observations {
        seen: Vec::new(),
        lost: true,
    };
    assert_eq!(touched.observe(&lost), [token(1), token(3)]);
    assert!(!touched.watching());
}

#[test]
fn a_forgotten_player_is_no_longer_watched() {
    let mut touched = Touched::default();
    touched.paused(&[token(1)]);
    touched.forget(&[token(1)]);
    assert!(!touched.watching());
    assert_eq!(touched.observe(&seen(&[Status(token(1), Playing)])), []);
}

#[cfg(any(target_os = "linux", windows))]
#[test]
fn read_back_waits_for_the_player_to_stop_playing() {
    let mut answers = vec![Some(Paused), Some(Playing), Some(Playing)];
    let status = read_back(5, std::time::Duration::ZERO, || answers.pop().flatten());
    assert_eq!(status, Some(Paused));
    // A player that keeps playing is read `tries` times, then left playing.
    let mut reads = 0;
    let status = read_back(3, std::time::Duration::ZERO, || {
        reads += 1;
        Some(Playing)
    });
    assert_eq!((status, reads), (Some(Playing), 3));
    // One that cannot be read is not paused.
    assert_eq!(read_back(2, std::time::Duration::ZERO, || None), None);
}
