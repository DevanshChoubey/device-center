#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers outside #[test] functions: an app that cannot start must stop the test"
)]

use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dc_core::{Clock, DeviceId, Reading, Timestamp, WriteState};
use tokio::io::AsyncWriteExt as _;
use tokio::net::UnixStream;

use super::wire::{self, Call, Hello, Request, Update};
use super::*;
use crate::testing::{self, ReplayOptions};
use crate::{
    ApiError, DeviceManager, DeviceSnapshot, EqPreset, LinkChange, ListeningMode, ManagerConfig,
    NcAsmSetting, Repaint, Setting, WriteOutcome,
};

// derived-upstream: BudsLink sonySocketV1.js, commit c7d169b (header of the fixture).
const INIT: &str = include_str!("../../tests/fixtures/xm4_init_derived.txt");

fn quiet() -> Repaint {
    Arc::new(|| {})
}

/// A window that never comes to the front.
fn unseen() -> Show {
    Arc::new(drop)
}

fn base() -> tempfile::TempDir {
    // Short: macOS allows 104 bytes for a socket path.
    tempfile::Builder::new().prefix("dc").tempdir().unwrap()
}

fn manager() -> DeviceManager {
    let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
    let clock = Clock::fixed(Timestamp::from_millis(1_000));
    DeviceManager::start(transport, clock, quiet(), ManagerConfig::new([0; 32])).unwrap()
}

fn listen(base: &Path) -> Listener {
    match claim_in(base) {
        Claim::Only(listener) => listener,
        other @ (Claim::AnotherRuns | Claim::NoPlace(_)) => panic!("{other:?}"),
    }
}

/// An app on the recorded headphones, and a client of it that has every device.
fn app(base: &Path) -> (DeviceManager, Client) {
    let manager = manager();
    manager.serve(listen(base), unseen());
    let client = Client::find_in(base, quiet()).unwrap().unwrap();
    client.listed().wait().unwrap();
    (manager, client)
}

fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(30), "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn headphones(client: &Client) -> DeviceSnapshot {
    client.devices().remove(0)
}

#[test]
fn a_client_sees_each_device_exactly_as_the_app_does() {
    let base = base();
    let (manager, client) = app(base.path());
    until("the headphones were read", || {
        manager.devices()[0].battery.len() == 1 && client.devices() == manager.devices()
    });
    assert!(headphones(&client).model.is_some());
}

#[test]
fn a_client_changes_a_setting_only_once_the_device_confirms() {
    let base = base();
    let (manager, client) = app(base.path());
    until("the headphones were read", || {
        matches!(headphones(&client).listening, Reading::Value { .. })
    });
    let id = headphones(&client).id;
    // Out of range: refused by the same check as the app's own requests.
    let loud = Setting::EqBands([99; 6]);
    let refused = client.set(&id, loud).wait();
    assert!(
        matches!(refused, Err(ApiError::InvalidValue { .. })),
        "{refused:?}"
    );
    // The recording answers no write, so it must not count.
    let off = Setting::Listening(NcAsmSetting {
        mode: ListeningMode::Off,
        focus_on_voice: false,
        ambient_level: 0,
    });
    assert_eq!(client.set(&id, off).wait(), Ok(WriteOutcome::NotConfirmed));
    let shown = match manager.devices().remove(0).listening {
        Reading::Value { value, .. } => value,
        other @ (Reading::Unsupported { .. } | Reading::Error(_)) => panic!("{other:?}"),
    };
    assert!(
        matches!(shown, WriteState::NotConfirmed { .. }),
        "{shown:?}"
    );
}

#[test]
fn a_client_connects_and_disconnects() {
    let base = base();
    let (_manager, client) = app(base.path());
    let id = headphones(&client).id;
    assert_eq!(client.disconnect(&id).wait(), Ok(LinkChange::Changed));
    assert_eq!(client.connect(&id).wait(), Ok(LinkChange::Changed));
    let nobody = DeviceId::from_bytes([9; 16]);
    assert_eq!(client.connect(&nobody).wait(), Err(ApiError::DeviceUnknown));
}

