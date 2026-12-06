#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers outside #[test] functions: an app that cannot start must stop the test"
)]
//! The Windows pipe end, run on the Windows CI job: the same guarantees as the Unix socket's
//! tests (`tests.rs`) where they apply. Each test has its own pipe (`scope`).

use std::io::{Read as _, Write as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use dc_core::{Clock, Reading, Timestamp};
use tokio::net::windows::named_pipe::ClientOptions;

use super::pipe::claim_scoped;
use super::wire::{self, Hello, Update};
use super::*;
use crate::testing::{self, ReplayOptions};
use crate::{ApiError, DeviceManager, ManagerConfig, Repaint, Setting, WriteOutcome};

// derived-upstream: BudsLink sonySocketV1.js, commit c7d169b (header of the fixture).
const INIT: &str = include_str!("../../tests/fixtures/xm4_init_derived.txt");
/// A SID no process runs as (the null SID).
const NOBODY: &str = "S-1-0-0";

fn quiet() -> Repaint {
    Arc::new(|| {})
}

fn unseen() -> Show {
    Arc::new(drop)
}

/// A pipe of this test alone.
fn scope() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!(
        "t{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    )
}

fn manager() -> DeviceManager {
    let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
    let clock = Clock::fixed(Timestamp::from_millis(1_000));
    DeviceManager::start(transport, clock, quiet(), ManagerConfig::new([0; 32])).unwrap()
}

fn listen(scope: &str) -> Listener {
    match claim_scoped(scope) {
        Claim::Only(listener) => listener,
        other @ (Claim::AnotherRuns | Claim::NoPlace(_)) => panic!("{other:?}"),
    }
}

fn find(scope: &str) -> Result<Option<Client>, ControlError> {
    Client::find_scoped(scope, quiet())
}

/// An app on the recorded headphones, and a client of it that has every device.
fn app(scope: &str) -> (DeviceManager, Client) {
    let manager = manager();
    manager.serve(listen(scope), unseen());
    let client = find(scope).unwrap().unwrap();
    client.listed().wait().unwrap();
    (manager, client)
}

/// An app whose server runs `on_stop` when it learns of the shutdown, before it acts on it.
fn app_pausing(scope: &str, on_stop: impl FnOnce(&str) + Send + 'static) -> DeviceManager {
    let manager = manager();
    let listener = listen(scope);
    *listener.on_stop.lock().unwrap() = Some(Box::new(on_stop));
    manager.serve(listener, unseen());
    manager.listed().wait().unwrap();
    manager
}

fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(30), "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_client_sees_each_device_exactly_as_the_app_does() {
    let scope = scope();
    let (manager, client) = app(&scope);
    until("the client has what the app has", || {
        client.devices() == manager.devices()
    });
    assert_ne!(client.devices().len(), 0);
}

#[test]
fn clients_one_after_another_and_together_are_answered() {
    let scope = scope();
    let (_manager, first) = app(&scope);
    // Each later instance is made with the same access list as the first.
    let second = find(&scope).unwrap().unwrap();
    let third = find(&scope).unwrap().unwrap();
    drop((first, second, third));
    let together: Vec<bool> = std::thread::scope(|s| {
        let all: Vec<_> = (0..4)
            .map(|_| s.spawn(|| find(&scope).is_ok_and(|c| c.is_some())))
            .collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(together, [true; 4]);
}

#[test]
fn closing_the_app_ends_requests_and_leaves_no_devices() {
    let scope = scope();
    let (manager, client) = app(&scope);
    until("the headphones were read", || {
        client
            .devices()
            .first()
            .is_some_and(|d| matches!(d.listening, Reading::Value { .. }))
    });
    let id = client.devices().remove(0).id;
    let waiting = client.set(&id, Setting::Dsee(true));
    manager.shutdown().wait().unwrap();
    assert!(!matches!(waiting.wait(), Ok(WriteOutcome::Confirmed)));
    until("the client noticed", || client.closed());
    assert_eq!(client.devices(), []);
    assert_eq!(client.connect(&id).wait(), Err(ApiError::Shutdown));
    // The pipe is gone with the app: no waiting.
    assert!(find(&scope).unwrap().is_none());
}

#[test]
fn the_pipe_is_gone_once_the_app_has_closed() {
    let scope = scope();
    // The server is slow to act on the shutdown.
    let manager = app_pausing(&scope, |_| std::thread::sleep(Duration::from_millis(300)));
    manager.shutdown().wait().unwrap();
    assert!(find(&scope).unwrap().is_none());
}

#[test]
fn a_client_that_comes_while_the_app_closes_is_answered() {
    let scope = scope();
    let (came, arrived) = std::sync::mpsc::channel();
    // Opens the pipe while it still listens, before the server acts on the shutdown.
    let manager = app_pausing(&scope, move |name| {
        let opened = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(name);
        came.send(opened).unwrap();
    });
    let closing = std::thread::spawn(move || manager.shutdown().wait());
    if let Ok(mut pipe) = arrived.recv().unwrap() {
        // The hello by hand, framed as `wire` frames it.
        let body = serde_json::to_vec(&Hello::ours()).unwrap();
        let length = u32::try_from(body.len()).unwrap().to_be_bytes();
        pipe.write_all(&length).unwrap();
        pipe.write_all(&body).unwrap();
        let mut length = [0; 4];
        pipe.read_exact(&mut length).unwrap();
        let mut body = vec![0; usize::try_from(u32::from_be_bytes(length)).unwrap()];
        pipe.read_exact(&mut body).unwrap();
        let hello: Hello = serde_json::from_slice(&body).unwrap();
        assert_eq!(hello.version, Hello::ours().version);
    }
    assert_eq!(closing.join().unwrap(), Ok(()));
    assert!(find(&scope).unwrap().is_none());
}

#[test]
fn one_app_runs_at_a_time_and_the_next_takes_over_after_it() {
    let scope = scope();
    let first = listen(&scope);
    assert!(matches!(claim_scoped(&scope), Claim::AnotherRuns));
    drop(first);
    let manager = manager();
    manager.serve(listen(&scope), unseen());
    assert!(matches!(claim_scoped(&scope), Claim::AnotherRuns));
    manager.shutdown().wait().unwrap();
    assert!(matches!(claim_scoped(&scope), Claim::Only(_)));
}

// An instance handle can close after the server has ended: the runtime closes it only once the
// system has cancelled what was pending on it (run 47567434068). The hook keeps one open that
// long; the manager may not answer its shutdown until it is closed.
#[test]
fn the_next_app_takes_over_even_when_a_handle_closes_late() {
    let scope = scope();
    let manager = manager();
    let listener = listen(&scope);
    *listener.on_finish.lock().unwrap() = Some(Box::new(|name: &str| {
        let identity = dc_desktop_windows::pipe::Identity::current().unwrap();
        let late = dc_desktop_windows::pipe::Instance::create(name, &identity, false).unwrap();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(late);
        });
    }));
    manager.serve(listener, unseen());
    manager.listed().wait().unwrap();
    manager.shutdown().wait().unwrap();
    let next = claim_scoped(&scope);
    assert!(matches!(next, Claim::Only(_)), "{next:?}");
}

