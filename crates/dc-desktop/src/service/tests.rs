use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::codec::{Codec, HeadsetCodec, Link};
use crate::mic::{Headset, Keep, Quality};
use crate::player::{Observation, Observations, PlayStatus};
use crate::tray::{ActionId, TrayItem};

#[derive(Default)]
struct Log(Mutex<Vec<String>>);

impl Log {
    fn push(&self, s: impl Into<String>) {
        self.0.lock().unwrap().push(s.into());
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

struct FakeNotifier(Arc<Log>, Result<(), DesktopError>);

impl Notifier for FakeNotifier {
    fn probe(&self) -> Result<(), DesktopError> {
        self.1.clone()
    }
    fn notify(&self, notice: &Notice) -> Result<(), DesktopError> {
        self.0.push(format!("notify {}", notice.summary));
        self.1.clone()
    }
}

struct FakeLogin(Arc<Mutex<LoginState>>, bool);

impl LoginItem for FakeLogin {
    fn read(&self) -> Result<LoginState, DesktopError> {
        Ok(*self.0.lock().unwrap())
    }
    fn set(&self, on: bool) -> Result<(), DesktopError> {
        // `false`: the system takes the call and changes nothing.
        if self.1 {
            *self.0.lock().unwrap() = if on { LoginState::On } else { LoginState::Off };
        }
        Ok(())
    }
}

struct FakeTray {
    log: Arc<Log>,
    starts: Arc<AtomicUsize>,
    /// Starts that fail before one works.
    fail_first: usize,
    sink: Arc<Mutex<Option<EventSink>>>,
}

impl TrayBackend for FakeTray {
    fn start(&mut self, model: TrayModel, sink: EventSink) -> Result<(), DesktopError> {
        let n = self.starts.fetch_add(1, Ordering::SeqCst);
        if n < self.fail_first {
            return Err(DesktopError::NoService);
        }
        *self.sink.lock().unwrap() = Some(sink);
        self.log.push(format!("start {}", model.title));
        Ok(())
    }
    fn show(&mut self, model: TrayModel) {
        self.log.push(format!("show {}", model.title));
    }
    fn stop(&mut self) {
        self.log.push("stop");
    }
}

fn model(title: &str) -> TrayModel {
    TrayModel {
        title: title.to_owned(),
        items: vec![TrayItem::Action {
            label: "Quit".to_owned(),
            action: ActionId(1),
            enabled: true,
        }],
        icons: Vec::new(),
        ..TrayModel::default()
    }
}

/// Waits (at most 5 s) until `n` events came, and returns them.
fn events(desktop: &Desktop, n: usize) -> Vec<Event> {
    let until = Instant::now().checked_add(Duration::from_secs(5)).unwrap();
    let mut out = Vec::new();
    while out.len() < n && Instant::now() < until {
        out.extend(desktop.poll());
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(out.len(), n, "{out:?}");
    out
}

fn wake_counter() -> (Wake, Arc<AtomicUsize>) {
    let n = Arc::new(AtomicUsize::new(0));
    let m = Arc::clone(&n);
    (Arc::new(move || _ = m.fetch_add(1, Ordering::SeqCst)), n)
}

#[test]
fn with_no_backends_every_part_is_not_on_this_system() {
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(Backends::default, wake);
    let first = events(&desktop, 2);
    assert_eq!(
        first[0],
        Event::Notifier(Err(DesktopError::NotOnThisSystem))
    );
    assert_eq!(
        first[1],
        Event::Login {
            asked: None,
            change: Ok(()),
            read: Err(DesktopError::NotOnThisSystem)
        }
    );
    assert!(desktop.send(Command::ShowTray(model("a"))));
    assert!(desktop.send(Command::SetLogin(true)));
    assert!(desktop.send(Command::Notify(Notice {
        summary: "s".into(),
        body: "b".into()
    })));
    assert_eq!(
        events(&desktop, 3),
        [
            Event::Tray(TrayStatus::Failed(DesktopError::NotOnThisSystem)),
            Event::Login {
                asked: Some(true),
                change: Err(DesktopError::NotOnThisSystem),
                read: Err(DesktopError::NotOnThisSystem)
            },
            Event::Notified(Err(DesktopError::NotOnThisSystem)),
        ]
    );
}

#[test]
fn none_sends_nothing_and_hears_nothing() {
    let desktop = Desktop::none();
    assert!(!desktop.present());
    assert!(!desktop.send(Command::HideTray));
    assert_eq!(desktop.poll(), []);
}

#[test]
fn it_reports_the_service_and_login_at_start_and_notifies_on_request() {
    let log = Arc::new(Log::default());
    let state = Arc::new(Mutex::new(LoginState::Blocked));
    let backends = Backends {
        notifier: Some(Box::new(FakeNotifier(Arc::clone(&log), Ok(())))),
        login: Some(Box::new(FakeLogin(Arc::clone(&state), true))),
        tray: None,
        players: None,
        mics: None,
        shortcuts: None,
        outputs: None,
        codecs: None,
        soundfix: None,
    };
    let (wake, woken) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    let first = events(&desktop, 2);
    assert_eq!(first[0], Event::Notifier(Ok(())));
    assert_eq!(
        first[1],
        Event::Login {
            asked: None,
            change: Ok(()),
            read: Ok(LoginState::Blocked)
        }
    );
    desktop.send(Command::Notify(Notice {
        summary: "low".into(),
        body: "10% left".into(),
    }));
    assert_eq!(events(&desktop, 1), [Event::Notified(Ok(()))]);
    assert_eq!(log.take(), ["notify low"]);
    assert!(woken.load(Ordering::SeqCst) >= 3);
}

#[test]
fn a_login_change_is_reported_as_read_back_not_as_asked() {
    let state = Arc::new(Mutex::new(LoginState::Off));
    // The system takes the call and changes nothing.
    let backends = Backends {
        login: Some(Box::new(FakeLogin(Arc::clone(&state), false))),
        ..Backends::default()
    };
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    events(&desktop, 2);
    desktop.send(Command::SetLogin(true));
    assert_eq!(
        events(&desktop, 1),
        [Event::Login {
            asked: Some(true),
            change: Ok(()),
            read: Ok(LoginState::Off)
        }]
    );
}

#[test]
fn the_tray_starts_once_then_updates_and_a_failed_start_is_tried_again() {
    let log = Arc::new(Log::default());
    let sink = Arc::new(Mutex::new(None));
    let tray = FakeTray {
        log: Arc::clone(&log),
        starts: Arc::new(AtomicUsize::new(0)),
        fail_first: 1,
        sink: Arc::clone(&sink),
    };
    let backends = Backends {
        tray: Some(Box::new(tray)),
        ..Backends::default()
    };
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    events(&desktop, 2);
    desktop.send(Command::ShowTray(model("a")));
    assert_eq!(
        events(&desktop, 1),
        [Event::Tray(TrayStatus::Failed(DesktopError::NoService))]
    );
    desktop.send(Command::ShowTray(model("b")));
    assert_eq!(events(&desktop, 1), [Event::Tray(TrayStatus::Shown)]);
    desktop.send(Command::ShowTray(model("c")));
    desktop.send(Command::HideTray);
    assert_eq!(events(&desktop, 1), [Event::Tray(TrayStatus::Hidden)]);
    assert_eq!(log.take(), ["start b", "show c", "stop"]);
}

#[test]
fn a_tray_click_reaches_the_app_and_wakes_it() {
    let sink = Arc::new(Mutex::new(None));
    let tray = FakeTray {
        log: Arc::new(Log::default()),
        starts: Arc::new(AtomicUsize::new(0)),
        fail_first: 0,
        sink: Arc::clone(&sink),
    };
    let backends = Backends {
        tray: Some(Box::new(tray)),
        ..Backends::default()
    };
    let (wake, woken) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    events(&desktop, 2);
    desktop.send(Command::ShowTray(model("a")));
    events(&desktop, 1);
    let before = woken.load(Ordering::SeqCst);
    let click = sink.lock().unwrap().clone().unwrap();
    click(TrayEvent::Choose(ActionId(7), 2));
    assert_eq!(
        events(&desktop, 1),
        [Event::TrayEvent(TrayEvent::Choose(ActionId(7), 2))]
    );
    assert_eq!(woken.load(Ordering::SeqCst), before + 1);
}

/// Players held by the test: what pausing finds, what they report, and what was asked of them.
#[derive(Default)]
struct PlayerState {
    /// What the next pause answers.
    pause: Option<Result<PauseReport, DesktopError>>,
    /// What the players reported, for the next look.
    reports: Vec<Observation>,
    lost: bool,
    /// The players each resume was asked for.
    resumed: Vec<Vec<PlayerToken>>,
}

struct FakePlayers(Arc<Mutex<PlayerState>>);

impl Players for FakePlayers {
    fn probe(&self) -> Result<(), DesktopError> {
        Ok(())
    }
    fn pause_playing(&mut self) -> Result<PauseReport, DesktopError> {
        self.0
            .lock()
            .unwrap()
            .pause
            .take()
            .unwrap_or(Ok(PauseReport::default()))
    }
    fn resume(&mut self, players: &[PlayerToken]) -> Result<ResumeReport, DesktopError> {
        let mut state = self.0.lock().unwrap();
        state.resumed.push(players.to_vec());
        Ok(ResumeReport {
            resumed: players.len(),
            skipped: 0,
        })
    }
    fn observe(&mut self) -> Observations {
        let mut state = self.0.lock().unwrap();
        Observations {
            seen: std::mem::take(&mut state.reports),
            lost: std::mem::take(&mut state.lost),
        }
    }
}

fn token(n: u64) -> PlayerToken {
    PlayerToken::from_number(n)
}

fn with_players(state: &Arc<Mutex<PlayerState>>) -> Desktop {
    let players = FakePlayers(Arc::clone(state));
    let backends = Backends {
        players: Some(Box::new(players)),
        ..Backends::default()
    };
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    events(&desktop, 2);
    desktop
}

#[test]
fn with_no_players_backend_pausing_is_not_on_this_system() {
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(Backends::default, wake);
    events(&desktop, 2);
    desktop.send(Command::Players(PlayerCommand::Probe));
    desktop.send(Command::Players(PlayerCommand::Pause { request: 1 }));
    desktop.send(Command::Players(PlayerCommand::Resume {
        request: 2,
        players: vec![token(1)],
    }));
    assert_eq!(
        events(&desktop, 3),
        [
            Event::Players(Err(DesktopError::NotOnThisSystem)),
            Event::Paused {
                request: 1,
                result: Err(DesktopError::NotOnThisSystem)
            },
            Event::Resumed {
                request: 2,
                result: Err(DesktopError::NotOnThisSystem)
            },
        ]
    );
}

#[test]
fn a_pause_is_answered_with_the_players_paused_and_those_still_playing() {
    let state = Arc::new(Mutex::new(PlayerState::default()));
    let desktop = with_players(&state);
    desktop.send(Command::Players(PlayerCommand::Probe));
    assert_eq!(events(&desktop, 1), [Event::Players(Ok(()))]);
    let report = PauseReport {
        paused: vec![token(1), token(2)],
        still_playing: 1,
    };
    state.lock().unwrap().pause = Some(Ok(report.clone()));
    desktop.send(Command::Players(PlayerCommand::Pause { request: 7 }));
    assert_eq!(
        events(&desktop, 1),
        [Event::Paused {
            request: 7,
            result: Ok(report)
        }]
    );
}

#[test]
fn a_player_used_after_the_pause_is_reported_and_not_resumed() {
    let state = Arc::new(Mutex::new(PlayerState::default()));
    let desktop = with_players(&state);
    state.lock().unwrap().pause = Some(Ok(PauseReport {
        paused: vec![token(1), token(2)],
        still_playing: 0,
    }));
    desktop.send(Command::Players(PlayerCommand::Pause { request: 1 }));
    events(&desktop, 1);
    // Player 2 is played, then paused again; player 1 only echoes our pause.
    state.lock().unwrap().reports = vec![
        Observation::Status(token(1), PlayStatus::Paused),
        Observation::Status(token(2), PlayStatus::Playing),
        Observation::Status(token(2), PlayStatus::Paused),
    ];
    // Watched players are looked at without any command.
    assert_eq!(events(&desktop, 1), [Event::PlayerTouched(token(2))]);
    desktop.send(Command::Players(PlayerCommand::Resume {
        request: 2,
        players: vec![token(1), token(2)],
    }));
    assert_eq!(
        events(&desktop, 1),
        [Event::Resumed {
            request: 2,
            result: Ok(ResumeReport {
                resumed: 1,
                skipped: 1
            })
        }]
    );
    assert_eq!(state.lock().unwrap().resumed, [vec![token(1)]]);
}

#[test]
fn lost_reports_resume_nothing() {
    let state = Arc::new(Mutex::new(PlayerState::default()));
    let desktop = with_players(&state);
    state.lock().unwrap().pause = Some(Ok(PauseReport {
        paused: vec![token(1)],
        still_playing: 0,
    }));
    desktop.send(Command::Players(PlayerCommand::Pause { request: 1 }));
    events(&desktop, 1);
    state.lock().unwrap().lost = true;
    assert_eq!(events(&desktop, 1), [Event::PlayerTouched(token(1))]);
    desktop.send(Command::Players(PlayerCommand::Resume {
        request: 2,
        players: vec![token(1)],
    }));
    assert_eq!(
        events(&desktop, 1),
        [Event::Resumed {
            request: 2,
            result: Ok(ResumeReport {
                resumed: 0,
                skipped: 1
            })
        }]
    );
    assert_eq!(state.lock().unwrap().resumed, [Vec::<PlayerToken>::new()]);
}

#[test]
fn a_player_never_paused_for_the_app_is_not_resumed() {
    let state = Arc::new(Mutex::new(PlayerState::default()));
    let desktop = with_players(&state);
    desktop.send(Command::Players(PlayerCommand::Resume {
        request: 1,
        players: vec![token(9)],
    }));
    assert_eq!(
        events(&desktop, 1),
        [Event::Resumed {
            request: 1,
            result: Ok(ResumeReport {
                resumed: 0,
                skipped: 1
            })
        }]
    );
}

#[test]
fn forgotten_players_are_no_longer_watched() {
    let state = Arc::new(Mutex::new(PlayerState::default()));
    let desktop = with_players(&state);
    state.lock().unwrap().pause = Some(Ok(PauseReport {
        paused: vec![token(1)],
        still_playing: 0,
    }));
    desktop.send(Command::Players(PlayerCommand::Pause { request: 1 }));
    events(&desktop, 1);
    desktop.send(Command::Players(PlayerCommand::Forget(vec![token(1)])));
    desktop.send(Command::Players(PlayerCommand::Probe));
    assert_eq!(events(&desktop, 1), [Event::Players(Ok(()))]);
    state.lock().unwrap().reports = vec![Observation::Status(token(1), PlayStatus::Playing)];
    desktop.send(Command::Players(PlayerCommand::Probe));
    // Only the probe's answer: player 1 is nobody's now.
    assert_eq!(events(&desktop, 1), [Event::Players(Ok(()))]);
    std::thread::sleep(PLAYERS_EVERY.saturating_mul(2));
    assert_eq!(desktop.poll(), []);
}

/// A sound system: a headset that mutes as asked, and Keep music quality that refuses to turn on
/// when `refuse_keep`.
struct FakeMics {
    reading: MicReading,
    refuse_keep: bool,
}

fn headset_id() -> DeviceId {
    DeviceId::from_bytes([3; 16])
}

impl Microphones for FakeMics {
    fn read(&mut self) -> Result<MicReading, DesktopError> {
        Ok(self.reading.clone())
    }
    fn set_mute(&mut self, device: DeviceId, mute: bool) -> Result<MicReading, DesktopError> {
        let headset = self
            .reading
            .headsets
            .get_mut(&device)
            .ok_or_else(|| DesktopError::Refused("not listed".into()))?;
        headset.muted = mute;
        Ok(self.reading.clone())
    }
    fn set_keep(&mut self, keep: bool) -> Result<MicReading, DesktopError> {
        if self.refuse_keep {
            return Err(DesktopError::Refused(
                "the setting did not read back".into(),
            ));
        }
        self.reading.keep = if keep { Keep::On } else { Keep::Off };
        Ok(self.reading.clone())
    }
}

fn unmuted() -> MicReading {
    MicReading {
        headsets: std::collections::BTreeMap::from([(
            headset_id(),
            Headset {
                muted: false,
                quality: Quality::Music,
            },
        )]),
        keep: Keep::Off,
        other_mic: true,
    }
}

fn with_mics(refuse_keep: bool) -> Desktop {
    let backends = Backends {
        mics: Some(Box::new(FakeMics {
            reading: unmuted(),
            refuse_keep,
        })),
        ..Backends::default()
    };
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    events(&desktop, 2);
    desktop
}

#[test]
fn with_no_microphone_backend_every_ask_is_not_on_this_system() {
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(Backends::default, wake);
    events(&desktop, 2);
    desktop.send(Command::Mic(MicCommand::Read));
    desktop.send(Command::Mic(MicCommand::SetMute {
        request: 4,
        device: headset_id(),
        mute: true,
    }));
    desktop.send(Command::Mic(MicCommand::SetKeep {
        request: 5,
        keep: true,
    }));
    let none = Err(DesktopError::NotOnThisSystem);
    assert_eq!(
        events(&desktop, 3),
        [
            Event::Mic {
                request: None,
                result: none.clone()
            },
            Event::Mic {
                request: Some(4),
                result: none.clone()
            },
            Event::Mic {
                request: Some(5),
                result: none
            },
        ]
    );
}

#[test]
fn a_read_and_each_write_are_answered_with_the_reading_that_confirms_them() {
    let desktop = with_mics(false);
    desktop.send(Command::Mic(MicCommand::Read));
    desktop.send(Command::Mic(MicCommand::SetMute {
        request: 1,
        device: headset_id(),
        mute: true,
    }));
    desktop.send(Command::Mic(MicCommand::SetKeep {
        request: 2,
        keep: true,
    }));
    let mut muted = unmuted();
    if let Some(h) = muted.headsets.get_mut(&headset_id()) {
        h.muted = true;
    }
    let mut kept = muted.clone();
    kept.keep = Keep::On;
    assert_eq!(
        events(&desktop, 3),
        [
            Event::Mic {
                request: None,
                result: Ok(unmuted())
            },
            Event::Mic {
                request: Some(1),
                result: Ok(muted)
            },
            Event::Mic {
                request: Some(2),
                result: Ok(kept)
            },
        ]
    );
}

#[test]
fn a_write_the_sound_system_refuses_is_answered_with_its_error() {
    let desktop = with_mics(true);
    desktop.send(Command::Mic(MicCommand::SetKeep {
        request: 7,
        keep: true,
    }));
    desktop.send(Command::Mic(MicCommand::SetMute {
        request: 8,
        device: DeviceId::from_bytes([9; 16]),
        mute: true,
    }));
    assert_eq!(
        events(&desktop, 2),
        [
            Event::Mic {
                request: Some(7),
                result: Err(DesktopError::Refused(
                    "the setting did not read back".into()
                ))
            },
            Event::Mic {
                request: Some(8),
                result: Err(DesktopError::Refused("not listed".into()))
            },
        ]
    );
}

/// A sound system whose headset plays AAC and switches as asked, or refuses every switch.
struct FakeCodecs {
    reading: CodecReading,
    refuse: bool,
}

fn on(codec: Codec) -> CodecReading {
    CodecReading {
        headsets: std::collections::BTreeMap::from([(
            headset_id(),
            HeadsetCodec {
                link: Link::Music(codec),
                offered: vec![Offer::Named(Codec::Aac), Offer::Named(Codec::Sbc)],
            },
        )]),
    }
}

impl Codecs for FakeCodecs {
    fn read(&mut self) -> Result<CodecReading, DesktopError> {
        Ok(self.reading.clone())
    }
    fn switch(&mut self, _device: DeviceId, to: &Offer) -> Result<CodecReading, DesktopError> {
        if self.refuse {
            return Err(DesktopError::Refused("the codec did not read back".into()));
        }
        if let (Some(h), Offer::Named(codec)) = (self.reading.headsets.get_mut(&headset_id()), to) {
            h.link = Link::Music(codec.clone());
        }
        Ok(self.reading.clone())
    }
}

fn with_codecs(refuse: bool) -> Desktop {
    let backends = Backends {
        codecs: Some(Box::new(FakeCodecs {
            reading: on(Codec::Aac),
            refuse,
        })),
        ..Backends::default()
    };
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    events(&desktop, 2);
    desktop
}

#[test]
fn with_no_codec_backend_every_ask_is_not_on_this_system() {
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(Backends::default, wake);
    events(&desktop, 2);
    desktop.send(Command::Codec(CodecCommand::Read));
    desktop.send(Command::Codec(CodecCommand::Switch {
        request: 7,
        device: headset_id(),
        to: Offer::Best,
    }));
    let none = Err(DesktopError::NotOnThisSystem);
    assert_eq!(
        events(&desktop, 2),
        [
            Event::Codec {
                request: None,
                result: none.clone()
            },
            Event::Codec {
                request: Some(7),
                result: none
            },
        ]
    );
}

#[test]
fn a_codec_read_and_switch_are_answered_with_the_reading_that_confirms_them() {
    let desktop = with_codecs(false);
    desktop.send(Command::Codec(CodecCommand::Read));
    desktop.send(Command::Codec(CodecCommand::Switch {
        request: 1,
        device: headset_id(),
        to: Offer::Named(Codec::Sbc),
    }));
    assert_eq!(
        events(&desktop, 2),
        [
            Event::Codec {
                request: None,
                result: Ok(on(Codec::Aac))
            },
            Event::Codec {
                request: Some(1),
                result: Ok(on(Codec::Sbc))
            },
        ]
    );
}

#[test]
fn a_failed_switch_is_followed_by_a_fresh_reading() {
    let desktop = with_codecs(true);
    desktop.send(Command::Codec(CodecCommand::Switch {
        request: 2,
        device: headset_id(),
        to: Offer::Named(Codec::Sbc),
    }));
    assert_eq!(
        events(&desktop, 2),
        [
            Event::Codec {
                request: Some(2),
                result: Err(DesktopError::Refused("the codec did not read back".into()))
            },
            Event::Codec {
                request: None,
                result: Ok(on(Codec::Aac))
            },
        ]
    );
}