#[test]
fn closing_the_app_ends_requests_and_leaves_no_devices() {
    let base = base();
    let (manager, client) = app(base.path());
    until("the headphones were read", || {
        matches!(headphones(&client).listening, Reading::Value { .. })
    });
    let id = headphones(&client).id;
    let waiting = client.set(&id, Setting::Dsee(true));
    manager.shutdown().wait().unwrap();
    // Either the session gave the write up first, or the connection ended.
    assert!(!matches!(waiting.wait(), Ok(WriteOutcome::Confirmed)));
    until("the client noticed", || client.closed());
    assert_eq!(client.devices(), []);
    assert_eq!(client.connect(&id).wait(), Err(ApiError::Shutdown));
    // The socket is gone with the app.
    until("the socket was removed", || {
        Client::find_in(base.path(), quiet()).unwrap().is_none()
    });
}

/// An app on the recorded headphones whose server runs `on_stop` when it learns of the
/// shutdown, before it acts on it.
fn app_pausing(base: &Path, on_stop: impl FnOnce(&Path) + Send + 'static) -> DeviceManager {
    let manager = manager();
    let listener = listen(base);
    *listener.on_stop.lock().unwrap() = Some(place::OnStop(Box::new(on_stop)));
    manager.serve(listener, unseen());
    manager.listed().wait().unwrap();
    manager
}

#[test]
fn the_socket_is_gone_once_the_app_has_closed() {
    let base = base();
    // The server is slow to act on the shutdown.
    let manager = app_pausing(base.path(), |_| {
        std::thread::sleep(Duration::from_millis(300));
    });
    manager.shutdown().wait().unwrap();
    // No waiting: a client never finds a socket that nobody will answer.
    assert!(Client::find_in(base.path(), quiet()).unwrap().is_none());
}

#[test]
fn a_client_that_comes_while_the_app_closes_is_answered() {
    let base = base();
    let (came, arrived) = std::sync::mpsc::channel();
    // Connects while the socket is still there, before the server acts on the shutdown.
    let manager = app_pausing(base.path(), move |path| {
        let found = std::os::unix::net::UnixStream::connect(path);
        came.send(found).unwrap();
    });
    let closing = std::thread::spawn(move || manager.shutdown().wait());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    // Either the socket was gone already, or the app says hello before it closes.
    if let Ok(stream) = arrived.recv().unwrap() {
        runtime.block_on(async {
            stream.set_nonblocking(true).unwrap();
            let mut stream = UnixStream::from_std(stream).unwrap();
            wire::write(&mut stream, &Hello::ours()).await.unwrap();
            let hello =
                tokio::time::timeout(Duration::from_secs(20), wire::read::<Hello>(&mut stream));
            let hello = hello.await.unwrap();
            assert_eq!(hello.map(|h| h.version).ok(), Some(Hello::ours().version));
        });
    }
    assert_eq!(closing.join().unwrap(), Ok(()));
    assert!(Client::find_in(base.path(), quiet()).unwrap().is_none());
}

#[test]
fn one_app_runs_at_a_time_and_a_crash_leaves_nothing_in_the_way() {
    let base = base();
    assert!(Client::find_in(base.path(), quiet()).unwrap().is_none());
    let first = listen(base.path());
    assert!(matches!(claim_in(base.path()), Claim::AnotherRuns));
    drop(first);
    // A crash leaves the socket file, with nobody listening.
    let path = base.path().join("device-center/control.sock");
    drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
    assert!(path.exists());
    assert!(Client::find_in(base.path(), quiet()).unwrap().is_none());
    let _second = listen(base.path());
}