// A new app that claimed the pipe while the old one waits for it to go is not taken for the
// old one's: the wait ends at once. Here the instance left open belongs to this process, which
// the old app takes for another (`process`), and it stays open for longer than the wait lasts.
#[test]
fn a_closing_app_does_not_wait_on_the_next_apps_pipe() {
    let scope = scope();
    let manager = manager();
    let mut listener = listen(&scope);
    listener.process = 0;
    let (kept, keep) = std::sync::mpsc::channel();
    *listener.on_finish.lock().unwrap() = Some(Box::new(move |name: &str| {
        let identity = dc_desktop_windows::pipe::Identity::current().unwrap();
        let next = dc_desktop_windows::pipe::Instance::create(name, &identity, false).unwrap();
        kept.send(next).unwrap();
    }));
    manager.serve(listener, unseen());
    manager.listed().wait().unwrap();
    let started = Instant::now();
    manager.shutdown().wait().unwrap();
    let next = keep.recv().unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    drop(next);
}

#[test]
fn of_apps_starting_together_one_listens() {
    let scope = scope();
    let together = std::sync::Barrier::new(8);
    let claims: Vec<Claim> = std::thread::scope(|s| {
        let start = || {
            together.wait();
            claim_scoped(&scope)
        };
        let all: Vec<_> = (0..8).map(|_| s.spawn(start)).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let count = |f: fn(&Claim) -> bool| claims.iter().filter(|c| f(c)).count();
    assert_eq!(count(|c| matches!(c, Claim::Only(_))), 1, "{claims:?}");
    assert_eq!(count(|c| matches!(c, Claim::AnotherRuns)), 7, "{claims:?}");
}

#[test]
fn the_app_refuses_another_user() {
    let scope = scope();
    let manager = manager();
    let mut listener = listen(&scope);
    listener.user = NOBODY.to_owned();
    manager.serve(listener, unseen());
    // To this app we are another user: it hangs up without a word.
    let refused = find(&scope);
    assert!(
        matches!(refused, Err(ControlError::NotAnswering)),
        "{refused:?}"
    );
}

#[test]
fn the_client_refuses_an_app_of_another_user() {
    let scope = scope();
    let manager = manager();
    let listener = listen(&scope);
    let name = listener.name.clone();
    manager.serve(listener, unseen());
    let theirs = Client::find_as(NOBODY, &name, quiet());
    assert!(matches!(theirs, Err(ControlError::Unsafe(_))), "{theirs:?}");
}

#[tokio::test]
async fn an_app_of_another_version_says_so_and_hangs_up() {
    let scope = scope();
    let manager = manager();
    let listener = listen(&scope);
    let name = listener.name.clone();
    manager.serve(listener, unseen());
    let mut old = ClientOptions::new().open(&name).unwrap();
    let version = "0.0.1".to_owned();
    wire::write(&mut old, &Hello { version }).await.unwrap();
    let theirs: Hello = wire::read(&mut old).await.unwrap();
    assert_eq!(theirs.version, Hello::ours().version);
    let read = async { while wire::read::<Update>(&mut old).await.is_ok() {} };
    assert!(
        tokio::time::timeout(Duration::from_secs(20), read)
            .await
            .is_ok()
    );
}

// derived-doc: coordinator ruling 2026-12-06 (dcx shortcut), as the Unix socket's
// `a_client_gets_the_headphones_the_app_kept`: the answer is the app's Connect choice,
// `last_headphones(manager.last_connected, kept)`; no connect was asked for through the manager.
#[test]
fn a_client_gets_the_headphones_the_app_kept() {
    let scope = scope();
    let manager = manager();
    let kept = dc_core::DeviceId::from_bytes([9; 16]);
    manager.serve_with(listen(&scope), unseen(), Arc::new(move || Some(kept)));
    let client = find(&scope).unwrap().unwrap();
    client.listed().wait().unwrap();
    assert_eq!(manager.last_connected(), None);
    assert_eq!(client.last_connected().wait(), Ok(Some(kept)));
}

#[test]
fn an_app_that_keeps_nothing_answers_none() {
    let scope = scope();
    let (manager, client) = app(&scope);
    assert_eq!(manager.last_connected(), None);
    assert_eq!(client.last_connected().wait(), Ok(None));
}