#[test]
fn the_app_answers_show_only_once_the_window_is_in_front() {
    let base = base();
    let (asked, window) = std::sync::mpsc::sync_channel(1);
    let manager = manager();
    let show: Show = Arc::new(move |shown| asked.send(shown).unwrap());
    manager.serve(listen(base.path()), show);
    let client = Client::find_in(base.path(), quiet()).unwrap().unwrap();

    let answer = client.show();
    window.recv().unwrap().send(()).unwrap();
    assert_eq!(answer.wait(), Ok(()));

    // The window's thread is stuck.
    let answer = client.show();
    let request = window.recv().unwrap();
    assert!(matches!(answer.wait(), Err(ApiError::Transport(_))));
    assert!(request.is_closed(), "nobody waits for it any more");
}

#[test]
fn only_the_users_own_directory_is_used() {
    let base = base();
    let _app = listen(base.path());
    let dir = base.path().join("device-center");
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&dir.join("control.sock")), 0o600);

    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let open = Client::find_in(base.path(), quiet());
    assert!(matches!(open, Err(ControlError::Unsafe(_))), "{open:?}");
    assert!(matches!(claim_in(base.path()), Claim::NoPlace(_)));

    let linked = self::base();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    symlink(&dir, linked.path().join("device-center")).unwrap();
    assert!(matches!(claim_in(linked.path()), Claim::NoPlace(_)));
}

#[test]
fn the_app_refuses_another_user() {
    let base = base();
    let manager = manager();
    let mut listener = listen(base.path());
    listener.user = listener.user.wrapping_add(1);
    manager.serve(listener, unseen());
    // To this app we are another user: it hangs up without a word.
    let refused = Client::find_in(base.path(), quiet());
    assert!(
        matches!(refused, Err(ControlError::NotAnswering)),
        "{refused:?}"
    );
}

#[test]
fn the_client_refuses_an_app_of_another_user() {
    let base = base();
    let manager = manager();
    let listener = listen(base.path());
    let us = listener.user;
    // This app takes us for its own user, so it does not hang up first. An app that hangs up
    // before the client asks who it is gives `NotAnswering` on macOS instead, which is what made
    // one test of both ends fail there now and then.
    manager.serve(listener, unseen());
    // To this client the app belongs to another user.
    let theirs = Client::find_of(us.wrapping_add(1), base.path(), quiet());
    assert!(matches!(theirs, Err(ControlError::Unsafe(_))), "{theirs:?}");
}

#[test]
fn of_apps_starting_together_one_listens() {
    let base = base();
    let together = std::sync::Barrier::new(8);
    let claims: Vec<Claim> = std::thread::scope(|s| {
        let start = || {
            together.wait();
            claim_in(base.path())
        };
        let apps: Vec<_> = (0..8).map(|_| s.spawn(start)).collect();
        apps.into_iter().map(|a| a.join().unwrap()).collect()
    });
    let count = |f: fn(&Claim) -> bool| claims.iter().filter(|c| f(c)).count();
    assert_eq!(count(|c| matches!(c, Claim::Only(_))), 1, "{claims:?}");
    assert_eq!(count(|c| matches!(c, Claim::AnotherRuns)), 7, "{claims:?}");
}

/// A connection by hand, after the hello.
async fn raw(base: &Path) -> UnixStream {
    let mut stream = UnixStream::connect(base.join("device-center/control.sock"))
        .await
        .unwrap();
    wire::write(&mut stream, &Hello::ours()).await.unwrap();
    let _: Hello = wire::read(&mut stream).await.unwrap();
    stream
}

/// Reads until the app closes the connection; false if it stays open.
async fn is_closed(mut stream: UnixStream) -> bool {
    let read = async { while wire::read::<Update>(&mut stream).await.is_ok() {} };
    tokio::time::timeout(Duration::from_secs(20), read)
        .await
        .is_ok()
}

#[tokio::test]
async fn messages_that_dcx_never_sends_end_the_connection() {
    let base = base();
    let manager = manager();
    manager.serve(listen(base.path()), unseen());

    let mut long = raw(base.path()).await;
    long.write_all(&u32::MAX.to_be_bytes()).await.unwrap();
    assert!(is_closed(long).await, "an oversized message");

    let mut partial = raw(base.path()).await;
    partial.write_all(&[0, 0, 0, 9, b'{']).await.unwrap();
    partial.shutdown().await.unwrap();
    assert!(is_closed(partial).await, "half a message");

    let mut unheard = raw(base.path()).await;
    let raw_value = Setting::EqPreset(EqPreset::Unknown(0x99));
    let call = Call::Set(DeviceId::from_bytes([1; 16]), raw_value);
    wire::write(&mut unheard, &Request { id: 1, call })
        .await
        .unwrap();
    assert!(is_closed(unheard).await, "a raw device value");

    let mut old = UnixStream::connect(base.path().join("device-center/control.sock"))
        .await
        .unwrap();
    let version = "0.0.1".to_owned();
    wire::write(&mut old, &Hello { version }).await.unwrap();
    let _: Hello = wire::read(&mut old).await.unwrap();
    assert!(is_closed(old).await, "another version");
}

#[test]
fn a_client_that_does_not_read_holds_nobody_up() {
    let base = base();
    let (_manager, client) = app(base.path());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    // Asks for far more than the socket holds, and reads none of it.
    let nobody = DeviceId::from_bytes([9; 16]);
    let mut slow = runtime.block_on(raw(base.path()));
    runtime.spawn(async move {
        for n in 0.. {
            let call = Call::Connect(nobody);
            if wire::write(&mut slow, &Request { id: n, call })
                .await
                .is_err()
            {
                return;
            }
        }
    });
    for _ in 0..20 {
        assert_eq!(client.connect(&nobody).wait(), Err(ApiError::DeviceUnknown));
    }
}

#[test]
fn an_app_that_does_not_answer_or_is_another_version_is_an_error() {
    let base = base();
    let listener = listen(base.path());
    let socket = listener.socket.try_clone().unwrap();
    socket.set_nonblocking(false).unwrap();
    let answer = std::thread::spawn(move || {
        // Closes without a word, then answers as another version.
        drop(socket.accept().unwrap());
        let (mut stream, _) = socket.accept().unwrap();
        let body = br#"{"version":"0.0.1"}"#;
        let length = u32::try_from(body.len()).unwrap();
        std::io::Write::write_all(&mut stream, &length.to_be_bytes()).unwrap();
        std::io::Write::write_all(&mut stream, body).unwrap();
        stream
    });
    let silent = Client::find_in(base.path(), quiet()).unwrap_err();
    assert_eq!(silent, ControlError::NotAnswering);
    let app = "0.0.1".to_owned();
    let old = Client::find_in(base.path(), quiet()).unwrap_err();
    assert_eq!(old, ControlError::OtherVersion { app });
    drop(answer.join().unwrap());
}

// derived-doc: coordinator ruling 2026-12-06 (dcx shortcut): the running app answers with the
// choice its own Connect key uses, `last_headphones(manager.last_connected, kept)`. Here no
// connect was asked for through the manager, so the kept id is the answer.
#[test]
fn a_client_gets_the_headphones_the_app_kept() {
    let base = base();
    let manager = manager();
    let kept = DeviceId::from_bytes([9; 16]);
    manager.serve_with(listen(base.path()), unseen(), Arc::new(move || Some(kept)));
    let client = Client::find_in(base.path(), quiet()).unwrap().unwrap();
    client.listed().wait().unwrap();
    assert_eq!(manager.last_connected(), None);
    assert_eq!(client.last_connected().wait(), Ok(Some(kept)));
}

#[test]
fn an_app_that_keeps_nothing_answers_none() {
    let base = base();
    let (manager, client) = app(base.path());
    assert_eq!(manager.last_connected(), None);
    assert_eq!(client.last_connected().wait(), Ok(None));
}

// provenance: behaviour defined here: the app answers the choice of a link as its manager does.
#[test]
fn a_choice_of_a_link_reaches_the_apps_manager() {
    let dir = tempfile::tempdir().unwrap();
    let (_manager, client) = app(dir.path());
    let unknown = DeviceId::from_bytes([9; 16]);
    assert_eq!(
        client.set_apple_link(&unknown, true).wait(),
        Err(ApiError::DeviceUnknown)
    );
}
